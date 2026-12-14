CREATE TABLE IF NOT EXISTS streams(
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    boot TEXT NOT NULL, run TEXT NOT NULL, provider TEXT NOT NULL,
    generation INTEGER NOT NULL, recording TEXT NOT NULL,
    catalog BLOB NOT NULL,
    last_seq INTEGER NOT NULL DEFAULT 0, last_mono INTEGER NOT NULL DEFAULT 0,
    last_utc INTEGER NOT NULL DEFAULT 0,
    UNIQUE(boot,run,provider,generation,recording)
);
CREATE INDEX IF NOT EXISTS by_recording ON streams(recording);
CREATE TABLE IF NOT EXISTS frames(
    cursor INTEGER PRIMARY KEY AUTOINCREMENT,
    stream INTEGER NOT NULL REFERENCES streams(id),
    lo INTEGER NOT NULL, hi INTEGER NOT NULL, utc INTEGER NOT NULL,
    tier INTEGER NOT NULL, payload BLOB NOT NULL
);
CREATE INDEX IF NOT EXISTS by_time ON frames(stream,hi,cursor,lo);
CREATE INDEX IF NOT EXISTS by_expiry ON frames(tier,utc);
CREATE TABLE IF NOT EXISTS recordings(
    id TEXT PRIMARY KEY, metadata BLOB, finished INTEGER NOT NULL DEFAULT 0,
    utc INTEGER NOT NULL DEFAULT 0
);
PRAGMA application_id=1162037327;
PRAGMA user_version=1;
