#!/bin/sh
# Rust til 6502 som mosefolket gør: kernebibliotekets kilder er hentet én gang (build/cargo),
# ellers sker alt uden net. Bygger c64/trial/rust6502/build/libl2-poc.a.
set -e
cd "$(dirname "$0")"
IMG=mrkits/rust-mos:13f2838f9-334fc98-8f3a80f8
test -f build/cargo/fetched || { echo "kør fetch første gang (se mosefolket/trial/rust6502/run.sh)" >&2; exit 1; }
docker run --rm --network none -u "$(id -u):$(id -g)" -v "$PWD:/w" -w /w/rs -e HOME=/tmp \
    -e CARGO_HOME=/w/build/cargo -e CARGO_NET_OFFLINE=true "$IMG" sh -ec '
    export PATH=/usr/local/rust-mos/bin:$PATH
    cargo build -q --release --target mos-c64-none -Z build-std=core -Z build-std-features=panic_immediate_abort \
        --target-dir ../build/rust'
