; Kode, der ikke er i RAM hele tiden (link.ld, STAMMER.md "RAM"). Stykkerne ligger i
; prg'en og gemmes i REU'en ved start, foer bss nulstilles; rutinerne her henter det,
; der skal bruges. De forbliver selv i programmet.
.include "layout.inc"

.equ BANK, 0x5e			; alle stykkerne ligger i denne REU-bank
.equ REU_KERN,  0x0000
.equ REU_FRONT, 0x8000
.equ REU_LOAD,  0xc000
.equ REU_HIGH,  0xd000
.equ REU_FX,    0x5000		; hoejst 10 KB
.equ REU_MSG,   0xe000		; hoejst 8 KB
.equ REU_START, 0x3000		; efter kernen: hoejst 8 KB

.global swap_front, swap_kernel, loader_in, start_in, message_in, fx_draw

; .init.050 koeres foer stak og bss (.init.100 og frem)
.section .init.050,"ax",@progbits
	jsr once

; ---------- een gang: ligger, hvor bss og stakken er bagefter ----------
.section BOOT,"ax",@progbits
once:
	lda #0
	sta 0xDF0A		; begge adresser taeller op (reu.s roerer den ikke)
#ifdef AUTOTEST
	; autoplay koerer uden menuer og med kun 512 KB REU: intet at gemme, og
	; startstykket skal bare paa plads
	lda #1
	sta reu_len
	lda #0
	sta reu_len+1
	lda #<swap_probe
	sta reu_c64
	lda #>swap_probe
	sta reu_c64+1
	lda #0x40
	sta reu_addr
	lda #0xf0
	sta reu_addr+1
	lda #7
	sta reu_addr+2
	lda #0x91
	sta reu_cmd
	jsr reu_transfer
	lda swap_probe
	cmp #1
	bne 3f
	ldy #0
	ldx #>__start_size+255
1:	lda __start_load,y
2:	sta 0xa000,y
	iny
	bne 1b
	inc 1b+2
	inc 2b+2
	dex
	bne 1b
	rts
3:
#endif
retry:	jsr reu_size
	cpx #SIZES
	bne no_reu
	lda $01			; billedet kan naa ind under BASIC
	pha
	and #$f8
	ora #$36
	sta $01
	ldy #0
save:	sty saved
	ldx saves,y		; stykkets post, og hvor det ligger i prg'en
	bmi 1f
	lda saves+1,y
	pha
	lda saves+2,y
	pha
	jsr piece
	pla
	sta reu_c64+1
	pla
	sta reu_c64
	lda #0x90
	sta reu_cmd
	jsr reu_transfer
	lda saved
	clc
	adc #3
	tay
	bne save
1:	pla
	sta $01
	rts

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
saved:	.byte 0
expect:	.byte 0
swap_probe: .byte 0
saves:
	.byte P_KERN
	.word KERN
	.byte P_FRONT
	.word __front_load
	.byte P_LOAD
	.word __load_load
	.byte P_HIGH
	.word __high_load
	.byte P_FX
	.word __fx_load
	.byte P_START
	.word __start_load
	.byte P_MSG
	.word __msg_load
	.byte 0xff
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
; adresse i C64'en, REU-side, laengde
.macro entry c64, reu, len
	.word \c64
	.byte >(\reu)
	.word \len
.endm
pieces:
.equ P_KERN, 0
	entry KERN, REU_KERN, __kern_size
.equ P_FRONT, 5			; med menuernes variable
	entry KERN, REU_FRONT, __front_size
.equ P_LOAD, 10
	entry 0x9000, REU_LOAD, __load_size
.equ P_HIGH, 15
	entry __high_at, REU_HIGH, __high_size
.equ P_FX, 20
	entry KERN, REU_FX, __fx_size
.equ P_FXSTATE, 25
	entry KERN, REU_FX, __fx_state
.equ P_UNFX, 30			; kernen, hvor effekterne laa
	entry KERN, REU_KERN, __fx_size
.equ P_START, 35
	entry 0xa000, REU_START, __start_size
.equ P_MSG, 40
	entry 0xe000, REU_MSG, __msg_size

; X = stykket: saetter overfoerslen op
piece:	lda pieces,x
	sta reu_c64
	lda pieces+1,x
	sta reu_c64+1
	lda pieces+2,x
	sta reu_addr+1
	lda pieces+3,x
	sta reu_len
	lda pieces+4,x
	sta reu_len+1
	lda #0
	sta reu_addr
	lda #BANK
	sta reu_addr+2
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
	jmp reu_transfer

; effekterne (fx.c) deler adresser med kernen: hent dem, koer dem, gem det, de
; husker, og hent kernen tilbage (kernen skriver aldrig i sin egen kode)
fx_draw:
	ldx #P_FX
	jsr fetch
	jsr fx_main
	ldx #P_FXSTATE
	jsr stash
	ldx #P_UNFX
	bne fetch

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
	beq fetch
1:	rts

.section .data.swap,"aw",@progbits
front_in:	.byte 0		; prg'en begynder med kernen
