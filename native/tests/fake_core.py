#!/usr/bin/env python3
"""A stand-in for `turbomc-server --serve`: enough of docs/development/API.md to drive the window by hand or in a screenshot.
Usage: TURBOMC_SOCKET=/path fake_core.py"""
import json, os, socket, threading, time

path = os.environ["TURBOMC_SOCKET"]
servers = [dict(id=i, name=n, softwareName=s, version="1.21.4", state="stopped", group=g, path="/tmp") for i, n, s, g in
           [("a", "Survival", "Paper", ""), ("b", "Creative flat", "Fabric", ""), ("c", "Modded night", "Fabric", "Friends")]]
history = {s["id"]: [{"level": "Launcher", "text": "Minecraft server prepared"}] for s in servers}
agreed = set()

def serve(client):
    lock = threading.Lock()
    def send(obj):
        with lock:
            client.sendall((json.dumps(obj) + "\n").encode())
    def line(sid, text, level="Info"):
        history[sid].append({"level": level, "text": text})
        send({"event": "console.line", "server": sid, "text": text, "level": level})
    def state(server, value):
        server["state"] = value
        send({"event": "server.state", "server": server["id"], "state": value})
    def boot(server):
        state(server, "starting")
        for i in range(60):
            line(server["id"], f"[12:00:{i:02d}] [Server thread/INFO]: Preparing spawn area: {i * 100 // 59}%")
            time.sleep(0.03)
        line(server["id"], "[12:01:00] [Server thread/WARN]: Can't keep up! Is the server overloaded?", "Warning")
        line(server["id"], "[12:01:01] [Server thread/ERROR]: Could not pass event to ExamplePlugin", "Error")
        line(server["id"], '[12:01:02] [Server thread/INFO]: Done (3.2s)! For help, type "help"')
        state(server, "running")
    for raw in client.makefile():
        req = json.loads(raw)
        method, params = req["method"], req.get("params", {})
        server = next((s for s in servers if s["id"] == params.get("id")), None)
        ok = lambda result: send({"id": req["id"], "ok": True, "result": result})
        if method == "servers.list":
            ok(servers)
        elif method == "servers.console":
            ok(history[server["id"]][-params["max"]:])
        elif method == "servers.start" and server["id"] not in agreed:
            send({"id": req["id"], "ok": False, "error": "eula"})
        elif method == "servers.start":
            ok({})
            threading.Thread(target=boot, args=(server,), daemon=True).start()
        elif method == "servers.acceptEula":
            agreed.add(server["id"])
            ok({})
        elif method == "servers.command":
            ok({})
            line(server["id"], f"> {params['text']}", "Launcher")
            line(server["id"], f"[12:02:00] [Server thread/INFO]: ran: {params['text']}")
        elif method in ("servers.stop", "servers.kill"):
            ok({})
            state(server, "stopping")
            line(server["id"], "[12:03:00] [Server thread/INFO]: Stopping the server")
            time.sleep(0.5)
            state(server, "stopped")
        else:
            send({"id": req["id"], "ok": False, "error": "the stand-in does not do " + method})

if os.path.exists(path):
    os.remove(path)
listener = socket.socket(socket.AF_UNIX)
listener.bind(path)
listener.listen()
while True:
    threading.Thread(target=serve, args=(listener.accept()[0],), daemon=True).start()
