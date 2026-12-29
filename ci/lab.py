"""Only serve the fixed fixture over loopback for the one CI user-network guest."""
from http.server import BaseHTTPRequestHandler, HTTPServer
import os
import subprocess
import threading

class Page(BaseHTTPRequestHandler):
    def do_GET(self):
        body = b"<html><style>body { color: #647589 }</style><h1>BIZ HTTP OK</h1><a href='next.html'>Next</a><script>hidden</script></html>"
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

if os.environ.get("GITHUB_ACTIONS") != "true":
    raise SystemExit("CI only")
with HTTPServer(("127.0.0.1", 18080), Page) as server:
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        subprocess.run(["bash", "ci/boot.sh", "build/network.iso"], check=True)
    finally:
        server.shutdown()
