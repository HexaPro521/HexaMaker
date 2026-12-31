#!/usr/bin/env bash
# Builds the web version into dist/web. Needs the wasm32-unknown-unknown target
# and a wasm-bindgen program of the version in Cargo.lock.
set -euo pipefail
cd "$(dirname "$0")/.."
# Keeps the list of processor features that wasm-bindgen reads.
export CARGO_PROFILE_RELEASE_STRIP=debuginfo
cargo build --release --locked --target wasm32-unknown-unknown --bin hexamaker
mkdir -p dist/web
wasm-bindgen --target web --no-typescript --remove-name-section --out-dir dist/web "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/hexamaker.wasm"
cp web/index.html assets/icon.png dist/web/
# Runs apps that are inside a link.
cp web/run.html web/run.js web/run-sw.js src/page.html assets/phone/icon-maskable.png dist/web/
# What it needs to make apps for other systems. tools/kits.ps1 makes them from the programs of this version.
rm -rf dist/web/kits
if [ -d kits ]; then cp -r kits dist/web/kits; else echo "WARNING: no kits: this website cannot make apps for other systems" >&2; fi
ls -l dist/web
