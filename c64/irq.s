; Raster-afbrydelsen, een gang pr. billede uanset hvor travlt hovedloekken har:
; musik (registre fra en ring, som main.c fylder fra REU'en), lydeffekter, der
; laaner stemme 3 (kalderne laegger numre i koen med snd, tribe.s; se MUSIK.md), en 1351-mus i port 1, der flytter sigtekornet, og tastaturet.

.global irq_install
.global mring, mhead, mtail, snd_pump, snd_keys, music_off, snd_off
.global curx, cury, mouse_live, mouse_moved, mouse_click, spr_on
.global ktap

.section .zp.bss,"aw",@nobits
mptr:	.zero 2

.section .bss.irq,"aw",@nobits
mhead:	.zero 1			; naeste plads, main.c skriver (0-63)
mtail:	.zero 1			; naeste billede, der spilles
curx:	.zero 2
cury:	.zero 1
mouse_live: .zero 1		; musen maa flytte sigtekornet
mouse_moved: .zero 1
mouse_click: .zero 1		; bit 4: venstre trykket, bit 0: hoejre
spr_on:	.zero 1		; haanden/sigtet foelger musen; bittene laegges i $d010
pot_x:	.zero 1
pot_y:	.zero 1
delta:	.zero 1
buttons: .zero 1
ktap:	.zero 9			; taster nede siden sidst, en byte pr. linje paa $DC01;
				; byte 8: ikke 0, naar der er scannet siden sidst
mframe:	.zero 16		; billedet, der spilles
music_off: .zero 1		; ikke 0: musikken er slaaet fra (N) og staar stille
snd_off: .zero 1		; ikke 0: ingen effekter (L)
ntsc:	.zero 1			; 0 = PAL, ellers 1-6: billeder til det, der springes over
fx:	.zero 1			; effekten, der spiller, 0 = ingen
fxat:	.zero 1			; dens naeste billede, $ff = stemmen toemmes foerst
fxto:	.zero 1			; hentet hertil; 128 = det hele
fxreg:	.zero 4			; billedet: tone lo/hi, kontrol og bredde, AD/SR
fxgot:	.zero 1			; snd_pump: den valgte
snd_was: .zero 1		; snd_keys: N og L, som de var

; ringen, 64 billeder a 16 byte, i RAM under I/O (link.ld); laeses med $01 = $34
.global mring
.section .bss.mring,"aw",@nobits
.balign 256
mring:	.space 1024
fxring:	.space 256		; effektens naeste 64 billeder a 4 byte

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
	ldx $02a6		; KERNAL: 0 = NTSC
	bne 2f
	ldx #6
	stx ntsc
2:	lda #$c0		; POT-indgangene foelger port 1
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
	lda ntsc		; 60 billeder i sekundet: hvert sjette spilles ikke
	beq 1f
	dec ntsc
	bne 1f
	lda #6
	sta ntsc
	bne 2f
1:	jsr music
	jsr effect
2:
	jsr mouse
	jsr keys
	pla
	tay
	pla
	tax
	pla
	rti

; 15 registre pr. billede, fem pr. stemme: frekvens lo/hi, bredde, kontrol, rate
music:	lda music_off
	beq 3f
	lda #0
	sta $d404
	sta $d40b
	ldx fx
	bne 9f
	sta $d412
	rts
3:	ldx mtail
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
	lda fx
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

; effektens naeste billede paa stemme 3
effect:	lda fx
	beq 9f
	lda fxat
	bmi 7f
	cmp fxto
	bcs 6f
	asl
	asl
	tay			; pladsen i ringen, billedet modulo 64
	ldx $01
	lda #$34
	sta $01
	.irp n, 0, 1, 2, 3
	lda fxring+\n,y
	sta fxreg+\n
	.endr
	stx $01
	lda fxreg+2
	bne 1f
	sta fx			; slut: musikken faar stemmen tilbage
	sta $d412
9:	rts
1:	ldx fxreg
	stx $d40e
	ldx fxreg+1
	stx $d40f
	sta $d411		; bredden: bit 1-3 af kontrollen
	lda fxreg+3
	and #$f0
	sta $d413
	lda fxreg+3
	ora #$f0
	sta $d414
	lda fxreg+2
	and #$f1
	sta $d412
	inc fxat
	rts
6:	lda fxreg+2		; hovedloekken er bagud: slip tonen, og vent
	and #$f0
	sta $d412
	rts
; et billede med alt paa 0, saa stemmen begynder fra stilhed
7:	lda #0
	sta $d412
	sta $d413
	sta $d414
	sta fxat
	rts

; Hovedloekken: starter den nyeste af de lyde, der er sat i koe, og henter effektens
; billeder fra REU'en. Som paa pc'en afbryder en ny lyd den gamle, undtagen at smaalydene
; (fxlow) ikke tager de foerste 10 billeder fra en anden.
snd_pump:
	ldx snd_n
	beq 5f
	lda #0
	sta snd_n
	sta fxgot
1:	dex
	bmi 3f
	lda snd_q,x
	beq 1b
	cmp #64
	bcs 1b
	jsr small
	bne 2f			; den nyeste, der ikke er en smaalyd
	ldy fxgot
	bne 1b
	sta fxgot
	beq 1b			; altid
2:	sta fxgot
3:	lda snd_off
	bne 5f
	lda fxgot
	beq 5f
	jsr small
	bne 4f
	lda fx
	beq 4f
	jsr small
	beq 4f
	lda fxat
	cmp #10
	bcc 5f
	cmp #$ff
	beq 5f
4:	lda #0			; stop den gamle, mens ringen fyldes
	sta fx
	sta fxto
	lda #$ff
	sta fxat
	jsr 7f
	jsr 7f
	lda fxgot
	sta fx
	rts
5:	lda fx			; mere af den, der spiller? 32 billeder forud
	beq 9f
	lda fxto
	bmi 9f			; alle 128 er hentet
	sec
	sbc fxat
	cmp #33
	bcs 9f
	lda fx
	sta fxgot
; hent 32 billeder: REU $98000 + nummer * 512 + fxto * 4
7:	lda fxto
	asl
	asl
	sta reu_c64
	sta reu_addr
	lda fxgot
	rol			; C: billede 64 og op
	ora #$80
	sta reu_addr+1
	lda #9
	sta reu_addr+2
	lda #>fxring
	sta reu_c64+1
	lda #128
	sta reu_len
	lda #0
	sta reu_len+1
	lda #$91
	sta reu_cmd
	jsr reu_transfer_ram
	lda fxto
	clc
	adc #32
	sta fxto
9:	rts

; Z = 1: A er en smaalyd (staal, en evne givet, byggerens sidste klodser). Bevarer A og X
small:	ldy #fxlow_n-1
1:	cmp fxlow,y
	beq 2f
	dey
	bpl 1b
2:	rts

; Tasterne N (musik) og L (effekter). Kaldes, foer ktap toemmes
snd_keys:
	lda ktap+8		; der er scannet siden sidst
	beq 2f
	lda ktap+7		; N
	and #$10
	sta fxgot
	lda ktap+2		; L
	and #$20
	ora fxgot
	tax
	eor snd_was		; kun naar den gaar ned
	stx snd_was
	and snd_was
	tay
	and #$10
	beq 1f
	lda music_off
	eor #1
	sta music_off
1:	tya
	and #$20
	beq 2f
	lda snd_off
	eor #1
	sta snd_off
2:	rts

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
	beq 8f
	lda #3			; begge haandens sprites
8:	ora spr_on		; og de andres (front.c)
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
fxlow:	.byte 5, 6, 13, $10, $34
.equ fxlow_n, . - fxlow
