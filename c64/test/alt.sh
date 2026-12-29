#!/bin/sh
# Alle prøverne før en commit, side om side: se alt.py.
#   c64/test/alt.sh [--kun test,m3,plan,blandet,stammer] [--baner 11,12] [--jobs N]
exec python3 "$(dirname "$0")/alt.py" "$@"
