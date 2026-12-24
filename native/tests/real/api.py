#!/usr/bin/env python3
"""One request to the real core: api.py METHOD [JSON params]. `import DIR NAME` also waits for the task."""
import json, os, socket, sys

s = socket.socket(socket.AF_UNIX)
s.connect(os.environ["TURBOMC_SOCKET"])
s.settimeout(120)
lines = s.makefile()

def call(method, params):
    s.sendall((json.dumps({"id": 1, "method": method, "params": params}) + "\n").encode())
    events = []
    for line in lines:
        v = json.loads(line)
        if v.get("id") == 1:
            if not v["ok"]:
                sys.exit(f"{method}: {v['error']}")
            return v["result"], events
        events.append(v)

method = sys.argv[1]
if method == "import":
    result, seen = call("servers.import", {"path": sys.argv[2], "name": sys.argv[3]})
    def done(v):
        return v.get("event") == "task" and v.get("task") == result["task"] and v["state"] != "running"
    last = next((v for v in seen if done(v)), None) or next(v for v in map(json.loads, lines) if done(v))
    print(json.dumps(last))
    sys.exit(0 if last["state"] == "done" else 1)
print(json.dumps(call(method, json.loads(sys.argv[2]) if len(sys.argv) > 2 else {})[0]))
