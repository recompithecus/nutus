#!/usr/bin/env python3
"""Static server for the mock-up that tells browsers never to cache, so edits show on reload."""
import http.server
import sys


class NoCache(http.server.SimpleHTTPRequestHandler):
    def end_headers(self):
        self.send_header("Cache-Control", "no-store, max-age=0")
        self.send_header("Pragma", "no-cache")
        super().end_headers()


port = int(sys.argv[1]) if len(sys.argv) > 1 else 8623
http.server.ThreadingHTTPServer(("0.0.0.0", port), NoCache).serve_forever()
