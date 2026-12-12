"""Exercise DPAPI with two client processes, or run Windows Hello across a reboot."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import winreg

from login import check, request

STORAGE = r"Software\PQC Kit\Login\v1"
ACCOUNT = "windows-dpapi-device"


def enroll(client):
    public_key = bytes.fromhex(subprocess.check_output([client, "--windows-enroll"], text=True, timeout=10).strip())
    check(len(public_key) == 1984, "Unexpected enrollment public key")
    return public_key


def removal(client, key_id):
    subprocess.run([client, "--windows-remove", key_id], check=True, timeout=10)


def exchange(server, client, public_key, interactive=False, test_store_errors=False):
    key_id = hashlib.sha256(public_key).hexdigest()
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, STORAGE) as key:
        ciphertext, kind = winreg.QueryValueEx(key, key_id)
        check(kind == winreg.REG_BINARY and len(ciphertext) > 64, "Expected a protected seed record")
    env = {name: value for name, value in os.environ.items() if not name.startswith("PQC_LOGIN_")}
    with tempfile.TemporaryDirectory() as temp:
        enrollment = Path(temp) / "enrolled.json"
        enrollment.write_text(json.dumps({"account": ACCOUNT, "public_key": public_key.hex()}), encoding="utf-8")
        with subprocess.Popen([server, enrollment], env=dict(env, PQC_LOGIN_PORT="0"),
                              stdout=subprocess.PIPE, text=True) as backend:
            try:
                line = backend.stdout.readline().strip()
                check(line.startswith("Listening on http://127.0.0.1:"), "Rust login service did not start")
                origin = line.split()[-1]
                issue = json.dumps({"account": ACCOUNT, "key_id": list(bytes.fromhex(key_id))})
                status, first_attempt, first = request(origin, "POST", "/login/challenge", issue)
                check(status == 200 and first_attempt, "First challenge issuance failed")
                status, second_attempt, second = request(origin, "POST", "/login/challenge", issue)
                check(status == 200 and second_attempt and second_attempt != first_attempt, "Second issuance failed")

                mode = "--windows-hello" if interactive else "--windows-test"
                output = subprocess.check_output([client, mode, key_id, ACCOUNT, origin],
                                                 input=first + b"\n" + second + b"\n",
                                                 timeout=100 if interactive else 10)
                proofs = output.splitlines()
                check(len(proofs) == 1, "Cancellation must return no proof")
                check(json.loads(proofs[0])["nonce"] == json.loads(first)["nonce"],
                      "Returned a proof for the cancelled request")
                # The HTTP client submits only a successful result. There is
                # one verify request and one session for these two challenges.
                status, _, grant = request(origin, "POST", "/login/verify", proofs[0], first_attempt)
                check(status == 200, "Rust refused the credential restored by DPAPI")
                token = json.loads(grant)["access_token"]
                status, _, profile = request(origin, "GET", "/me", token=token)
                check(status == 200 and json.loads(profile)["account"] == ACCOUNT, "Session failed")
                check(request(origin, "POST", "/logout", token=token)[0] == 204, "Logout failed")

                if test_store_errors:
                    corrupted = ciphertext[:-1] + bytes([ciphertext[-1] ^ 1])
                    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, STORAGE, 0, winreg.KEY_SET_VALUE) as key:
                        winreg.SetValueEx(key, key_id, 0, winreg.REG_BINARY, corrupted)
                    command = [client, "--windows-unavailable", key_id, ACCOUNT, origin]
                    check(not subprocess.check_output(command, input=second + b"\n", timeout=10),
                          "Corrupted credential produced a proof")
                    removal(client, key_id)
                    check(not subprocess.check_output(command, input=second + b"\n", timeout=10),
                          "Missing credential produced a proof")
            finally:
                backend.terminate()
                backend.wait(timeout=5)
    print("Windows DPAPI restored the enrolled key in a new process. One proof and session, then cancellation.")


def automated(server, client):
    public_key = enroll(client)
    try:
        exchange(server, client, public_key, test_store_errors=True)
    finally:
        removal(client, hashlib.sha256(public_key).hexdigest())


def boot_time():
    return subprocess.check_output([
        "powershell.exe", "-NoProfile", "-Command",
        "(Get-CimInstance Win32_OperatingSystem).LastBootUpTime.ToUniversalTime().ToString('o')",
    ], text=True, timeout=20).strip()


def interactive(phase, server, client, state):
    boot = boot_time()
    check(boot, "Could not determine Windows boot time")
    if phase == "before":
        with state.open("x", encoding="utf-8") as record:
            public_key = enroll(client)
            json.dump({"boot": boot, "public_key": public_key.hex()}, record)
        exchange(server, client, public_key, interactive=True)
        return
    record = json.loads(state.read_text(encoding="utf-8"))
    check(phase == "after" and boot != record["boot"], "Restart Windows before the after phase")
    public_key = bytes.fromhex(record["public_key"])
    exchange(server, client, public_key, interactive=True)
    removal(client, hashlib.sha256(public_key).hexdigest())
    print("Windows boot changed. Reused the original enrollment and removed the test credential.")


if __name__ == "__main__":
    phase, server, client, state = sys.argv[1:]
    interactive(phase, server, client, Path(state))
