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
CREATE TABLE IF NOT EXISTS pqc_login.enrollments (
    audience text COLLATE "C" NOT NULL,
    account text COLLATE "C" NOT NULL,
    key_id bytea NOT NULL CHECK (octet_length(key_id) = 32),
    public_key bytea CHECK (octet_length(public_key) = 1984 AND sha256(public_key) = key_id),
    PRIMARY KEY (audience, account, key_id)
);
CREATE INDEX IF NOT EXISTS sessions_device ON pqc_login.sessions (audience, account, key_id);
CREATE INDEX IF NOT EXISTS attempts_device ON pqc_login.attempts (audience, account, key_id);

-- Only committed operator changes belong in this journal. Keep credential data out of its schema.
CREATE TABLE IF NOT EXISTS pqc_login.device_audit (
    event_id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    occurred_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    actor name NOT NULL DEFAULT session_user,
    audience text COLLATE "C" NOT NULL,
    account text COLLATE "C" NOT NULL,
    action text NOT NULL,
    old_key_id bytea CHECK (octet_length(old_key_id) = 32),
    new_key_id bytea CHECK (octet_length(new_key_id) = 32),
    CHECK ((action = 'enroll' AND old_key_id IS NULL AND new_key_id IS NOT NULL)
        OR (action = 'revoke' AND old_key_id IS NOT NULL AND new_key_id IS NULL)
        OR (action = 'rotate' AND old_key_id IS NOT NULL AND new_key_id IS NOT NULL AND old_key_id <> new_key_id))
);
CREATE TABLE IF NOT EXISTS pqc_login.login_failures (
    audience text COLLATE "C" NOT NULL,
    account text COLLATE "C" NOT NULL,
    consecutive integer NOT NULL CHECK (consecutive > 0),
    last_failed_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    PRIMARY KEY (audience, account)
);

-- Optional operator overrides. Login hosts only read the common policy.
CREATE TABLE IF NOT EXISTS pqc_login.account_rate_policy (
    audience text COLLATE "C" PRIMARY KEY,
    request_limit integer NOT NULL CHECK (request_limit > 0),
    window_seconds integer NOT NULL CHECK (window_seconds > 0)
);
CREATE TABLE IF NOT EXISTS pqc_login.account_rate_windows (
    audience text COLLATE "C" NOT NULL,
    account text COLLATE "C" NOT NULL,
    expires_at timestamptz NOT NULL,
    requests integer NOT NULL CHECK (requests > 0),
    PRIMARY KEY (audience, account)
);
CREATE INDEX IF NOT EXISTS account_rate_expiry ON pqc_login.account_rate_windows (audience, expires_at);

-- Preserve pre-registry state and deadlines without treating a legacy key ID as enrollment.
-- Only a trusted operator can supply the matching public key and activate these rows.
DO $$
DECLARE
    child regclass;
BEGIN
    FOREACH child IN ARRAY ARRAY['pqc_login.sessions'::regclass, 'pqc_login.attempts'::regclass]
    LOOP
        IF NOT EXISTS (SELECT FROM pg_constraint WHERE conrelid = child AND conname = 'enrolled_device') THEN
            EXECUTE format('LOCK TABLE %s IN SHARE ROW EXCLUSIVE MODE', child);
            EXECUTE format('INSERT INTO pqc_login.enrollments(audience, account, key_id)
                SELECT DISTINCT audience, account, key_id FROM %s ON CONFLICT DO NOTHING', child);
            EXECUTE format('ALTER TABLE %s ADD CONSTRAINT enrolled_device
                FOREIGN KEY (audience, account, key_id)
                REFERENCES pqc_login.enrollments(audience, account, key_id) ON DELETE CASCADE', child);
        END IF;
    END LOOP;
END $$;
COMMIT;
