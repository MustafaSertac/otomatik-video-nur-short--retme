"""PostgreSQL bağlantısı ve şema. Her iş parçacığı kendi bağlantısını kullanır."""
import threading
from contextlib import contextmanager

import psycopg
from psycopg.rows import dict_row

from . import config

SCHEMA = """
CREATE TABLE IF NOT EXISTS recordings(
  id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY, title TEXT NOT NULL, path TEXT NOT NULL UNIQUE,
  duration DOUBLE PRECISION NOT NULL, signature TEXT NOT NULL,
  segment_count INTEGER NOT NULL DEFAULT 0, has_words INTEGER NOT NULL DEFAULT 0,
  source TEXT NOT NULL DEFAULT 'dosya', book_uid TEXT, speaker TEXT NOT NULL DEFAULT '',
  credit TEXT NOT NULL DEFAULT '', ready INTEGER NOT NULL DEFAULT 1,
  created TIMESTAMPTZ NOT NULL DEFAULT now());
CREATE INDEX IF NOT EXISTS recordings_book ON recordings(book_uid);
CREATE TABLE IF NOT EXISTS segments(
  id BIGINT PRIMARY KEY, recording_id BIGINT NOT NULL REFERENCES recordings(id) ON DELETE CASCADE,
  start DOUBLE PRECISION NOT NULL, "end" DOUBLE PRECISION NOT NULL, text TEXT NOT NULL, words TEXT,
  page INTEGER, gap INTEGER NOT NULL DEFAULT 0, tsv TSVECTOR NOT NULL);
CREATE INDEX IF NOT EXISTS segments_time ON segments(recording_id, start);
CREATE INDEX IF NOT EXISTS segments_page ON segments(page, recording_id) WHERE page IS NOT NULL;
CREATE INDEX IF NOT EXISTS segments_tsv ON segments USING gin(tsv);
CREATE TABLE IF NOT EXISTS books(uid TEXT PRIMARY KEY, name TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS pages(
  book_uid TEXT NOT NULL REFERENCES books(uid), page INTEGER NOT NULL, text TEXT NOT NULL, tsv TSVECTOR NOT NULL,
  PRIMARY KEY(book_uid, page));
CREATE INDEX IF NOT EXISTS pages_tsv ON pages USING gin(tsv);
CREATE TABLE IF NOT EXISTS projects(
  id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY, title TEXT NOT NULL,
  recording_id BIGINT NOT NULL REFERENCES recordings(id),
  start DOUBLE PRECISION NOT NULL, "end" DOUBLE PRECISION NOT NULL, plan TEXT NOT NULL,
  version INTEGER NOT NULL DEFAULT 1,
  created TIMESTAMPTZ NOT NULL DEFAULT now(), updated TIMESTAMPTZ NOT NULL DEFAULT now());
CREATE TABLE IF NOT EXISTS assets(
  id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY, provider TEXT NOT NULL, provider_id TEXT NOT NULL,
  kind TEXT NOT NULL, title TEXT NOT NULL, author TEXT NOT NULL, page_url TEXT NOT NULL,
  license TEXT NOT NULL, license_url TEXT NOT NULL, credit TEXT NOT NULL, checked TEXT NOT NULL,
  file TEXT NOT NULL, width INTEGER, height INTEGER, duration DOUBLE PRECISION,
  UNIQUE(provider, provider_id));
CREATE TABLE IF NOT EXISTS stock_items(
  provider TEXT NOT NULL, provider_id TEXT NOT NULL, item TEXT NOT NULL, seen DOUBLE PRECISION NOT NULL,
  PRIMARY KEY(provider, provider_id));
CREATE TABLE IF NOT EXISTS stock_cache(key TEXT PRIMARY KEY, result TEXT NOT NULL, saved DOUBLE PRECISION NOT NULL);
CREATE TABLE IF NOT EXISTS jobs(
  id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY, kind TEXT NOT NULL, project_id BIGINT, payload TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'queued', progress DOUBLE PRECISION NOT NULL DEFAULT 0,
  message TEXT NOT NULL DEFAULT '', result TEXT,
  created TIMESTAMPTZ NOT NULL DEFAULT now());
CREATE INDEX IF NOT EXISTS jobs_status ON jobs(status, id);
"""

_local = threading.local()


def connect():
    conn = getattr(_local, 'conn', None)
    if conn is None or conn.closed or conn.broken:
        conn = _local.conn = psycopg.connect(**config.POSTGRES, autocommit=True, row_factory=dict_row,
                                             connect_timeout=10, application_name='video-ekibi')
    return conn


@contextmanager
def write():
    """Tek yazar: aynı anda iki işlem birbirinin sayaç ve kuyruk kararını bozmaz."""
    conn = connect()
    with conn.transaction():
        conn.execute('SELECT pg_advisory_xact_lock(7201)')
        yield conn


def copy(conn, table, columns, rows):
    with conn.cursor() as cursor, cursor.copy(f'COPY {table}({",".join(columns)}) FROM STDIN') as out:
        for row in rows:
            out.write_row(row)


def init():
    config.prepare()
    with write() as conn:
        conn.execute(SCHEMA)
