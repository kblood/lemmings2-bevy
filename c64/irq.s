; Raster-afbrydelsen, een gang pr. billede uanset hvor travlt hovedloekken har:
; musik (registre fra en ring, som main.c fylder fra REU'en), lydeffekter paa
; stemme 3, en 1351-mus i port 1, der flytter sigtekornet, og tastaturet.

.global irq_install
.global sfx, mring, mhead, mtail
.global curx, cury, mouse_live, mouse_moved, mouse_click, spr_on
.global ktap
.global flip_to, flip

.section .zp.bss,"aw",@nobits
mptr:	.zero 2

.section .bss.irq,"aw",@nobits
sfx:	.zero 1
mhead:	.zero 1			; naeste plads, main.c skriver (0-63)
mtail:	.zero 1			; naeste billede, der spilles
curx:	.zero 2
cury:	.zero 1
mouse_live: .zero 1		; musen maa flytte sigtekornet
mouse_moved: .zero 1
mouse_click: .zero 1		; bit 4: venstre trykket, bit 0: hoejre
spr_on:	.zero 1
flip_to: .zero 1		; ikke 0: $D018 for skaermen, der skal vises (view.c)
flip_now: .zero 1		; naeste afbrydelse er ved linje 251 og skifter kun skaerm
pot_x:	.zero 1
pot_y:	.zero 1
delta:	.zero 1
buttons: .zero 1
ktap:	.zero 9			; taster nede siden sidst, en byte pr. linje paa $DC01;
				; byte 8: ikke 0, naar der er scannet siden sidst
mframe:	.zero 16		; billedet, der spilles
fxtime:	.zero 1
fxhi:	.zero 1
fxstep:	.zero 1
fxwave:	.zero 1

; ringen, 64 billeder a 16 byte, i RAM under I/O (link.ld); laeses med $01 = $34
.global mring
.section .bss.mring,"aw",@nobits
.balign 256
mring:	.space 1024

.section .text.start.irq,"ax",@progbits
irq_install:
	sei
	lda #$7f
	sta $dc0d
	sta $dd0d
	lda $dc0d
	lda $dd0d
	lda #<irq_ram		; $01 = $35: vektoren i RAM
	sta $fffe
	lda #>irq_ram
	sta $ffff
	lda #<irq_kernal	; $01 = $37: gennem KERNAL
	sta $0314
	lda #>irq_kernal
	sta $0315
	lda #<nmi
	sta $fffa
	sta $0318
	lda #>nmi
	sta $fffb
	sta $0319
	ldx #24
	lda #0
1:	sta $d400,x
	dex
	bpl 1b
	lda #$0f
	sta $d418
	lda #$c0		; POT-indgangene foelger port 1
	sta $dc02
	lda #$40
	sta $dc00
	lda #120		; langt fra linje 251, hvor view.c skifter skaerm
	sta $d012
	lda $d011
	and #$7f
	sta $d011
	lda #1
	sta $d01a
	lda #$ff
	sta $d019
	cli
	rts

.section .text.irq,"ax",@progbits
nmi:	rti

irq_ram:
	pha
	txa
	pha
	tya
	pha
irq_kernal:			; KERNAL har allerede gemt A, X og Y
	cld
	lda #$01
	sta $d019
	lda flip_now
	bne 1f
	jsr music
	jsr effect
	jsr mouse
	jsr keys
	jsr flip_ask
	jmp 2f
1:	jsr flip_do
	lda #0
	sta flip_now
	lda #120
	sta $d012
2:
	pla
	tay
	pla
	tax
	pla
	rti

; Skaermen skiftes uden for billedet (linje 251 til 50). Hovedloekken venter ikke:
; afbrydelsen ved linje 120 stiller sig selv til linje 251, naar der er noget at vise.
; flip kaldes af view.c, naar flip_to er sat; er linje 120 forbi, stiller den selv om.
flip:	php
	sei
	bit $d011
	bmi 2f
	lda $d012		; linjen laeses foer flaget: med turbo kan afbrydelsen
	cmp #120		; ved linje 120 allerede vaere faerdig paa samme linje
	bcc 1f			; (linje 0-50 kunne skifte nu; det goer 251 ogsaa)
	lda $d019		; linje 120 er lige naaet: afbrydelsen klarer det
	lsr
	bcs 1f
2:	jsr flip_ask
1:	plp
	rts
flip_ask:
	lda flip_to
	beq 9f
	lda $d011		; over linje 255, eller 248 og frem: nu
	bmi flip_do
	lda $d012
	cmp #248
	bcs flip_do
	cmp #48			; linje 120 blev meget forsinket
	bcc flip_do
	lda #251
	sta $d012
	sta flip_now
9:	rts
flip_do:
	ldx flip_to
	beq 9b
	lda $dd00
	and #$fc		; $08: bank 3, $38: bank 2
	cpx #$38
	bne 1f
	ora #1
1:	sta $dd00
	stx $d018
	lda #0
	sta flip_to
	rts

; 15 registre pr. billede, fem pr. stemme: frekvens lo/hi, bredde, kontrol, rate
music:	ldx mtail
	cpx mhead
	beq 9f
	txa			; mptr = mring + x * 16
	asl
	asl
	asl
	asl
	sta mptr
	txa
	lsr
	lsr
	lsr
	lsr
	clc
	adc #>mring
	sta mptr+1
	inx
	txa
	and #63
	sta mtail
	lda $01			; hent billedets 16 byte ud af ringen
	pha
	lda #$34
	sta $01
	ldy #15
0:	lda (mptr),y
	sta mframe,y
	dey
	bpl 0b
	pla
	sta $01
	ldy #0
	ldx #0
1:	cpx #14			; stemme 3 laanes af lydeffekterne
	bne 2f
	lda fxtime
	bne 9f
2:	lda mframe,y
	sta $d400,x
	iny
	lda mframe,y
	sta $d401,x
	iny
	lda mframe,y
	sta $d403,x
	iny
	iny
	lda mframe,y
	and #$f0
	sta $d405,x
	lda mframe,y
	ora #$f0
	sta $d406,x
	dey
	lda mframe,y
	sta $d404,x
	iny
	iny
	txa
	clc
	adc #7
	tax
	cpx #21
	bne 1b
9:	rts

effect: ldx sfx
	beq 5f
	lda #0
	sta sfx
	sta $d412
	sta $d40e
	sta $d413
	lda #$f4
	sta $d414
	lda fxlen-1,x
	sta fxtime
	lda fxfreq-1,x
	sta fxhi
	lda fxadd-1,x
	sta fxstep
	lda fxw-1,x
	sta fxwave
5:	lda fxtime
	beq 8f
	dec fxtime
	bne 6f
	lda fxwave
	and #$fe
	sta $d412
	rts
6:	lda fxhi
	clc
	adc fxstep
	sta fxhi
	sta $d40f
	lda fxwave
	sta $d412
8:	rts

mouse:	lda #0			; knapperne laeses med port A som indgange, ellers
	sta $dc02		; ses mellemrum som venstre knap og 1 som hoejre
	lda $dc01		; et nyt tryk huskes
	ldy #$c0
	sty $dc02
	eor #$ff
	and #$11
	tax
	eor buttons
	stx buttons
	and buttons
	ora mouse_click
	sta mouse_click
	lda $d419
	ldy #0
	jsr moved
	beq 2f
	jsr live
	beq 2f
	ldx #0
	lda delta
	bpl 1f
	dex
1:	clc
	adc curx
	sta curx
	txa
	adc curx+1
	sta curx+1
	bpl 3f
	lda #0			; til venstre for skaermen
	sta curx
	sta curx+1
3:	lda curx+1
	beq 2f
	lda curx
	cmp #64			; 319 er yderst
	bcc 2f
	lda #63
	sta curx
2:	lda $d41a
	ldy #1
	jsr moved
	beq 7f
	jsr live
	beq 7f
	lda delta		; POT Y vokser opad
	bmi 4f
	lda cury
	sec
	sbc delta
	bcs 6f
	lda #0
	beq 6f
4:	lda cury
	sec
	sbc delta		; minus et negativt tal
	bcs 5f			; laan betyder her: under 256
	cmp #200
	bcc 6f
5:	lda #199
6:	sta cury
7:	lda spr_on
	beq 9f
	lda curx		; som view_cursor i view.c
	clc
	adc #13
	sta $d000
	sta $d002		; menuernes haand er to sprites
	lda curx+1
	adc #0
	sta $d010
	lda cury
	clc
	adc #40
	sta $d001
	sta $d003
9:	rts

; Hovedloekken kan vaere over et halvt sekund om en omgang ved 1 MHz, saa korte
; tryk samles op her. Med museknap eller joystick nede scannes der ikke: de deler
; linjer med tastaturet.
keys:	sec			; bit 7: scannet (en taeller ville loebe rundt)
	ror ktap+8
	lda buttons		; mouse har lige laest dem
	bne 9f
	sta $dc02		; A = 0: port A er indgange
	lda #$ff
	sta $dc01
	lda $dc00
	ora #$e0
	cmp #$ff
	bne 8f
	lda #$7f
	sta delta		; linjen, der vaelges (moved er faerdig med den)
	ldx #7
1:	lda delta
	sta $dc01
	lda $dc00
	eor #$ff
	ora ktap,x
	sta ktap,x
	sec
	ror delta
	dex
	bpl 1b
	lda #$ff
	sta $dc01
8:	lda #$c0		; POT-indgangene tilbage til port 1
	sta $dc02
	lda #$40
	sta $dc00
9:	rts

live:	lda mouse_live
	beq 1f
	sta mouse_moved
1:	rts

; A: POT-vaerdien, Y: akse. Halve skridt modulo 64; returnerer Z=1, naar
; musen ikke har flyttet sig, ellers afstanden i `delta`.
moved:	tax
	sec
	sbc pot_x,y
	and #$7f
	cmp #$40
	bcs 1f
	lsr
	beq 3f
	bne 2f
1:	ora #$c0
	cmp #$ff
	beq 3f
	sec
	ror
2:	sta delta
	txa
	sta pot_x,y
	lda #1
	rts
3:	lda #0
	rts

.section .rodata.irq,"a",@progbits
; evne, hjemme, fald, vundet
fxlen:	.byte 6, 14, 18, 40
fxfreq:	.byte $20, $28, $18, $20
fxadd:	.byte $04, $03, $ff, $02
fxw:	.byte $11, $21, $81, $21
