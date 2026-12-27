"""FFmpeg çağrıları. İkili dosya imageio-ffmpeg paketiyle gelir, sistem kurulumu gerekmez."""
import functools
import re
import subprocess
import tempfile

import imageio_ffmpeg

NO_WINDOW = getattr(subprocess, 'CREATE_NO_WINDOW', 0)


class Cancelled(Exception):
    pass


@functools.lru_cache(None)
def exe():
    return imageio_ffmpeg.get_ffmpeg_exe()


def probe(path):
    """Süre, genişlik, yükseklik ve ses bilgisini döndürür."""
    out = subprocess.run([exe(), '-hide_banner', '-i', str(path)], capture_output=True,
                         stdin=subprocess.DEVNULL, creationflags=NO_WINDOW, timeout=60)
    text = out.stderr.decode('utf-8', 'replace')
    found = re.search(r'Duration: (\d+):(\d+):(\d+(?:\.\d+)?)', text)
    duration = None
    if found:
        duration = int(found[1]) * 3600 + int(found[2]) * 60 + float(found[3])
    video = re.search(r'Stream #.*Video:.*?[ ,](\d{2,5})x(\d{2,5})', text)
    return {'duration': duration, 'audio': bool(re.search(r'Stream #.*Audio:', text)),
            'width': int(video[1]) if video else None, 'height': int(video[2]) if video else None}


def run(args, cwd=None, total=None, on_progress=None, cancelled=None):
    """FFmpeg'i çalıştırır, ilerlemeyi 0-1 arasında bildirir ve iptali dinler."""
    with tempfile.TemporaryFile() as log:
        proc = subprocess.Popen(
            [exe(), '-hide_banner', '-loglevel', 'error', '-nostdin', '-y',
             '-stats_period', '0.3', '-progress', 'pipe:1', *map(str, args)],
            cwd=cwd, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=log,
            text=True, creationflags=NO_WINDOW)
        try:
            for line in proc.stdout:
                if cancelled and cancelled():
                    raise Cancelled
                if total and on_progress and line.startswith('out_time_us='):
                    value = line.split('=', 1)[1].strip()
                    if value.lstrip('-').isdigit():
                        on_progress(min(1, max(0, int(value) / 1e6 / total)))
            proc.wait()
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
            proc.stdout.close()
        if proc.returncode:
            log.seek(0)
            detail = log.read().decode('utf-8', 'replace').strip()[-600:]
            detail = re.sub(r'https?://\S+', '<ses adresi>', detail)  # Adres geçici erişim imzası taşır.
            raise RuntimeError(f'FFmpeg hata verdi: {detail}')


@functools.lru_cache(None)
def encoder():
    """NVIDIA kodlayıcı gerçekten çalışıyorsa onu, yoksa x264'ü seçer."""
    try:
        subprocess.run([exe(), '-loglevel', 'error', '-f', 'lavfi', '-i', 'color=s=1080x1920:d=0.1',
                        '-c:v', 'h264_nvenc', '-f', 'null', '-'], check=True, capture_output=True,
                       stdin=subprocess.DEVNULL, creationflags=NO_WINDOW, timeout=20)
        return 'h264_nvenc'
    except (subprocess.SubprocessError, OSError):
        return 'libx264'


def video_args(quality):
    if encoder() == 'h264_nvenc':
        return ['-c:v', 'h264_nvenc', '-preset', 'p5', '-rc', 'vbr', '-cq', str(quality), '-b:v', '0',
                '-pix_fmt', 'yuv420p']
    return ['-c:v', 'libx264', '-preset', 'veryfast', '-crf', str(quality), '-pix_fmt', 'yuv420p']
