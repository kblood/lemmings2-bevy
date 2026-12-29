#!/usr/bin/env python3
"""Serves the page of target/web to this machine only, with the game's files from L2_DATA.

    L2_DATA=<folder of the game> python3 crates/l2-app/web/serve.py [port] [folder of the page]

The files are read from their own folder at each request; nothing is copied. Without L2_DATA the page
asks for the folder."""

import functools
import http.server
import os
import sys
import urllib.parse

GAME = "/assets/game/"


def find(root, parts):
    """The file, whatever the case of its name, as on the Amiga."""
    for part in parts:
        if part in ("", ".", "..") or "\\" in part:
            return None
        names = {n.lower(): n for n in os.listdir(root)} if os.path.isdir(root) else {}
        if part.lower() not in names:
            return None
        root = os.path.join(root, names[part.lower()])
    return root if os.path.isfile(root) else None


class Page(http.server.SimpleHTTPRequestHandler):
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map, ".wasm": "application/wasm", "": "application/octet-stream"}

    def translate_path(self, path):
        path = urllib.parse.unquote(path.split("?")[0])
        if not path.startswith(GAME):
            return super().translate_path(path)
        data = os.environ.get("L2_DATA")
        return data and find(data, path[len(GAME):].split("/")) or os.path.join(self.directory, "missing")

    def end_headers(self):
        self.send_header("Cache-Control", "no-cache")
        super().end_headers()

    def log_message(self, *a):
        pass


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8080
    top = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../..")
    page = sys.argv[2] if len(sys.argv) > 2 else os.path.join(top, "target/web")
    server = http.server.ThreadingHTTPServer(("127.0.0.1", port), functools.partial(Page, directory=page))
    print(f"http://localhost:{server.server_port}/", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
