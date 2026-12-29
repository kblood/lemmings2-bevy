; Det samlede REU-billede (c64/samlet, LAGRING.md): banerne ligger pakket oeverst i
; REU'en og pakkes ud til $0-$7FFFF med REU-overfoersler. Koden her ligger selv i
; billedet, saa den koster intet i prg'en: load.c laegger bufferen $5800-$87FF
; vaek, henter koden til $8200 og kalder den med gruppens nummer i A (lav) og X.
; A = 0 ud: hentet, 1: den findes ikke.
;
; REU $600000: "L2PK", saa 4 byte pr. nummer: stykkets adresse (0 = findes ikke) og
; nummeret paa det, der skal pakkes ud foerst (0 = intet). 0-127 er banerne, resten
; er stammernes faelles billeder. Et stykke: 3 byte adresse paa det naeste (0 =
; sidste), 3 byte REU-adresse at pakke ud til, 2 byte laengde (hoejst 8 KB), data.
;   +$404: banken (512 KB, side / 256), hvor det sidst brugte faelles billede gemmes
;          udpakket (0 = ingen), og nummeret paa det
;   +$406: indtil $FF $FF: 2 byte gruppe ($100 og op), 2 byte $00, stykkets adresse
;          og $00. Kun grupper, hvis plads er delt med en anden; resten ligger der.
;   +$800: denne kode
;
; Formatet ligner ZX0: bit for bit (hoejeste foerst) mellem hele byte, og tal
; staar som flettet Elias-gamma (0 = een bit mere, 1 = slut).
;
;   efter en kopi:       0 = litteraler (tal, saa byte), 1 = ny afstand
;   efter litteraler:    0 = kopi med samme afstand (tal), 1 = ny afstand
;   ny afstand:          tal - 1 er hoej byte (256 = slut), en hel byte er den
;                        lave; saa laengden - 1 som tal
;   afstand 0:           lad det staa, der ligger der (det faelles billede)
;
; Et stykke begynder med litteraler og afstand 0.
.global start

.equ STORE,  0x600000
.equ BUFFER, 0x5800
.equ COPY,   0x7800
.equ COPY_PAGES, 0x0a		; til $81FF

.equ REU_CMD,  0xdf01
.equ REU_C64,  0xdf02
.equ REU_REU,  0xdf04
.equ REU_LEN,  0xdf07
.equ REU_CTRL, 0xdf0a

; __rc2-__rc9: et kald maa oedelaegge dem (__rc0 ligger altid paa $02, link.ld)
.equ src,  0x04
.equ bits, 0x06
.equ val,  0x08			; tallet; under en kopi det, der mangler
.equ dist, 0x0a			; afstanden fra "from" til dst

.section .text.expand,"ax",@progbits
start:
	sta number_lo
	stx number_hi
	ldx 0xd030		; C128-turbo, hvis den er slaaet til (main.c)
	stx turbo
	ldx #0
	stx 0xd030
	ldx 0xd030
	cpx #0xfe
	bne 1f
	inc 0xd030
1:	lda #0
	sta REU_CTRL
	lda number_hi
	beq 7f
	jmp group
7:

	lda number_lo		; en bane
	jsr lookup
	lda entry+2
	bne 7f
	lda #1			; den findes ikke
	jmp leave
7:	ldx #2
2:	lda entry,x
	sta rest,x
	dex
	bpl 2b
	lda entry+3
	beq 5f
	sta number_lo		; foerst det faelles
	lda #<0x404		; er det gemt fra sidst?
	ldx #>0x404
	jsr lookup_at
	lda entry
	sta bank
	beq 3f
	lda entry+1
	cmp number_lo
	bne 3f
	ldx bank
	ldy #0
	jsr whole
	jmp 5f
3:	lda number_lo
	jsr lookup
	jsr chain
	lda bank
	beq 5f
	lda #0			; glem det gamle foerst: en nulstilling midt i det
	jsr remember		; maa ikke efterlade et halvt billede med et nummer
	ldx #0
	ldy bank
	jsr whole
	lda number_lo
	jsr remember
5:	ldx #2
6:	lda rest,x
	sta entry,x
	dex
	bpl 6b
	jsr chain
leave:	ldx turbo
	stx 0xd030
	rts

; A = nummeret paa det gemte faelles billede (0 = intet)
remember:
	sta entry
	lda #<0x405
	sta REU_REU
	lda #>0x405
	sta REU_REU+1
	lda #STORE >> 16
	sta REU_REU+2
	lda #<entry
	sta REU_C64
	lda #>entry
	sta REU_C64+1
	ldx #0
	stx REU_LEN+1
	inx
	stx REU_LEN
	lda #0x90
	sta REU_CMD
	rts

; en gruppe: den ligger paa sin plads, medmindre den staar i listen
group:	lda #0x06
	sta bank
1:	lda bank
	ldx #>0x406
	jsr lookup_at
	ldx entry+1
	inx
	beq 3f			; slut paa listen
	lda bank
	clc
	adc #8
	sta bank
	lda entry
	cmp number_lo
	bne 1b
	lda entry+1
	cmp number_hi
	bne 1b
	lda bank		; adressen er de sidste fire byte
	sec
	sbc #4
	ldx #>0x406
	jsr lookup_at
	jsr chain
3:	lda #0
	beq leave

; flytter 512 KB fra bank X til bank Y (side / 256) gennem $5800-$77FF
whole:	stx from+2
	sty upk_dst+2
	lda #0
	sta from
	sta from+1
	sta upk_dst
	sta upk_dst+1
	sta piece
	lda #0x20
	sta piece+1
	ldx #64
1:	lda #<BUFFER
	sta REU_C64
	lda #>BUFFER
	sta REU_C64+1
	lda #0
	sta REU_LEN
	sta REU_REU
	lda #0x20
	sta REU_LEN+1
	lda from+1
	sta REU_REU+1
	lda from+2
	sta REU_REU+2
	lda #0xb1		; hent, og stil adresse og laengde tilbage
	sta REU_CMD
	jsr store
	clc
	lda from+1
	adc #0x20
	sta from+1
	bcc 2f
	inc from+2
2:	dex
	bne 1b
	rts

; pakker stykkerne fra "entry" ud, til der ikke er flere; A = 0
chain:	lda #<head
	sta REU_C64
	lda #>head
	sta REU_C64+1
	ldx #0
	lda #8
	jsr fetch
	lda #<BUFFER
	sta REU_C64
	lda #>BUFFER
	sta REU_C64+1
	clc			; stykkerne krydser ingen 512 KB-graense
	lda entry
	adc #8
	sta entry
	bcc 1f
	inc entry+1
	bne 1f
	inc entry+2
1:	lda head+6
	ldx head+7
	jsr fetch
	lda 0xd020		; der sker noget
	eor #11
	sta 0xd020
	jsr expand
	ldx #2
2:	lda head,x
	sta entry,x
	dex
	bpl 2b
	lda entry+2
	bne chain
	rts

; A = nummeret: dets fire byte til "entry"
lookup:	ldx #0
	stx entry+1
	asl
	rol entry+1
	asl
	rol entry+1
	ldx entry+1
	adc #4
	bcc lookup_at
	inx
; fire byte fra STORE + X*256 + A til "entry"
lookup_at:
	sta entry
	stx entry+1
	lda #STORE >> 16
	sta entry+2
	lda #<entry
	sta REU_C64
	lda #>entry
	sta REU_C64+1
	lda #4
	ldx #0
; henter X*256 + A byte fra "entry" til den satte C64-adresse
fetch:	sta REU_LEN
	stx REU_LEN+1
	lda entry
	sta REU_REU
	lda entry+1
	sta REU_REU+1
	lda entry+2
	sta REU_REU+2
	lda #0x91
	sta REU_CMD
	rts

turbo:	.byte 0
number_lo: .byte 0
number_hi: .byte 0
bank:	.byte 0
entry:	.zero 4
rest:	.zero 3
head:	.zero 3			; naeste
upk_dst: .zero 3
	.zero 2
from:	.zero 3
off:	.zero 2
piece:	.zero 2

expand:
	lda #<BUFFER
	sta src
	lda #>BUFFER
	sta src+1
	lda #0x80
	sta bits
	asl
	sta off
	sta off+1

literals:
	jsr number
	lda src
	sta REU_C64
	lda src+1
	sta REU_C64+1
	lda val
	sta REU_LEN
	sta piece
	lda val+1
	sta REU_LEN+1
	sta piece+1
	jsr store
	lda REU_C64		; REU'en har talt adressen frem
	sta src
	lda REU_C64+1
	sta src+1
	asl bits
	bne 1f
	jsr refill
1:	bcs offset
	jsr number		; samme afstand igen
	jmp match
done:	rts

offset:
	jsr number
	ldx val+1
	bne done
	ldx val
	dex
	stx off+1
	jsr byte
	sta off
	jsr number
	inc val
	bne match
	inc val+1

match:
	lda off
	sta dist
	ora off+1
	bne 1f
	lda val			; afstand 0: spring over
	sta piece
	lda val+1
	sta piece+1
	jsr advance
	jmp after
; det almindelige: under en side lang og ikke laengere end afstanden
1:	lda val+1
	bne 1f
	lda off+1
	bne 8f
	lda off
	cmp val
	bcc 1f
8:	lda #<COPY
	sta REU_C64
	lda #>COPY
	sta REU_C64+1
	sec
	lda upk_dst
	sbc off
	sta REU_REU
	lda upk_dst+1
	sbc off+1
	sta REU_REU+1
	lda upk_dst+2
	sbc #0
	sta REU_REU+2
	lda val
	sta REU_LEN
	sta piece
	lda #0
	sta REU_LEN+1
	sta piece+1
	lda #0xb1		; hent, og stil adresse og laengde tilbage
	sta REU_CMD
	jsr store
after:	asl bits
	bne 2f
	jsr refill
2:	bcs 7f
	jmp literals
7:	jmp offset

1:	lda off+1
	sta dist+1
	sec			; from = dst - off
	lda upk_dst
	sbc off
	sta from
	lda upk_dst+1
	sbc off+1
	sta from+1
	lda upk_dst+2
	sbc #0
	sta from+2

; stykket er det mindste af det, der mangler, afstanden og bufferen
copy:	lda val
	ldx val+1
	cpx dist+1
	bcc 3f
	bne 2f
	cmp dist
	bcc 3f
2:	lda dist
	ldx dist+1
3:	cpx #COPY_PAGES
	bcc 4f
	lda #0
	ldx #COPY_PAGES
4:	sta piece
	stx piece+1
	sta REU_LEN
	stx REU_LEN+1
	jsr buffer
	lda from
	sta REU_REU
	lda from+1
	sta REU_REU+1
	lda from+2
	sta REU_REU+2
	lda #0xb1
	sta REU_CMD
	jsr store
	sec
	lda val
	sbc piece
	sta val
	lda val+1
	sbc piece+1
	sta val+1
	ora val
	bne 7f
	jmp after
7:
	lda dist+1		; kort afstand: from bliver staaende, og
	cmp #COPY_PAGES		; moensteret er nu dobbelt saa langt
	bcs 5f
	lda dist
	adc piece
	sta dist
	lda dist+1
	adc piece+1
	sta dist+1
	jmp copy
5:	clc
	lda from
	adc piece
	sta from
	lda from+1
	adc piece+1
	sta from+1
	bcc 6f
	inc from+2
6:	jmp copy

buffer:	lda #<COPY
	sta REU_C64
	lda #>COPY
	sta REU_C64+1
	rts

; laegger overfoerslen (C64-adresse og laengde er sat) paa dst og taeller den frem
store:	lda upk_dst
	sta REU_REU
	lda upk_dst+1
	sta REU_REU+1
	lda upk_dst+2
	sta REU_REU+2
	lda #0x90
	sta REU_CMD
advance:
	clc
	lda upk_dst
	adc piece
	sta upk_dst
	lda upk_dst+1
	adc piece+1
	sta upk_dst+1
	bcc 1f
	inc upk_dst+2
1:	rts

; et tal til val
number:	ldx #1
	stx val
	dex
	stx val+1
1:	asl bits
	beq 4f
2:	bcs 6f
	asl bits
	beq 5f
3:	rol val
	rol val+1
	bcc 1b			; altid: 16 bit er nok
4:	jsr refill
	bne 2b			; altid: maerket er der
5:	jsr refill
	bne 3b
6:	rts

; bits er tom: den foerste bit af den naeste byte til C; X roeres ikke
refill:	jsr byte
	rol			; maerket (C = 1 efter asl) gaar ind for neden
	sta bits
	rts
; naeste byte til A; C og X roeres ikke
byte:	ldy #0
	lda (src),y
	inc src
	bne 1f
	inc src+1
1:	rts
