#!/bin/sh
# Bygger et overlay-objekt pr. stamme: build/ovl/<stamme>.ovl.o og build/ovl/ovl.ld,
# som link.ld laeser. En stammes filer er dem i tribes/<stamme>/parts, der findes,
# alle .s i tribes/<stamme>/, og det, de beder om med "/* needs: lib/navn */".
set -e
cd "$(dirname "$0")"
MOS=${MOS:-$HOME/tools/llvm-mos}
d=build/ovl
rm -rf "$d"
mkdir -p "$d/o"
asm() { # fil.s -> objekt
    o="$d/o/$(echo "${1%.s}" | tr / _).o"
    [ -f "$o" ] || "$MOS/bin/mos-c64-clang" -c "$1" -Iasm -o "$o"
    echo "$o"
}
ld1="" ld2="" objs=""
for t in beach cavelem circus egyptian highland medieval outdoor polar shadow space sports; do
    files=""
    if [ -f "tribes/$t/parts" ]; then
        for p in $(grep -v '^#' "tribes/$t/parts"); do
            [ -f "$p.s" ] && files="$files $p.s"
        done
    fi
    for f in "tribes/$t"/*.s; do
        [ -f "$f" ] && files="$files $f"
    done
    needs=""
    [ -n "$files" ] && needs=$(sed -n 's|^/\* needs: \(.*\) \*/$|\1|p' $files | tr ' ' '\n' | sort -u)
    for p in $needs; do files="$files $p.s"; done
    o=$(asm ovl/head.s)
    for f in $files; do o="$o $(asm "$f")"; done
    o="$o $(asm ovl/tail.s)"
    "$MOS/bin/ld.lld" -r $o -o "$d/$t.ovl.o"
    # alt, hvad stammen selv definerer, er lokalt: samme fil kan vaere i flere overlays
    "$MOS/bin/llvm-objcopy" --keep-global-symbol=__ingen "$d/$t.ovl.o"
    in="*$t.ovl.o"
    ld1="$ld1
    .ovl_$t { KEEP($in(.ovl.head)) KEEP($in(.ovl.states)) KEEP($in(.ovl.init)) KEEP($in(.ovl.tick)) KEEP($in(.ovl.objects)) $in(.text .text.* .rodata .rodata.* .data .data.*) }"
    ld2="$ld2
    .ovl2_$t { $in(.ovl2 .ovl2.*) }"
    objs="$objs $d/$t.ovl.o"
done
{
    echo "/* skrevet af ovl.sh; adresserne svarer til OVL1/OVL2 i asm/tribe.inc */"
    echo "MEMORY {"
    echo "    ovl : ORIGIN = 0x9000, LENGTH = 0x1000"
    echo "    ovl2 : ORIGIN = 0xC480, LENGTH = 0x0B80"
    echo "}"
    echo "SECTIONS {"
    echo "OVERLAY : NOCROSSREFS AT(0x100000) {$ld1"
    echo "} >ovl"
    echo "OVERLAY : AT(0x200000) {$ld2"
    echo "} >ovl2"
    # programmet begynder stadig paa $0801 (c64.ld's hoved foelger taelleren)
    echo "}"
} > "$d/ovl.ld"
echo $objs > "$d/objs"
