"""Disposable PostgreSQL registry for the Android Keystore rotation integration test."""
import base64
import hashlib
import json
import os
import secrets
import subprocess
import time


class RotationRegistry:
    def __init__(self, stack, root, directory, env, origin, legacy_record):
        self.replacement_record = directory / "replacement.json"
        self.login = root / "target/debug/pqc-login"
        password = secrets.token_hex(24)
        self.container = subprocess.check_output([
            "docker", "run", "-d", "--rm", "--tmpfs", "/var/lib/postgresql/data",
            "-e", "POSTGRES_PASSWORD", "-p", "127.0.0.1::5432", "postgres:17-alpine",
            "-c", "log_statement=none", "-c", "log_error_verbosity=terse",
            "-c", "log_parameter_max_length=0", "-c", "log_parameter_max_length_on_error=0",
        ], env=dict(os.environ, POSTGRES_PASSWORD=password), text=True).strip()
        stack.callback(subprocess.run, ["docker", "rm", "-f", self.container],
                       check=True, stdout=subprocess.DEVNULL)
        for _ in range(100):
            ready = subprocess.run(["docker", "exec", self.container, "pg_isready", "-q", "-h", "127.0.0.1"],
                                   capture_output=True)
            if ready.returncode == 0:
                break
            time.sleep(0.2)
        else:
            raise RuntimeError("Test PostgreSQL did not become ready")
        self.sql((root / "login/sessions.sql").read_text())
        host = subprocess.check_output(["docker", "port", self.container, "5432/tcp"], text=True).strip()
        self.env = dict(env, PQC_LOGIN_DATABASE_URL=f"postgres://postgres:{password}@{host}/postgres?sslmode=disable",
                        PQC_LOGIN_AUDIENCE=origin)
        self.old_id = self.operator("enroll", legacy_record)
        if self.old_id != hashlib.sha256(bytes.fromhex(json.loads(legacy_record.read_text())["public_key"])).hexdigest():
            raise RuntimeError("Unexpected legacy enrollment")

    def sql(self, statement):
        return subprocess.check_output(["docker", "exec", "-i", self.container, "psql", "-XAtq",
            "-U", "postgres", "-v", "ON_ERROR_STOP=1"], input=statement, text=True).strip()

    def operator(self, *args):
        return subprocess.check_output([self.login, *args], env=self.env, text=True, timeout=15).strip()

    def check_registration(self, key_id, rotations):
        # This disposable database has one device. Failed changes must leave no committed rotation event.
        enrolled = self.sql("SELECT encode(key_id, 'hex') FROM pqc_login.enrollments")
        events = self.sql("SELECT count(*) FROM pqc_login.device_audit WHERE action = 'rotate'")
        if enrolled != key_id or int(events) != rotations:
            raise RuntimeError("Unexpected enrollment or committed rotation count")

    def fail_rotation(self, encoded):
        pub = base64.b64decode(encoded, validate=True)
        new_id = hashlib.sha256(pub).hexdigest()
        if len(pub) != 1984 or new_id == self.old_id:
            raise RuntimeError("Invalid replacement public key")
        self.replacement_record.write_text(json.dumps({"account": "android-login", "public_key": pub.hex()}))
        self.new_id = new_id
        # Fail the last write, after the transaction deleted the old enrollment and installed the new one.
        self.sql("ALTER TABLE pqc_login.device_audit ADD CONSTRAINT test_reject_rotation CHECK (action <> 'rotate')")
        attempt = subprocess.run([self.login, "rotate", "android-login", self.old_id, self.replacement_record],
                                 env=self.env, capture_output=True, text=True, timeout=15)
        if attempt.returncode == 0 or "SQLSTATE 23514" not in attempt.stderr:
            raise RuntimeError("Expected the rotate command to fail its audit constraint")
        self.check_registration(self.old_id, 0)

    def retry_rotation(self):
        self.sql("ALTER TABLE pqc_login.device_audit DROP CONSTRAINT test_reject_rotation")
        # The old-credential 401s must precede the original deadlines. Convert the remaining DB lifetime
        # to a monotonic host deadline without depending on the emulator's wall clock.
        started = time.monotonic()
        remaining = self.sql("""
            SELECT min(LEAST(a.issued_at + 120, extract(epoch FROM s.expires_at))) - extract(epoch FROM clock_timestamp())
            FROM pqc_login.attempts a JOIN pqc_login.sessions s USING (audience, account, key_id);
        """)
        deadline = started + float(remaining)
        if self.operator("rotate", "android-login", self.old_id, self.replacement_record) != self.new_id:
            raise RuntimeError("Unexpected rotation result")
        self.check_registration(self.new_id, 1)
        return deadline
