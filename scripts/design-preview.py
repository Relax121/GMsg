"""Serve the local design studio and rebuild GMsg when its Rust source changes."""

import argparse
import functools
import hashlib
import json
import subprocess
import tempfile
import threading
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import urlsplit


ROOT = Path(__file__).resolve().parents[1]


def source_revision():
    digest = hashlib.sha256()
    for path in sorted(ROOT.joinpath("src").rglob("*.rs")) + [
        ROOT / "src/native/gmsg.manifest", ROOT / "build.rs", ROOT / "Cargo.toml", ROOT / "Cargo.lock"
    ]:
        digest.update(path.relative_to(ROOT).as_posix().encode())
        digest.update(path.read_bytes())
    return digest.hexdigest()


def build_model():
    result = subprocess.run(
        ["cargo", "build", "--locked", "--bin", "gmsg", "--message-format=json-render-diagnostics"],
        cwd=ROOT, stdout=subprocess.PIPE, encoding="utf-8", check=False,
    )
    executable = None
    for line in result.stdout.splitlines():
        message = json.loads(line)
        if message.get("reason") == "compiler-message":
            print(message["message"].get("rendered") or "", end="", flush=True)
        if message.get("reason") == "compiler-artifact" and message["target"]["name"] == "gmsg":
            executable = message.get("executable") or executable
    if result.returncode or not executable:
        raise RuntimeError("GMsg compilation did not produce an executable")

    with tempfile.TemporaryDirectory(prefix="gmsg-design-") as folder:
        snapshot = Path(folder) / "design.json"
        subprocess.run([executable, "--design-model", str(snapshot)], check=True)
        values = json.loads(snapshot.read_text(encoding="utf-8"))
    print(f"GMsg native preview build: {executable}", flush=True)
    return values


class BuildState:
    def __init__(self):
        self.lock = threading.Lock()
        self.payload = {"status": "building", "revision": None, "values": None}

    def update(self, **changes):
        with self.lock:
            self.payload.update(changes)

    def response(self):
        with self.lock:
            return json.dumps(self.payload, ensure_ascii=False).encode("utf-8")

    def watch(self, stop):
        last_attempt = None
        while not stop.is_set():
            try:
                revision = source_revision()
                if revision != last_attempt:
                    last_attempt = revision
                    self.update(status="building")
                    values = build_model()
                    if source_revision() == revision:
                        self.update(status="ready", revision=revision, values=values)
            except (OSError, ValueError, RuntimeError, subprocess.SubprocessError) as error:
                self.update(status="error")
                print(f"Design preview build: {error}", flush=True)
            stop.wait(0.75)


class PreviewHandler(SimpleHTTPRequestHandler):
    def __init__(self, *args, state, **kwargs):
        self.design_state = state
        super().__init__(*args, directory=str(ROOT / "docs"), **kwargs)

    def do_GET(self):
        if urlsplit(self.path).path != "/design-model.json":
            return super().do_GET()
        payload = self.design_state.response()
        self.send_response(200)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)

    def log_request(self, code="-", size="-"):
        if self.path != "/design-model.json":
            super().log_request(code, size)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", type=int, default=8766)
    args = parser.parse_args()
    state = BuildState()
    stop = threading.Event()
    handler = functools.partial(PreviewHandler, state=state)
    with ThreadingHTTPServer(("127.0.0.1", args.port), handler) as server:
        threading.Thread(target=state.watch, args=(stop,), daemon=True).start()
        print(f"http://127.0.0.1:{server.server_port}/design/studio.html", flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass
        finally:
            stop.set()


if __name__ == "__main__":
    main()
