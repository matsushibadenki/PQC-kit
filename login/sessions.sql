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
-- One login attempt owns exactly one challenge. Keep only the digest of its bearer ticket.
CREATE TABLE IF NOT EXISTS pqc_login.attempts (
    audience text COLLATE "C" NOT NULL,
    token_hash bytea NOT NULL CHECK (octet_length(token_hash) = 32),
    account text COLLATE "C" NOT NULL,
    key_id bytea NOT NULL CHECK (octet_length(key_id) = 32),
    nonce bytea NOT NULL CHECK (octet_length(nonce) = 32),
    issued_at bigint NOT NULL CHECK (issued_at >= 0),
    PRIMARY KEY (audience, token_hash),
    UNIQUE (audience, nonce)
);
CREATE INDEX IF NOT EXISTS attempts_issued ON pqc_login.attempts (audience, issued_at);
COMMIT;
