import json
import os
import subprocess
import sys
import tempfile
import time
import unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

TEMP = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
os.environ['VIDEO_DATA_DIR'] = str(Path(TEMP.name, 'data'))
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scratch_db  # noqa: E402

scratch_db.use()
from app.main import app  # noqa: E402
from app import cache, config, db, ffmpeg  # noqa: E402
from app.modules import archive, projects, render, stock  # noqa: E402
from fastapi.testclient import TestClient  # noqa: E402

LINES = [(0, 4, 'Bir avuç toprağa bir tohum bıraktım.'), (4, 8.5, 'Her sabah aynı saksıya baktım.'),
         (8.5, 12, 'Bir sabah, iki küçük yaprak vardı.'), (12, 19, "Allah'ın rahmeti yağmur gibi toprağa indi, tohum sabırla bekledi ve sonunda ışığa doğru yavaşça uzandı.")]


def make(*args):
    subprocess.run([ffmpeg.exe(), '-loglevel', 'error', '-y', *map(str, args)], check=True)


class Pure(unittest.TestCase):
    def test_fold_keeps_length(self):
        text = 'IĞDIR İstanbul ŞÇÖÜ âlîmû ﷺ “Kur’ân” 😀'
        self.assertEqual(len(archive.fold(text)), len(text))
        self.assertTrue(archive.fold(text).startswith('igdir istanbul scou alimu'))

    def test_formats(self):
        with tempfile.TemporaryDirectory() as tmp:
            cases = {'a.srt': '1\r\n00:00:01,500 --> 00:00:03,000\r\nMerhaba <i>dünya</i>\r\n',
                     'b.vtt': 'WEBVTT\n\n00:01.500 --> 00:03.000 align:start\nMerhaba dünya\n',
                     'c.json': json.dumps({'segments': [{'start_ms': 1500, 'end_ms': 3000, 'metin': 'Merhaba dünya'}]}),
                     'd.csv': 'baslangic;bitis;metin\n1,5;3;Merhaba dünya\n',
                     'e.jsonl': '{"start":1.5,"end":3,"text":"Merhaba dünya"}\n'}
            for name, body in cases.items():
                path = Path(tmp, name)
                path.write_text(body, encoding='utf-8', newline='')
                self.assertEqual(archive.parse(path), [(1.5, 3.0, 'Merhaba dünya', [])], name)
            for body in ('{}', '[{"text":"x"}]', '[{"start":"nan","end":2,"text":"x"}]'):
                Path(tmp, 'x.json').write_text(body, encoding='utf-8')
                with self.assertRaises(ValueError):
                    archive.parse(Path(tmp, 'x.json'))

    def test_arabic_marks_are_ignored(self):
        wanted = archive.terms('بسم')
        text = 'De ki: بِسْمِ اللّٰهِ'
        self.assertIn('بسم', archive.tokenize(text))
        a, b = archive.highlight(text, wanted)[0]
        self.assertEqual(archive.tokenize(text[a:b]), ['بسم'])

    def test_query_cannot_break_out(self):
        for text in ("a' | 'b", '\\ & !( :*', '"', "x:*A <-> 'y"):
            wanted = archive.terms(text)
            self.assertRegex(archive.tsquery(wanted, "b'; drop") if wanted else "'#b'", r"^[a-z0-9'*:A&|()<># -]+$")

    def test_split(self):
        parts = projects.split_text(LINES[3][2])
        self.assertEqual(' '.join(parts), LINES[3][2])
        self.assertTrue(all(len(p) <= projects.LINE for p in parts))
        self.assertEqual(projects.split_text('a' * 100), ['a' * 100])

    def test_plan_rules(self):
        with self.assertRaises(ValueError):
            projects.Scene(id=1, start_sec=0, end_sec=1, text='x', kind='quote', verified=True)
        gap = projects.Plan(scenes=[{'id': 1, 'start_sec': 0, 'end_sec': 1, 'text': 'x'}, {'id': 2, 'start_sec': 1.5, 'end_sec': 2, 'text': 'y'}])
        with self.assertRaises(ValueError):
            projects.check(gap, 2)

    def test_download_hosts(self):
        import httpx
        for url in ('http://videos.pexels.com/a', 'https://evilpexels.com/a', 'https://127.0.0.1/a'):
            with self.assertRaises(ValueError):
                stock._guard(httpx.Request('GET', url))
        stock._guard(httpx.Request('GET', 'https://videos.pexels.com/a'))

    def test_shots_merge_and_count(self):
        base = {'asset_start': 0, 'fit': 'cover'}
        scenes = [{'start_sec': 0, 'end_sec': 1.01, 'asset_id': 1, **base}, {'start_sec': 1.01, 'end_sec': 2.02, 'asset_id': 1, **base},
                  {'start_sec': 2.02, 'end_sec': 3, 'asset_id': None, **base}]
        out = render.shots(scenes)
        self.assertEqual(len(out), 2)
        self.assertEqual(sum(s['frames'] for s in out), 90)


class Studio(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.folder = Path(TEMP.name, 'Dersler ı ş')
        cls.folder.mkdir()
        make('-f', 'lavfi', '-i', 'sine=f=220:d=20', cls.folder / 'tohum dersi.mp3')
        make('-f', 'lavfi', '-i', 'sine=f=220:d=2', cls.folder / 'dokumsuz.wav')
        make('-f', 'lavfi', '-i', 'sine=f=220:d=2', cls.folder / 'bozuk.wav')
        (cls.folder / 'bozuk.json').write_text('{', encoding='utf-8')
        cls.write([{'start': a, 'end': b, 'text': t} for a, b, t in LINES])
        cls.context = TestClient(app, base_url='http://localhost')
        cls.api = cls.context.__enter__()
        cls.first = cls.wait(cls.api.post('/api/import', json={'folder': str(cls.folder)}))

    @classmethod
    def tearDownClass(cls):
        cls.context.__exit__(None, None, None)
        db.connect().close()
        db._local.conn = None

    @classmethod
    def write(cls, rows):
        (cls.folder / 'tohum dersi.json').write_text(json.dumps({'segments': rows}, ensure_ascii=False), encoding='utf-8')

    @classmethod
    def wait(cls, reply, seconds=60):
        assert reply.status_code == 202, reply.text
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            job = cls.api.get(f"/api/jobs/{reply.json()['id']}").json()
            if job['status'] not in ('queued', 'running'):
                return job
            time.sleep(.05)
        raise AssertionError('İş bitmedi')

    def project(self, start=0, end=19):
        rid = self.api.get('/api/recordings').json()[0]['id']
        reply = self.api.post('/api/projects', json={'recording_id': rid, 'start': start, 'end': end})
        self.assertEqual(reply.status_code, 201, reply.text)
        return reply.json()

    def save(self, p, **extra):
        return self.api.put(f"/api/projects/{p['id']}", json={k: p[k] for k in ('version', 'title', 'start', 'end', 'plan')} | extra)

    def test_import_report(self):
        r = self.first['result']
        self.assertEqual((r['added'], r['error_count'], r['missing_count']), (1, 1, 1))

    def test_reimport_keeps_identity(self):
        before = self.api.get('/api/recordings').json()[0]['id']
        again = self.wait(self.api.post('/api/import', json={'folder': str(self.folder)}))['result']
        self.assertEqual((again['added'], again['unchanged']), (0, 1))
        self.write([{'start': a, 'end': b, 'text': t} for a, b, t in LINES] + [{'start': 19, 'end': 19.5, 'text': 'Zeyilname'}])
        self.wait(self.api.post('/api/import', json={'folder': str(self.folder)}))
        self.assertEqual(self.api.get('/api/recordings').json()[0]['id'], before)
        self.assertEqual(len(self.api.get('/api/search', params={'q': 'zeyilname'}).json()), 1)
        self.assertEqual(len(self.api.get('/api/search', params={'q': 'saksıya'}).json()), 1)

    def test_search(self):
        find = lambda q: self.api.get('/api/search', params={'q': q}).json()  # noqa: E731
        self.assertEqual(find('TOPRAĞA TOHUM')[0]['start'], 0)
        self.assertIn('rahmeti', find('allah rahmet')[0]['text'])
        hit = find('kucuk yaprak')[0]
        self.assertEqual([hit['text'][a:b] for a, b in hit['marks']], ['küçük', 'yaprak'])
        self.assertEqual(find('saksıya yaprak')[0]['start'], 4)
        self.assertTrue(find('"aynı saksıya"'))
        self.assertFalse(find('"saksıya aynı"'))
        for odd in ('', '"', 'a"b*', 'NOT AND (', "';--", '-', 'x' * 300):
            self.assertIsInstance(find(odd), list, odd)

    def test_suggest(self):
        hit = self.api.get('/api/search', params={'q': 'saksıya'}).json()[0]
        s = self.api.get(f"/api/suggest/{hit['id']}").json()
        self.assertLess(s['start'], s['end'])
        self.assertLessEqual(s['end'] - s['start'], 40)

    def test_version_conflict(self):
        p = self.project()
        self.assertEqual(self.save(p, title='Bir').status_code, 200)
        self.assertEqual(self.save(p, title='İki').status_code, 409)

    def test_download_records_license(self):
        import httpx
        from unittest import mock
        clip = Path(TEMP.name, 'stok.mp4')
        make('-f', 'lavfi', '-i', 'testsrc2=s=360x640:d=1:r=25', '-pix_fmt', 'yuv420p', clip)
        item = {'provider_id': '7', 'kind': 'video', 'title': 'yağmur', 'author': 'Deneme', 'page_url': 'https://www.pexels.com/video/7/',
                'credit': 'Deneme / Pexels', 'download': 'https://videos.pexels.com/7.mp4'}
        with db.write() as conn:
            for key, change in {'7': {}, '8': {'download': 'https://videos.pexels.com/kacis'}}.items():
                conn.execute('INSERT INTO stock_items VALUES(%s,%s,%s,0)', ('pexels', key, json.dumps({**item, 'provider_id': key, **change})))

        def serve(request):
            if request.url.path == '/kacis':
                return httpx.Response(302, headers={'location': 'https://example.com/a.mp4'})
            return httpx.Response(200, content=clip.read_bytes())
        real = httpx.Client
        with mock.patch.object(stock.httpx, 'Client', lambda **kw: real(transport=httpx.MockTransport(serve), **kw)):
            done = self.wait(self.api.post('/api/stock', json={'provider': 'pexels', 'provider_id': '7'}))
            before = len(list(config.ASSETS.iterdir()))
            escaped = self.wait(self.api.post('/api/stock', json={'provider': 'pexels', 'provider_id': '8'}))
        self.assertEqual(done['status'], 'done', done['message'])
        saved = stock.asset(done['result']['asset_id'])
        self.assertEqual((saved['license'], saved['width'], saved['credit']), ('Pexels Lisansı', 360, 'Deneme / Pexels'))
        self.assertEqual(escaped['status'], 'failed')
        self.assertEqual(len(list(config.ASSETS.iterdir())), before)

    def test_sentences_from_words(self):
        from app.modules import hub
        words = [(0, .4, ' Prof.'), (.4, .8, ' Dr.'), (.8, 1.2, ' Ahmet'), (1.2, 1.6, " Bey'"), (1.6, 1.8, 'in'), (1.8, 2.4, ' dersi.'),
                 (2.5, 3, ' İkinci'), (3, 3.4, ' söz'), (3.4, 3.8, ' burada'), (5.4, 6, ' duraklamadan'), (6, 6.5, ' sonra')]
        rows = hub.sentences(words)
        self.assertEqual([r[2] for r in rows], ["Prof. Dr. Ahmet Bey'in dersi.", 'İkinci söz burada', 'duraklamadan sonra'])
        self.assertTrue(all(len(r[3]) == len(r[2].split()) for r in rows))
        long = hub.sentences([(i, i + .5, f' k{i}') for i in range(70)])
        self.assertTrue(all(r[1] - r[0] <= 15 for r in long))
        self.assertEqual(sum(len(r[3]) for r in long), 70)

    def test_layout_marks_missing_sentences(self):
        from app.modules import hub
        places = hub.layout([(0, 2.0, 1.0, 3.0), (1, 1.0, 3.5, 4.5), (4, 1.0, 9.0, 10.0), (5, 1.0, 30.0, 31.0)])
        self.assertEqual(places, [(0.0, False), (2.5, False), (5.5, True), (7.7, False)])

    def test_books_pages_and_filters(self):
        from unittest import mock

        from app import media
        from app.modules import books
        rows = [(0, 4, 'Güneş gibi parlak bir hakikat.', [], 12, 0), (4.2, 8, 'Zerreler de şahittir.', [], 12, 0),
                (10, 14, 'Eksik cümleden sonra gelen satır.', [], 13, 1)]
        with db.write() as conn:
            books.store_pages(conn, {'sozler': 'Sözler'}, [('sozler', 12, 'Güneş gibi parlak bir hakikat. Zerreler de şahittir.'),
                                                           ('sozler', 14, 'Sessiz sayfa: zerreler.')])
            rid = archive.store(conn, 'Sözler, Deneme', 's3://kova/kitap/a.flac', 14, 'x', rows, source='kitap', book='sozler', speaker='Okuyan')
        cache.invalidate()
        get = lambda path: self.api.get(path).json()
        self.assertEqual([h['page'] for h in get('/api/search?q=zerreler&book=sozler')], [12])
        self.assertEqual(get('/api/search?q=zerreler&source=sohbet'), [])
        hit = get('/api/search?q=hakikat&source=kitap')[0]
        self.assertTrue(hit['at_estimated'] and 2 < hit['at'] < 4)
        self.assertEqual({p['page'] for p in get('/api/pages?q=zerre')}, {12, 14})
        page = get('/api/books/sozler/pages/12')
        self.assertEqual((page['following'], len(page['sentences'])), (14, 2))
        self.assertEqual(get('/api/books')[0]['recordings'], 1)
        self.assertEqual(get(f"/api/suggest/{hit['id']}")['end'], 8)  # Eksik cümlenin ötesine geçmez.
        with mock.patch.object(media, 'source', lambda path: 'http://127.0.0.1:9100/imzali'):
            reply = self.api.get(f'/api/recordings/{rid}/audio', follow_redirects=False)
        self.assertEqual((reply.status_code, reply.headers['location']), (307, 'http://127.0.0.1:9100/imzali'))
        with db.write() as conn:
            conn.execute('DELETE FROM recordings WHERE id=%s', (rid,))

    def test_suggest_keeps_whole_sentences(self):
        texts = ['Önceki bitti.', 'Uzun cümle başlar', 've sürer', 'aranan burada', 'hâlâ sürüyor', 've biter.', 'Yeni cümle.', 'Yarım kalan']
        with db.write() as conn:
            rid = archive.store(conn, 'uzun', 'uzun.flac', 80, 'x', [(i * 10, i * 10 + 10, t, []) for i, t in enumerate(texts)])
            hit = conn.execute("SELECT id FROM segments WHERE recording_id=%s AND text='aranan burada'", (rid,)).fetchone()['id']
        found = archive.suggest(hit)
        self.assertEqual((found['start'], found['end']), (10, 60))
        with db.write() as conn:
            conn.execute('DELETE FROM recordings WHERE id=%s', (rid,))

    def test_cache_layers_and_invalidation(self):
        calls = []

        def compute():
            calls.append(1)
            time.sleep(.1)
            return {'n': len(calls)}
        with ThreadPoolExecutor(8) as pool:  # Aynı anda gelen sekiz istek tek hesap yapar.
            self.assertEqual({r['n'] for r in pool.map(lambda _: cache.get('deneme', compute), range(8))}, {1})
        cache._local.clear()
        self.assertEqual(cache.get('deneme', compute)['n'], 1)  # Redis'ten gelir.
        cache.invalidate()
        self.assertEqual(cache.get('deneme', compute)['n'], 2)
        with self.assertRaises(LookupError):
            cache.get('hata', lambda: (_ for _ in ()).throw(LookupError()))
        self.assertEqual(cache._flying, {})

    def test_search_without_redis(self):
        from unittest import mock

        cache.client.cache_clear()
        try:
            with mock.patch.dict(config.REDIS, port=1):
                began = time.monotonic()
                cache.invalidate()
                self.assertTrue(self.api.get('/api/search?q=tohum').json())
                self.assertTrue(cache._stale)
                self.assertLess(time.monotonic() - began, 2)
        finally:
            cache.client.cache_clear()
            cache._down_until = 0
        before = int(cache.client().get(cache._name('surum')) or 0)
        cache.get('sonra', lambda: 1)
        self.assertEqual(int(cache.client().get(cache._name('surum'))), before + 1)  # Kaçan geçersiz kılma telafi edilir.

    def test_cached_search_shows_fresh_ready(self):
        hit = self.api.get('/api/search?q=tohum').json()[0]
        for value in (0, 1):
            with db.write() as conn:
                conn.execute('UPDATE recordings SET ready=%s WHERE id=%s', (value, hit['recording_id']))
            again = next(h for h in self.api.get('/api/search?q=tohum').json() if h['id'] == hit['id'])
            self.assertEqual(again['ready'], value)

    def test_foreign_origin_and_host(self):
        self.assertEqual(self.api.get('/api/status', headers={'origin': 'https://example.com'}).status_code, 403)
        self.assertEqual(self.api.get('/api/status', headers={'host': 'example.com'}).status_code, 403)
        self.assertEqual(self.api.get('/api/outputs/..%2Fstudio.db').status_code, 404)

    def test_exports(self):
        p = self.project(0, 12)
        self.assertIn('00:00:04,000 --> 00:00:08,500', self.api.get(f"/api/projects/{p['id']}/srt").text)
        self.assertEqual(self.api.get(f"/api/projects/{p['id']}/shotlist").json()['duration_sec'], 12)

    def test_words_and_range(self):
        words = [{'word': w, 'start': i, 'end': i + .8} for i, w in enumerate('bir iki üç dört beş altı'.split())]
        path = Path(TEMP.name, 'k.json')
        path.write_text(json.dumps([{'start': 0, 'end': 6, 'text': 'bir iki üç dört beş altı', 'words': words}]), encoding='utf-8')
        with db.write() as conn:
            rid = archive.store(conn, 'kelime', str(path), 6, 'x', archive.parse(path))
        try:
            self.assertEqual(projects.autoplan(rid, 1.9, 5)['scenes'][0]['text'], 'üç dört beş')
        finally:
            with db.write() as conn:
                conn.execute('DELETE FROM recordings WHERE id=%s', (rid,))

    def test_render_draft_and_final(self):
        clip, image, rain = (Path(TEMP.name, n) for n in ('klip.mp4', 'hat.png', 'yağmur.wav'))
        make('-f', 'lavfi', '-i', 'testsrc2=s=640x360:d=2:r=25', '-pix_fmt', 'yuv420p', clip)
        make('-f', 'lavfi', '-i', 'testsrc=s=900x500', '-frames:v', 1, image)
        make('-f', 'lavfi', '-i', 'anoisesrc=d=3:c=pink:a=0.2', rain)
        ids = []
        for path in (clip, image, rain):
            with open(path, 'rb') as f:
                reply = self.api.post('/api/assets', files={'file': (path.name, f)}, data={'source': 'Test', 'license': 'CC0'})
            self.assertEqual(reply.status_code, 201, reply.text)
            ids.append(reply.json()['id'])
        p = self.project(0, 12)
        s = p['plan']['scenes']
        s[0]['asset_id'], s[1]['asset_id'], s[1]['fit'] = ids[0], ids[1], 'contain'
        s[2].update(kind='quote', text='Deneme {alıntı}')
        p['plan']['ambience_id'] = ids[2]
        saved = self.save(p)
        self.assertEqual(saved.status_code, 200, saved.text)
        p = saved.json()
        self.assertTrue(p['draft'])
        job = self.wait(self.api.post(f"/api/projects/{p['id']}/render"), 120)
        self.assertEqual(job['status'], 'done', job['message'])
        self.assertIn('taslak', job['result']['file'])
        info = ffmpeg.probe(config.OUTPUTS / job['result']['file'])
        self.assertEqual((info['width'], info['height'], info['audio']), (1080, 1920, True))
        self.assertAlmostEqual(info['duration'], 12, delta=.1)
        self.assertIn('CC0', (config.OUTPUTS / job['result']['credits']).read_text(encoding='utf-8'))
        self.assertEqual(self.api.get(f"/api/outputs/{job['result']['file']}", headers={'range': 'bytes=0-9'}).status_code, 206)
        self.assertEqual(self.api.delete(f'/api/assets/{ids[0]}').status_code, 400)
        p['plan']['scenes'][2].update(source_ref='Örnek eser, s. 1', verified=True)
        self.assertFalse(self.save(p).json()['draft'])
        self.assertFalse(list(config.TEMP.glob('render-*')))


if __name__ == '__main__':
    unittest.main()
