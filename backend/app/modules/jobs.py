"""Arka plan işleri. Kuyruk veritabanındadır, yarım kalan işler açılışta işaretlenir."""
import json
import logging
import threading
import time

from .. import db, ffmpeg

HANDLERS = {}
_wake = threading.Condition()
_stop = False
_cancel = set()
log = logging.getLogger('studio.jobs')


class Job:
    def __init__(self, row):
        self.id, self.payload, self.project_id = row['id'], json.loads(row['payload']), row['project_id']
        self._last = 0

    def cancelled(self):
        return _stop or self.id in _cancel

    def check(self):
        if self.cancelled():
            raise ffmpeg.Cancelled

    def update(self, progress, message):
        now = time.monotonic()
        if now - self._last > .25 or progress in (0, 1):
            self._last = now
            db.connect().execute('UPDATE jobs SET progress=%s,message=%s WHERE id=%s', (progress, message, self.id))


def handler(kind):
    def register(fn):
        HANDLERS[kind] = fn
        return fn
    return register


def add(kind, payload, project_id=None):
    with db.write() as conn:
        same = conn.execute("SELECT id FROM jobs WHERE kind=%s AND payload=%s AND status IN ('queued','running')",
                            (kind, json.dumps(payload, sort_keys=True))).fetchone()
        job_id = same['id'] if same else conn.execute(
            'INSERT INTO jobs(kind,payload,project_id,message) VALUES(%s,%s,%s,%s) RETURNING id',
            (kind, json.dumps(payload, sort_keys=True), project_id, 'Sırada')).fetchone()['id']
    with _wake:
        _wake.notify_all()
    return get(job_id)


def get(job_id):
    row = db.connect().execute('SELECT * FROM jobs WHERE id=%s', (job_id,)).fetchone()
    if not row:
        raise LookupError('İş bulunamadı.')
    data = dict(row)
    data.pop('payload')
    data['result'] = json.loads(row['result']) if row['result'] else None
    return data


def cancel(job_id):
    with db.write() as conn:
        done = conn.execute("UPDATE jobs SET status='cancelled',message='İptal edildi' WHERE id=%s AND status='queued'",
                            (job_id,)).rowcount
        if not done and conn.execute("SELECT 1 FROM jobs WHERE id=%s AND status='running'", (job_id,)).fetchone():
            _cancel.add(job_id)
    return get(job_id)


def _claim():
    with db.write() as conn:
        row = conn.execute("""UPDATE jobs SET status='running',message='Başladı' WHERE id=(
            SELECT id FROM jobs WHERE status='queued' ORDER BY id LIMIT 1 FOR UPDATE SKIP LOCKED) RETURNING *""").fetchall()
    return row[0] if row else None


def _loop():
    while not _stop:
        row = _claim()
        if row is None:
            with _wake:
                _wake.wait(2)
            continue
        job = Job(row)
        try:
            result, status, message = HANDLERS[row['kind']](job), 'done', 'Tamamlandı'
        except ffmpeg.Cancelled:
            result, status, message = None, 'cancelled', 'İptal edildi'
        except Exception as exc:
            log.error('İş %s başarısız: %s', job.id, exc, exc_info=not isinstance(exc, (ValueError, LookupError)))
            result, status, message = None, 'failed', str(exc)[:800]
        _cancel.discard(job.id)
        db.connect().execute('UPDATE jobs SET status=%s,message=%s,result=%s,progress=CASE WHEN %s=\'done\' THEN 1 ELSE progress END WHERE id=%s',
                             (status, message, json.dumps(result, ensure_ascii=False) if result else None, status, job.id))


def start(workers=2):
    global _stop
    _stop = False
    db.connect().execute("UPDATE jobs SET status='failed',message='Uygulama kapandığı için yarım kaldı. Yeniden başlatın.' "
                         "WHERE status='running'")
    threads = [threading.Thread(target=_loop, daemon=True, name=f'job-{i}') for i in range(workers)]
    for thread in threads:
        thread.start()
    return threads


def stop(threads):
    global _stop
    _stop = True
    with _wake:
        _wake.notify_all()
    for thread in threads:
        thread.join(5)
