CREATE TABLE summaries(
    stream INTEGER NOT NULL REFERENCES streams(id),
    metric TEXT NOT NULL, width INTEGER NOT NULL,
    bucket INTEGER NOT NULL, utc INTEGER NOT NULL, data BLOB NOT NULL,
    PRIMARY KEY(stream,metric,width,bucket)
) WITHOUT ROWID;
CREATE INDEX summary_expiry ON summaries(width,utc);
PRAGMA user_version=2;
