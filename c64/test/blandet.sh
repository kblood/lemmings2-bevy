#!/bin/sh
# Classic med evnerne blandet: alle ti baner mod pc'en, 3000 trin og samme
# jord (BANER vaelger faerre). m3.sh proever kun een evne ad gangen. Kraever L2_DATA og VICE_ROMS.
set -eu
cd "$(dirname "$0")"
exec python3 paritet.py ${BANER:-1 2 3 4 5 6 7 8 9 10} --passes "${PASSES:-3000}"
