#!/usr/bin/env python3
import json
import os
import shutil
import subprocess
import sys
import tempfile
import urllib.error
import urllib.parse
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BIN = os.environ.get("UNDERPAINT") or os.path.join(os.environ.get("CARGO_TARGET_DIR", os.path.join(ROOT, "target")), "release", "underpaint")

DOC = """screen Home w=393 h=852 fill=#FFFFFF
  col page w=fill h=fill p=24 gap=12
    text title "Welcome" size=28 color=#0B0B0F
    text sub "Sign in to continue" size=15 color=#3F3F46
    rect chip w=80 h=44 radius=8 fill=#2457D6
"""


class Mcp:
    def __init__(self, cwd):
        self.proc = subprocess.Popen([BIN, "mcp"], cwd=cwd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.id = 0

    def call(self, name, **args):
        self.id += 1
        msg = {"jsonrpc": "2.0", "id": self.id, "method": "tools/call", "params": {"name": name, "arguments": args}}
        self.proc.stdin.write(json.dumps(msg) + "\n")
        self.proc.stdin.flush()
        result = json.loads(self.proc.stdout.readline())["result"]
        return result["isError"], "\n".join(c["text"] for c in result["content"] if c["type"] == "text")

    def close(self):
        self.proc.stdin.close()
        self.proc.wait(timeout=10)


failed = []


def check(cond, what, detail=""):
    print(("ok   " if cond else "FAIL ") + what)
    if not cond:
        failed.append(what)
        print(detail)


def save_from_editor(url, text):
    req = urllib.request.Request(url + "api/file?path=app.up", data=text.encode(), method="PUT")
    with urllib.request.urlopen(req, timeout=10) as r:
        return r.status


def status(url):
    try:
        with urllib.request.urlopen(url, timeout=10) as r:
            return r.status
    except urllib.error.HTTPError as e:
        return e.code


def main():
    d = tempfile.mkdtemp(prefix="up-seen-")
    path = os.path.join(d, "app.up")
    server = None
    try:
        agent = Mcp(d)
        err, text = agent.call("write", path="app.up", text=DOC, render=False)
        check(not err, "the agent writes a file", text)
        agent.close()

        server = subprocess.Popen([BIN, "open", d, "--serve"], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        url = None
        while url is None:
            line = server.stdout.readline()
            if not line:
                raise SystemExit("the server did not start")
            at = line.find("http://127.0.0.1:")
            if at >= 0:
                url = line[at:].split()[0].split("?")[0].rstrip("/") + "/"
        with open(path) as f:
            mine = f.read()
        person = mine.replace('"Welcome"', '"Welcome home"').replace("size=15", "size=17") + '    text more "Need help?" size=13 color=#3F3F46\n'
        check(save_from_editor(url, person) == 200, "the person saves through the editor's write endpoint")

        agent = Mcp(d)
        err, text = agent.call("write", path="app.up", text=mine, render=False)
        print(text)
        wanted = ['Home/page/title: text "Welcome" -> "Welcome home"', "Home/page/sub: size 15 -> 17", 'Home/page/more: added text "Need help?"', "force: true"]
        check(err and all(w in text for w in wanted), "the next write is refused with the change list", text)
        with open(path) as f:
            check(f.read() == person, "the refused write left the person's file alone")

        err, text = agent.call("patch", path="app.up", ops=[{"op": "set", "path": "Home/page/chip", "props": {"w": 120}}], render=False)
        with open(path) as f:
            now = f.read()
        check(not err and text.startswith("Changed outside") and "Welcome home" in now and "Need help?" in now and "w=120" in now, "patch keeps the person's change and says so", text)

        save_from_editor(url, now.replace('"Need help?"', '"Help"'))
        err, text = agent.call("read", path="app.up")
        check(not err and text.startswith("Changed outside") and '"Need help?" -> "Help"' in text, "read says what changed", text)
        with open(path) as f:
            latest = f.read()
        err, text = agent.call("write", path="app.up", text=latest.replace("w=120", "w=140"), render=False)
        with open(path) as f:
            now = f.read()
        check(not err and "w=140" in now and '"Help"' in now, "read then write succeeds", text)
        agent.close()

        seen = urllib.parse.quote(".underpaint/seen/app.up")
        check(status(url + "api/file?path=" + seen) == 404, "the server does not open the seen copy")
        with urllib.request.urlopen(url + "api/files", timeout=10) as r:
            listed = [f["path"] for f in json.load(r)["files"]]
        check(listed == ["app.up"], "the server does not list the seen copy", str(listed))
    finally:
        if server:
            server.terminate()
            server.wait(timeout=10)
        shutil.rmtree(d, ignore_errors=True)
    print(f"{len(failed)} failed")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
