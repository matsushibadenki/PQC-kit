BEGIN;
CREATE SCHEMA IF NOT EXISTS pqc_login;
CREATE TABLE IF NOT EXISTS pqc_login.sessions (
    audience text COLLATE "C" NOT NULL,
    token_hash bytea NOT NULL CHECK (octet_length(token_hash) = 32),
    account text NOT NULL,
    key_id bytea NOT NULL CHECK (octet_length(key_id) = 32),
    expires_at timestamptz NOT NULL,
    PRIMARY KEY (audience, token_hash)
);
CREATE INDEX IF NOT EXISTS sessions_expiry ON pqc_login.sessions (audience, expires_at);
COMMIT;
