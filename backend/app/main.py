"""Yerel stüdyo API'si. Yalnız bu bilgisayardan erişilmek üzere tasarlandı."""
import sys
from contextlib import asynccontextmanager
from typing import Literal
from urllib.parse import urlsplit

from . import config

sys.path.insert(0, str(config.ROOT))  # Depodaki tools/ araçları burada da kullanılır.

from fastapi import FastAPI, File, Form, Query, Request, UploadFile  # noqa: E402
from fastapi.exceptions import RequestValidationError  # noqa: E402
from fastapi.responses import FileResponse, JSONResponse, PlainTextResponse, RedirectResponse  # noqa: E402
from pydantic import BaseModel, Field  # noqa: E402

from . import db, ffmpeg, media  # noqa: E402
from .modules import archive, books, jobs, projects, render, stock  # noqa: E402

LOCAL = {'localhost', '127.0.0.1', '::1'}


@jobs.handler('import')
def _import(job):
    return archive.import_folder(job.payload['folder'], job)


@jobs.handler('download')
def _download(job):
    return stock.download(job.payload['provider'], job.payload['provider_id'], job)


@jobs.handler('render')
def _render(job):
    return render.render(job.project_id, job.payload['version'], job)


@asynccontextmanager
async def lifespan(_):
    db.init()
    threads = jobs.start()
    yield
    jobs.stop(threads)


app = FastAPI(title='Video Ekibi Stüdyo', lifespan=lifespan)


@app.middleware('http')
async def local_only(request: Request, call_next):
    # Başka bir web sitesinin tarayıcı üzerinden bu API'yi kullanmasını engeller.
    origin = request.headers.get('origin')
    if request.url.hostname not in LOCAL or (origin and urlsplit(origin).hostname not in LOCAL):
        return JSONResponse({'detail': 'Yalnız bu bilgisayardan erişilebilir.'}, 403)
    return await call_next(request)


@app.exception_handler(LookupError)
async def missing(_, exc):
    return JSONResponse({'detail': str(exc)}, 404)


@app.exception_handler(ValueError)
async def invalid(_, exc):
    return JSONResponse({'detail': str(exc)}, 400)


@app.exception_handler(projects.Conflict)
async def conflict(_, exc):
    return JSONResponse({'detail': str(exc)}, 409)


@app.exception_handler(RequestValidationError)
async def malformed(_, exc):
    return JSONResponse({'detail': exc.errors()[0]['msg'].removeprefix('Value error, ')}, 422)


class Folder(BaseModel):
    folder: str = Field(min_length=1, max_length=1000)


class NewProject(BaseModel):
    title: str = ''
    recording_id: int
    start: float
    end: float


class SaveProject(BaseModel):
    version: int
    title: str
    start: float
    end: float
    plan: projects.Plan


class StockPick(BaseModel):
    provider: str
    provider_id: str


@app.get('/api/status')
def status():
    row = db.connect().execute('SELECT count(*) n, coalesce(sum(duration),0) d, coalesce(sum(segment_count),0) s, coalesce(sum(ready),0) r FROM recordings').fetchone()
    return {'recordings': row['n'], 'seconds': row['d'], 'segments': row['s'], 'ready': row['r'], 'encoder': ffmpeg.encoder(),
            'providers': stock.providers(), 'data': str(config.DATA)}


@app.post('/api/import', status_code=202)
def start_import(body: Folder):
    return jobs.add('import', {'folder': body.folder.strip().strip('"')})


@app.get('/api/search')
def find(q: str = Query(max_length=300), limit: int = Query(30, ge=1, le=100), offset: int = Query(0, ge=0, le=10000),
         recording_id: int | None = None, source: Literal['dosya', 'sohbet', 'kitap'] | None = None,
         book: str | None = Query(None, max_length=40)):
    return archive.search(q, limit, offset, recording_id, source, book)


@app.get('/api/books')
def book_list():
    return books.listing()


@app.get('/api/books/{uid}/pages/{number}')
def book_page(uid: str, number: int):
    return books.page(uid, number)


@app.get('/api/pages')
def find_pages(q: str = Query(max_length=300), limit: int = Query(30, ge=1, le=100), offset: int = Query(0, ge=0, le=10000),
               book: str | None = Query(None, max_length=40)):
    return books.search(q, limit, offset, book)


@app.get('/api/suggest/{segment_id}')
def suggestion(segment_id: int):
    return archive.suggest(segment_id)


@app.get('/api/recordings')
def recordings(offset: int = Query(0, ge=0), limit: int = Query(50, ge=1, le=200)):
    return [dict(r) for r in db.connect().execute(
        'SELECT id,title,duration,segment_count,has_words FROM recordings ORDER BY title COLLATE "tr-x-icu" LIMIT %s OFFSET %s', (limit, offset))]


@app.get('/api/recordings/{rid}/segments')
def segments(rid: int, start: float = 0, end: float = 600):
    return [dict(r) for r in db.connect().execute(
        'SELECT id,start,"end",text FROM segments WHERE recording_id=%s AND "end">=%s AND start<=%s ORDER BY start LIMIT 1000', (rid, start, end))]


@app.get('/api/recordings/{rid}/audio')
def audio(rid: int):
    row = db.connect().execute('SELECT path FROM recordings WHERE id=%s', (rid,)).fetchone()
    if not row:
        raise LookupError('Kayıt bulunamadı.')
    if media.is_object(row['path']):
        return RedirectResponse(media.source(row['path']), 307)
    return _file(row['path'])


def _file(path, **kwargs):
    from pathlib import Path
    if not Path(path).is_file():
        raise LookupError('Dosya diskte bulunamadı. Taşındıysa klasörü yeniden içe aktarın.')
    return FileResponse(path, **kwargs)


@app.get('/api/projects')
def project_list():
    return projects.listing()


@app.post('/api/projects', status_code=201)
def project_create(body: NewProject):
    return projects.create(body.title, body.recording_id, body.start, body.end)


@app.get('/api/projects/{pid}')
def project_get(pid: int):
    data = projects.get(pid)
    data.pop('recording_path')
    row = db.connect().execute("SELECT id FROM jobs WHERE project_id=%s AND kind='render' ORDER BY id DESC LIMIT 1", (pid,)).fetchone()
    data['job'] = jobs.get(row['id']) if row else None
    return data


@app.put('/api/projects/{pid}')
def project_save(pid: int, body: SaveProject):
    projects.save(pid, body.version, body.title, body.start, body.end, body.plan)
    return project_get(pid)


@app.delete('/api/projects/{pid}', status_code=204)
def project_delete(pid: int):
    projects.get(pid)
    if db.connect().execute("SELECT 1 FROM jobs WHERE project_id=%s AND status IN ('queued','running')", (pid,)).fetchone():
        raise ValueError('Önce süren video üretimini iptal edin.')
    db.connect().execute('DELETE FROM projects WHERE id=%s', (pid,))


@app.post('/api/projects/{pid}/render', status_code=202)
def project_render(pid: int):
    project = projects.get(pid)
    return jobs.add('render', {'project': pid, 'version': project['version']}, pid)


@app.get('/api/projects/{pid}/shotlist')
def project_shotlist(pid: int):
    return JSONResponse(projects.shotlist(projects.get(pid)), headers={'Content-Disposition': 'attachment; filename="shotlist.json"'})


@app.get('/api/projects/{pid}/srt')
def project_srt(pid: int):
    return PlainTextResponse(projects.srt(projects.get(pid)), headers={'Content-Disposition': 'attachment; filename="altyazi.srt"'})


@app.get('/api/stock')
def stock_search(provider: str, q: str = Query(max_length=200), page: int = Query(1, ge=1, le=20)):
    return stock.search(provider, q, page)


@app.post('/api/stock', status_code=202)
def stock_download(body: StockPick):
    return jobs.add('download', body.model_dump())


@app.get('/api/assets')
def asset_list():
    return stock.assets()


@app.post('/api/assets', status_code=201)
def asset_upload(file: UploadFile = File(), source: str = Form(), license: str = Form(), page_url: str = Form('')):
    return stock.upload(file.file, file.filename or '', source, license, page_url)


@app.get('/api/assets/{aid}/file')
def asset_file(aid: int):
    return _file(config.ASSETS / stock.asset(aid)['file'])


@app.get('/api/assets/{aid}/thumb')
def asset_thumb(aid: int):
    return _file((config.ASSETS / stock.asset(aid)['file']).with_suffix('.thumb.jpg'), headers={'Cache-Control': 'max-age=86400'})


@app.delete('/api/assets/{aid}', status_code=204)
def asset_delete(aid: int):
    stock.remove(aid)


@app.get('/api/jobs/{jid}')
def job_get(jid: int):
    return jobs.get(jid)


@app.post('/api/jobs/{jid}/cancel')
def job_cancel(jid: int):
    return jobs.cancel(jid)


@app.get('/api/outputs/{name}')
def output(name: str, download: bool = False):
    if name not in {p.name for p in config.OUTPUTS.iterdir()}:
        raise LookupError('Çıktı bulunamadı.')
    return _file(config.OUTPUTS / name, filename=name if download else None)
