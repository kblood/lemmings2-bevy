; Raster-afbrydelsen, een gang pr. billede uanset hvor travlt hovedloekken har:
; skift af skaerm, musik (registre fra en ring, som main.c fylder fra REU'en), lydeffekter,
; der laaner stemme 3 (kalderne laegger numre i koen med snd, tribe.s; se MUSIK.md), og al
; styring: mus, joystick og tastatur flytter sigtekornet her, og hvert tryk laegges i en
; koe med stedet og billedet, det blev gjort paa. Hovedloekken roerer ikke portene, saa
; intet afhaenger af, hvor laenge en omgang varer.

.global irq_install
.global mring, mhead, mtail, snd_pump, music_off, snd_off
.global curx, cury, mouse_live, mouse_moved, mouse_click, spr_on, spr_x8, buttons
.global ev_head, ev_tail, ev_kind, ev_xlo, ev_line, ev_pic, view_pic, push, kdown, joy_more, cur_top
.global flip_to, flip_pic, flip

.section .zp.bss,"aw",@nobits
mptr:	.zero 2

; Lige under billedet: her skiftes skaermen, og spriten flyttes ikke, mens den tegnes
.global IRQ_LINE
IRQ_LINE = 251

.section .bss.irq,"aw",@nobits
mhead:	.zero 1			; naeste plads, main.c skriver (0-63)
mtail:	.zero 1			; naeste billede, der spilles
curx:	.zero 2
cury:	.zero 1
mouse_live: .zero 1		; sigtekornet maa flyttes
mouse_moved: .zero 1		; musen flyttede det sidst (ikke joystick eller taster)
mouse_click: .zero 1		; proeverne: bit 4: et tryk paa fire, bit 0: paa hoejre knap
spr_on:	.zero 1			; spriten foelger med; bit 7: under spillet
spr_x8:	.zero 1			; de andre sprites' bit i $D010 (view.c: rammen)
flip_to: .zero 1		; ikke 0: $D018 for skaermen, der skal vises (view.c)
flip_pic: .zero 1		; og dens nummer til view_pic
view_pic: .zero 1		; billedet, der vises (0-15, view.c)
push:	.zero 2			; billeder ved kanten, med fortegn, vandret og lodret (hoejst 16)
cur_top: .zero 1		; saa hoejt oppe maa sigtekornet staa (forhaandsvisningen: 64)
joy_more: .zero 1		; script-udgavens joystick
; tryk, der ikke er behandlet: handlingen (keymap), stedet, billedet (bit 7: x > 255)
EV = 16
ev_head: .zero 1
ev_tail: .zero 1
ev_kind: .zero EV
ev_xlo:	.zero EV
ev_line: .zero EV
ev_pic:	.zero EV

port:	.zero 1			; porten paa SID'ens POT-indgange: $40 er 1, $80 er 2
mport:	.zero 1			; porten med en mus, 0 = ingen fundet
pot_x:	.zero 1
pot_y:	.zero 1
new_x:	.zero 1
new_y:	.zero 1
delta:	.zero 1
buttons: .zero 1		; bit 4: fire eller venstre nede, bit 0: hoejre
dirs:	.zero 1			; joystick og cursortaster: 1 op, 2 ned, 4 venstre, 8 hoejre
speed:	.zero 1
step:	.zero 1
base:	.zero 1			; kolonner, joystick 2 (eller en knap) holder lave
mask:	.zero 1
shift:	.zero 1			; $c0, naar SHIFT er nede
kany:	.zero 1			; en tast er nede
kdown:	.zero 8			; tasterne, en byte pr. linje paa $DC01
know:	.zero 8
mframe:	.zero 16		; billedet, der spilles
music_off: .zero 1		; ikke 0: musikken er slaaet fra (N) og staar stille
snd_off: .zero 1		; ikke 0: ingen effekter (K)
ntsc:	.zero 1			; 0 = PAL, ellers 1-6: billeder til det, der springes over
fx:	.zero 1			; effekten, der spiller, 0 = ingen
fxat:	.zero 1			; dens naeste billede, $ff = stemmen toemmes foerst
fxto:	.zero 1			; hentet hertil; 128 = det hele
fxreg:	.zero 4			; billedet: tone lo/hi, kontrol og bredde, AD/SR
fxgot:	.zero 1			; snd_pump: den valgte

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
	sta port
	lda #IRQ_LINE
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
	lda #IRQ_LINE		; introen saetter sin egen
	sta $d012
	jsr flip_do		; foerst, mens straalen er under billedet
	lda ntsc		; 60 billeder i sekundet: hvert sjette spilles ikke
	beq 1f
	dec ntsc
	bne 1f
	lda #6
	sta ntsc
	bne 2f
1:	jsr music
	jsr effect
2:	jsr input
	jsr flip_done		; tryk fra denne afbrydelse gjaldt det forrige billede
	pla
	tay
	pla
	tax
	pla
	rti

; Skaermen skiftes uden for billedet (linje 251 til 50), og hovedloekken venter ikke:
; den saetter flip_to og flip_pic og kalder flip, der goer det nu, hvis straalen er der,
; og ellers lader afbrydelsen goere det.
flip:	php
	sei
	bit $d011		; over linje 255
	bmi 2f
	lda $d012
	cmp #48
	bcc 2f
	cmp #IRQ_LINE
	bcc 1f
2:	lda $d019		; linjen foerst, saa flaget: venter afbrydelsen, klarer den det
	lsr
	bcs 1f
	jsr flip_do
	jsr flip_done
1:	plp
	rts
flip_do:
	ldx flip_to
	beq 9f
	lda $dd00
	and #$fc		; $08: bank 3, $38: bank 2
	cpx #$38
	bne 1f
	ora #1
1:	sta $dd00
	stx $d018
	lda #0
	sta flip_to
9:	rts
flip_done:
	lda flip_to
	bne 9b
	lda flip_pic
	sta view_pic
	rts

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

; ---------- styring ----------
; SID'en maaler POT i perioder paa 512 cyklusser, og de to linjer i $DC00, der vaelger
; porten, bruges ogsaa til tasterne. Derfor laeses POT foerst: linjerne har staaet stille
; siden sidste afbrydelse, uanset turbo.
input:	lda $d419
	sta new_x
	ldy $d41a
	sty new_y
	cmp #$ff
	bne 1f
	cpy #$ff
	bne 1f
	lda port		; ingen mus: proev den anden port til naeste gang
	eor #$c0
	sta port
	lda #0
	sta mport
	beq 2f
1:	lda mport
	bne 2f
	lda port		; en ny mus: den staar, hvor den staar
	sta mport
	lda new_x
	sta pot_x
	sty pot_y

	; alt er indgange, ellers ses mellemrum som venstre knap og 1 som hoejre
2:	lda #0
	sta $dc02
	sta $dc03
	sta $dc01		; linjerne vaelges i $dc03 og er ellers aabne, saa et
				; joystick i port 1 ikke kortsluttes af scanningen
	jsr columns
	sta base
3:	lda $dc01
	cmp $dc01
	bne 3b
	eor #$ff
	and #$1f
	tax			; X = port 1
	lda base
	and #$1f
	ora joy_more
	tay			; Y = port 2
	lda mport
	bmi 4f
	bne 5f
	tya			; to joystick; holder det ene en linje, kan en tast ligne
	bne 6f			; det andet
	txa
6:	tay
	lda #0
	beq 7f
4:	stx mask		; musen er i port 2: byt om
	tya
	tax
	ldy mask
5:	txa			; X = musen, Y = joysticket
	and #$11
	beq 7f
	ldy #0			; som ovenfor
7:	sta mask
	tya
	and #$0f
	sta dirs
	tya
	and #$10
	ora mask
	tax
	lda buttons		; prel er forbi paa et billede
	eor #$ff
	sta mask
	txa
	sta buttons
	and mask
	ora mouse_click
	ldx #0
	stx mouse_click
	lsr
	bcc 1f
	ldy #RIGHT
	jsr event
1:	and #$10 >> 1
	beq 2f
	ldy #FIRE
	jsr event
2:

; ---------- tastaturet ----------
	lda #$ff		; alle linjer paa een gang: er der noget?
	sta $dc03
	jsr columns
	eor base
	ora kany
	bne 1f
	jmp nokeys
1:	lda #$80
	sta mask
	ldx #7
1:	lda mask
	sta $dc03
	jsr columns
	sta know,x		; kolonner, der er lave i forvejen, siger intet: saa
	lda base		; gaelder det, der blev set sidst
	and kdown,x
	sta delta
	lda base
	eor #$ff
	and know,x
	ora delta
	sta know,x
	lsr mask
	dex
	bpl 1b
	lda know+7		; SHIFT
	and #$02
	sta shift
	lda know+4
	and #$40
	ora shift
	beq 2f
	lda #$c0
2:	sta shift
	lsr			; cursortasterne: bit 0 i linje 2 og 7
	sta mask
	lda know+7
	lsr
	bcc 4f
	lda #1			; SHIFT: op
	bit mask
	bvs 3f
	asl
3:	ora dirs
	sta dirs
4:	lda know+2
	lsr
	bcc 6f
	lda #4			; venstre
	bit mask
	bvs 5f
	asl
5:	ora dirs
	sta dirs
6:	ldx #7
	lda #0
	sta kany
7:	lda kdown,x		; nye tryk
	eor #$ff
	and know,x
	sta mask
	lda know,x
	sta kdown,x
	ora kany
	sta kany
	lda mask
	beq 9f
	stx delta
	txa
	asl
	asl
	asl
	tax
8:	lsr mask
	bcc 2f
	lda keymap,x
	beq 2f
	bpl 3f
	and #$7f		; en F-tast: med SHIFT den naeste evne
	bit shift
	bpl 3f
	clc
	adc #1
3:	tay
	txa
	pha
	jsr event
	pla
	tax
2:	inx
	lda mask
	bne 8b
	ldx delta
9:	dex
	bpl 7b
nokeys:	lda #0
	sta $dc03
	lda port		; POT-indgangene tilbage
	sta $dc00
	lda #$c0
	sta $dc02

; ---------- sigtekornet ----------
	lda mouse_live
	bne 1f
	jmp place
1:	lda dirs		; langsomt i starten, saa hurtigere
	beq 8f
	ldy #0
	sty mouse_moved
	ldy speed
	cpy #32
	bcs 2f
	inc speed
2:	tya
	lsr
	lsr
	lsr
	clc
	adc #1
	sta step
	lda dirs
	lsr
	bcc 3f
	pha
	jsr minus
	jsr go_y
	pla
3:	lsr
	bcc 4f
	pha
	lda step
	jsr go_y
	pla
4:	lsr
	bcc 5f
	pha
	jsr minus
	jsr go_x
	pla
5:	lsr
	bcc 6f
	lda step
	jsr go_x
	jmp 6f
8:	sta speed

6:	lda mport
	beq 7f
	lda new_x
	ldy #0
	jsr moved
	beq 1f
	sta mouse_moved
	lda delta
	jsr go_x
1:	lda new_y
	ldy #1
	jsr moved
	beq 7f
	sta mouse_moved
	sec			; POT Y vokser opad
	lda #0
	sbc delta
	jsr go_y

	; billeder ved kanten; main.c scroller saa langt, som tiden svarer til
7:	lda curx+1
	bne 1f
	lda curx
	bne 2f
	lda #4
	ldx #0
	ldy #$ff
	jsr edge
	jmp 2f
1:	lda curx
	cmp #63
	bne 2f
	lda #8
	ldx #0
	ldy #1
	jsr edge
2:	ldx #1
	lda cury
	bne 3f
	lda #1
	ldy #$ff
	jsr edge
3:	cmp #199
	bne place
	lda #2
	ldy #1
	jsr edge

place:	lda spr_on
	beq 9f
	bpl 1f
	ldx #1			; hvidt; gult, saa laenge et tryk venter
	lda ev_head
	cmp ev_tail
	beq 2f
	ldx #7
2:	stx $d027
1:	lda curx		; midten er punkt (11, 10)
	clc
	adc #13
	sta $d000
	sta $d002		; menuernes haand er to sprites
	lda curx+1
	adc #0
	beq 3f
	lda #3
3:	ora spr_x8
	sta $d010
	lda cury
	clc
	adc #40
	sta $d001
	sta $d003
9:	rts

; de lave kolonner paa $DC00, naar de har lagt sig. Et par laesninger foerst: med turbo
; er det dem, der giver linjerne tid.
columns:
	bit $dc00
	bit $dc00
1:	lda $dc00
	cmp $dc00
	bne 1b
	eor #$ff
	rts

; Y = handlingen: i koeen med stedet, som det ses paa skaermen, og billedet. Bevarer A.
event:	pha
	ldx ev_head
	tya
	sta ev_kind,x
	lda curx
	sta ev_xlo,x
	lda cury
	sta ev_line,x
	lda curx+1
	lsr
	lda #0
	ror
	ora view_pic
	sta ev_pic,x
	inx
	txa
	and #EV-1
	cmp ev_tail
	beq 1f			; fuld: det nye glemmes
	sta ev_head
1:	pla
	rts

minus:	sec
	lda #0
	sbc step
	rts

; A = punkter med fortegn
go_x:	ldy #0
	tax
	bpl 1f
	dey
1:	clc
	adc curx
	sta curx
	tya
	adc curx+1
	sta curx+1
	bpl 2f
	lda #0
	sta curx
	sta curx+1
2:	beq 3f
	lda curx
	cmp #64			; 319 er yderst
	bcc 3f
	lda #63
	sta curx
3:	rts

go_y:	tax
	clc
	adc cury
	cpx #$80
	bcs 1f
	cmp #200		; ned
	bcc 2f
	lda #199
	bcs 2f
1:	cmp #200		; op: uden mente gik det under 0
	bcc 2f
	lda #0
2:	cmp cur_top
	bcs 3f
	lda cur_top
3:	sta cury
	rts

; A = retningens bit, X = akse, Y = 1 eller -1. Med joystick og taster skal der trykkes
; mod kanten; musen skal bare blive der. Giver A = cury.
edge:	and dirs
	ora mouse_moved
	beq 1f
	tya
	clc
	adc push,x
	cmp #17
	beq 1f
	cmp #$ef
	beq 1f
	sta push,x
1:	lda cury
	rts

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
; handlingerne: 1-8 vaelger evnen; resten er de samme tal som i main.c. Bit 7: en F-tast
FIRE = 9
RIGHT = 10
PAUSE = 11
FAN = 12
AGAIN = 13
ESCAPE = 14
MENU = 15
FAST = 16
CENTRE = 17
MUSIC = 18
LOCK = 19
LEAVE = 20
NEXT = 21
PREV = 22
SOUND = 23
DEMO = $40			; D er demoen i menuerne og plads 6 i spillet (main.c: next_event)
; en linje pr. bit i $DC01, otte kolonner fra bit 0 i $DC00
; N er musikken, K effekterne, L laasen
keymap:	.byte LEAVE, 3, 5, 7, 0, NEXT, 0, 1		; DEL 3 5 7 9 + pund 1
	.byte FIRE, 2, AGAIN, 0, 0, PAUSE, 0, ESCAPE	; RETURN W R Y I P * pil
	.byte 0, 4, DEMO + 6, 0, 0, LOCK, 0, 0		; hoejre A D G J L ; CTRL
	.byte $87, 4, 6, 8, 0, PREV, 0, 2		; F7 4 6 8 0 - HOME 2
	.byte $81, 7, CENTRE, 0, MENU, 0, 0, PAUSE	; F1 Z C B M . SHIFT mellemrum
	.byte $83, 5, FAN, 0, SOUND, 0, 0, 0		; F3 S F H K : = C=
	.byte $85, 3, FAST, 0, 0, 0, 0, 1		; F5 E T U O @ pil-op Q
	.byte 0, 0, 8, 0, MUSIC, 0, 0, MENU		; ned SHIFT X V N , / STOP
