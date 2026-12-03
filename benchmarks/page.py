"""Answers every HTTP request with 204 No Content.

The local Xray server sends all its traffic here, so a client's test and probe
requests go client -> its core -> the local server -> this page, and never to
the internet.
"""

import argparse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


class NoContent(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def _reply(self):
        self.send_response(204)
        self.send_header("Content-Length", "0")
        self.end_headers()

    do_GET = do_HEAD = do_POST = _reply

    def log_message(self, *args):
        pass


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--port", type=int, default=18080)
    args = ap.parse_args()
    server = ThreadingHTTPServer(("127.0.0.1", args.port), NoContent)
    server.daemon_threads = True
    print(f"204 page on http://127.0.0.1:{args.port}/ (Ctrl+C to stop)")
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
