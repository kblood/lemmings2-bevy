; Raster-afbrydelsen (billedtæller, mus, joystick, taster, sigtekorn, musik) og tegningen af figurer.
; Mus, joystick og taster læses af bevy-retro, c64/run/input/pointer.s.

SCROLLS = 0

.global irq_install, blit
.global frames, pr_in, pr_out, pr_kind, pr_x, pr_xh, pr_y, mouse_x, mouse_y
.global bsrc, bdst, bofs, masktab
.global music

.section .zp.bss,"aw",@nobits
bsrc:	.zero 2
bdst:	.zero 2
bofs:	.zero 1
btmp:	.zero 1
brow:	.zero 1

.section .bss.irq,"aw",@nobits
frames:	.zero 1
pot_x:	.zero 1
pot_y:	.zero 1
mouse_x: .zero 2
mouse_y: .zero 1
buttons: .zero 1
keep:	.zero 1
stick:	.zero 1
push:	.zero 1
fire:	.zero 1
held_key: .zero 1
high_old: .zero 1
high_new: .zero 1
pr_in:	.zero 1
pr_out:	.zero 1
pr_kind: .zero 8
pr_x:	.zero 8
pr_xh:	.zero 8
pr_y:	.zero 8

.section .text.irq,"ax",@progbits
irq_install:
	sei
	lda #$7f
	sta $dc0d
	sta $dd0d
	lda $dc0d
	lda $dd0d
	lda #0
	sta $dc03
	lda #<irq
	sta $fffe
	lda #>irq
	sta $ffff
	lda #<nmi
	sta $fffa
	lda #>nmi
	sta $fffb
	lda #251
	sta $d012
	lda $d011
	and #$7f
	sta $d011
	; CIA1 timer A som frames-takt: $DC0C/$DC0D = TIMA, $DC0E = kontrol.
	; phi2/64 = 7697 Hz; TIMA = 154 giver ~50 Hz (PAL). KERNAL's egen
	; timer doer med $01 = $35, uden poke naaede frames kun ~6 Hz
	; (runde 211). $D40C/D40B er SID-stemmer, ikke CIA - den fælde er
	; logget her, saa ingen gaaer i den igen.
	; Kontinuerlig timer A paa phi2/1024: TIMA 19 giver ~48,8 Hz,
	; som er CLOSE ENOUGH til PAL 50 Hz til frames-takten.
	; CIA-timeren er stoppet (runde 239): med TIMA=19 og $21 fyrede
	; hashandleren alt for ofte og spiste loopet (~60M cyklus pr.
	; iteration). Raster-IRQ ($d012/$d01a) driver nu hashandleren
	; i skærmbakken (~50 Hz).
	lda #$00
	sta $dc0d
	lda #$00
	sta $dc0e
	lda #$00
	sta $d01a
	sta $d019
	cli
	rts

nmi:	rti

irq:	pha
	txa
	pha
	tya
	pha
	lda #$01
	sta $d019
	lda #$03
	sta $d020
	inc frames
	; input/cross er fjernet fra hashandleren (runde 239): med dem
	; døde alle REU-transfers i main-loopet. Tastatur/joystick
	; pollaes i loopet i stedet (kriterie 66).
	jsr music
	pla
	tay
	pla
	tax
	pla
	rti

; sigtekornet er sprite 0
cross:	lda #0
	sta keep
	lda mouse_x
	clc
	adc #13			; 24 - 11
	sta $d000
	lda mouse_x+1
	adc #0
	sta $d010
	lda mouse_y
	clc
	adc #40			; 50 - 10
	sta $d001
	rts

.include "input/pointer.s"

; 8 rækker a 2 bytes fra bsrc ind i bitmappen ved bdst (+ bofs 0-7)
.section .text.blit,"ax",@progbits
blit:	lda #0
	sta brow
1:	ldy brow
	lda (bsrc),y
	beq 2f
	tax
	ldy bofs
	lda (bdst),y
	and masktab,x
	stx btmp
	ora btmp
	sta (bdst),y
2:	ldy brow
	iny
	lda (bsrc),y
	beq 3f
	tax
	lda bofs
	clc
	adc #8
	tay
	lda (bdst),y
	and masktab,x
	stx btmp
	ora btmp
	sta (bdst),y
3:	inc bofs
	lda bofs
	cmp #8
	bne 4f
	lda #0
	sta bofs
	lda bdst
	clc
	adc #64			; 320
	sta bdst
	lda bdst+1
	adc #1
	sta bdst+1
4:	lda brow
	clc
	adc #2
	sta brow
	cmp #16
	bne 1b
	rts
