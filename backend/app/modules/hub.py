"""Hugging Face'teki Risale-i Nur ses arşivini indirir, MinIO'ya yükler ve dizine ekler.

Yarıda kesilirse yeniden çalıştırmak yeterlidir: biten kayıtlar atlanır.
"""
import collections
import hashlib
import io
import json
import re
import shutil
import subprocess
import threading
import time
import wave
from concurrent.futures import ThreadPoolExecutor, as_completed

import httpx

from .. import cache, config, db, ffmpeg, media
from . import archive, books

HOST = 'https://huggingface.co'
# Sürümler sabittir: arşiv sonradan değişse de dizin ile ses birbirini tutar.
TALKS = ('risaleinur/risale-i-nur-sohbet', 'bc48a46e2517ce14db3c687aeb28c6ffaaa35a3b')
CORPUS = ('risaleinur/risale-nur-audio', '6f5104b83e32ff7953804c6142609f02e5d9a7b6')
CLIPS = ('risaleinur/risalei-nur-text-audio', '4fdd896679054339a1ef8342a88b598e9e8b4508')
TALK_CREDIT = 'Prof. Dr. Şener Dilek, Risale-i Nur Sohbet veri kümesi, izinle | https://huggingface.co/datasets/risaleinur/risale-i-nur-sohbet'
BOOK_CREDIT = 'RNK Neşriyat, yazılı izinle, CC BY 4.0, cümleler birleştirildi | https://huggingface.co/datasets/risaleinur/risalei-nur-text-audio'
RATE = 16000
MISSING = 2.0  # Arşivde bulunmayan cümlenin yerine konan sessizlik (sn)
SHORT = re.compile(r'^(?:prof|doç|dr|hz|sn|vb|vs|bkz|yy|no|cilt|s|c|\d+|[^\W\d_])\.$', re.I)

_http = httpx.Client(follow_redirects=True, timeout=httpx.Timeout(30, read=60), limits=httpx.Limits(max_connections=16))


def say(text):
    print(time.strftime('%H:%M:%S'), text, flush=True)


def retry(work, tries=6):
    for n in range(tries):
        try:
            return work()
        except Exception as exc:  # Ağ, disk ve depo hataları aynı biçimde yeniden denenir.
            if n == tries - 1:
                raise
            wait = min(120, 5 * 2 ** n)
            say(f'{type(exc).__name__}, {wait} sn sonra yeniden denenecek')
            time.sleep(wait)


def url(repo, path):
    return f'{HOST}/datasets/{repo[0]}/resolve/{repo[1]}/{path}'


def files(repo, folder):
    reply = _http.get(f'{HOST}/api/datasets/{repo[0]}/tree/{repo[1]}/{folder}', params={'recursive': 'true', 'limit': 1000})
    reply.raise_for_status()
    return [(f['path'], f['size'], (f.get('lfs') or {}).get('oid')) for f in reply.json() if f['path'].endswith('.parquet')]


def fetch(repo, path, sha=None):
    """Dosyayı geçici klasöre indirir ve özetini denetler."""
    target = config.HUB_TEMP / repo[0].split('/')[1] / path
    if target.is_file():
        return target
    target.parent.mkdir(parents=True, exist_ok=True)
    part = target.with_name(target.name + '.part')

    def once():
        digest = hashlib.sha256()
        with _http.stream('GET', url(repo, path)) as reply, open(part, 'wb') as out:
            reply.raise_for_status()
            for block in reply.iter_bytes(1 << 20):
                digest.update(block)
                out.write(block)
        if sha and digest.hexdigest() != sha:
            raise ValueError(f'{path}: dosya özeti tutmuyor')
        part.replace(target)
    retry(once)
    return target


def fetch_all(repo, folders):
    listed = [f for folder in folders for f in retry(lambda: files(repo, folder))]
    with ThreadPoolExecutor(4) as pool:
        return list(pool.map(lambda f: fetch(repo, f[0], f[2]), listed))


def sentences(words):
    """Kelime zamanlarından cümle kurar. words: (başlangıç, bitiş, ham metin)"""
    tokens = []
    for start, end, text in words:
        pieces = text.split()
        if pieces and tokens and not text[0].isspace() and start - tokens[-1][1] < .3:
            tokens[-1][1], tokens[-1][2] = max(end, tokens[-1][1]), tokens[-1][2] + pieces.pop(0)
        # Bir kelime 2,5 saniyeyi aşıyorsa döküm sessizliği kelimeye saymıştır.
        tokens += [[start, min(max(end, start + .02), start + 2.5), piece] for piece in pieces]
    rows, line = [], []

    def close(items):
        if items:
            rows.append((items[0][0], max(w[1] for w in items), ' '.join(w[2] for w in items), items))

    for i, token in enumerate(tokens):
        line.append(token)
        following = tokens[i + 1] if i + 1 < len(tokens) else None
        stop = token[2][-1] in '.!?…' and not SHORT.match(token[2]) and len(line) >= 3
        pause = following and following[0] - token[1] >= (1.2 if len(line) >= 3 else 3)
        if stop or pause:
            close(line)
            line = []
        elif len(line) >= 30 or token[1] - line[0][0] >= 14:
            # Noktalama yoksa cümleyi en uzun duraklamadan böl.
            at = max(range(len(line) // 2, len(line)), key=lambda n: line[n][0] - line[n - 1][1], default=len(line)) if len(line) > 3 else len(line)
            close(line[:at])
            line = line[at:]
    close(line)
    return rows


def _groups(paths, key, columns):
    """Parquet satırlarını sıralı anahtara göre gruplar."""
    import pyarrow.parquet as pq
    for path in paths:
        now, rows = None, []
        for batch in pq.ParquetFile(path).iter_batches(65536, columns=[key, *columns]):
            data = batch.to_pydict()
            for row in zip(*(data[c] for c in (key, *columns))):
                if row[0] != now:
                    if rows:
                        yield now, rows
                    now, rows = row[0], []
                rows.append(row[1:])
        if rows:
            yield now, rows


def index_talks():
    import pyarrow.parquet as pq
    known = {r['path'] for r in db.connect().execute("SELECT path FROM recordings WHERE source='sohbet'")}
    paths = fetch_all(TALKS, ['data/catalog', 'data/quality-audio-index', 'data/word-timestamps'])
    pick = lambda name: [p for p in paths if p.parent.name == name]
    catalog = {r['lesson_id']: r for p in pick('catalog') for r in pq.read_table(p).to_pylist()}
    names = {archive.fold(r['name']): r['uid'] for r in db.connect().execute('SELECT * FROM books')}
    count = 0
    for lesson, words in _groups(pick('word-timestamps'), 'lesson_id', ['start_ms', 'end_ms', 'text']):
        path = media.ref(f'sohbet/{lesson}.flac')
        if path in known:
            continue
        known.add(path)
        info = catalog[lesson]
        rows = sentences(sorted((s / 1000, e / 1000, t) for s, e, t in words))
        if not rows:
            continue
        with db.write() as conn:
            archive.store(conn, info['title'] or lesson, path, info['duration_seconds'], TALKS[1][:8], rows, source='sohbet', ready=0,
                          speaker=info['primary_speaker'], book=names.get(archive.fold(info['work'] or '')), credit=TALK_CREDIT)
        count += 1
        if count % 200 == 0:
            say(f'{count} sohbet dizine eklendi')
    cache.invalidate()
    say(f'Sohbet dizini hazır: {len(known)} kayıt')


def index_pages():
    import pyarrow.parquet as pq
    clips = pq.read_table(fetch(CORPUS, 'clips/clips.parquet')).to_pylist()
    pages = pq.read_table(fetch(CORPUS, 'page-index/page_index.parquet')).to_pylist()
    listed = {p['book_uid'] for p in pages}
    with db.write() as conn:
        books.store_pages(conn, {c['book_uid']: c['book_name'] for c in clips if c['book_uid'] in listed},
                          [(p['book_uid'], p['page'], p['text'] or '') for p in pages])
    cache.invalidate()
    say(f'Sayfa dizini hazır: {len(listed)} kitap, {len(pages)} sayfa')


def talk_audio():
    """Sohbetleri doğrudan MinIO'ya aktarır; özeti tutmayan kayıt hazır sayılmaz."""
    import pyarrow.parquet as pq
    index = [r for p in fetch_all(TALKS, ['data/quality-audio-index'])
             for r in pq.read_table(p, columns=['lesson_id', 'quality_audio_sha256', 'audio']).to_pylist()]
    waiting = {r['path'] for r in db.connect().execute("SELECT path FROM recordings WHERE source='sohbet' AND ready=0")}
    todo = [r for r in index if media.ref(f"sohbet/{r['lesson_id']}.flac") in waiting]
    say(f'{len(todo)} sohbet sesi indirilecek')
    total, began, lock = [0, 0], time.time(), threading.Lock()

    def one(row):
        key = f"sohbet/{row['lesson_id']}.flac"
        path = 'data/quality-audio-files/' + row['audio']['path'].split('/quality-audio-files/', 1)[1]

        def once():
            digest = hashlib.sha256()
            with _http.stream('GET', url(TALKS, path)) as reply:
                reply.raise_for_status()
                size = int(reply.headers['content-length'])
                blocks = reply.iter_bytes(1 << 20)

                class Body(io.RawIOBase):
                    rest = b''

                    def read(self, n=-1):
                        while n < 0 or len(self.rest) < n:
                            block = next(blocks, None)
                            if block is None:
                                break
                            digest.update(block)
                            self.rest += block
                        out, self.rest = (self.rest, b'') if n < 0 else (self.rest[:n], self.rest[n:])
                        return out
                media.client().put_object(bucket_name=config.MINIO_BUCKET, object_name=key, data=Body(), length=size,
                                          content_type='audio/flac', part_size=16 << 20)
            if digest.hexdigest() != row['quality_audio_sha256']:
                raise ValueError(f'{key}: dosya özeti tutmuyor')
            return size
        size = retry(once)
        with db.write() as conn:
            conn.execute('UPDATE recordings SET ready=1 WHERE path=%s', (media.ref(key),))
        with lock:
            total[0] += 1
            total[1] += size
            if total[0] % 20 == 0:
                say(f'{total[0]} / {len(todo)} sohbet, {total[1] / 1e9:.1f} GB, {total[1] / 1e6 / (time.time() - began):.0f} MB/sn')

    failed = 0
    with ThreadPoolExecutor(4) as pool:
        for future in as_completed([pool.submit(one, row) for row in todo]):
            if future.exception():
                failed += 1
                say(f'Atlandı: {future.exception()}')
    say(f'Sohbet sesleri: {total[0]} tamam, {failed} hata')


def layout(rows):
    """Cümleleri kayıt sırasına dizer. rows: (sıra, süre, kaynak başlangıcı, kaynak bitişi)

    Her cümle için (yeni başlangıç, önünde eksik cümle var mı) döndürür. Bilinen duraklamalar
    korunur; arşivde olmayan cümlenin yeri belirgin bir sessizlikle işaretlenir.
    """
    out, at, previous = [], 0.0, None
    for index, length, start, end in rows:
        gap = previous is not None and index != previous[0] + 1
        if gap:
            at += MISSING
        elif previous is not None:
            pause = start - previous[1] if start is not None and previous[1] is not None else .25
            at += min(1.2, max(0, pause))
        elif index > 0:
            gap = True  # Kaydın ilk cümlesi eksik.
        out.append((round(at * RATE) / RATE, gap))
        at = out[-1][0] + length
        previous = index, end
    return out


def _unpack(path, folder, index, done):
    """Bir parçadaki klipleri kaynak kayda göre ham ses dosyalarına ekler."""
    import pyarrow.parquet as pq
    added = collections.defaultdict(list)
    for batch in pq.ParquetFile(path).iter_batches(256, columns=['audio', 'text', 'source_audio_id', 'record_id']):
        grouped = collections.defaultdict(list)
        for row in batch.to_pylist():
            grouped[row['source_audio_id']].append(row)
        for source, rows in grouped.items():
            with open(folder / (source.replace('/', '__') + '.pcm'), 'ab') as out:
                for row in rows:
                    with wave.open(io.BytesIO(row['audio']['bytes'])) as clip:
                        if (clip.getnchannels(), clip.getsampwidth(), clip.getframerate()) != (1, 2, RATE):
                            raise ValueError(f"{row['record_id']}: beklenmeyen ses biçimi")
                        data = clip.readframes(clip.getnframes())
                    added[source].append([int(row['record_id'].rsplit('/', 1)[1]), out.tell(), len(data), row['text']])
                    out.write(data)
    for source, rows in added.items():
        index.setdefault(source, []).extend(rows)
    done.append(path.name)
    state = folder / 'index.json'
    state.with_suffix('.tmp').write_text(json.dumps({'done': done, 'index': index}, ensure_ascii=False), encoding='utf-8')
    state.with_suffix('.tmp').replace(state)
    path.unlink()


def book_audio():
    import pyarrow.parquet as pq
    have = db.connect().execute("SELECT count(*) AS n FROM recordings WHERE source='kitap'").fetchone()['n']
    folder = config.HUB_TEMP / 'kitap'
    if have and not folder.exists():
        say(f'Kitap sesleri zaten hazır: {have} kayıt')
        return
    folder.mkdir(parents=True, exist_ok=True)
    state = folder / 'index.json'
    saved = json.loads(state.read_text(encoding='utf-8')) if state.is_file() else {'done': [], 'index': {}}
    done, index = saved['done'], saved['index']
    shards = [f for f in retry(lambda: files(CLIPS, 'audio-text')) if f[0].rsplit('/', 1)[1] not in done]
    with ThreadPoolExecutor(3) as pool:
        for n, future in enumerate([pool.submit(fetch, CLIPS, f[0], f[2]) for f in shards], 1):
            _unpack(future.result(), folder, index, done)
            say(f'Kitap paketi {n} / {len(shards)}')

    lines = collections.defaultdict(dict)
    for r in pq.read_table(fetch(CORPUS, 'segments/segments.parquet')).to_pylist():
        lines[r['audio_file'].removeprefix('audio/')][r['segment_index']] = r
    clips = {c['file_name'].removeprefix('audio/'): c for c in pq.read_table(fetch(CORPUS, 'clips/clips.parquet')).to_pylist()}
    known = {r['path'] for r in db.connect().execute("SELECT path FROM recordings WHERE source='kitap'")}

    def one(source):
        key = f"kitap/{source.rsplit('.', 1)[0]}.flac"
        if media.ref(key) in known:
            return 0
        info, table = clips[source], lines[source]
        rows = sorted(index[source])
        places = layout([(i, size / 2 / RATE, table[i]['verified_start'], table[i]['verified_end']) for i, _, size, _ in rows])
        target = folder / (source.replace('/', '__') + '.flac')
        with open(folder / (source.replace('/', '__') + '.pcm'), 'rb') as raw:
            proc = subprocess.Popen([ffmpeg.exe(), '-loglevel', 'error', '-y', '-f', 's16le', '-ar', str(RATE), '-ac', '1', '-i', 'pipe:0',
                                     str(target)], stdin=subprocess.PIPE, creationflags=ffmpeg.NO_WINDOW)
            at, segments = 0, []
            for (i, offset, size, text), (start, gap) in zip(rows, places):
                frame = round(start * RATE)
                proc.stdin.write(bytes((frame - at) * 2))
                raw.seek(offset)
                proc.stdin.write(raw.read(size))
                at = frame + size // 2
                segments.append((round(start, 3), round(at / RATE, 3), ' '.join(text.split()), [], table[i]['page'], int(gap)))
            proc.stdin.close()
            if proc.wait():
                raise RuntimeError(f'{source}: ses kodlanamadı')
        media.client().fput_object(bucket_name=config.MINIO_BUCKET, object_name=key, file_path=str(target), content_type='audio/flac')
        target.unlink()
        title = ', '.join(filter(None, [info['book_name'], info['section'], info['subsection']]))
        with db.write() as conn:
            archive.store(conn, title, media.ref(key), at / RATE, CLIPS[1][:8], segments, source='kitap', ready=1,
                          speaker=info['reader_name'], book=info['book_uid'], credit=BOOK_CREDIT)
        return len(segments)

    with ThreadPoolExecutor(4) as pool:
        for n, count in enumerate(pool.map(one, sorted(index)), 1):
            if n % 100 == 0:
                say(f'{n} / {len(index)} kitap kaydı birleştirildi')
    cache.invalidate()
    say(f'Kitap sesleri hazır: {len(index)} kayıt')
    shutil.rmtree(folder)


def run():
    if not media.client().bucket_exists(bucket_name=config.MINIO_BUCKET):
        media.client().make_bucket(bucket_name=config.MINIO_BUCKET)
    config.HUB_TEMP.mkdir(parents=True, exist_ok=True)
    index_pages()
    index_talks()
    book_audio()
    talk_audio()
    db.connect().execute('VACUUM ANALYZE segments')
    db.connect().execute('ANALYZE')
    say('Tamamlandı')
