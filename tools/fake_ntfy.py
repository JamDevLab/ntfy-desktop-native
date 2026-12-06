# Minimal fake ntfy server for local UI tests: streams a few messages on /<topics>/json.
# Usage: python3 tools/fake_ntfy.py PORT [--quiet]   (--quiet: send no messages)
import http.server, json, time, sys
MSGS = [
    {"title": "Backup finished", "message": "Nightly backup of /home completed in 4m 12s.", "tags": ["white_check_mark", "backup"], "priority": 3, "topic": "backups"},
    {"title": "Disk almost full", "message": "/dev/sda1 is at 94% capacity.", "tags": ["warning"], "priority": 4, "topic": "alerts", "click": "https://example.com/disk"},
    {"title": "Server down", "message": "web-01 is not responding to pings.", "tags": ["rotating_light"], "priority": 5, "topic": "alerts",
     "actions": [{"action": "view", "label": "Open dashboard", "url": "https://example.com/status"}]},
    {"message": "Low priority note without title", "priority": 2, "topic": "backups",
     "attachment": {"name": "backup.log", "url": "https://example.com/backup.log", "type": "text/plain", "size": 48213}},
]
class H(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("Content-Length", 0))).decode()
        sys.stderr.write(f"POST {self.path} auth={self.headers.get('Authorization')} body={body!r}\n")
        out = b"{}"
        self.send_response(200); self.send_header("Content-Length", str(len(out))); self.end_headers(); self.wfile.write(out)
    def do_GET(self):
        sys.stderr.write(f"GET {self.path} auth={self.headers.get('Authorization')}\n")
        self.send_response(200); self.send_header("Content-Type", "application/x-ndjson"); self.send_header("Transfer-Encoding", "chunked"); self.end_headers()
        def send(obj):
            line = (json.dumps(obj) + "\n").encode()
            self.wfile.write(b"%x\r\n%s\r\n" % (len(line), line)); self.wfile.flush()
        send({"id": "open1", "time": int(time.time()), "event": "open", "topic": "alerts,backups"})
        for i, m in enumerate([] if '--quiet' in sys.argv else MSGS):
            time.sleep(0.3)
            send({"id": f"m{i}", "time": int(time.time()) - (len(MSGS) - i) * 600, "event": "message", **m})
        time.sleep(30)
http.server.ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), H).serve_forever()
