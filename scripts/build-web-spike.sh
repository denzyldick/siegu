#!/usr/bin/env bash
# Build the GPUI + Ely WASM spike into a self-contained, servable bundle.
set -euo pipefail

cd "$(dirname "$0")/.."

version="$(grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | grep -m1 '^version' | cut -d'"' -f2)"
installed="$(wasm-bindgen --version 2>/dev/null | awk '{print $2}' || true)"
if [[ "$installed" != "$version" ]]; then
  echo "wasm-bindgen-cli $version is required (found: ${installed:-none})." >&2
  echo "Install it with: cargo install wasm-bindgen-cli --version $version --locked" >&2
  exit 1
fi

cargo +nightly build -p siegu-web --target wasm32-unknown-unknown --release
rm -rf crates/siegu-web/pkg
wasm-bindgen \
  --target web \
  --out-dir crates/siegu-web/pkg \
  target/wasm32-unknown-unknown/release/siegu-web.wasm
cp crates/siegu-web/index.html crates/siegu-web/pkg/index.html

test -f crates/siegu-web/pkg/index.html
test -f crates/siegu-web/pkg/siegu-web.js
test -f crates/siegu-web/pkg/siegu-web_bg.wasm
echo "Web spike bundle ready in crates/siegu-web/pkg"
