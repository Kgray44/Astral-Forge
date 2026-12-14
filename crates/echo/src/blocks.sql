-- v2 rows remain readable. A touched member moves into its block atomically.
CREATE TABLE summary_blocks(
    stream INTEGER NOT NULL REFERENCES streams(id),
    width INTEGER NOT NULL, chunk INTEGER NOT NULL, bucket INTEGER NOT NULL,
    oldest INTEGER NOT NULL, mask INTEGER NOT NULL,
    members INTEGER NOT NULL CHECK(members BETWEEN 1 AND 32),
    data BLOB NOT NULL,
    PRIMARY KEY(stream,width,chunk,bucket)
);
CREATE INDEX block_expiry ON summary_blocks(width,oldest);
PRAGMA user_version=3;
