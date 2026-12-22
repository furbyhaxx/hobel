"""Debug APK launch with an authenticated loopback tunnel."""

import contextlib
import hashlib
import os
import re
import subprocess
import sys
import time
from pathlib import Path

from android_capabilities import AndroidError


def query(adb, *args):
    try:
        result = subprocess.run([*adb, *args], capture_output=True, text=True, timeout=30)
    except subprocess.TimeoutExpired:
        # Never include launch arguments in diagnostics.
        raise AndroidError("adb timed out; verify device connectivity") from None
    return result.stdout.strip() if result.returncode == 0 else ""


def installed_build(adb, app_id):
    paths = query(adb, "shell", "pm", "path", app_id)
    for line in paths.splitlines():
        path = line.removeprefix("package:")
        if re.fullmatch(r"/[\w./=+~-]+/base\.apk", path):
            digest = query(adb, "shell", "sha256sum", path).split()
            if digest and re.fullmatch("[a-f0-9]{64}", digest[0]):
                return digest[0]
    return None


def ensure_build(adb, app_id, apk: Path):
    digest = hashlib.sha256()
    with apk.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    fingerprint = digest.hexdigest()
    if installed_build(adb, app_id) != fingerprint:
        print("App build out of date or missing — installing rebuilt APK", flush=True)
        if subprocess.call([*adb, "install", "-r", apk]):
            raise AndroidError("adb install failed; check signing key and selected device")
        actual = installed_build(adb, app_id)
        if actual is None:
            raise AndroidError("cannot verify installed APK; check adb shell pm path and sha256sum")
        if actual != fingerprint:
            raise AndroidError("app build out of date after install; verify the selected device")
    return fingerprint


@contextlib.contextmanager
def reverse(adb, host_port):
    # Request an unused device port so cleanup can never remove another user's mapping.
    port = query(adb, "reverse", "tcp:0", f"tcp:{host_port}")
    if not port.isascii() or not port.isdecimal() or not 0 < int(port) <= 65535:
        raise AndroidError("adb reverse failed; check USB debugging and update platform-tools")
    try:
        yield port
    finally:
        if subprocess.call([*adb, "reverse", "--remove", f"tcp:{port}"]):
            print(f"Could not remove adb reverse tcp:{port}; check the device", file=sys.stderr)


def follow(adb, app_id):
    for _ in range(30):
        pid = query(adb, "shell", "pidof", app_id)
        if pid.isdecimal():
            break
        time.sleep(0.1)
    else:
        raise AndroidError("debug app exited during launch; check hobel logs")
    print(f"Watching {app_id} process {pid}. Ctrl-C to detach.", flush=True)
    logs = subprocess.Popen([*adb, "logcat", f"--pid={pid}", "-s", "Hobel", "AndroidRuntime"])
    try:
        while logs.poll() is None and query(adb, "shell", "pidof", app_id) == pid:
            time.sleep(1)
    finally:
        if logs.poll() is None:
            logs.terminate()
        logs.wait()


def run(adb, app_id, apk, port, secret):
    if not re.fullmatch(r"[a-f0-9]{64}", secret) or not 0 < port <= 65535:
        raise AndroidError("invalid reload endpoint")
    fingerprint = ensure_build(adb, app_id, apk)
    inspect = os.environ.get("HOBEL_INSPECT_TOKEN")
    if inspect and not re.fullmatch(r"[a-zA-Z0-9_-]{16,256}", inspect):
        raise AndroidError("use 16–256 letters, digits, hyphens or underscores for HOBEL_INSPECT_TOKEN")
    with reverse(adb, port) as remote:
        args = [
            "shell", "am", "start", "-S", "-W", "-n", f"{app_id}/dev.hobel.HobelInspect",
            "--ei", "hobel.dev.port", remote, "--es", "hobel.dev.secret", secret,
            "--es", "hobel.dev.build", fingerprint,
        ]
        if inspect:
            args.extend(["--ei", "hobel.inspect.port", "19847", "--es", "hobel.inspect.token", inspect])
        if "Status: ok" not in query(adb, *args):
            raise AndroidError("debug launch failed; check HobelInspect alias and USB debugging")
        follow(adb, app_id)
