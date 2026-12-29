; Stammekortets tegning (front.c kalder; dataene laver c64-front.rs). Kortets celler har
; fast baggrund (sort) og fast farveram. Hvor talismanens stykker ligger, faar cellen de
; to skaermfarver, alle stykkerne deler (HPAIR); landskabet regnet om til netop dem ligger
; faerdigt i REU'en ("under"), saa et stykke kun er en maske og nogle bits pr. byte.
;
;   map_put    A = k    landskab k (5 = navneskiltet) i det skjulte billede
;   map_piece  A = i    stykke i paa sin plads, klippet til X0-Y1
;   map_name   A = t    stammens navn paa skiltet
;
; Bufferne og tilstanden ($0400-$06FF) deler plads med kernens tabeller. Intet her krydser
; en 512 KB-graense i REU'en (c64-front.rs), og alle tabeller begynder paa en side.

.global map_piece, map_put, map_name

STRIP = $0400			; 5 soejler a 40 byte, saa deres masker
UBUF  = $0590			; en raekke af "under"
DIST  = $05c0			; front.c: struct map_state
COL   = $05cc			; stykkets post: soejle + 8, raekke + 8, linje, side
ROW   = $05cd
YOFF  = $05ce
PAGE  = $05cf
X0    = $05d4			; klippet, celler + 8, enden ikke med
X1    = $05d5
Y0    = $05d6
Y1    = $05d7
BITS  = $05d8			; det skjulte billedes sider
SCR   = $05d9
rr    = $05da
kk    = $05db
aa    = $05dc
bb    = $05dd
len   = $05de
a0    = $05df
sub   = $05e2
HEAD  = $0600			; front.c: struct map_head: x, y, b, h, billeder, vent, side
HUNDER = $0630
HPOS  = $0632
HNAMES = $0634
HPAIR = $0638
FR    = $0648			; pr. landskab: u24 billedet nu, 17 * b, 9 * b

c0    = __rc2
n     = __rc3
colo  = __rc4
cohi  = __rc5
d     = __rc6
sk    = __rc8
u     = __rc10
src   = __rc12
cnt   = __rc14
t     = __rc15
sx    = __rc16

.section .text.map,"ax",@progbits
; t = raekken, A = soejlen: colo/cohi = raekke * 320 + soejle * 8
offset:
	pha
	lda t
	lsr
	lsr
	clc
	adc t
	sta cohi
	lda t
	and #3
	lsr
	ror
	ror
	sta colo
	pla
	asl
	asl
	asl
	bcc 1f
	inc cohi
	clc
1:	adc colo
	sta colo
	bcc 1f
	inc cohi
1:	rts

; d = cellen i bitmappen, sk = i skaermen
pointers:
	lda colo
	sta d
	lda cohi
	clc
	adc BITS
	sta d+1
	lda cohi
	lsr
	sta sk+1
	lda colo
	ror
	lsr sk+1
	ror
	lsr sk+1
	ror
	sta sk
	lda sk+1
	clc
	adc SCR
	sta sk+1
	rts

; REU -> C64; som i reu.s faar DMA'en to nop at begynde i (turbo)
fetch:	lda #$91
	sta $df01
	nop
	nop
	rts

; a0 += A
forward:
	clc
	adc a0
	sta a0
	bcc 1f
	inc a0+1
	bne 1f
	inc a0+2
1:	rts

map_piece:
	tax
	lda DIST,x		; posten: side HPOS + 4 i, byte 8 * afstanden
	sta t
	lda #0
	asl t
	rol
	asl t
	rol
	asl t
	rol
	sta cohi
	txa
	asl
	asl
	adc cohi
	adc HPOS
	sta $df05
	lda #0
	adc HPOS+1
	sta $df06
	lda t
	sta $df04
	lda #<COL
	sta $df02
	lda #>COL
	sta $df03
	lda #5
	sta $df07
	lda #0
	sta $df08
	sta $df0a
	jsr fetch

	lda COL			; helt uden for klippet?
	cmp X1
	bcs 9f
	adc #5
	cmp X0
	bcc 9f
	beq 9f
	lda ROW
	cmp Y1
	bcs 9f
	adc #4
	cmp Y0
	bcc 9f
	bne 1f
9:	rts
1:	lda #<STRIP
	sta $df02
	lda #>STRIP
	sta $df03
	lda #0
	sta $df04
	lda PAGE
	sta $df05
	lda PAGE+1
	sta $df06
	lda #<400
	sta $df07
	lda #>400
	sta $df08
	jsr fetch
	lda #0			; laengden er kort herfra
	sta $df08
	sta rr

	lda COL			; soejlerne c0 .. c0 + n - 1
	cmp X0
	bcs 1f
	lda X0
1:	sta c0
	lda COL
	clc
	adc #5
	cmp X1
	bcc 1f
	lda X1
1:	sec
	sbc c0
	sta n
	lda $01			; bitmapperne ligger under BASIC og KERNAL
	pha
	lda #$35
	sta $01

row:	lda ROW
	clc
	adc rr
	cmp Y0
	bcs 1f
	jmp row_done
1:	cmp Y1
	bcc 1f
	jmp done
1:	sbc #7			; C = 0: minus 8
	sta t
	lda c0
	sec
	sbc #8
	jsr offset

	lda c0			; landskabet under stykket, i dets farver
	sec
	sbc COL
	asl
	asl
	asl
	adc #<UBUF
	sta u
	sta $df02
	lda #>UBUF
	sta u+1
	sta $df03
	lda colo
	sta $df04
	lda cohi
	clc
	adc HUNDER
	sta $df05
	lda #0
	adc HUNDER+1
	sta $df06
	lda n
	asl
	asl
	asl
	sta $df07
	jsr fetch

	ldy #4*8		; og de billeder, der bevaeger sig, oven i
1:	jsr over
	tya
	sec
	sbc #8
	tay
	bpl 1b

	jsr pointers
	lda c0			; stedet i strimlen
	sec
	sbc COL
	tax
	lda rr
	asl
	asl
	asl
	adc #8
	sec
	sbc YOFF
	clc
	adc times40,x
	tax
	lda n
	sta cnt

cell:	ldy #0
	lda HPAIR
	cmp (sk),y
	beq covered
	stx sx			; er der noget af stykket i cellen?
	ldy #8
1:	lda STRIP+200,x
	cmp #$ff
	bne 2f
	inx
	dey
	bne 1b
	beq cell_next
2:	ldx sx
	ldy #0
	lda HPAIR
	sta (sk),y
	lda u
	sta src
	lda u+1
	sta src+1
	bne 3f
covered:
	lda d
	sta src
	lda d+1
	sta src+1
3:	ldy #0
4:	lda (src),y
	and STRIP+200,x
	ora STRIP,x
	sta (d),y
	inx
	iny
	cpy #8
	bne 4b
cell_next:
	txa
	clc
	adc #32
	tax
	lda u
	clc
	adc #8
	sta u
	lda d
	clc
	adc #8
	sta d
	bcc 1f
	inc d+1
1:	inc sk
	bne 1f
	inc sk+1
1:	dec cnt
	bne cell

row_done:
	inc rr
	lda rr
	cmp #4
	beq done
	jmp row
done:	pla
	sta $01
	rts

; et af landskabets billeder (y = 8 k) ind over raekken t af under
over:	lda t
	sec
	sbc HEAD+1,y
	cmp HEAD+3,y
	bcc 1f
	rts
1:	tax			; raekken i billedet
	lda c0
	sec
	sbc #8
	sta bb
	cmp HEAD,y
	bcs 1f
	lda HEAD,y
1:	sta aa
	lda bb
	clc
	adc n
	sta bb
	lda HEAD,y
	clc
	adc HEAD+2,y
	cmp bb
	bcs 1f
	sta bb
1:	lda bb
	sec
	sbc aa
	beq 9f
	bcc 9f
	sta len
	lda FR,y
	sta a0
	lda FR+1,y
	sta a0+1
	lda FR+2,y
	sta a0+2
	cpx #0
	beq 2f
1:	lda FR+3,y
	jsr forward
	dex
	bne 1b
2:	lda aa
	sec
	sbc HEAD,y
	asl
	asl
	asl
	adc FR+4,y
	jsr forward
	jsr set_reu
	lda aa
	clc
	adc #8
	sec
	sbc COL
	asl
	asl
	asl
	adc #<UBUF
	sta $df02
	lda #>UBUF
	sta $df03
	lda len
	asl
	asl
	asl
	sta $df07
	jsr fetch
9:	rts

set_reu:
	lda a0
	sta $df04
	lda a0+1
	sta $df05
	lda a0+2
	sta $df06
	rts

; Hver raekke i et billede: bitmap (8 b), skaermfarver (b), under (8 b)
map_put:
	asl
	asl
	asl
	tay
	lda HEAD+1,y
	sta t
	lda HEAD,y
	jsr offset
	jsr pointers
	lda HEAD+3,y
	sta cnt
	lda FR,y
	sta a0
	lda FR+1,y
	sta a0+1
	lda FR+2,y
	sta a0+2
	lda #0
	sta $df08
	sta $df0a
1:	jsr set_reu
	lda d
	sta $df02
	lda d+1
	sta $df03
	lda HEAD+2,y
	asl
	asl
	asl
	sta $df07
	jsr fetch
	lda sk			; REU'ens adresse staar nu ved skaermfarverne
	sta $df02
	lda sk+1
	sta $df03
	lda HEAD+2,y
	sta $df07
	jsr fetch
	lda FR+3,y
	jsr forward
	lda sk
	clc
	adc #40
	sta sk
	bcc 2f
	inc sk+1
2:	jsr down
	dec cnt
	bne 1b
	rts

; d en raekke ned
down:	lda d
	clc
	adc #<320
	sta d
	lda d+1
	adc #>320
	sta d+1
	rts

; navnene: to sider hver, skiltets celler raekke for raekke, punkterne er 11 (farveram)
map_name:
	asl
	clc
	adc HNAMES
	sta $df05
	lda #0
	sta $df04
	sta $df0a
	sta $df02
	sta src
	adc HNAMES+1
	sta $df06
	lda #>STRIP
	sta $df03
	sta src+1
	lda #<400
	sta $df07
	lda #>400
	sta $df08
	jsr fetch
	lda HEAD+5*8+1
	sta t
	lda HEAD+5*8
	jsr offset
	jsr pointers
	lda HEAD+5*8+3
	sta cnt
	lda HEAD+5*8+2
	asl
	asl
	asl
	sta n
	lda $01
	pha
	lda #$35
	sta $01
1:	ldy n
2:	dey
	lda (src),y
	ora (d),y
	sta (d),y
	tya
	bne 2b
	lda src
	clc
	adc n
	sta src
	bcc 3f
	inc src+1
3:	jsr down
	dec cnt
	bne 1b
	pla
	sta $01
	rts

.section .rodata.map,"a",@progbits
times40: .byte 0, 40, 80, 120, 160
