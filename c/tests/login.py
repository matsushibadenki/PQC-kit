"""Verify a signature made by the installed C or C++ consumer against the Rust login service."""
import hashlib
import http.client
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from urllib.parse import urlsplit


def request(origin, method, path, body=None, token=None):
    headers = {}
    if body is not None:
        headers["Content-Type"] = "application/json"
    if token is not None:
        headers["Authorization"] = "Bearer " + token
    client = http.client.HTTPConnection(urlsplit(origin).netloc, timeout=5)
    try:
        client.request(method, path, body, headers)
        response = client.getresponse()
        return response.status, response.getheader("x-login-attempt"), response.read()
    finally:
        client.close()


def check(condition, description):
    if not condition:
        raise RuntimeError(description)


def main(server, client, fixtures):
    public_key = (fixtures / "signer.pub").read_bytes()
    seed = fixtures / "signer.seed"
    account = "native-device"
    env = {name: value for name, value in os.environ.items() if not name.startswith("PQC_LOGIN_")}
    with tempfile.TemporaryDirectory() as temp:
        enrollment = Path(temp) / "enrolled.json"
        enrollment.write_text(json.dumps({"account": account, "public_key": public_key.hex()}), encoding="utf-8")
        with subprocess.Popen([server, enrollment], env=dict(env, PQC_LOGIN_PORT="0"),
                              stdout=subprocess.PIPE, text=True) as backend:
            try:
                line = backend.stdout.readline().strip()
                check(line.startswith("Listening on http://127.0.0.1:"), "Rust login service did not start")
                origin = line.split()[-1]
                challenge = json.dumps({"account": account, "key_id": list(hashlib.sha256(public_key).digest())})
                wrong_seed = Path(temp) / "other.seed"
                wrong_seed.write_bytes(bytes(64))
                for extra in ([], [fixtures / "signer.pub"]):
                    status, attempt, payload = request(origin, "POST", "/login/challenge", challenge)
                    check(status == 200 and attempt is not None, "Challenge issuance failed")
                    command = [client, seed, account, origin, *extra]
                    changed = json.loads(payload)
                    changed["key_id"][-1] ^= 1
                    bad_lifetime = dict(json.loads(payload), expires_at=0)
                    for command_variant, invalid_json, expected_error in (
                            ([client, seed, account, "http://wrong.example", *extra], payload, 5),
                            ([client, seed, "wrong-account", origin, *extra], payload, 5),
                            (command, json.dumps(changed).encode(), 5),
                            (command, json.dumps(bad_lifetime).encode(), 6),
                            ([client, wrong_seed, account, origin, *extra], payload, 5),
                            (command, b"[]", 6)):
                        rejection = subprocess.run(command_variant, input=invalid_json, capture_output=True, timeout=5)
                        expected = f"PQC Kit returned {expected_error}".encode()
                        check(rejection.returncode == 1 and not rejection.stdout and expected in rejection.stderr,
                              "Consumer did not reject the invalid challenge, key or context")
                        if extra:
                            calls = rejection.stderr.count(b"approval requested")
                            check(calls == (3 if command_variant[1] == wrong_seed else 0),
                                  "Unexpected key access during validation")
                    proof = subprocess.run(command, input=payload, stdout=subprocess.PIPE, check=True, timeout=5).stdout
                    status, _, grant = request(origin, "POST", "/login/verify", proof, attempt)
                    check(status == 200, "Rust refused the device response")
                    token = json.loads(grant)["access_token"]
                    status, _, profile = request(origin, "GET", "/me", token=token)
                    check(status == 200 and json.loads(profile)["account"] == account, "Session failed")
                    check(request(origin, "POST", "/login/verify", proof, attempt)[0] == 401, "Rust accepted a replay")
                    check(request(origin, "POST", "/logout", token=token)[0] == 204, "Logout failed")
                    check(request(origin, "GET", "/me", token=token)[0] == 401, "Revoked session still usable")
            finally:
                backend.terminate()
                backend.wait(timeout=5)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], Path(sys.argv[3]))
    if sys.platform == "win32":
        from windows_login import automated
        automated(sys.argv[1], sys.argv[2])
