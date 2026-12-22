#!/usr/bin/env python3
"""Local HTTP mirror so the JDK can fetch Google Maven artifacts."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import urllib.error
import urllib.request

UPSTREAM = {
    "/google/": "https://dl.google.com/dl/android/maven2/",
    "/plugins/": "https://plugins.gradle.org/m2/",
    "/maven/": "https://repo.maven.apache.org/maven2/",
}


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        self.serve(False)

    def do_HEAD(self):
        self.serve(True)

    def serve(self, head_only: bool):
        target = None
        for prefix, base in UPSTREAM.items():
            if self.path.startswith(prefix):
                target = base + self.path[len(prefix) :]
                break
        if target is None:
            self.send_error(404)
            return
        try:
            req = urllib.request.Request(target, method="GET", headers={"User-Agent": "transcriptico-maven-proxy"})
            with urllib.request.urlopen(req, timeout=60) as resp:
                data = resp.read()
                self.send_response(resp.status)
                self.send_header("Content-Type", resp.headers.get("Content-Type", "application/octet-stream"))
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                if not head_only:
                    self.wfile.write(data)
        except urllib.error.HTTPError as err:
            self.send_error(err.code)
        except Exception:
            self.send_error(502)

    def log_message(self, fmt, *args):
        return


if __name__ == "__main__":
    ThreadingHTTPServer(("127.0.0.1", 8765), Handler).serve_forever()
