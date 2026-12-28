#!/bin/sh
# Bygger et overlay pr. bane: build/ovl/b<bane>.ovl.o og build/ovl/ovl.ld, som link.ld
# laeser. Se ovl.py.
set -e
cd "$(dirname "$0")"
MOS=${MOS:-$HOME/tools/llvm-mos} python3 ovl.py --byg
