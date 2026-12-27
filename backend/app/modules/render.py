"""Sahne planından altyazılı 1080×1920 MP4 üretir."""
import shutil
import threading
from concurrent.futures import ThreadPoolExecutor

from .. import config, ffmpeg, media
from ..config import FPS, HEIGHT, WIDTH
from . import projects, stock

SIZE = f'{WIDTH}x{HEIGHT}'
HEADER = f"""[Script Info]
ScriptType: v4.00+
PlayResX: {WIDTH}
PlayResY: {HEIGHT}
WrapStyle: 0
ScaledBorderAndShadow: yes
YCbCr Matrix: TV.709

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, OutlineColour, BackColour, Bold, Italic, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Speech,{config.FONT},76,&H00FFFFFF,&H00201A12,&H80000000,-1,0,1,4,2,2,96,96,470,1
Style: Quote,{config.QUOTE_FONT},74,&H00D8F1FB,&H00201A12,&H80000000,0,0,1,4,2,5,110,110,0,1
Style: Draft,{config.FONT},34,&H40FFFFFF,&H60201A12,&H80000000,-1,0,1,2,0,8,60,60,120,1

[Events]
Format: Layer, Start, End, Style, Text
"""


def _stamp(sec):
    cs = round(sec * 100)
    return f'{cs // 360000}:{cs // 6000 % 60:02}:{cs // 100 % 60:02}.{cs % 100:02}'


def _escape(text):
    return text.replace('\\', '⧵').replace('{', '(').replace('}', ')').replace('\n', ' ')


def subtitles(project):
    lines = []
    for s in project['plan']['scenes']:
        quote = s['kind'] == 'quote'
        if not (project['plan']['captions'] or quote):
            continue
        text = _escape(s['text'])
        if quote and s['verified']:
            text += r'\N{\fs38\alpha&H30&}' + _escape(s['source_ref'])
        lines.append(f"Dialogue: 0,{_stamp(s['start_sec'])},{_stamp(s['end_sec'])},{'Quote' if quote else 'Speech'},"
                     r'{\fad(140,90)}' + text)
    if projects.is_draft(project['plan']):
        lines.append(f"Dialogue: 1,{_stamp(0)},{_stamp(project['duration'])},Draft,TASLAK · doğrulanmamış alıntı")
    return HEADER + '\n'.join(lines) + '\n'


def shots(scenes):
    """Aynı görüntüyü kullanan komşu sahneleri tek çekimde birleştirir, görüntü baştan başlamaz."""
    out = []
    for s in scenes:
        look = (s['asset_id'], s['asset_start'], s['fit'])
        first, last = round(s['start_sec'] * FPS), round(s['end_sec'] * FPS)
        if out and out[-1]['look'] == look:
            out[-1]['frames'] += last - first
        elif last > first:
            out.append({'look': look, 'frames': last - first})
    return out


def _shot_args(shot, index, dim):
    asset_id, start, fit = shot['look']
    seconds, dark = shot['frames'] / FPS, f',drawbox=c=black@{dim}:t=fill' if dim else ''
    if asset_id is None:
        a, b = [('0x0b2f2f', '0x1f5a50'), ('0x15233f', '0x2f4d74'), ('0x33241a', '0x6b4a2c')][index % 3]
        return ['-f', 'lavfi', '-i', f'gradients=s={SIZE}:r={FPS}:c0={a}:c1={b}:x0=0:y0=0:x1={WIDTH}:y1={HEIGHT}:speed=0.008',
                '-vf', 'noise=alls=3:allf=t,format=yuv420p']
    item = stock.asset(asset_id)
    path = config.ASSETS / item['file']
    if not path.is_file():
        raise ValueError(f"Medya dosyası bulunamadı: {item['title']}")

    def frame(w, h):
        if fit == 'contain':
            return (f'split[a][b];[a]scale={w // 4}:{h // 4}:force_original_aspect_ratio=increase,crop={w // 4}:{h // 4},'
                    f'gblur=sigma=14,eq=brightness=-0.18,scale={w}:{h}[bg];'
                    f'[b]scale={w * 9 // 10}:{h * 7 // 10}:force_original_aspect_ratio=decrease[fg];[bg][fg]overlay=(W-w)/2:(H-h)*0.38')
        return f'scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h}'
    if item['kind'] == 'image':
        w, h = WIDTH * 2, HEIGHT * 2
        zoom = f"zoompan=z='1+0.10*on/{shot['frames']}':x='iw/2-iw/zoom/2':y='ih/2-ih/zoom/2':d={shot['frames']}:s={SIZE}:fps={FPS}"
        return ['-i', path, '-vf', f'{frame(w, h)},{zoom}{dark},setsar=1,format=yuv420p']
    start = min(start, max(0, (item['duration'] or 0) - .5))
    return ['-stream_loop', '-1', '-ss', start, '-t', start + seconds + 1, '-i', path,
            '-vf', f'fps={FPS},{frame(WIDTH, HEIGHT)}{dark},setsar=1,format=yuv420p']


def render(project_id, version, job):
    project = projects.get(project_id)
    if project['version'] != version:
        raise ValueError('Proje, iş başlamadan değişti. Yeniden üretin.')
    plan, total = project['plan'], project['duration']
    work = config.TEMP / f'render-{job.id}'
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir(parents=True)
    failed = threading.Event()
    try:
        parts, done, lock = shots(plan['scenes']), [0], threading.Lock()
        everything = sum(p['frames'] for p in parts)
        job.update(0, 'Sahneler hazırlanıyor')

        def one(entry):
            i, shot = entry
            try:
                ffmpeg.run([*_shot_args(shot, i, plan['dim']), '-an', '-frames:v', shot['frames'], '-r', FPS,
                            *ffmpeg.video_args(18), '-video_track_timescale', 15360, f'{i:03}.mp4'],
                           cwd=work, cancelled=lambda: failed.is_set() or job.cancelled())
            except BaseException:
                failed.set()
                raise
            with lock:
                done[0] += shot['frames']
                return done[0] / everything

        errors = []
        with ThreadPoolExecutor(3) as pool:
            futures = [pool.submit(one, entry) for entry in enumerate(parts)]
            for n, future in enumerate(futures, 1):
                try:
                    future.result()
                    job.update(.6 * done[0] / everything, f'Sahne çekimi {n} / {len(parts)}')
                except Exception as exc:
                    errors.append(exc)
        real = [e for e in errors if not isinstance(e, ffmpeg.Cancelled)]
        if errors:
            raise real[0] if real else errors[0]

        (work / 'list.txt').write_text(''.join(f"file '{i:03}.mp4'\n" for i in range(len(parts))), encoding='utf-8')
        (work / 'text.ass').write_text(subtitles(project), encoding='utf-8')
        voice = f'[1:a:0]aresample=48000,aformat=channel_layouts=stereo,afade=t=in:d=0.04,afade=t=out:st={max(0, total - .25)}:d=0.25,apad,atrim=0:{total}'
        args = ['-f', 'concat', '-safe', 0, '-i', 'list.txt', '-ss', project['start'], '-t', total, '-i', media.source(project['recording_path'])]
        if plan['ambience_id']:
            args += ['-stream_loop', '-1', '-i', config.ASSETS / stock.asset(plan['ambience_id'])['file']]
            audio = (f"{voice},loudnorm=I=-15:TP=-2:LRA=11,aresample=48000[v];"
                     f"[2:a:0]aresample=48000,aformat=channel_layouts=stereo,atrim=0:{total},loudnorm=I=-16:TP=-2,aresample=48000,"
                     f"volume={plan['ambience_db']}dB,afade=t=in:d=1,afade=t=out:st={max(0, total - 1.2)}:d=1.2[m];"
                     f"[v][m]amix=inputs=2:normalize=0:duration=first,alimiter=limit=0.84:level=0[a]")
        else:
            audio = f'{voice},loudnorm=I=-14:TP=-1.5:LRA=11,aresample=48000[a]'
        name = f"{projects.slug(project['title'])}-v{version}-{'taslak' if project['draft'] else 'final'}-{job.id}"
        ffmpeg.run([*args, '-filter_complex', f'[0:v]ass=text.ass[o];{audio}', '-map', '[o]', '-map', '[a]',
                    *ffmpeg.video_args(20), '-r', FPS, '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709',
                    '-c:a', 'aac', '-b:a', '192k', '-t', total, '-movflags', '+faststart', 'film.mp4'],
                   cwd=work, total=total, cancelled=job.cancelled,
                   on_progress=lambda p: job.update(.6 + .39 * p, 'Altyazı ve ses birleştiriliyor'))
        info = ffmpeg.probe(work / 'film.mp4')
        if (info['width'], info['height']) != (WIDTH, HEIGHT) or not info['audio'] or abs(info['duration'] - total) > .15:
            raise RuntimeError('Üretilen dosya süre, boyut veya ses denetiminden geçmedi.')
        (config.OUTPUTS / f'{name}.srt').write_text(projects.srt(project), encoding='utf-8')
        (config.OUTPUTS / f'{name}.txt').write_text(projects.credits(project), encoding='utf-8')
        target = config.OUTPUTS / f'{name}.mp4'
        shutil.move(work / 'film.mp4', target)
        return {'file': target.name, 'srt': f'{name}.srt', 'credits': f'{name}.txt', 'draft': project['draft'],
                'version': version, 'duration': info['duration'], 'bytes': target.stat().st_size, 'encoder': ffmpeg.encoder()}
    finally:
        shutil.rmtree(work, ignore_errors=True)
