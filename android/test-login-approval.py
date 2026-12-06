"""Drive real OS prompts on an unlocked, disposable emulator with a known test PIN."""
import argparse
import base64
from collections import Counter
from contextlib import ExitStack
import http.client
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import os
from pathlib import Path
import queue
import re
import subprocess
import tempfile
import threading
import time
import xml.etree.ElementTree as ET
from urllib.parse import urlsplit
from uuid import UUID, uuid4

from login_rotation_test import RotationRegistry

root = Path(__file__).resolve().parent.parent
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("serial", help="disposable emulator serial")
parser.add_argument("--rotate", action="store_true", help="rotate a legacy enrollment on a 16 KiB emulator with PostgreSQL")
parser.add_argument("--reboot", action="store_true", help="with --rotate, reboot Android after rollback and unlock with the test PIN")
parser.add_argument("--restart-server", action="store_true",
                    help="with --rotate, restart the Rust login service on the same PostgreSQL database after rollback")
args = parser.parse_args()
if args.reboot and not args.rotate:
    parser.error("--reboot requires --rotate")
if args.restart_server and not args.rotate:
    parser.error("--restart-server requires --rotate")
if not re.fullmatch(r"emulator-\d+", args.serial):
    parser.error("select a disposable Android emulator")
pin = os.environ.get("PQC_TEST_AVD_PIN", "2468")
if not re.fullmatch(r"[0-9]{4,16}", pin):
    parser.error("expected numeric test PIN")
sdk = os.environ.get("ANDROID_HOME")
adb = [str(Path(sdk) / "platform-tools/adb") if sdk else "adb", "-s", args.serial]


def device(*command):
    return subprocess.check_output(adb + list(command), text=True, timeout=30).strip()


def saved_signer_digest(key_id):
    suffix = base64.urlsafe_b64encode(bytes.fromhex(key_id)).decode("ascii").rstrip("=")
    record = "no_backup/org.pqckit.device-signer.v1." + suffix
    digest = device("shell", "run-as", "org.pqckit.sample", "sha256sum", record).split()[0]
    if not re.fullmatch(r"[0-9a-f]{64}", digest):
        raise RuntimeError("Could not fingerprint the encrypted signer record")
    return digest


def system_ui_nodes():
    xml = device("exec-out", "uiautomator", "dump", "/dev/tty")
    start, end = xml.find("<hierarchy"), xml.find("</hierarchy>")
    if start < 0 or end <= start:
        return {}
    return {node.get("resource-id"): node for node in ET.fromstring(xml[start:end + 12]).iter("node")
            if node.get("package") == "com.android.systemui"}


def answer(step):
    # Never send the test PIN to an application window. The OS owns the credential UI.
    title = "Protect login key" if step in ("cancel_enroll", "enroll") else "Approve device login"
    deadline = time.monotonic() + 25
    prefix = "com.android.systemui:id/"
    while time.monotonic() < deadline:
        nodes = system_ui_nodes()
        label = nodes.get(prefix + "title")
        if (label is not None and label.get("text") == title and prefix + "lockPassword" in nodes
                and prefix + "back_button" in nodes):
            break
        time.sleep(0.15)
    else:
        raise RuntimeError(f"Missing system credential prompt during {step}")
    if step in ("cancel", "cancel_again", "cancel_enroll"):
        bounds = nodes[prefix + "back_button"].get("bounds")
        x1, y1, x2, y2 = map(int, re.findall(r"\d+", bounds))
        device("shell", "input", "tap", str((x1 + x2) // 2), str((y1 + y2) // 2))
    else:
        device("shell", "input", "text", pin)
        device("shell", "input", "keyevent", "ENTER")


def reboot_and_unlock(port):
    boot_id_path = "/proc/sys/kernel/random/boot_id"
    previous = UUID(device("shell", "cat", boot_id_path))
    device("reboot")
    deadline = time.monotonic() + 90
    while time.monotonic() < deadline:
        try:
            boot = subprocess.run(adb + ["shell", f"getprop sys.boot_completed && cat {boot_id_path}"],
                                  capture_output=True, text=True, timeout=5)
        except subprocess.TimeoutExpired:
            continue
        fields = boot.stdout.split()
        if boot.returncode == 0 and len(fields) == 2 and fields[0] == "1":
            current = UUID(fields[1])
            if current != previous:
                break
        time.sleep(0.5)
    else:
        raise RuntimeError("Android did not complete a new kernel boot")
    if device("shell", "getconf", "PAGE_SIZE") != "16384":
        raise RuntimeError("Expected 16 KiB pages after reboot")
    user_state = ("shell", "am", "get-started-user-state", "0")
    if device(*user_state) != "RUNNING_LOCKED":
        raise RuntimeError("Expected user 0 to require first unlock")
    device("shell", "input", "keyevent", "KEYCODE_WAKEUP")
    device("shell", "wm", "dismiss-keyguard")
    while time.monotonic() < deadline:
        nodes = system_ui_nodes()
        if {"com.android.systemui:id/keyguard_pin_view", "com.android.systemui:id/pinEntry"} <= nodes.keys():
            break
        time.sleep(0.2)
    else:
        raise RuntimeError("Missing system lock-screen PIN entry")
    device("shell", "input", "text", pin)
    device("shell", "input", "keyevent", "ENTER")
    while device(*user_state) != "RUNNING_UNLOCKED":
        if time.monotonic() >= deadline:
            raise RuntimeError("User storage did not unlock")
        time.sleep(0.2)
    # adb reverse is transport-local. Restore the route to the original service origin.
    endpoint = f"tcp:{port}"
    mappings = [line.split()[-2:] for line in device("reverse", "--list").splitlines()]
    if [endpoint, endpoint] not in mappings:
        device("reverse", "--no-rebind", endpoint, endpoint)
    print(f"Android boot ID {previous} -> {current}; user 0 unlocked; 16384-byte pages.", flush=True)


counts = Counter()


class Relay(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass  # Tickets, proofs and bearer tokens are never logged.

    def forward(self):
        backend = http.client.HTTPConnection("127.0.0.1", self.server.backend_port, timeout=10)
        try:
            body = self.rfile.read(int(self.headers.get("Content-Length", 0)))
            headers = {h: self.headers[h] for h in ("Content-Type", "Authorization") if h in self.headers}
            backend.request(self.command, self.path, body=body, headers=headers)
            response = backend.getresponse()
            data = response.read()
            counts[self.path, response.status] += 1
            if response.status == 401:
                self.server.last_rejection = time.monotonic()
            self.send_response(response.status)
            for h in ("Content-Type", "x-login-attempt"):
                if response.getheader(h):
                    self.send_header(h, response.getheader(h))
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
        finally:
            backend.close()

    do_POST = do_GET = forward


def stop(process):
    if process.poll() is None:
        process.terminate()
    process.wait(timeout=10)


def start_backend(stack, server_args, env, relay):
    backend = subprocess.Popen(server_args, stdout=subprocess.PIPE, text=True, env=env)
    stack.callback(backend.stdout.close)
    stack.callback(stop, backend)
    greeting = backend.stdout.readline().strip()
    if not greeting.startswith("Listening on http://127.0.0.1:"):
        raise RuntimeError("Rust login service did not start")
    relay.backend_port = urlsplit(greeting.split()[-1]).port
    return backend


def instrument(stack, origin, extras):
    runner = subprocess.Popen(adb + ["shell", "am", "instrument", "-w", "-e", "loginOrigin", origin, *extras,
        "org.pqckit.sample.test/org.pqckit.sample.Profile1Instrumentation"], stdout=subprocess.PIPE, text=True)
    stack.callback(stop, runner)
    lines = queue.Queue()

    def read_lines():
        for line in runner.stdout:
            lines.put(line.strip())
        lines.put(None)

    threading.Thread(target=read_lines, daemon=True).start()
    return runner, lines


def check_counts(challenges, proofs, session_reads, *, rejected_sessions=0):
    expected = Counter({("/login/challenge", 200): challenges, ("/login/verify", 200): proofs, ("/me", 200): session_reads})
    if rejected_sessions:
        expected.update({("/login/challenge", 401): 1, ("/login/verify", 401): 1, ("/me", 401): rejected_sessions})
    if +counts != +expected:
        raise RuntimeError(f"Unexpected Rust HTTP counts: {counts}")


with ExitStack() as stack:
    temp = Path(stack.enter_context(tempfile.TemporaryDirectory()))
    record = temp / "enrolled.json"
    record.write_text(json.dumps({"account": "android-login", "public_key":
        (root / "swift/Tests/PQCKitTests/Profile1/signer.pub").read_bytes().hex()}))
    relay = stack.enter_context(HTTPServer(("127.0.0.1", 0), Relay))
    port = relay.server_port
    origin = f"http://127.0.0.1:{port}"
    env = {k: v for k, v in os.environ.items() if not k.startswith("PQC_LOGIN_")}
    server_args = [root / "target/debug/pqc-login"]
    instrumentation_args = []
    if args.rotate:
        if device("shell", "getconf", "PAGE_SIZE") != "16384":
            raise RuntimeError("Rotation check requires a 16 KiB emulator")
        run_id = uuid4().hex
        registry = RotationRegistry(stack, root, temp, env, origin, record)
        env = registry.env
        instrumentation_args = ["-e", "rotationRun", run_id]
    else:
        server_args.append(record)
    server_env = dict(env, PQC_LOGIN_PORT="0", PQC_LOGIN_AUDIENCE=origin)
    backend = start_backend(stack, server_args, server_env, relay)
    threading.Thread(target=relay.serve_forever, daemon=True).start()
    stack.callback(relay.shutdown)
    device("reverse", "--no-rebind", f"tcp:{port}", f"tcp:{port}")
    stack.callback(device, "reverse", "--remove", f"tcp:{port}")
    for apk in ("debug/sample-debug.apk", "androidTest/debug/sample-debug-androidTest.apk"):
        device("install", "-r", "-t", str(root / "android/sample/build/outputs/apk" / apk))
    stack.callback(device, "shell", "am", "force-stop", "org.pqckit.sample")
    runner, lines = instrument(stack, origin, instrumentation_args)
    expected_steps = iter(["cancel_enroll", "enroll", "rotate", "retry", "approve", "approve_again", "cancel_again"] if args.rotate else
                          ["enroll", "cancel", "approve", "cancel_again"])
    result = []
    while (line := lines.get(timeout=45)) is not None:
        if line.startswith("INSTRUMENTATION_STATUS: rotate_to="):
            if not args.rotate or next(expected_steps, None) != "rotate":
                raise RuntimeError("Unexpected rotation request")
            check_counts(5, 3, 5)
            candidate = line.partition("=")[2]
            registry.fail_rotation(candidate)
            saved_digest = saved_signer_digest(registry.new_id)
            original_pid = device("shell", "pidof", "-s", "org.pqckit.sample")
            if not original_pid.isdecimal():
                raise RuntimeError("Missing live preparation process")
            if args.restart_server:
                if backend.poll() is not None:
                    raise RuntimeError("Original Rust server exited before the restart")
                original_backend_pid = backend.pid
                stop(backend)
            if args.reboot:
                reboot_and_unlock(port)
            else:
                device("shell", "am", "force-stop", "org.pqckit.sample")
            runner.wait(timeout=15)
            stopped = subprocess.run(adb + ["shell", "pidof", "org.pqckit.sample"], capture_output=True)
            if stopped.returncode != 1 or stopped.stdout.strip():
                raise RuntimeError("Expected the app to be stopped before relaunch")
            if args.restart_server:
                backend = start_backend(stack, server_args, server_env, relay)
                if backend.pid == original_backend_pid:
                    raise RuntimeError("Expected a different Rust server PID")
                print(f"Rust server PID {original_backend_pid} -> {backend.pid}; same database and origin.", flush=True)
            runner, lines = instrument(stack, origin, [*instrumentation_args, "-e", "resumeRotation", "true"])
            continue
        if line.startswith("INSTRUMENTATION_STATUS: retry_rotation="):
            if not args.rotate or next(expected_steps, None) != "retry":
                raise RuntimeError("Unexpected rotation retry")
            if line.partition("=")[2] != candidate or saved_signer_digest(registry.new_id) != saved_digest:
                raise RuntimeError("Restored replacement public key or encrypted record changed")
            resumed_pid = device("shell", "pidof", "-s", "org.pqckit.sample")
            if not resumed_pid.isdecimal() or (not args.reboot and resumed_pid == original_pid):
                raise RuntimeError("Rotation retry requires a new app process")
            print(f"Android process {original_pid} stopped; {resumed_pid} redeemed the original credentials.", flush=True)
            check_counts(5, 4, 9)
            old_deadline = registry.retry_rotation()
            device("shell", "run-as", "org.pqckit.sample", "touch", "files/rotated-" + run_id)
            continue
        result.append(line)
        if line.startswith("INSTRUMENTATION_STATUS: login_step="):
            step = line.split("=")[1]
            if step != next(expected_steps):
                raise RuntimeError("Unexpected prompt order")
            print(f"System credential prompt: {step}", flush=True)
            answer(step)
    name = "login_rotation" if args.rotate else "login_approval"
    if (next(expected_steps, None) or f"INSTRUMENTATION_RESULT: {name}=passed" not in result
            or "INSTRUMENTATION_CODE: -1" not in result or runner.wait() != 0):
        raise RuntimeError("\n".join(result))
    if args.rotate:
        check_counts(8, 6, 11, rejected_sessions=4)
        if relay.last_rejection >= old_deadline:
            raise RuntimeError("Old credentials could have expired before the rejection")
        print("Legacy session and pre-issued proofs worked after save cancellation and retry. "
              "Failed server rotation preserved all old sessions and an outstanding challenge. "
              "After retry: four old sessions, pending proof and new challenge rejected (401). "
              "Replacement logins: two PIN approvals, two signatures and usable sessions; cancellation signed nothing.")
    else:
        check_counts(3, 1, 1)
        print("3 challenges, 1 signing call, 1 verification, 1 Rust session accepted by /me.")
