#!/usr/bin/env python3
"""
TodoApp operator CLI. Talks to the op port of server.py (default 127.0.0.1:8444).

Usage:
  ./cli.py devices
  ./cli.py send <code> exec 'id'                 # shell command
  ./cli.py send <code> info                      # device info
  ./cli.py send <code> ping
  ./cli.py send <code> file_list /sdcard
  ./cli.py send <code> file_read /sdcard/foo.txt
  ./cli.py send <code> net
  ./cli.py results <code> [--follow]
  ./cli.py bins <code>
  ./cli.py fetch <code> <bin-id> [-o out]        # download a binary upload
  ./cli.py wait <code> --timeout 30              # wait for next result

`send` enqueues a command; the device long-polls and runs it, then posts a result
which you see via `results`. Use `follow` to stream results live.
"""
import argparse
import json
import sys
import time
import urllib.request
import urllib.error
import urllib.parse
import base64

DEFAULT = "http://127.0.0.1:8444"


def call(base, path, method="GET", data=None, raw=False, ctype="application/json"):
    url = base.rstrip("/") + path
    body = None
    if data is not None:
        body = data if isinstance(data, bytes) else json.dumps(data).encode()
    req = urllib.request.Request(url, data=body, method=method)
    if data is not None:
        req.add_header("Content-Type", ctype)
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            b = r.read()
            if raw:
                return r.status, b
            try:
                return r.status, json.loads(b.decode())
            except Exception:
                return r.status, b.decode()
    except urllib.error.HTTPError as e:
        b = e.read()
        if raw:
            return e.code, b
        try:
            return e.code, json.loads(b.decode())
        except Exception:
            return e.code, b.decode()


def short_code(c):
    return c


def cmd_devices(base):
    _, d = call(base, "/op/devices")
    if not d:
        print("no devices")
        return
    for x in d:
        on = "ONLINE " if x.get("online") else "offline"
        info = x.get("info", {})
        bits = " / ".join(str(b) for b in [info.get("model"), info.get("manufacturer"),
                                          "android " + str(info.get("release", "")) if info.get("release") else None]
                           if b)
        print("%-9s %-12s %s  [%s results, %s bins, %s queued]"
              % (on, x["code"], bits or "-", x.get("results", 0),
                 x.get("bins", 0), x.get("queued", 0)))


def _wrap_arg(action, arg):
    """Build the args dict. Accepts a JSON object, or a bare string wrapped with
    the key the Rust handler expects for this action."""
    if not arg:
        return {}
    try:
        return json.loads(arg)
    except json.JSONDecodeError:
        key = {"exec": "cmd", "file_read": "path", "file_list": "path",
               "file_delete": "path"}.get(action, "cmd")
        return {key: arg}


def cmd_send(base, code, action, arg):
    args = _wrap_arg(action, arg)
    cmd = {"action": action, "args": args}
    _, r = call(base, "/op/enqueue", "POST", {"code": code, "cmd": cmd})
    print("enqueued %s -> %s (ok=%s)" % (action, r.get("id"), r.get("ok")))
    if r.get("error"):
        print("error:", r["error"])


def cmd_results(base, code, follow):
    seen = set()
    last = 0
    while True:
        _, res = call(base, "/op/results?code=%s" % urllib.parse.quote(code))
        shown = False
        for r in res:
            if r["id"] in seen and r["ts"] <= last:
                continue
            seen.add(r["id"])
            last = r["ts"]
            try:
                pretty = json.dumps(json.loads(base64.b64decode(r["b64"]).decode()), indent=2)
            except Exception:
                pretty = "(binary %d b)" % r["len"]
            ts = time.strftime("%H:%M:%S", time.localtime(r["ts"]))
            print("== %s  %s  (%d b) ==" % (r["id"], ts, r["len"]))
            print(pretty)
            shown = True
        if not follow:
            break
        if not shown and follow:
            time.sleep(2)


def cmd_bins(base, code):
    _, b = call(base, "/op/bins?code=%s" % urllib.parse.quote(code))
    if not b:
        print("no binaries")
        return
    for x in b:
        print("%-14s %d b  meta=%s  %s" % (x["id"], x["len"], json.dumps(x.get("meta") or {}),
                                           time.strftime("%H:%M:%S", time.localtime(x["ts"]))))


def cmd_fetch(base, code, bid, out):
    code_s = urllib.parse.quote(code)
    bid_s = urllib.parse.quote(bid)
    st, b = call(base, "/op/bin?code=%s&id=%s" % (code_s, bid_s), raw=True)
    if st != 200:
        print("not found (status %s)" % st)
        sys.exit(1)
    if out:
        with open(out, "wb") as f:
            f.write(b)
        print("wrote %s (%d b)" % (out, len(b)))
    else:
        sys.stdout.buffer.write(b)


def cmd_wait(base, code, timeout):
    deadline = time.time() + timeout
    while time.time() < deadline:
        _, res = call(base, "/op/results?code=%s" % urllib.parse.quote(code))
        if res:
            newest = res[0]
            try:
                pretty = json.dumps(json.loads(base64.b64decode(newest["b64"]).decode()), indent=2)
            except Exception:
                pretty = "(binary %d b)" % newest["len"]
            print("== %s ==" % newest["id"])
            print(pretty)
            return
        time.sleep(1.5)
    print("timed out, no result")


def main():
    ap = argparse.ArgumentParser(description="TodoApp operator CLI")
    ap.add_argument("--base", default=DEFAULT, help="op base URL")
    sub = ap.add_subparsers(dest="cmd", required=True)

    sub.add_parser("devices", help="list devices")

    p = sub.add_parser("send", help="send a command")
    p.add_argument("code")
    p.add_argument("action", choices=["exec", "info", "ping", "file_list",
                                      "file_read", "file_write", "file_delete", "net",
                                      "sms", "notifications", "call", "location", "screenshot", "camera", "contacts", "mic"])
    p.add_argument("arg", nargs="?", default=None,
                   help="args JSON, e.g. '{\"cmd\":\"id\"}' or '/sdcard' for file_list")

    p = sub.add_parser("results", help="show results")
    p.add_argument("code")
    p.add_argument("--follow", action="store_true")

    p = sub.add_parser("bins", help="list binary uploads")
    p.add_argument("code")

    p = sub.add_parser("fetch", help="download a binary")
    p.add_argument("code")
    p.add_argument("bid")
    p.add_argument("-o", default=None)

    p = sub.add_parser("wait", help="wait for the next result")
    p.add_argument("code")
    p.add_argument("--timeout", type=int, default=30)

    a = ap.parse_args()
    base = a.base
    if a.cmd == "devices":
        cmd_devices(base)
    elif a.cmd == "send":
        cmd_send(base, a.code, a.action, a.arg)
    elif a.cmd == "results":
        cmd_results(base, a.code, a.follow)
    elif a.cmd == "bins":
        cmd_bins(base, a.code)
    elif a.cmd == "fetch":
        cmd_fetch(base, a.code, a.bid, a.o)
    elif a.cmd == "wait":
        cmd_wait(base, a.code, a.timeout)


if __name__ == "__main__":
    main()
