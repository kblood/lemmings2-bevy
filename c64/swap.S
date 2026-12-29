; Kode, der ikke er i RAM hele tiden (link.ld, STAMMER.md "RAM"). Stykkerne ligger pakket
; efter programmet i prg'en (prg.py) og pakkes ud i REU'en ved start, foer bss nulstilles;
; rutinerne her henter det, der skal bruges. De forbliver selv i programmet.
.include "layout.inc"

.equ BANK, 0x5e			; alle stykkerne ligger i denne REU-bank; pladserne staar i link.ld

.global swap_front, swap_kernel, loader_in, start_in, message_in, fx_draw, fx_more

; .init.050 koeres foer stak og bss (.init.100 og frem)
.section .init.050,"ax",@progbits
	jsr once

; ---------- een gang: ligger, hvor bss og stakken er bagefter ----------
.section BOOT,"ax",@progbits
once:
	lda #0
	sta 0xDF0A		; begge adresser taeller op (reu.s roerer den ikke)
retry:	jsr reu_size
	cpx #SIZES
	bne no_reu
	lda $01			; billedet kan naa ind under BASIC
	pha
	and #$f8
	ora #$36
	sta $01
	lda #<__packed
	sta __rc2
	lda #>__packed
	sta __rc3
	lda #0
	sta boot_upk_dst
	sta boot_upk_dst+1
	lda #BANK
	sta boot_upk_dst+2
	jsr boot_unpack
	pla
	sta $01
	; programmet begynder med kernen paa plads, og effekternes sidste del
	ldx #P_KERN
	jsr fetch
	ldx #P_FXKEEP
	jmp fetch

; skriver, hvad der blev fundet, og hvad der skal til; en tast proever igen
no_reu:	txa
	asl
	asl
	asl
	tax			; 8 tegn pr. stoerrelse
	ldy #7
1:	lda sizes,x
	sta found,y
	inx
	dey
	bpl 1b
	ldx #<text
	ldy #>text
	stx 2f+1
	sty 2f+2
2:	lda 0xffff
	beq 3f
	jsr $ffd2
	inc 2b+1
	bne 2b
	inc 2b+2
	bne 2b
3:	jsr $ffe4		; GETIN
	beq 3b
	bne retry

; X = REU'ens stoerrelse: 0 ingen, 1 = 64 KB, 2 = 128 KB ... 9 = 16 MB. Et maerke i
; bank 0, 1, 2, 4 ... $80, det laveste sidst: taeller en bank rundt til en lavere, er dens
; maerke skrevet over. Det, der laa der (startprogrammer), laegges tilbage.
.equ SIZES, 9
reu_size:
	ldx #SIZES-1
1:	jsr probe_get
	sta old,x
	dex
	bpl 1b
	ldx #SIZES-1
2:	txa
	eor #$5a
	jsr probe_put
	dex
	bpl 2b
	inx
3:	jsr probe_get
	sta expect
	txa
	eor #$5a
	cmp expect
	bne 4f
	inx
	cpx #SIZES
	bne 3b
4:	stx expect
	ldx #SIZES-1
5:	lda old,x
	jsr probe_put
	dex
	bpl 5b
	ldx expect
	rts

; X = bankens nummer i raekken: hent dens byte til A, eller laeg A der
probe_get:
	ldy #0x91
	lda #0
	beq 1f
probe_put:
	ldy #0x90
1:	sta swap_probe
	sty reu_cmd
	lda banks,x
	sta reu_addr+2
	ldy #<swap_probe
	sty reu_c64
	ldy #>swap_probe
	sty reu_c64+1
	ldy #1
	sty reu_len
	dey
	sty reu_len+1
	ldy #0xf0
	sty reu_addr
	ldy #0xff
	sty reu_addr+1
	jsr reu_transfer
	lda swap_probe
	rts

banks:	.byte 0, 1, 2, 4, 8, 0x10, 0x20, 0x40, 0x80
old:	.zero SIZES
; baglaens
sizes:	.ascii "    ENON"
	.ascii "   BK 46"
	.ascii "  BK 821"
	.ascii "  BK 652"
	.ascii "  BK 215"
	.ascii "    BM 1"
	.ascii "    BM 2"
	.ascii "    BM 4"
	.ascii "    BM 8"
expect:	.byte 0
swap_probe: .byte 0
; PETSCII: store bogstaver, som de staar
text:	.byte 147
	.ascii "LEMMINGS 2 NEEDS A RAM EXPANSION (REU)"
	.byte 13
	.ascii "OF 16 MB."
	.byte 13, 13
	.ascii "FOUND: "
found:	.ascii "        "
	.byte 13, 13
	.ascii "ULTIMATE: IN THE MENU, UNDER \"C64 AND"
	.byte 13
	.ascii "CARTRIDGE SETTINGS\", SET RAM EXPANSION"
	.byte 13
	.ascii "UNIT TO ENABLED AND REU SIZE TO 16 MB."
	.byte 13, 13
	.ascii "MISTER: HARDWARE, REU: 16MB."
	.byte 13, 13
	.ascii "VICE: SETTINGS, CARTRIDGES, RAM"
	.byte 13
	.ascii "EXPANSION MODULE: 16384 KB."
	.byte 13, 13
	.ascii "THEN PRESS A KEY TO TRY AGAIN."
	.byte 13, 0

; ---------- stykkerne ----------
.section .text.swap,"ax",@progbits
; adresse i C64'en, i REU'en og laengde
.macro entry c64, reu, len
	.word \c64
	.word \reu
	.word \len
.endm
pieces:
.equ P_KERN, 0
	entry KERN, REU_KERN, __kern_size
.equ P_FRONT, 6			; med menuernes variable
	entry KERN, REU_FRONT, __front_size
.equ P_LOAD, 12
	entry 0x9000, REU_LOAD, __load_size
.equ P_HIGH, 18
	entry __high_at, REU_HIGH, __high_size
.equ P_FX, 24
	entry __fx_at, REU_FX, __fx_size
.equ P_START, 30
	entry 0xa000, REU_START, __start_size
.equ P_MSG, 36
	entry 0xe000, REU_MSG, __msg_size
; effekterne i tre dele (link.ld): det efter kernen, som bliver i RAM, det, der
; altid skal bruges, og det sjaeldne; og kernen, hvor de to sidste laa
.equ P_FXKEEP, 42
	entry __fx_keep, REU_FX_KEEP, __fx_keep_size
.equ P_FXHOT, 48
	entry __fx_hot, REU_FX_HOT, __fx_hot_size
.equ P_UNHOT, 54
	entry __fx_hot, REU_UNHOT, __unhot_size
.equ P_FXRARE, 60
	entry __fx_at, REU_FX, __fx_rare_size
.equ P_UNRARE, 66
	entry __fx_at, REU_UNRARE, __fx_rare_size

; X = stykket: saetter overfoerslen op. C = 0: det er tomt
piece:	lda pieces,x
	sta reu_c64
	lda pieces+1,x
	sta reu_c64+1
	lda pieces+2,x
	sta reu_addr
	lda pieces+3,x
	sta reu_addr+1
	lda #BANK
	sta reu_addr+2
	lda pieces+4,x
	sta reu_len
	lda pieces+5,x
	sta reu_len+1
	ora reu_len
	cmp #1
	rts

; indlaeseren (load.c, uci.c) paa $9000 og $C480: hent den, foer den kaldes.
; Overlayene og introens afspiller bruger de samme omraader.
loader_in:
	ldx #P_LOAD
	jsr fetch
	ldx #P_HIGH
	bne fetch

; beskeden, naar noget er galt (besked.c), i bitmap B
message_in:
	ldx #P_MSG
	bne fetch

; startstykket (start.c og kernens banestart) i bitmap A, som ikke maa ses imens
start_in:
	ldx #P_START
fetch:	lda #0x91
	.byte 0x2c		; springer lda over
stash:	lda #0x90
	sta reu_cmd
	jsr piece
	bcc 1f
	jmp reu_transfer

; effekterne (fx.c) deler adresser med det sidste af kernen: hent det, der mangler, koer
; dem, og hent kernen tilbage (den skriver aldrig i sin egen kode)
fx_draw:
	lda #0
	sta rare_in
	ldx #P_FXHOT
	jsr fetch
	jsr fx_main
	ldx #P_UNHOT
	jsr fetch
	lda rare_in
	beq 1f
	ldx #P_UNRARE
	bne fetch
; fx.c: de sjaeldne funktioner skal bruges i dette billede
fx_more:
	lda rare_in
	bne 1f
	inc rare_in
	ldx #P_FXRARE
	bne fetch
1:	rts

swap_front:
	lda front_in
	bne 1f
	inc front_in
	ldx #P_FRONT
	bne fetch

; menuerne har deres variable i deres eget stykke, saa det gemmes foerst
swap_kernel:
	lda front_in
	beq 1f
	dec front_in
	ldx #P_FRONT
	jsr stash
	ldx #P_KERN
	jsr fetch
	ldx #P_FXKEEP
	bne fetch
1:	rts

.section .data.swap,"aw",@progbits
front_in:	.byte 0		; prg'en begynder med kernen
rare_in:	.byte 0		; de sjaeldne effekter ligger paa kernens plads
