# Minimal fake ntfy server for local UI tests: streams a few messages on /<topics>/json.
# Usage: python3 tools/fake_ntfy.py PORT [--quiet] [--demo] [--last=TITLE]
#   --quiet: send no messages; --demo: neutral demo set for README screenshots; --last: send that message last (on top)
import http.server, json, time, sys, zlib, struct
MSGS = [
    {"title": "Backup finished", "message": "Nightly backup of /home completed in 4m 12s.", "tags": ["white_check_mark", "backup"], "priority": 3, "topic": "backups"},
    {"title": "Disk almost full", "message": "/dev/sda1 is at 94% capacity.", "tags": ["warning"], "priority": 4, "topic": "alerts", "click": "https://example.com/disk"},
    {"title": "Server down", "message": "web-01 is not responding to pings.", "tags": ["rotating_light"], "priority": 5, "topic": "alerts",
     "actions": [{"action": "view", "label": "Open dashboard", "url": "https://example.com/status"},
                 {"action": "http", "label": "Restart", "url": "http://127.0.0.1:18080/hook", "method": "PUT", "headers": {"X-Test": "1"}, "body": "restart"},
                 {"action": "copy", "label": "Copy code", "value": "web-01-7342"},
                 {"action": "broadcast", "label": "Android only"}]},
    {"title": "Release notes", "message": "# v1.2\n**Bold**, *italic* and `code`\n- item one\n- item [link](https://example.com)\n![img](https://example.com/x.png)", "topic": "backups", "content_type": "text/markdown"},
    {"title": "Graph", "message": "CPU graph", "topic": "alerts", "attachment": {"name": "cpu.png", "url": "http://127.0.0.1:18080/img.png", "type": "image/png", "size": 4000}},
    {"title": "Long: Jellyseerr request approved for The Lord of the Rings The Fellowship of the Ring Extended Edition", "message": "A very long message text that should wrap inside the card instead of running past the right edge of the window, with a link https://example.com/a/very/long/path/that/keeps/going/and/going/without/any/spaces/at/all?query=1 and more words after it.", "topic": "alerts"},
    {"message": "Low priority note without title", "priority": 2, "topic": "backups",
     "attachment": {"name": "backup.log", "url": "https://example.com/backup.log", "type": "text/plain", "size": 48213}},
]
# README and social preview: generic, no third-party product names, newest last (shown on top).
DEMO = [
    {"title": "Backup finished", "message": "Nightly backup completed in 4 min, 2.1 GB.", "tags": ["white_check_mark"], "priority": 3, "topic": "backups"},
    {"title": "Weekly report", "message": "**12** builds, **0** failures\n- uptime 99.98 %\n- 3 updates installed", "tags": ["bar_chart"], "topic": "builds", "content_type": "text/markdown"},
    {"title": "Build passed", "message": "main #482 is green and deployed.", "tags": ["rocket"], "priority": 2, "topic": "builds"},
    {"title": "Disk almost full", "message": "/data is at 94 % capacity.", "tags": ["warning"], "priority": 4, "topic": "alerts"},
    {"title": "Server down", "message": "web-01 is not responding to pings.", "tags": ["rotating_light"], "priority": 5, "topic": "alerts",
     "actions": [{"action": "view", "label": "Open dashboard", "url": "https://example.com/status"},
                 {"action": "copy", "label": "Copy host", "value": "web-01"}]},
]
if '--demo' in sys.argv: MSGS = DEMO
LAST = next((a[7:] for a in sys.argv if a.startswith('--last=')), None)
if LAST: MSGS.sort(key=lambda m: m.get('title') == LAST)
class H(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("Content-Length", 0))).decode()
        sys.stderr.write(f"POST {self.path} auth={self.headers.get('Authorization')} body={body!r}\n")
        # The app takes a message for sent only if the server returns it, like ntfy does.
        try: topic = json.loads(body)["topic"]
        except (ValueError, KeyError): topic = "t"
        out = json.dumps({"id": "pub1", "time": int(time.time()), "event": "message", "topic": topic}).encode()
        self.send_response(200); self.send_header("Content-Length", str(len(out))); self.end_headers(); self.wfile.write(out)
    def do_GET(self):
        if self.path == "/img.png":  # 64x64 gradient, generated so no file is needed
            raw = b"".join(b"\0" + bytes(v for x in range(64) for v in (x * 4, y * 4, 128)) for y in range(64))
            def chunk(t, d): return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
            png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 64, 64, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")
            self.send_response(200); self.send_header("Content-Type", "image/png"); self.send_header("Content-Length", str(len(png))); self.end_headers(); self.wfile.write(png)
            return
        sys.stderr.write(f"GET {self.path} auth={self.headers.get('Authorization')}\n")
        self.send_response(200); self.send_header("Content-Type", "application/x-ndjson"); self.send_header("Transfer-Encoding", "chunked"); self.end_headers()
        def send(obj):
            line = (json.dumps(obj) + "\n").encode()
            self.wfile.write(b"%x\r\n%s\r\n" % (len(line), line)); self.wfile.flush()
        send({"id": "open1", "time": int(time.time()), "event": "open", "topic": "alerts,backups"})
        for i, m in enumerate([] if '--quiet' in sys.argv else MSGS):
            time.sleep(0.05)
            send({"id": f"m{i}", "time": int(time.time()) - (len(MSGS) - i) * 600, "event": "message", **m})
        time.sleep(30)
http.server.ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), H).serve_forever()
