#!/usr/bin/env python3
"""Serve the generated GPUI web spike with cross-origin isolation headers.

GPUI's WASM build uses `SharedArrayBuffer`; browsers only expose it when the
page is cross-origin isolated. The headers below are required for both this
spike and the future `siegu-cli web` host.
"""

import functools
import http.server
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1] / "crates" / "siegu-web" / "pkg"


class Handler(http.server.SimpleHTTPRequestHandler):
    def end_headers(self):
        self.send_header("Cross-Origin-Opener-Policy", "same-origin")
        self.send_header("Cross-Origin-Embedder-Policy", "require-corp")
        super().end_headers()


def main() -> None:
    if not (ROOT / "index.html").exists():
        raise SystemExit(f"No bundle at {ROOT}; run scripts/build-web-spike.sh first")
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8080
    handler = functools.partial(Handler, directory=str(ROOT))
    with http.server.ThreadingHTTPServer(("127.0.0.1", port), handler) as server:
        print(f"Serving {ROOT} at http://127.0.0.1:{port}")
        server.serve_forever()


if __name__ == "__main__":
    main()
