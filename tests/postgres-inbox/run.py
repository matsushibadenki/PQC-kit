"""Exercise two network-isolated receiver hosts against a fresh PostgreSQL database."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import json
import os
import subprocess
import time
import uuid

HERE = Path(__file__).resolve().parent
RUN = uuid.uuid4()
PROJECT = "pqc-inbox-" + RUN.hex[:12]
# A /28 leaves the daemon's default address pools available to other projects.
os.environ.setdefault("PQC_TEST_SUBNET", f"10.233.{RUN.bytes[0]}.{RUN.bytes[1] & 240}/28")
COMPOSE = ["docker", "compose", "-p", PROJECT, "-f", str(HERE / "compose.yaml")]
PSQL = COMPOSE + ["exec", "-T", "db", "psql", "-XAtq", "-v", "ON_ERROR_STOP=1", "-U", "postgres"]
HOSTS = ["receiver-a", "receiver-b"]


def sql(statement):
    return subprocess.check_output(PSQL, input=statement, text=True, timeout=15).strip()


def helper(host, name, marker, data="", options=()):
    cmd = COMPOSE + ["exec", "-T", *options, host, "receiver", "--ignored", "--exact", name, "--nocapture"]
    output = subprocess.check_output(cmd, input=data, text=True, timeout=60)
    return next(line.split(marker, 1)[1].strip() for line in output.splitlines() if marker in line)


def deliver(host, envelope, options=()):
    return helper(host, "receive", "OUTCOME ", envelope, options)


def await_query(query, condition):
    end = time.monotonic() + 20
    while time.monotonic() < end:
        result = sql(query)
        if condition(result):
            return result
        time.sleep(0.05)
    raise TimeoutError(f"database barrier timed out: {query}")


def expect(actual, expected, operation):
    if actual != expected:
        raise AssertionError(f"{operation}: expected {expected!r}, got {actual!r}")


def lock_table(gate, table):
    gate.stdin.write(f"BEGIN; LOCK TABLE pqc_inbox.{table} IN SHARE MODE;\n")
    gate.stdin.flush()
    await_query(f"""SELECT count(*) FROM pg_locks WHERE relation = 'pqc_inbox.{table}'::regclass
                    AND mode = 'ShareLock' AND granted""", lambda count: count == "1")


def wait_for_receivers(table, host_count):
    return await_query(f"""
        SELECT string_agg(DISTINCT host(a.client_addr), ',' ORDER BY host(a.client_addr))
        FROM pg_locks l JOIN pg_stat_activity a USING (pid)
        WHERE l.relation = 'pqc_inbox.{table}'::regclass AND l.mode = 'RowExclusiveLock'
          AND NOT l.granted AND a.usename = 'receiver'
          AND (l.relation = 'pqc_inbox.receipts'::regclass
               OR EXISTS (SELECT 1 FROM pg_locks r WHERE r.pid = l.pid
                      AND r.relation = 'pqc_inbox.receipts'::regclass
                      AND r.mode = 'RowExclusiveLock' AND r.granted))
    """, lambda value: bool(value) and len(value.split(",")) == host_count)


def race(envelope):
    # Hold both real INSERTs at the database until PostgreSQL sees distinct client addresses.
    with subprocess.Popen(PSQL, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, text=True) as gate:
        lock_table(gate, "receipts")
        with ThreadPoolExecutor(max_workers=2) as pool:
            attempts = [pool.submit(deliver, host, envelope) for host in HOSTS]
            try:
                addresses = wait_for_receivers("receipts", 2)
            finally:
                gate.communicate("COMMIT;\n", timeout=10)
            if gate.returncode:
                raise RuntimeError("database barrier failed")
            outcomes = sorted(attempt.result() for attempt in attempts)
    if not outcomes[0].startswith("accepted ") or outcomes[1] != "replay":
        raise AssertionError(f"unexpected concurrent outcomes: {outcomes}")
    print(f"{addresses}: {outcomes}", flush=True)
    return int(outcomes[0].split()[1])


def counts():
    return sql("SELECT (SELECT count(*) FROM pqc_inbox.receipts), (SELECT count(*) FROM pqc_inbox.documents)")


def check_crash_recovery(committed):
    committed_count = len(committed)
    pending = helper(HOSTS[0], "emit_envelope", "ENVELOPE ")
    started = sql("SELECT pg_postmaster_start_time()")
    with ThreadPoolExecutor(max_workers=1) as pool:
        with subprocess.Popen(PSQL, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, text=True) as gate:
            lock_table(gate, "documents")
            attempt = pool.submit(deliver, HOSTS[0], pending, ["-e", "TEST_EXPECT_DISCONNECT=1"])
            wait_for_receivers("documents", 1)
            # Only the throwaway database in this uniquely named Compose project is stopped.
            subprocess.run(COMPOSE + ["kill", "-s", "SIGKILL", "db"], check=True, timeout=20)
            gate.wait(timeout=15)
        expect(attempt.result(), "disconnected", "in-flight receiver")
    subprocess.run(COMPOSE + ["up", "--no-build", "--no-recreate", "-d", "--wait", "db"],
                   check=True, timeout=90)
    if sql("SELECT pg_postmaster_start_time()") == started:
        raise AssertionError("PostgreSQL did not restart")
    expect(counts(), f"{committed_count}|{committed_count}", "committed rows after recovery")
    for envelope, receipt_id in committed:
        expect(deliver(HOSTS[1], envelope), "replay", "committed envelope after recovery")
        expect_document(receipt_id)
    recovered_id = race(pending)
    expect_document(recovered_id)
    expect(counts(), f"{committed_count + 1}|{committed_count + 1}", "retried interrupted import")


def expect_document(receipt_id):
    contents = sql(f"""SELECT encode(r.purpose, 'hex'), encode(d.body, 'hex')
                       FROM pqc_inbox.receipts r JOIN pqc_inbox.documents d ON r.id = d.receipt_id
                       WHERE r.id = {receipt_id}""")
    expect(contents, "test/取込\0v1".encode().hex() + "|" + b"report\0\xff".hex(), "stored document")


def check_imports():
    sql((HERE.parents[1] / "rust/src/authenticated_message/postgres.sql").read_text())
    sql("""
        CREATE USER receiver PASSWORD 'integration-receiver-only';
        GRANT USAGE ON SCHEMA pqc_inbox TO receiver;
        GRANT SELECT, INSERT ON ALL TABLES IN SCHEMA pqc_inbox TO receiver;
        GRANT USAGE ON ALL SEQUENCES IN SCHEMA pqc_inbox TO receiver;
        ALTER ROLE receiver SET statement_timeout = '45s';
    """)
    committed = []
    for number in range(1, 4):
        envelope = helper(HOSTS[0], "emit_envelope", "ENVELOPE ")
        if number == 1:
            expect(deliver(HOSTS[1], envelope, ["-e", "TEST_REJECT_SIZE=1"]), "oversized", "size limit")
            sql("ALTER TABLE pqc_inbox.documents ADD CONSTRAINT test_fail_document CHECK (false)")
            expect(deliver(HOSTS[0], envelope), "document-failed", "failed document write")
            expect(counts(), "0|0", "rolled-back rows")
            sql("ALTER TABLE pqc_inbox.documents DROP CONSTRAINT test_fail_document")
        receipt_id = race(envelope)
        expect(deliver(HOSTS[1], envelope), "replay", "reconnected receiver")
        expect(counts(), f"{number}|{number}", "committed rows")
        expect_document(receipt_id)
        committed.append((envelope, receipt_id))
    check_crash_recovery(committed)
    print("Rollback, cross-host replay rejection and database crash recovery passed.", flush=True)


def auth(host, op, **fields):
    request = json.dumps({"op": op, **fields})
    return json.loads(helper(host, "device_auth_host", "AUTH ", request))


def auth_race(session, response, expire_at_barrier=False):
    relation = "'pqc_device_auth.scopes'::regclass"
    with subprocess.Popen(PSQL, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, text=True) as gate:
        gate.stdin.write("BEGIN; LOCK TABLE pqc_device_auth.scopes IN EXCLUSIVE MODE;\n")
        gate.stdin.flush()
        await_query(f"SELECT count(*) FROM pg_locks WHERE relation={relation} "
                    "AND mode='ExclusiveLock' AND granted", lambda n: n == "1")
        with ThreadPoolExecutor(max_workers=2) as pool:
            attempts = [pool.submit(auth, host, "verify", session=session, response=response) for host in HOSTS]
            try:
                addresses = await_query(f"""
                    SELECT string_agg(DISTINCT host(a.client_addr), ',' ORDER BY host(a.client_addr))
                    FROM pg_locks l JOIN pg_stat_activity a USING(pid)
                    WHERE l.relation={relation} AND l.mode='RowShareLock' AND NOT l.granted
                      AND a.usename='receiver'
                """, lambda value: len(value.split(",")) == 2)
                if expire_at_barrier:
                    # Both hosts have already checked the signatures and are waiting to consume.
                    sql(f"""UPDATE pqc_device_auth.sessions SET expires_at=clock_timestamp()
                            WHERE id=decode('{session}','hex')""")
            finally:
                gate.communicate("COMMIT;\n", timeout=10)
            expect(gate.returncode, 0, "device verification barrier")
            expected = ["rejected", "rejected"] if expire_at_barrier else ["accepted", "rejected"]
            expect(sorted(task.result() for task in attempts), expected, "concurrent device verification")
    print(f"Device authentication from {addresses}: {expected}", flush=True)


def check_session_expiry(schema):
    a, b = HOSTS
    def proof(session):
        return auth(b, "respond", challenge=auth(a, "issue", session=session))

    # Recreate a pre-deadline login and confirm the upgrade is both fail-closed and repeatable.
    legacy = auth(a, "start")
    old_proof = proof(legacy)
    sql("ALTER TABLE pqc_device_auth.sessions DROP COLUMN expires_at")
    sql(schema)
    expect(auth(b, "verify", session=legacy, response=old_proof), "rejected", "pre-upgrade proof")
    expect(auth(a, "issue", session=legacy), "rejected", "pre-upgrade login")

    start_time = sql("SELECT clock_timestamp()")
    ongoing = auth(b, "start")
    deadline = f"SELECT expires_at FROM pqc_device_auth.sessions WHERE id=decode('{ongoing}','hex')"
    original = sql(deadline)
    expect(sql(f"""SELECT ({deadline}) BETWEEN '{start_time}'::timestamptz + interval '5 minutes'
                   AND clock_timestamp() + interval '5 minutes'"""), "t", "default login lifetime")
    sql(schema)
    expect(sql(deadline), original, "schema reapplication preserves existing deadline")
    valid_proof = proof(ongoing)

    abandoned = auth(a, "start")
    pending = proof(abandoned)
    # Stop the issuing host without ending the login. Shorten only this fixture's wait.
    subprocess.run(COMPOSE + ["stop", a], check=True, timeout=30)
    row = f"FROM pqc_device_auth.sessions WHERE id=decode('{abandoned}','hex')"
    sql(f"""UPDATE pqc_device_auth.sessions SET expires_at=clock_timestamp()+interval '1 second'
            WHERE id=decode('{abandoned}','hex')""")
    await_query(f"SELECT expires_at <= clock_timestamp() {row}", lambda value: value == "t")
    expect(auth(b, "issue", session=abandoned), "rejected", "expired login on surviving host")
    expect(auth(b, "verify", session=abandoned, response=pending), "rejected", "abandoned login proof")
    subprocess.run(COMPOSE + ["start", a], check=True, timeout=30)
    expect(auth(a, "verify", session=abandoned, response=pending), "rejected", "restarted issuer")
    expect(auth(a, "verify", session=ongoing, response=valid_proof), "accepted", "other active login")

    inflight = auth(a, "start")
    expect(sql(f"SELECT count(*) {row}"), "0", "expired session cleanup")
    expect(sql(f"SELECT count(*) FROM pqc_device_auth.challenges WHERE session=decode('{abandoned}','hex')"),
           "0", "expired session challenge cleanup")
    auth_race(inflight, proof(inflight), expire_at_barrier=True)
    expect(auth(b, "verify", session=ongoing, response=proof(ongoing)), "accepted", "unaffected session")
    print("Session deadline, issuer shutdown, in-flight expiry and schema upgrade checks passed.", flush=True)


def check_session_reaping():
    a, b = HOSTS
    active = "active-during-reaping"
    auth(b, "enroll", account=active)
    blocked_account, free_account = "idle-first", "idle-second"
    for account in (blocked_account, free_account):
        auth(a, "enroll", account=account)

    def abandoned(account):
        session = auth(a, "start", account=account)
        auth(a, "issue", account=account, session=session)
        return session

    first, next_one = [abandoned(blocked_account) for _ in range(2)]
    free = [abandoned(free_account) for _ in range(2)]
    for day, session in enumerate([first, next_one, *free], start=1):
        sql(f"UPDATE pqc_device_auth.sessions SET expires_at='2000-01-{day:02d} UTC' "
            f"WHERE id=decode('{session}','hex')")
    expect(auth(a, "reap", limit=0), 0, "zero batch")

    # Hold the first session's challenge row. The worker now owns the scope while its
    # real cascading DELETE waits, so unrelated work must finish before we release it.
    with ThreadPoolExecutor(max_workers=1) as pool:
        with subprocess.Popen(PSQL, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, text=True) as gate:
            gate.stdin.write("SET application_name='reap_test_barrier'; BEGIN;\n"
                             "SELECT nonce FROM pqc_device_auth.challenges "
                             f"WHERE session=decode('{first}','hex') FOR UPDATE;\n")
            gate.stdin.flush()
            try:
                await_query("""SELECT count(*) FROM pg_stat_activity WHERE application_name='reap_test_barrier'
                               AND state='idle in transaction' AND query LIKE 'SELECT nonce%'""", lambda n: n == "1")
                worker = pool.submit(auth, a, "reap", limit=1)
                await_query("""SELECT count(*) FROM pg_stat_activity w JOIN pg_stat_activity g
                                 ON g.pid=ANY(pg_blocking_pids(w.pid))
                               WHERE w.usename='receiver' AND g.application_name='reap_test_barrier'""",
                            lambda n: n == "1")
                session = auth(b, "start", account=active)
                challenge = auth(b, "issue", session=session, account=active)
                response = auth(b, "respond", challenge=challenge, account=active)
                expect(auth(b, "verify", session=session, response=response, account=active), "accepted",
                       "login completed during cleanup on another host")
                expect(auth(b, "reap", limit=2), 2, "second worker skips busy scope")
                expect(auth(b, "reap", limit=1), 0, "only busy expired rows remain")
            finally:
                gate.communicate("COMMIT;\n", timeout=10)
        expect(worker.result(), 1, "first worker respects batch limit")
    expect(auth(b, "reap", limit=5), 1, "remaining expired session")
    expect(auth(a, "reap", limit=5), 0, "repeat cleanup")
    for account in (blocked_account, free_account):
        scope = f"SELECT id FROM pqc_device_auth.scopes WHERE account=convert_to('{account}', 'UTF8')"
        for table, count in (("sessions", "0"), ("challenges", "0"), ("keys", "1")):
            expect(sql(f"SELECT count(*) FROM pqc_device_auth.{table} WHERE scope=({scope})"),
                   count, f"{account} {table} after cleanup")
    print("Bounded cross-account cleanup, concurrent workers and active login passed.", flush=True)


def check_foreground_cleanup():
    a, b = HOSTS
    account = "cleanup-capacity"
    key = auth(a, "enroll", account=account)
    current = auth(a, "start", account=account)
    scope = f"(SELECT id FROM pqc_device_auth.scopes WHERE account=convert_to('{account}', 'UTF8'))"
    # Fill all challenge slots on an expired session outside the first 32 in expiry order.
    sql(f"""INSERT INTO pqc_device_auth.sessions(scope,id,expires_at)
            SELECT {scope},sha256(int4send(i)),timestamptz '2000-01-01 UTC'+i*interval '1 second'
            FROM generate_series(1,34) AS i;
            INSERT INTO pqc_device_auth.challenges(scope,nonce,key_id,session,issued_at)
            SELECT {scope},sha256(int4send(i)),decode('{key}','hex'),sha256(int4send(34)),
                   floor(extract(epoch FROM clock_timestamp()))::bigint FROM generate_series(1,1024) AS i""")
    challenge = auth(a, "issue", account=account, session=current)
    response = auth(b, "respond", account=account, challenge=challenge)
    expect(auth(b, "verify", account=account, response=response, session=current), "accepted",
           "expired backlog releases occupied challenge slots")
    expect(sql(f"SELECT count(*) FROM pqc_device_auth.challenges WHERE scope={scope}"), "0",
           "all 1,024 expired-session challenges reclaimed")
    expect(sql(f"""SELECT count(*) FROM pqc_device_auth.sessions WHERE scope={scope}
                   AND expires_at <= clock_timestamp()"""), "2", "foreground cleanup budget")
    expect(auth(b, "reap", limit=8), 2, "background cleanup of remaining backlog")
    print("Foreground cleanup limit and recovery of all 1,024 challenge slots passed.", flush=True)


def check_device_auth():
    schema = (HERE.parents[1] / "rust/src/device_auth/postgres.sql").read_text()
    sql(schema)
    sql("""
        GRANT USAGE ON SCHEMA pqc_device_auth TO receiver;
        GRANT SELECT, INSERT, UPDATE (account) ON pqc_device_auth.scopes TO receiver;
        GRANT SELECT, INSERT, DELETE ON pqc_device_auth.keys, pqc_device_auth.sessions,
            pqc_device_auth.challenges TO receiver;
        GRANT USAGE ON ALL SEQUENCES IN SCHEMA pqc_device_auth TO receiver;
    """)
    # The global batch-count assertions start with an empty authentication database.
    check_session_reaping()
    check_foreground_cleanup()
    a, b = HOSTS
    auth(a, "enroll")
    session = auth(a, "start")
    other = auth(b, "start")

    def proof(login):
        return auth(b, "respond", challenge=auth(a, "issue", session=login))

    for _ in range(3):
        response = proof(session)
        expect(auth(b, "verify", session=other, response=response), "rejected", "other login")
        expect(auth(b, "verify", session=session, response=response, account="other"), "rejected", "other account")
        expect(auth(b, "verify", session=session, response=response, audience="other"), "rejected", "other service")
        bad = dict(response, signature=[])
        expect(auth(a, "verify", session=session, response=bad), "rejected", "invalid signature")
        auth_race(session, response)

    cancelled, unaffected = proof(session), proof(other)
    auth(b, "end", session=session)
    for host in HOSTS:
        expect(auth(host, "issue", session=session), "rejected", "ended login issuance")
        expect(auth(host, "verify", session=session, response=cancelled), "rejected", "ended login proof")
    expect(auth(a, "verify", session=other, response=unaffected), "accepted", "unaffected login")

    revoked = proof(other)
    auth(b, "remove")
    expect(auth(a, "issue", session=other), "rejected", "removed enrollment")
    auth(a, "enroll")
    expect(auth(b, "verify", session=other, response=revoked), "rejected", "re-enrollment cannot revive proof")
    expect(auth(b, "verify", session=other, response=proof(other)), "accepted", "re-enrolled device")

    challenge = auth(a, "issue", session=other)
    nonce = bytes(challenge["nonce"]).hex()
    stamp = sql(f"""UPDATE pqc_device_auth.challenges SET issued_at=floor(extract(epoch FROM clock_timestamp()))::bigint-120
                    WHERE nonce=decode('{nonce}','hex') RETURNING issued_at""")
    challenge["issued_at"] = int(stamp)
    challenge["expires_at"] = int(stamp) + 120
    expired = auth(b, "respond", challenge=challenge)
    expect(auth(b, "verify", session=other, response=expired), "rejected", "expired signed challenge")
    expect(sql(f"SELECT count(*) FROM pqc_device_auth.challenges WHERE nonce=decode('{nonce}','hex')"),
           "0", "expired nonce discarded")
    print("Shared device enrollment, login termination and expiry checks passed.", flush=True)
    check_session_expiry(schema)


if __name__ == "__main__":
    subprocess.run(COMPOSE + ["build", "receiver-a"], check=True)
    try:
        subprocess.run(COMPOSE + ["up", "--no-build", "-d", "--wait"], check=True)
        check_imports()
        check_device_auth()
    finally:
        subprocess.run(COMPOSE + ["down", "--volumes"], check=True)
