"""Ses dosyalarına erişim: diskteki yol veya yerel MinIO nesnesi (s3://kova/anahtar)."""
import functools
from datetime import timedelta
from pathlib import Path

from . import config


@functools.lru_cache(None)
def client():
    from minio import Minio
    if not (config.key('MINIO_ACCESS_KEY') and config.key('MINIO_SECRET_KEY')):
        raise ValueError('.env dosyasına MINIO_ACCESS_KEY ve MINIO_SECRET_KEY ekleyin.')
    return Minio(endpoint=config.MINIO_ENDPOINT, access_key=config.key('MINIO_ACCESS_KEY'),
                 secret_key=config.key('MINIO_SECRET_KEY'), secure=False, region='us-east-1')


def is_object(path):
    return path.startswith('s3://')


def ref(key):
    return f's3://{config.MINIO_BUCKET}/{key}'


def source(path):
    """FFmpeg'in ve tarayıcının açabileceği adresi veya dosya yolunu döndürür."""
    if is_object(path):
        bucket, key = path[5:].split('/', 1)
        return client().presigned_get_object(bucket_name=bucket, object_name=key, expires=timedelta(hours=12))
    if not Path(path).is_file():
        raise LookupError('Dosya diskte bulunamadı. Taşındıysa klasörü yeniden içe aktarın.')
    return path
