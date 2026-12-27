"""Kitapların basılı sayfa metni ve sayfayı okuyan ses kayıtları."""
from .. import cache, db
from .archive import highlight, terms, tokenize, tsquery, vector, with_ready


def store_pages(conn, names, pages):
    """Sayfa indeksini baştan yazar. pages: (kitap, sayfa, metin)"""
    conn.execute('DELETE FROM pages')
    conn.cursor().executemany('INSERT INTO books(uid,name) VALUES(%s,%s) ON CONFLICT(uid) DO UPDATE SET name=excluded.name', list(names.items()))
    db.copy(conn, 'pages', ('book_uid', 'page', 'text', 'tsv'),
            ((book, page, text, vector(tokenize(text), tags=[f'b{book}'])) for book, page, text in pages))


def listing():
    return [dict(r) for r in db.connect().execute("""
        SELECT b.uid, b.name, p.pages, p.first_page, coalesce(r.recordings,0) recordings, coalesce(r.seconds,0) seconds
        FROM books b JOIN (SELECT book_uid, count(*) pages, min(page) first_page FROM pages GROUP BY book_uid) p ON p.book_uid=b.uid
        LEFT JOIN (SELECT book_uid, count(*) recordings, sum(duration) seconds FROM recordings WHERE source='kitap' GROUP BY book_uid) r
          ON r.book_uid=b.uid ORDER BY b.name COLLATE "tr-x-icu" """)]


def page(uid, number):
    data = cache.get(('sayfa', uid, number), lambda: _page(uid, number))
    return {**data, 'sentences': with_ready(data['sentences'])}


def _page(uid, number):
    conn = db.connect()
    row = conn.execute("""SELECT p.page, p.text, b.uid, b.name,
        (SELECT max(page) FROM pages WHERE book_uid=p.book_uid AND page<p.page) previous,
        (SELECT min(page) FROM pages WHERE book_uid=p.book_uid AND page>p.page) following
        FROM pages p JOIN books b ON b.uid=p.book_uid WHERE p.book_uid=%s AND p.page=%s""", (uid, number)).fetchone()
    if not row:
        raise LookupError('Sayfa bulunamadı.')
    sentences = conn.execute("""SELECT s.id, s.recording_id, r.title, r.speaker, r.ready, s.start, s."end", s.text, s.gap
        FROM recordings r JOIN segments s ON s.recording_id=r.id
        WHERE r.book_uid=%s AND r.source='kitap' AND s.page=%s ORDER BY r.path, s.start""", (uid, number)).fetchall()
    return {**dict(row), 'sentences': [dict(s) for s in sentences]}


def search(query, limit=30, offset=0, book=None):
    """Sesi olsun olmasın bütün basılı sayfalarda arar. Kelimelerin hepsi aynı sayfada geçmelidir."""
    wanted = terms(query)
    if not wanted:
        return []
    return cache.get(('sayfalar', wanted, limit, offset, book), lambda: _search(wanted, limit, offset, book))


def _search(wanted, limit, offset, book):
    rows = db.connect().execute("""
        WITH query AS (SELECT %s::tsquery AS q)
        SELECT p.book_uid, b.name, p.page, p.text FROM query, pages p JOIN books b ON b.uid=p.book_uid WHERE p.tsv @@ q
        ORDER BY ts_rank(p.tsv, q, 1) DESC, p.book_uid, p.page LIMIT %s OFFSET %s""",
                                (tsquery(wanted, f'b{book}' if book else None, spill=False), limit, offset)).fetchall()
    found = []
    for row in rows:
        marks = highlight(row['text'], wanted)
        first = marks[0][0] if marks else 0
        left = row['text'].rfind(' ', 0, max(0, first - 90)) + 1
        text = row['text'][left:left + 260]
        found.append({'book_uid': row['book_uid'], 'name': row['name'], 'page': row['page'], 'text': text,
                      'marks': [[a - left, b - left] for a, b in marks if b - left <= len(text)]})
    return found
