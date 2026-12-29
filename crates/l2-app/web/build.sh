#!/bin/sh
# Builds the page into target/web. Needs the target wasm32-unknown-unknown and wasm-bindgen in the
# version of Cargo.lock; WASM_BINDGEN says where it is. wasm-opt makes the program smaller if it is there.
set -e
cd "$(dirname "$0")/../../.."
out=${1:-target/web}
target=${CARGO_TARGET_DIR:-target}
version=$(sed -n '/^name = "wasm-bindgen"$/{n;s/version = "\(.*\)"/\1/p}' Cargo.lock)
bindgen=${WASM_BINDGEN:-wasm-bindgen}
if ! "$bindgen" --version 2>/dev/null | grep -qF "$version"; then
    echo "wasm-bindgen $version is needed: cargo install wasm-bindgen-cli --version $version" >&2
    exit 1
fi
cargo build -p l2-app --profile web --target wasm32-unknown-unknown
mkdir -p "$out"
"$bindgen" --target web --no-typescript --remove-name-section --remove-producers-section --out-name lemmings2 --out-dir "$out" \
    "$target/wasm32-unknown-unknown/web/lemmings2.wasm"
if command -v wasm-opt >/dev/null; then
    wasm-opt -Os --all-features -o "$out/small.wasm" "$out/lemmings2_bg.wasm"
    mv "$out/small.wasm" "$out/lemmings2_bg.wasm"
fi
cp crates/l2-app/web/index.html "$out/"
ls -l "$out"
