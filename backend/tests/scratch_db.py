"""Testler gerçek veriye dokunmaz: her çalıştırma kendi geçici veritabanını kurar ve siler."""
import atexit
import os
import uuid

import psycopg


def use():
    from app import config
    name = f'video_ekibi_test_{uuid.uuid4().hex[:10]}'
    server = {**config.POSTGRES, 'dbname': 'postgres'}
    with psycopg.connect(**server, autocommit=True) as conn:
        conn.execute(f'CREATE DATABASE {name}')
    config.POSTGRES['dbname'] = name

    def drop():
        from app import cache
        for key in cache.client().scan_iter(f'{name}:*'):
            cache.client().delete(key)
        with psycopg.connect(**server, autocommit=True) as conn:
            conn.execute(f'DROP DATABASE {name} WITH (FORCE)')
    atexit.register(drop)
