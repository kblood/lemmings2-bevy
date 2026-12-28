#!/bin/sh
# Bygger et overlay-objekt pr. stamme (med alt i common/): build/ovl/<stamme>.ovl.o og build/ovl/ovl.ld,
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
# BYTE(0) i 2. og 3. del: lld taber LMA-kaeden i en OVERLAY, hvis en sektion er tom
ld1="" ld2="" ld3="" objs=""
for t in beach cavelem circus egyptian highland medieval outdoor polar shadow space sports; do
    files=""
    if [ -f "tribes/$t/parts" ]; then
        for p in $(grep -v '^#' "tribes/$t/parts"); do
            [ -f "$p.s" ] && files="$files $p.s"
        done
    fi
    for f in "tribes/$t"/*.s common/*.s; do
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
    .ovl2_$t { $in(.ovl2 .ovl2.*) BYTE(0) }"
    ld3="$ld3
    .ovl3_$t { $in(.ovl3 .ovl3.*) BYTE(0) }"
    objs="$objs $d/$t.ovl.o"
done
{
    echo "/* skrevet af ovl.sh; adresserne svarer til OVL1-OVL3 i asm/tribe.inc */"
    echo "MEMORY {"
    echo "    ovl : ORIGIN = 0x9000, LENGTH = 0x1000"
    echo "    ovl2 : ORIGIN = 0xC480, LENGTH = 0x0B80"
    echo "    ovl3 : ORIGIN = 0x8000, LENGTH = 0x0800"
    echo "}"
    echo "SECTIONS {"
    echo "OVERLAY : NOCROSSREFS AT(0x100000) {$ld1"
    echo "} >ovl"
    echo "OVERLAY : AT(0x200000) {$ld2"
    echo "} >ovl2"
    echo "OVERLAY : AT(0x300000) {$ld3"
    echo "} >ovl3"
    echo "}"
    cat <<'LD'
/* overlayene maa ikke ramme kernen, skaerme, bitmaps, sigtekorn eller I/O (link.ld) */
ASSERT(ORIGIN(ovl) >= 0x9000 && ORIGIN(ovl) + LENGTH(ovl) <= 0xA000, "overlayets 1. del skal ligge mellem skaerm A og bitmap A");
ASSERT(ORIGIN(ovl2) >= 0xC480 && ORIGIN(ovl2) + LENGTH(ovl2) <= 0xD000, "overlayets 2. del skal ligge mellem skaerm B og I/O");
ASSERT(ORIGIN(ovl3) + LENGTH(ovl3) <= 0x8800, "overlayets 3. del skal ligge under sigtekornet");
ASSERT(ADDR(.kern) + SIZEOF(.kern) <= ORIGIN(ovl3), "kernen rammer overlayets 3. del: saenk KERN i link.ld");
LD
} > "$d/ovl.ld"
echo $objs > "$d/objs"
