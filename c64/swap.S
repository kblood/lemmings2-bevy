; Kode, der ikke er i RAM hele tiden (link.ld, STAMMER.md "RAM"). Stykkerne ligger i
; prg'en og gemmes i REU'en ved start, foer bss nulstilles; rutinerne her henter det,
; der skal bruges. De forbliver selv i programmet.
.include "layout.inc"

.equ BANK, 0x5e			; alle stykkerne ligger i denne REU-bank
.equ REU_KERN,  0x0000
.equ REU_FRONT, 0x8000
.equ REU_LOAD,  0xc000
.equ REU_HIGH,  0xd000
; REU_FX (0x5000, hoejst 10 KB) og dens dele staar i link.ld
.equ REU_START, 0x3000		; efter kernen: hoejst 8 KB

.global swap_front, swap_kernel, loader_in, start_in, fx_draw, fx_more

; .init.050 koeres foer stak og bss (.init.100 og frem)
.section .init.050,"ax",@progbits
	jsr once

; ---------- een gang: ligger, hvor bss og stakken er bagefter ----------
.section BOOT,"ax",@progbits
once:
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
	; mindst 512 KB: bank 0 og bank 4 skal kunne holde hver sin vaerdi
	lda #0
	jsr probe_put
	lda #4
	jsr probe_put
	lda #0
	jsr probe_get
	bne no_reu
	lda #4
	jsr probe_get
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

no_reu:	ldy #0
1:	lda text,y
2:	beq 2b
	jsr $ffd2
	iny
	bne 1b

; A = banken: laeg et maerke, eller laes det (NE = det er der ikke)
probe_put:
	ldx #0x90
	.byte 0x2c		; springer ldx over
probe_get:
	ldx #0x91
	stx reu_cmd
	sta reu_addr+2
	clc
	adc #0x11
	sta expect
	ldx #0
	stx reu_len+1
	inx
	stx reu_len
	ldx #<swap_probe
	stx reu_c64
	ldx #>swap_probe
	stx reu_c64+1
	ldx #0xf0
	stx reu_addr
	ldx #0xff
	stx reu_addr+1
	lda reu_cmd
	lsr			; C: hent
	lda #0
	bcs 1f
	lda expect
1:	sta swap_probe
	jsr reu_transfer
	lda swap_probe
	cmp expect
	rts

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
	.byte 0xff
; smaa bogstaver vises som store i tegnsaettet: her PETSCII direkte
text:	.byte 13
	.ascii "LEMMINGS 2 KRAEVER EN REU"
	.byte 13
	.ascii "PAA MINDST 8 MB."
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
; effekterne i tre dele (link.ld): det efter kernen, som bliver i RAM, det, der
; altid skal bruges, og det sjaeldne; og kernen, hvor de to sidste laa
.equ P_FXKEEP, 36
	entry __fx_keep, REU_FX_KEEP, __fx_keep_size
.equ P_FXHOT, 42
	entry __fx_hot, REU_FX_HOT, __fx_hot_size
.equ P_UNHOT, 48
	entry __fx_hot, REU_UNHOT, __fx_hot_size
.equ P_FXRARE, 54
	entry __fx_at, REU_FX, __fx_rare_size
.equ P_UNRARE, 60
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
