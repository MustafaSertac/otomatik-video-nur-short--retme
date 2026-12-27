"""Ses arşivi: zamanlı dökümleri okur, dizine ekler ve arar."""
import csv
import io
import json
import math
import os
import re
import unicodedata
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from .. import cache, db, ffmpeg

AUDIO = {'.mp3', '.wav', '.m4a', '.aac', '.ogg', '.opus', '.flac', '.wma', '.mp4', '.mkv', '.webm', '.mov'}
SIDECARS = ('.json', '.jsonl', '.srt', '.vtt', '.csv', '.tsv')
START = ('start', 'start_sec', 'begin', 'from', 'start_time', 'baslangic', 'başlangıç')
END = ('end', 'end_sec', 'stop', 'to', 'end_time', 'bitis', 'bitiş')
TEXT = ('text', 'metin', 'heard', 'content', 'word', 'soz', 'söz')
LISTS = ('segments', 'cues', 'items', 'lines', 'results', 'transcript', 'satirlar')


def _fold_char(ch):
    if ch in 'İIı':
        return 'i'
    base = unicodedata.normalize('NFKD', ch.lower())[:1]
    return base if base and base.isalnum() else (ch if not ch.isalnum() else ch.lower()[:1])


_FOLD = {}


def fold(text):
    """Türkçe harfleri sadeleştirir. Uzunluk korunur, böylece vurgu konumları kaymaz."""
    out = []
    for ch in text:
        value = _FOLD.get(ch)
        if value is None:
            value = _FOLD[ch] = _fold_char(ch)
        out.append(value)
    return ''.join(out)


def clock(value):
    """Saniye, '00:01:02,500' veya '1:02.5' biçimini saniyeye çevirir."""
    if isinstance(value, bool) or value is None:
        raise ValueError('Zaman değeri eksik.')
    if isinstance(value, (int, float)):
        number = float(value)
    else:
        parts = str(value).strip().replace(',', '.').split(':')
        if len(parts) > 3:
            raise ValueError(f'Zaman okunamadı: {value}')
        number = 0.0
        for part in parts:
            number = number * 60 + float(part)
    if not math.isfinite(number) or number < 0:
        raise ValueError(f'Geçersiz zaman: {value}')
    return number


def _pick(row, names):
    for name in names:
        if row.get(name) not in (None, ''):
            return clock(row[name])
        if row.get(name + '_ms') not in (None, ''):
            return clock(row[name + '_ms']) / 1000
    raise ValueError(f'Zaman alanı bulunamadı. Beklenen adlar: {", ".join(names[:4])}')


def _row(row):
    if not isinstance(row, dict):
        raise ValueError('Her satır alan adları olan bir kayıt olmalı.')
    text = next((str(row[k]) for k in TEXT if row.get(k)), '')
    words = []
    for word in row.get('words') or []:
        try:
            words.append([round(_pick(word, START), 3), round(_pick(word, END), 3), _pick_text(word)])
        except (ValueError, AttributeError):
            words = []  # Eksik kelime zamanı varsa hiçbirine güvenilmez.
            break
    return _pick(row, START), _pick(row, END), text, words


def _pick_text(word):
    return str(next(word[k] for k in ('word', 'text', 'metin') if word.get(k))).strip()


def _cues(text):
    rows = []
    for block in re.split(r'\n\s*\n', text.replace('\r', '')):
        lines = block.strip().split('\n')
        at = next((i for i, line in enumerate(lines) if '-->' in line), None)
        if at is None:
            continue
        left, right = lines[at].split('-->', 1)
        body = re.sub(r'<[^>]+>', '', ' '.join(lines[at + 1:]))
        rows.append((clock(left), clock(right.split()[0]), body, []))
    return rows


def parse(path):
    """Döküm dosyasını (başlangıç, bitiş, metin, kelimeler) listesine çevirir."""
    path = Path(path)
    text = path.read_text(encoding='utf-8-sig')
    kind = path.suffix.lower()
    if kind in ('.srt', '.vtt'):
        rows = _cues(text)
    elif kind in ('.csv', '.tsv'):
        delimiter = '\t' if kind == '.tsv' else (';' if text.split('\n', 1)[0].count(';') else ',')
        rows = [_row({(k or '').strip().lower(): v for k, v in row.items()})
                for row in csv.DictReader(io.StringIO(text), delimiter=delimiter)]
    else:
        data = [json.loads(line) for line in text.splitlines() if line.strip()] \
            if kind == '.jsonl' else json.loads(text)
        if isinstance(data, dict):
            data = next((data[k] for k in LISTS if isinstance(data.get(k), list)), None)
        if not isinstance(data, list):
            raise ValueError('JSON içinde segments listesi bulunamadı.')
        rows = [_row(row) for row in data]
    clean = []
    for start, end, body, words in rows:
        body = ' '.join(body.split())
        if body and end > start:
            clean.append((round(start, 3), round(end, 3), body, words))
    if not clean:
        raise ValueError('Zamanlı satır bulunamadı.')
    return sorted(clean, key=lambda row: row[0])


def store(conn, title, path, duration, signature, rows, source='dosya', book=None, speaker='', credit='', ready=1):
    """Bir kaydı ve satırlarını yazar. Aynı yol varsa içeriğini yeniler, kimliğini korur.

    Satır: (başlangıç, bitiş, metin, kelimeler[, sayfa, önünde eksik cümle var mı])
    """
    values = (title, duration, signature, len(rows), int(all(row[3] for row in rows)), source, book, speaker, credit, ready)
    rid = conn.execute("""INSERT INTO recordings(path,title,duration,signature,segment_count,has_words,source,book_uid,speaker,credit,ready)
        VALUES(%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s) ON CONFLICT(path) DO UPDATE SET title=excluded.title, duration=excluded.duration,
        signature=excluded.signature, segment_count=excluded.segment_count, has_words=excluded.has_words, source=excluded.source,
        book_uid=excluded.book_uid, speaker=excluded.speaker, credit=excluded.credit, ready=excluded.ready
        RETURNING id""", (path, *values)).fetchone()['id']
    conn.execute('DELETE FROM segments WHERE recording_id=%s', (rid,))
    first = conn.execute('SELECT coalesce(max(id),0)+1 AS id FROM segments').fetchone()['id']
    tokens = [tokenize(row[2]) for row in rows] + [[]]
    tags = [f'k{source}'] + ([f'b{book}'] if book else [])
    db.copy(conn, 'segments', ('id', 'recording_id', 'start', '"end"', 'text', 'words', 'page', 'gap', 'tsv'), (
        (first + i, rid, s, e, t, json.dumps(w, ensure_ascii=False, separators=(',', ':')) if w else None,
         *(extra or (None, 0)), vector(tokens[i], tokens[i + 1], tags))
        for i, (s, e, t, w, *extra) in enumerate(rows)))
    return rid


def _sidecar(audio, names):
    for ext in SIDECARS:
        found = names.get(audio.stem.lower() + ext) or names.get(audio.name.lower() + ext)
        if found:
            return found
    return None


def scan(folder):
    """Klasördeki ses dosyalarını dökümleriyle eşleştirir."""
    pairs, missing = [], []
    for base, dirs, files in os.walk(folder):
        dirs[:] = [d for d in dirs if not d.startswith('.')]
        names = {name.lower(): Path(base, name) for name in files}
        for name in sorted(files):
            audio = Path(base, name)
            if audio.suffix.lower() in AUDIO:
                side = _sidecar(audio, names)
                (pairs.append((audio, side)) if side else missing.append(audio))
    return pairs, missing


def _signature(audio, side):
    a, s = audio.stat(), side.stat()
    return f'{a.st_size}:{a.st_mtime_ns}:{side.name}:{s.st_size}:{s.st_mtime_ns}'


def _read(pair):
    audio, side = pair
    try:
        info = ffmpeg.probe(audio)
        if not info['duration'] or not info['audio']:
            raise ValueError('Ses akışı okunamadı.')
        rows = parse(side)
        if rows[-1][0] >= info['duration'] + 1:
            raise ValueError('Döküm zamanları ses süresini aşıyor.')
        return audio, info['duration'], _signature(audio, side), rows, None
    except Exception as exc:  # Tek bozuk dosya bütün aktarımı durdurmamalı.
        return audio, 0, '', [], f'{side.name}: {exc}'


def import_folder(folder, job):
    folder = Path(folder)
    if not folder.is_dir():
        raise ValueError('Klasör bulunamadı.')
    job.update(0, 'Klasör taranıyor')
    pairs, missing = scan(folder)
    known = {r['path']: r['signature'] for r in db.connect().execute('SELECT path,signature FROM recordings')}
    todo = [p for p in pairs if known.get(str(p[0].resolve())) != _signature(*p)]
    errors, added = [], 0
    with ThreadPoolExecutor(min(8, os.cpu_count() or 2)) as pool:
        for start in range(0, len(todo), 32):
            job.check()
            ready = list(pool.map(_read, todo[start:start + 32]))
            with db.write() as conn:
                for audio, duration, signature, rows, error in ready:
                    if error:
                        errors.append(error)
                    else:
                        store(conn, audio.stem, str(audio.resolve()), duration, signature, rows)
                        added += 1
            cache.invalidate()
            job.update((start + len(ready)) / len(todo), f'{start + len(ready)} / {len(todo)} kayıt')
    if added:
        db.connect().execute('ANALYZE recordings, segments')
    return {'added': added, 'unchanged': len(pairs) - len(todo), 'errors': errors[:50],
            'error_count': len(errors), 'missing': [p.name for p in missing[:50]], 'missing_count': len(missing)}


MARKS = '\u0610-\u061a\u064b-\u065f\u0670\u06d6-\u06ed'  # Arapça harekeler


def tokenize(text):
    """Metni aranan kelimelere ayırır. Harekeler yok sayılır."""
    return re.findall(r'[^\W_]+', re.sub(f'[{MARKS}]', '', fold(text)))


def vector(body, following=(), tags=()):
    """PostgreSQL tsvector değeri: satır A, sonraki satır B ağırlıklı; etiketler # ile başlar."""
    places = {}
    for i, token in enumerate([*body, *following][:16000], 1):
        places.setdefault(token[:200], []).append(f"{i}{'A' if i <= len(body) else 'B'}")
    return ' '.join([f"'{t}':{','.join(p[:200])}" for t, p in places.items()] + [f"'#{t}'" for t in tags])


def terms(query):
    """Tırnak içi ifadeler aynen, diğer kelimeler ek alabilecek biçimde aranır."""
    found = []
    for phrase, word in re.findall(r'"([^"]+)"|(\S+)', query):
        tokens = [t[:200] for t in tokenize(phrase or word)]
        if phrase and tokens:
            found.append((' '.join(tokens), False))
        else:
            found += [(token, len(token) >= 3) for token in tokens]
    return found[:12]


def tsquery(wanted, tag=None, spill=True):
    """Kelimelerin hepsini ister. Cümle iki satıra bölünmüş olabilir: en az biri bu satırda olmalıdır."""
    def one(value, prefix, body):
        first, *rest = value.split()
        flags = ('*' if prefix else '') + ('A' if body else '')
        return '(' + ' <-> '.join([f"'{first}'" + (f':{flags}' if flags else '')] + [f"'{t}'" for t in rest]) + ')'
    parts = [one(v, p, not spill) for v, p in wanted]
    if spill:
        parts.append('(' + ' | '.join(one(v, p, True) for v, p in wanted) + ')')
        if len(wanted) == 1:
            parts = parts[1:]
    return ' & '.join(parts + ([f"'#{re.sub(r'[^a-z0-9]', '', tag)}'"] if tag else []))


def highlight(text, wanted):
    folded, marks = fold(text), []
    for value, prefix in wanted:
        spelled = [f'[{MARKS}]*'.join(map(re.escape, token)) for token in value.split()]
        pattern = r'(?<![^\W_])' + r'[\W_]+'.join(spelled) + ('' if prefix else r'(?![^\W_])')
        marks += [[m.start(), m.end()] for m in re.finditer(pattern, folded)]
    merged = []
    for a, b in sorted(marks):
        if merged and a <= merged[-1][1]:
            merged[-1][1] = max(b, merged[-1][1])
        else:
            merged.append([a, b])
    return merged


CANDIDATES = 5000  # Çok sık geçen kelimede yalnız ilk eşleşmeler puanlanır, süre sabit kalır.


def word_time(row, position):
    """Metindeki konumun ses zamanını verir. Kelime zamanı yoksa harf oranıyla tahmin eder."""
    words = json.loads(row['words']) if row['words'] else []
    index = len(row['text'][:position].split())
    if len(words) == len(row['text'].split()) and index < len(words):
        return words[index][0], False
    return round(row['start'] + (row['end'] - row['start']) * position / max(1, len(row['text'])), 3), True


def with_ready(rows):
    """Sesin inip inmediği sık değişir, bu yüzden önbellekten değil veritabanından okunur."""
    ids = list({row['recording_id'] for row in rows})
    ready = {r['id']: r['ready'] for r in db.connect().execute('SELECT id,ready FROM recordings WHERE id=ANY(%s)', (ids,))} if ids else {}
    return [{**row, 'ready': ready[row['recording_id']]} for row in rows if row['recording_id'] in ready]


def search(query, limit=30, offset=0, recording_id=None, source=None, book=None):
    wanted = terms(query)
    if not wanted:
        return []
    return with_ready(cache.get(('ses', wanted, limit, offset, recording_id, source, book),
                                lambda: _search(wanted, limit, offset, recording_id, source, book)))


def _search(wanted, limit, offset, recording_id, source, book):
    tag = f'b{book}' if book else f'k{source}' if source else None
    where = ' AND recording_id=%(rid)s' if recording_id else ''
    rows = db.connect().execute(f"""
        WITH query AS (SELECT %(q)s::tsquery AS q),
        candidates AS MATERIALIZED (
          SELECT id, tsv FROM segments, query WHERE tsv @@ q{where} LIMIT {CANDIDATES}),
        hits AS (
          SELECT id, ts_rank('{{0,0,0.1,1}}', tsv, q, 1) AS score FROM candidates, query
          ORDER BY score DESC, id LIMIT %(limit)s OFFSET %(offset)s)
        SELECT s.id, s.recording_id, r.title, r.source, r.speaker, r.ready, r.book_uid, s.page, s.start, s."end", s.text, s.words,
               (SELECT n.text FROM segments n WHERE n.id=s.id+1 AND n.recording_id=s.recording_id) AS next
        FROM hits h JOIN segments s ON s.id=h.id JOIN recordings r ON r.id=s.recording_id
        ORDER BY h.score DESC, h.id""", {'q': tsquery(wanted, tag), 'rid': recording_id, 'limit': limit, 'offset': offset}).fetchall()
    found = []
    for row in rows:
        marks = highlight(row['text'], wanted)
        at, estimated = word_time(row, marks[0][0]) if marks else (row['start'], False)
        found.append({**dict(row), 'marks': marks, 'at': at, 'at_estimated': estimated})
        del found[-1]['words']
    return found


def suggest(segment_id, target=36.0):
    """Bulunan satırın çevresinden cümle sınırına uyan bir kesit önerir."""
    conn = db.connect()
    hit = conn.execute('SELECT * FROM segments WHERE id=%s', (segment_id,)).fetchone()
    if not hit:
        raise LookupError('Satır bulunamadı.')
    rows = conn.execute('SELECT id,start,"end",text,gap FROM segments WHERE recording_id=%s AND start BETWEEN %s AND %s ORDER BY start,id',
                        (hit['recording_id'], hit['start'] - 45, hit['start'] + target + 45)).fetchall()
    at = first = next(i for i, row in enumerate(rows) if row['id'] == hit['id'])

    def closed(row):
        return row['text'].rstrip('"”’»)')[-1:] in tuple('.!?…')
    # Cümlenin başına dön. Önünde eksik bölüm olan satır, kesitin içinde kalmamalı.
    while first > 0 and not rows[first]['gap'] and not closed(rows[first - 1]) and hit['end'] - rows[first - 1]['start'] <= target + 4:
        first -= 1
    last = fallback = at
    best = at if closed(rows[at]) else None
    while last + 1 < len(rows) and not rows[last + 1]['gap'] and (best is None or rows[best]['end'] - rows[first]['start'] < target * .75):
        length = rows[last + 1]['end'] - rows[first]['start']
        if length > target + (4 if best is not None else 24):  # Cümle bitmediyse biraz daha uzayabilir.
            break
        last += 1
        if length <= target + 4:
            fallback = last
        if closed(rows[last]):
            best = last
    return {'recording_id': hit['recording_id'], 'start': rows[first]['start'], 'end': rows[fallback if best is None else best]['end']}
