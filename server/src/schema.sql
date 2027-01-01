-- Stüdyo şeması. Her açılışta çalışır, var olan veriye dokunmaz.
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
-- Kitaplık klasörleri yalnız görünümdür: dosyanın diskteki yeri değişmez, klasör silinince dosya kalır.
CREATE TABLE IF NOT EXISTS folders(id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY, name TEXT NOT NULL);
ALTER TABLE assets ADD COLUMN IF NOT EXISTS folder_id BIGINT REFERENCES folders(id) ON DELETE SET NULL;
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
CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
-- Sesin nereden indirileceği: sohbette dosya yolu ve özeti, kitapta paket parçaları ve cümle zamanları.
ALTER TABLE recordings ADD COLUMN IF NOT EXISTS origin TEXT;
-- Yapay zekâ bağlantıları. Anahtar burada değil .env dosyasındadır (AI_KEY_<id>).
CREATE TABLE IF NOT EXISTS connections(
  id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY, name TEXT NOT NULL, method TEXT NOT NULL, protocol TEXT NOT NULL,
  address TEXT NOT NULL DEFAULT '', model TEXT NOT NULL DEFAULT '',
  limit_usd DOUBLE PRECISION, limit_tokens BIGINT, price_in DOUBLE PRECISION, price_out DOUBLE PRECISION,
  created TIMESTAMPTZ NOT NULL DEFAULT now());
CREATE TABLE IF NOT EXISTS ai_usage(
  id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY, connection_id BIGINT NOT NULL, run_id BIGINT, step TEXT NOT NULL, model TEXT NOT NULL,
  input BIGINT NOT NULL, output BIGINT NOT NULL, cost DOUBLE PRECISION, created TIMESTAMPTZ NOT NULL DEFAULT now());
CREATE INDEX IF NOT EXISTS ai_usage_month ON ai_usage(connection_id, created);
CREATE TABLE IF NOT EXISTS flows(
  id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY, name TEXT NOT NULL, builtin TEXT UNIQUE, config TEXT NOT NULL,
  created TIMESTAMPTZ NOT NULL DEFAULT now());
CREATE TABLE IF NOT EXISTS runs(
  id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY, flow_name TEXT NOT NULL, topic TEXT NOT NULL, config TEXT NOT NULL,
  status TEXT NOT NULL, step TEXT NOT NULL, message TEXT NOT NULL DEFAULT '', version INTEGER NOT NULL DEFAULT 1,
  project_id BIGINT REFERENCES projects(id) ON DELETE SET NULL, job_id BIGINT, fixed BOOLEAN NOT NULL DEFAULT false,
  created TIMESTAMPTZ NOT NULL DEFAULT now(), updated TIMESTAMPTZ NOT NULL DEFAULT now());
CREATE TABLE IF NOT EXISTS run_steps(
  run_id BIGINT NOT NULL REFERENCES runs(id) ON DELETE CASCADE, step TEXT NOT NULL, status TEXT NOT NULL, attempt INTEGER NOT NULL DEFAULT 1,
  note TEXT NOT NULL DEFAULT '', output TEXT, attention TEXT NOT NULL DEFAULT '', used TEXT NOT NULL DEFAULT '[]',
  seconds DOUBLE PRECISION, updated TIMESTAMPTZ NOT NULL DEFAULT now(), PRIMARY KEY(run_id, step));

CREATE TABLE IF NOT EXISTS films(
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY, run_id bigint, project_id bigint, style text NOT NULL,
    asset_id bigint, rounds int NOT NULL DEFAULT 0, seconds double precision NOT NULL DEFAULT 0, created timestamptz NOT NULL DEFAULT now());
