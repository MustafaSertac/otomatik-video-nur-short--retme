"""Video projeleri: sahne planı, altyazı bölme, dışa aktarma."""
import json
import re
from typing import Literal

from pydantic import BaseModel, ConfigDict, Field, field_validator, model_validator

from tools.subtitles import millis, render as render_srt

from .. import db

MAX_CLIP = 180
LINE = 72


class Conflict(Exception):
    pass


class Scene(BaseModel):
    model_config = ConfigDict(extra='forbid')
    id: int
    start_sec: float
    end_sec: float
    text: str = Field(max_length=400)
    visual: str = Field('', max_length=400)
    estimated: bool = False
    kind: Literal['speech', 'quote'] = 'speech'
    source_ref: str = Field('', max_length=300)
    verified: bool = False
    asset_id: int | None = None
    asset_start: float = Field(0, ge=0)
    fit: Literal['cover', 'contain'] = 'cover'

    @field_validator('text')
    @classmethod
    def tidy(cls, value):
        value = ' '.join(value.split())
        if not value or '-->' in value:
            raise ValueError('Altyazı boş olamaz.')
        return value

    @model_validator(mode='after')
    def source(self):
        if self.kind == 'speech':
            self.verified = False
        elif self.verified and not self.source_ref.strip():
            raise ValueError(f'Sahne {self.id}: doğrulanan alıntı için eser ve sayfa yazın.')
        return self


class Plan(BaseModel):
    model_config = ConfigDict(extra='forbid')
    scenes: list[Scene] = Field(min_length=1, max_length=120)
    captions: bool = True
    dim: float = Field(.25, ge=0, le=.8)
    ambience_id: int | None = None
    ambience_db: float = Field(-24, ge=-50, le=0)


def check(plan, duration):
    """Sahne zamanlarını mevcut altyazı aracının kurallarıyla denetler."""
    data = plan.model_dump()
    render_srt({'scenes': data['scenes'], 'duration_sec': duration})
    return data


def split_text(text, limit=LINE):
    """Metni anlam sınırlarına öncelik vererek altyazı boyunda parçalara böler."""
    words, parts = text.split(), []
    while words:
        size, best, score = 0, 1, -1
        for i, word in enumerate(words, 1):
            size += len(word) + (i > 1)
            if size > limit and i > 1:
                break
            bonus = 40 if word[-1] in '.!?…' else 22 if word[-1] in ',;:' else 0
            if size + bonus >= score:
                best, score = i, size + bonus
        if sum(map(len, words)) + len(words) - 1 <= limit:
            best = len(words)
        elif len(words) - best == 1 and best > 2:
            best -= 1  # Son satırda tek kelime bırakma.
        parts.append(' '.join(words[:best]))
        words = words[best:]
    return parts


def autoplan(recording_id, start, end):
    rows = db.connect().execute(
        'SELECT start,"end",text,words FROM segments WHERE recording_id=%s AND "end">%s AND start<%s ORDER BY start,id',
        (recording_id, start, end)).fetchall()
    pieces = []
    for row in rows:
        words = json.loads(row['words']) if row['words'] else []
        tokens = row['text'].split()
        aligned = len(words) == len(tokens)
        if aligned:
            kept = [i for i, w in enumerate(words) if w[0] >= start - .05 and w[1] <= end + .05]
            if not kept:
                continue
            tokens, words = [tokens[i] for i in kept], [words[i] for i in kept]
        elif min(row['end'], end) - max(row['start'], start) < (row['end'] - row['start']) * .5:
            continue  # Kelime zamanı yokken yarım satırın metni tahmin edilmez.
        at, total, used = 0, sum(map(len, tokens)), 0
        for part in split_text(' '.join(tokens)):
            count = len(part.split())
            begin = words[at][0] if aligned else row['start'] + (row['end'] - row['start']) * used / total
            pieces.append((begin, part, not aligned and used > 0))
            used += sum(map(len, part.split()))
            at += count
    if not pieces:
        raise ValueError('Bu aralıkta tam bir konuşma satırı yok. Aralığı genişletin.')
    duration = round(end - start, 3)
    marks = [0.0]
    for begin, _, _ in pieces[1:]:
        marks.append(round(min(max(begin - start, marks[-1] + .2), duration), 3))
    scenes = []
    for i, (_, text, estimated) in enumerate(pieces):
        stop = marks[i + 1] if i + 1 < len(pieces) else duration
        if stop - marks[i] < .05:
            scenes[-1]['text'] += ' ' + text
            continue
        scenes.append({'id': len(scenes) + 1, 'start_sec': marks[i], 'end_sec': stop, 'text': text, 'estimated': estimated})
    scenes[-1]['end_sec'] = duration
    return check(Plan(scenes=scenes), duration)


def _range(recording_id, start, end):
    rec = db.connect().execute('SELECT duration FROM recordings WHERE id=%s', (recording_id,)).fetchone()
    if not rec:
        raise LookupError('Kayıt bulunamadı.')
    start, end = millis(start) / 1000, min(millis(end) / 1000, round(rec['duration'], 3))
    if not 1 <= end - start <= MAX_CLIP:
        raise ValueError(f'Kesit 1 ile {MAX_CLIP} saniye arasında olmalı.')
    return start, end


def create(title, recording_id, start, end):
    start, end = _range(recording_id, start, end)
    plan = autoplan(recording_id, start, end)
    title = ' '.join(title.split())[:160] or ' '.join(plan['scenes'][0]['text'].split()[:7])
    pid = db.connect().execute('INSERT INTO projects(title,recording_id,start,"end",plan) VALUES(%s,%s,%s,%s,%s) RETURNING id',
                               (title, recording_id, start, end, json.dumps(plan, ensure_ascii=False))).fetchone()['id']
    return get(pid)


def get(project_id):
    row = db.connect().execute("""SELECT p.*, r.title AS recording_title, r.path AS recording_path, r.credit AS recording_credit,
        r.duration AS recording_duration FROM projects p JOIN recordings r ON r.id=p.recording_id
        WHERE p.id=%s""", (project_id,)).fetchone()
    if not row:
        raise LookupError('Proje bulunamadı.')
    data = dict(row)
    data['plan'] = json.loads(row['plan'])
    data['duration'] = round(row['end'] - row['start'], 3)
    data['draft'] = is_draft(data['plan'])
    data['gaps'] = db.connect().execute('SELECT count(*) AS n FROM segments WHERE recording_id=%s AND gap=1 AND start>%s AND start<%s',
                                        (row['recording_id'], row['start'] + .05, row['end'])).fetchone()['n']
    return data


def is_draft(plan):
    return any(s['kind'] == 'quote' and not s['verified'] for s in plan['scenes'])


def listing():
    return [dict(r) for r in db.connect().execute("""
        SELECT p.id,p.title,p.version,p.updated,p."end"-p.start AS duration,r.title AS recording_title,
          (SELECT j.id FROM jobs j WHERE j.project_id=p.id AND j.kind='render' AND j.status='done' ORDER BY j.id DESC LIMIT 1) AS last_render
        FROM projects p JOIN recordings r ON r.id=p.recording_id ORDER BY p.updated DESC, p.id DESC LIMIT 200""")]


def save(project_id, version, title, start, end, plan):
    """Planı kaydeder. Aralık değişirse sahneler yeni sesten kurulur."""
    old = get(project_id)
    start, end = _range(old['recording_id'], start, end)
    if (start, end) != (old['start'], old['end']):
        data = {**plan.model_dump(), 'scenes': autoplan(old['recording_id'], start, end)['scenes']}
    else:
        data = check(plan, old['duration'])
    wanted = {s['asset_id'] for s in data['scenes'] if s['asset_id']} | ({data['ambience_id']} - {None})
    known = {r['id']: r['kind'] for r in db.connect().execute(
        'SELECT id,kind FROM assets WHERE id=ANY(%s)', (list(wanted),))}
    if wanted - set(known):
        raise ValueError('Seçilen görüntü veya ses kitaplıkta yok.')
    if any(known.get(s['asset_id']) == 'audio' for s in data['scenes']) or \
            (data['ambience_id'] and known[data['ambience_id']] != 'audio'):
        raise ValueError('Sahneye görüntü, ortam sesine ses dosyası seçin.')
    changed = db.connect().execute(
        'UPDATE projects SET title=%s,start=%s,"end"=%s,plan=%s,version=version+1,updated=CURRENT_TIMESTAMP WHERE id=%s AND version=%s',
        (' '.join(title.split())[:160] or old['title'], start, end, json.dumps(data, ensure_ascii=False),
         project_id, version)).rowcount
    if not changed:
        raise Conflict('Proje başka bir sekmede değişti. Sayfayı yenileyin.')
    return get(project_id)


def srt(project):
    return render_srt({'scenes': project['plan']['scenes'], 'duration_sec': project['duration']})


def shotlist(project):
    return {'project_id': f"proje-{project['id']}", 'version': project['version'], 'duration_sec': project['duration'],
            'source': {'title': project['recording_title'], 'start_sec': project['start'], 'end_sec': project['end']},
            'scenes': project['plan']['scenes']}


def credits(project):
    plan = project['plan']
    ids = list(dict.fromkeys([s['asset_id'] for s in plan['scenes'] if s['asset_id']]
                             + ([plan['ambience_id']] if plan['ambience_id'] else [])))
    lines = [project['title'], f"Ses: {project['recording_title']}", *filter(None, [project['recording_credit']]), '']
    sources = dict.fromkeys(s['source_ref'] for s in plan['scenes'] if s['kind'] == 'quote' and s['verified'])
    if sources:
        lines += ['Kaynaklar', *sources, '']
    if ids:
        lines.append('Görüntü ve ses')
        for aid in ids:
            a = db.connect().execute('SELECT * FROM assets WHERE id=%s', (aid,)).fetchone()
            lines.append(' | '.join(filter(None, [a['credit'], a['title'], a['license'], a['page_url']])))
    return '\n'.join(lines).strip() + '\n'


def slug(text):
    from .archive import fold
    return re.sub(r'[^a-z0-9]+', '-', fold(text)).strip('-')[:50] or 'video'
