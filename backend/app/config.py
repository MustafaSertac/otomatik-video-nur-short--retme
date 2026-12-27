"""Ayarlar: depo kökündeki .env dosyası ve ortam değişkenleri."""
import os
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def _load_env():
    path = ROOT / '.env'
    if not path.is_file():
        return
    for line in path.read_text(encoding='utf-8-sig').splitlines():
        line = line.strip()
        if line and not line.startswith('#') and '=' in line:
            key, value = line.split('=', 1)
            os.environ.setdefault(key.strip(), value.strip().strip('"\''))


_load_env()

DATA = Path(os.environ.get('VIDEO_DATA_DIR') or ROOT / 'work' / 'studio').resolve()
ASSETS = DATA / 'assets'
OUTPUTS = DATA / 'outputs'
TEMP = DATA / 'tmp'
POSTGRES = {'host': os.environ.get('POSTGRES_HOST') or '127.0.0.1', 'port': int(os.environ.get('POSTGRES_PORT') or 5434),
            'dbname': os.environ.get('POSTGRES_DB') or 'video_ekibi', 'user': os.environ.get('POSTGRES_USER') or 'video_ekibi',
            'password': os.environ.get('POSTGRES_PASSWORD') or ''}
REDIS = {'host': os.environ.get('REDIS_HOST') or '127.0.0.1', 'port': int(os.environ.get('REDIS_PORT') or 6390),
         'password': os.environ.get('REDIS_PASSWORD') or None}
MINIO_ENDPOINT = os.environ.get('MINIO_ENDPOINT') or '127.0.0.1:9100'
MINIO_BUCKET = os.environ.get('MINIO_BUCKET') or 'risale-sesler'
# İndirme sırasında yaklaşık 45 GB geçici alan gerekir; MinIO ile aynı diskte tutulur.
HUB_TEMP = Path(os.environ['MINIO_DATA_DIR']).resolve().parent / 'gecici' if os.environ.get('MINIO_DATA_DIR') else DATA / 'gecici'
FONT = os.environ.get('VIDEO_FONT') or 'Segoe UI'
QUOTE_FONT = os.environ.get('VIDEO_QUOTE_FONT') or 'Georgia'
WIDTH, HEIGHT, FPS = 1080, 1920, 30


def key(name):
    return (os.environ.get(name) or '').strip()


def prepare():
    for folder in (DATA, ASSETS, OUTPUTS, TEMP):
        folder.mkdir(parents=True, exist_ok=True)
