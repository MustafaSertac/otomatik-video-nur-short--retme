"""Stok kaynakları ve medya kitaplığı. Her dosya lisans kaydıyla birlikte saklanır."""
import json
import shutil
import time
import uuid
from concurrent.futures import ThreadPoolExecutor
from datetime import date
from urllib.parse import quote, urlsplit

import httpx

from .. import config, db, ffmpeg

CACHE = 24 * 3600
MAX_BYTES = 600 * 1024 * 1024
HOSTS = ('pexels.com', 'pixabay.com', 'images-assets.nasa.gov', 'images.metmuseum.org')
PROVIDERS = {
    'pexels': ('Pexels', 'PEXELS_API_KEY', 'Pexels Lisansı', 'https://www.pexels.com/license/', 'https://www.pexels.com'),
    'pixabay': ('Pixabay', 'PIXABAY_API_KEY', 'Pixabay İçerik Lisansı', 'https://pixabay.com/service/license-summary/', 'https://pixabay.com'),
    'nasa': ('NASA', None, 'NASA medya kuralları (üçüncü taraf notunu kontrol edin)', 'https://www.nasa.gov/nasa-brand-center/images-and-media/', 'https://images.nasa.gov'),
    'met': ('The Met · İslam sanatı', None, 'Open Access (kamu malı)', 'https://www.metmuseum.org/policies/image-resources', 'https://www.metmuseum.org'),
}


def providers():
    return [{'id': k, 'name': v[0], 'ready': not v[1] or bool(config.key(v[1])), 'env': v[1], 'home': v[4]}
            for k, v in PROVIDERS.items()]


def _guard(request):
    host = request.url.host
    if request.url.scheme != 'https' or not any(host == h or host.endswith('.' + h) for h in HOSTS):
        raise ValueError('İndirme adresi izin verilen kaynaklarda değil.')


def _json(url, **kwargs):
    # Hata iletilerine adres eklenmez, çünkü adreste API anahtarı bulunabilir.
    try:
        reply = httpx.get(url, timeout=20, follow_redirects=True, **kwargs)
    except httpx.HTTPError as exc:
        raise ValueError(f'Kaynağa ulaşılamadı ({type(exc).__name__}).') from None
    if reply.status_code in (401, 403):
        raise ValueError('Kaynak isteği reddetti. API anahtarını kontrol edin.')
    if reply.status_code == 429:
        raise ValueError('Kaynağın istek sınırı doldu. Biraz sonra yeniden deneyin.')
    if reply.status_code != 200:
        raise ValueError(f'Kaynak hata verdi (HTTP {reply.status_code}).')
    return reply.json()


def _best(files):
    """Kısa kenarı 1080 olan en küçük dosyayı, yoksa en büyüğünü seçer."""
    files = [f for f in files if f[0] and f[1] and f[2]]
    good = [f for f in files if min(f[0], f[1]) >= 1080]
    return min(good, key=lambda f: f[0] * f[1]) if good else max(files, key=lambda f: f[0] * f[1], default=None)


def _pexels(query, page):
    data = _json('https://api.pexels.com/v1/videos/search', headers={'Authorization': config.key('PEXELS_API_KEY')},
                 params={'query': query, 'orientation': 'portrait', 'per_page': 24, 'page': page, 'locale': 'tr-TR'})
    for v in data.get('videos', []):
        best = _best([(f.get('width'), f.get('height'), f.get('link')) for f in v.get('video_files', [])
                      if f.get('file_type') == 'video/mp4'])
        if best:
            author = v.get('user', {}).get('name', '')
            yield {'provider_id': str(v['id']), 'kind': 'video', 'title': urlsplit(v['url']).path.strip('/').split('/')[-1].replace('-', ' '),
                   'author': author, 'page_url': v['url'], 'thumb': v.get('image'), 'duration': v.get('duration'),
                   'width': best[0], 'height': best[1], 'download': best[2], 'credit': f'{author} / Pexels'}


def _pixabay(query, page):
    data = _json('https://pixabay.com/api/videos/', params={'key': config.key('PIXABAY_API_KEY'), 'q': query[:100],
                 'lang': 'tr', 'per_page': 24, 'page': page, 'safesearch': 'true'})
    for v in data.get('hits', []):
        files = v.get('videos', {})
        best = _best([(f.get('width'), f.get('height'), f.get('url')) for f in files.values()])
        if best:
            yield {'provider_id': str(v['id']), 'kind': 'video', 'title': v.get('tags', ''), 'author': v.get('user', ''),
                   'page_url': v['pageURL'], 'thumb': files.get('tiny', {}).get('thumbnail'), 'duration': v.get('duration'),
                   'width': best[0], 'height': best[1], 'download': best[2], 'credit': f"{v.get('user', '')} / Pixabay"}


def _nasa(query, page):
    data = _json('https://images-api.nasa.gov/search', params={'q': query, 'media_type': 'video', 'page_size': 24, 'page': page})
    for v in data.get('collection', {}).get('items', []):
        info = v['data'][0]
        thumb = next((l['href'] for l in v.get('links', []) if l.get('render') == 'image'), None)
        yield {'provider_id': info['nasa_id'], 'kind': 'video', 'title': info.get('title', ''), 'author': info.get('center', 'NASA'),
               'page_url': 'https://images.nasa.gov/details/' + quote(info['nasa_id']), 'duration': None,
               'thumb': thumb.replace('http://', 'https://').replace(' ', '%20') if thumb else None,
               'width': None, 'height': None, 'download': None, 'credit': f"NASA / {info.get('center', '')}".rstrip(' /')}


def _met(query, page):
    api = 'https://collectionapi.metmuseum.org/public/collection/'
    found = _json(api + 'v1.1/search', params={'departmentId': 14, 'hasImages': 'true', 'isPublicDomain': 'true',
                  'q': query, 'limit': 18, 'offset': (page - 1) * 18})
    ids = (found.get('objectIDs') or [])[:18]

    def read(oid):
        try:
            return _json(f'{api}v1/objects/{oid}')
        except ValueError:
            return None
    with ThreadPoolExecutor(6) as pool:
        for v in pool.map(read, ids):
            if v and v.get('isPublicDomain') and v.get('primaryImage'):
                yield {'provider_id': str(v['objectID']), 'kind': 'image', 'duration': None, 'width': None, 'height': None,
                       'title': ', '.join(filter(None, [v['title'], v.get('objectDate')])), 'author': v.get('artistDisplayName') or '',
                       'page_url': v.get('objectURL') or f"https://www.metmuseum.org/art/collection/search/{v['objectID']}",
                       'thumb': v.get('primaryImageSmall'), 'download': v['primaryImage'], 'credit': 'The Metropolitan Museum of Art'}


SEARCH = {'pexels': _pexels, 'pixabay': _pixabay, 'nasa': _nasa, 'met': _met}


def search(provider, query, page=1):
    if provider not in PROVIDERS:
        raise LookupError('Kaynak bulunamadı.')
    env = PROVIDERS[provider][1]
    if env and not config.key(env):
        raise ValueError(f'{PROVIDERS[provider][0]} için .env dosyasına {env} ekleyin.')
    query = ' '.join(query.split())
    if not query:
        return []
    conn, cache = db.connect(), f'{provider}:{page}:{query.lower()}'
    hit = conn.execute('SELECT result FROM stock_cache WHERE key=%s AND saved>%s', (cache, time.time() - CACHE)).fetchone()
    if hit:
        items = json.loads(hit['result'])
    else:
        items = list(SEARCH[provider](query, page))
        now = time.time()
        with db.write():
            conn.execute('DELETE FROM stock_cache WHERE saved<%s', (now - CACHE,))
            conn.execute('INSERT INTO stock_cache VALUES(%s,%s,%s) ON CONFLICT(key) DO UPDATE SET result=excluded.result,saved=excluded.saved', (cache, json.dumps(items, ensure_ascii=False), now))
            conn.cursor().executemany('INSERT INTO stock_items VALUES(%s,%s,%s,%s) ON CONFLICT(provider,provider_id) '
                                      'DO UPDATE SET item=excluded.item,seen=excluded.seen', [
                (provider, i['provider_id'], json.dumps(i, ensure_ascii=False), now) for i in items])
    owned = {r['provider_id']: r['id'] for r in conn.execute('SELECT id,provider_id FROM assets WHERE provider=%s', (provider,))}
    return [{**{k: v for k, v in i.items() if k != 'download'}, 'provider': provider,
             'asset_id': owned.get(i['provider_id'])} for i in items]


def _nasa_file(nasa_id):
    data = _json('https://images-api.nasa.gov/asset/' + quote(nasa_id, safe=''))
    links = [i['href'].replace('http://', 'https://') for i in data['collection']['items']]
    for size in ('~large.mp4', '~medium.mp4', '~mobile.mp4', '~small.mp4', '~orig.mp4'):
        for link in links:
            if link.endswith(size):
                return link
    raise ValueError('Bu NASA kaydında indirilebilir MP4 yok.')


def _register(path, record, delete_on_error=True):
    """Medyayı denetler, küçük resmini çıkarır ve kitaplığa ekler."""
    try:
        info = ffmpeg.probe(path)
        kind = record['kind']
        if kind == 'audio' and not (info['audio'] and info['duration']) or kind != 'audio' and not info['width']:
            raise ValueError('Dosya okunabilir bir medya değil.')
        if kind != 'audio':
            at = min(1, (info['duration'] or 0) / 3) if kind == 'video' else 0
            ffmpeg.run(['-ss', at, '-i', path, '-frames:v', 1, '-vf', 'scale=480:480:force_original_aspect_ratio=decrease',
                        path.with_suffix('.thumb.jpg')])
        return db.connect().execute(
            'INSERT INTO assets(provider,provider_id,kind,title,author,page_url,license,license_url,credit,checked,file,width,height,duration) '
            'VALUES(%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s) RETURNING id',
            (record['provider'], record['provider_id'], kind, record['title'][:300], record['author'][:200], record['page_url'],
             record['license'], record['license_url'], record['credit'][:300], date.today().isoformat(), path.name,
             info['width'], info['height'], info['duration'] if kind != 'image' else None)).fetchone()['id']
    except BaseException:
        path.unlink(missing_ok=True)
        path.with_suffix('.thumb.jpg').unlink(missing_ok=True)
        raise


def download(provider, provider_id, job):
    conn = db.connect()
    owned = conn.execute('SELECT id FROM assets WHERE provider=%s AND provider_id=%s', (provider, provider_id)).fetchone()
    if owned:
        return {'asset_id': owned['id']}
    row = conn.execute('SELECT item FROM stock_items WHERE provider=%s AND provider_id=%s', (provider, provider_id)).fetchone()
    if not row:
        raise LookupError('Önce bu klibi arama sonuçlarından seçin.')
    item = json.loads(row['item'])
    url = item['download'] or _nasa_file(provider_id)
    ext = '.mp4' if item['kind'] == 'video' else '.jpg'
    path = config.ASSETS / (uuid.uuid4().hex + ext)
    try:
        with httpx.Client(timeout=30, follow_redirects=True, event_hooks={'request': [_guard]}) as client, \
                client.stream('GET', url) as reply, open(path, 'wb') as out:
            if reply.status_code != 200:
                raise ValueError(f'Dosya indirilemedi (HTTP {reply.status_code}).')
            total, done = int(reply.headers.get('content-length') or 0), 0
            if total > MAX_BYTES:
                raise ValueError('Dosya 600 MB sınırını aşıyor.')
            for chunk in reply.iter_bytes(1 << 18):
                job.check()
                out.write(chunk)
                done += len(chunk)
                if done > MAX_BYTES:
                    raise ValueError('Dosya 600 MB sınırını aşıyor.')
                job.update(done / total if total else 0, f'{done / 1e6:.1f} MB indirildi')
    except BaseException as exc:
        path.unlink(missing_ok=True)
        if isinstance(exc, httpx.HTTPError):
            raise ValueError(f'İndirme tamamlanamadı ({type(exc).__name__}).') from None
        raise
    _, _, license_name, license_url, _ = PROVIDERS[provider]
    return {'asset_id': _register(path, {**item, 'provider': provider, 'license': license_name, 'license_url': license_url})}


KINDS = {'.mp4': 'video', '.mov': 'video', '.webm': 'video', '.mkv': 'video', '.jpg': 'image', '.jpeg': 'image',
         '.png': 'image', '.webp': 'image', '.mp3': 'audio', '.wav': 'audio', '.m4a': 'audio', '.ogg': 'audio', '.flac': 'audio'}


def upload(stream, name, source, license_name, page_url):
    from pathlib import PurePath
    ext = PurePath(name).suffix.lower()
    if ext not in KINDS:
        raise ValueError('Desteklenen türler: MP4, MOV, WEBM, MKV, JPG, PNG, WEBP, MP3, WAV, M4A, OGG, FLAC.')
    if not source.strip() or not license_name.strip():
        raise ValueError('Kaynak ve lisans bilgisini yazın.')
    if page_url and urlsplit(page_url).scheme not in ('http', 'https'):
        raise ValueError('Kaynak adresi http veya https ile başlamalı.')
    ident = uuid.uuid4().hex
    path = config.ASSETS / (ident + ext)
    with open(path, 'wb') as out:
        shutil.copyfileobj(stream, out, 1 << 20)
    aid = _register(path, {'provider': 'upload', 'provider_id': ident, 'kind': KINDS[ext], 'title': PurePath(name).stem,
                           'author': '', 'page_url': page_url, 'license': license_name.strip()[:200], 'license_url': '',
                           'credit': source.strip()})
    return asset(aid)


def asset(asset_id):
    row = db.connect().execute('SELECT * FROM assets WHERE id=%s', (asset_id,)).fetchone()
    if not row:
        raise LookupError('Medya bulunamadı.')
    return dict(row)


def assets():
    return [dict(r) for r in db.connect().execute('SELECT * FROM assets ORDER BY id DESC LIMIT 500')]


def remove(asset_id):
    item = asset(asset_id)
    for row in db.connect().execute('SELECT title,plan FROM projects'):
        plan = json.loads(row['plan'])
        if asset_id == plan['ambience_id'] or any(s['asset_id'] == asset_id for s in plan['scenes']):
            raise ValueError(f"Bu medya “{row['title']}” projesinde kullanılıyor.")
    db.connect().execute('DELETE FROM assets WHERE id=%s', (asset_id,))
    path = config.ASSETS / item['file']
    path.unlink(missing_ok=True)
    path.with_suffix('.thumb.jpg').unlink(missing_ok=True)
