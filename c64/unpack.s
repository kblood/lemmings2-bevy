; Udpakker en fil fra pack.py til REU'en (formatet staar dér). REU'en laver
; selv kopieringen: litteraler gemmes direkte fra filen, gentagelser hentes fra
; det allerede udpakkede, og loeb skrives med fast C64-adresse.
;
; unpack(src): src = stumperne (efter filens hoved), upk_dst = 24-bit
; REU-adresse.
; Oversaettes to gange (build.sh): til indlaeseren (load.c), og med BOOTCOPY til swap.S, som
; pakker prg'ens egne stykker ud, foer bss nulstilles (boot_unpack, boot_upk_dst).
.global unpack, upk_dst

.ifdef BOOTCOPY
.equ COPY, 0xcf00		; en side til gentagelser: lige efter det, prg'en kan fylde
.else
.equ COPY, 0x0700		; kernens raekketabeller, som foerst fyldes igen ved banestart
.endif
.equ REU_CMD,  0xdf01
.equ REU_C64,  0xdf02
.equ REU_REU,  0xdf04
.equ REU_LEN,  0xdf07
.equ REU_CTRL, 0xdf0a

.include "imag.inc"
.equ upk_src, __rc2		; argumentet

.ifdef BOOTCOPY
.section BOOT,"ax",@progbits
.else
.section .bss.unpack,"aw",@nobits
.endif
upk_dst: .zero 3
from:    .zero 3
off:     .zero 2
len:     .zero 2
piece:   .zero 2

.ifndef BOOTCOPY
.section .text.unpack,"ax",@progbits
.endif
unpack:
	lda #0
	sta REU_CTRL
next:
	ldy #0
	lda (upk_src),y
	bne 1f
	rts
1:	bmi 2f

; ---------- A litteraler, lige fra filen ----------
	sta REU_LEN
	sty REU_LEN+1
	jsr skip1
	lda upk_src
	sta REU_C64
	lda upk_src+1
	sta REU_C64+1
	lda REU_LEN
	sta len
	sty len+1
	jsr reu_dst
	lda #0x90
	sta REU_CMD
	lda REU_C64		; REU'en har talt adressen frem
	sta upk_src
	lda REU_C64+1
	sta upk_src+1
	jmp advance

2:	cmp #0xe0
	bcc match

; ---------- loeb ----------
	and #0x1f
	sta len+1
	iny
	lda (upk_src),y
	clc
	adc #1
	sta len
	bcc 3f
	inc len+1
3:	lda #2			; byten, der gentages
	jsr skip
	lda upk_src
	sta REU_C64
	lda upk_src+1
	sta REU_C64+1
	lda len
	sta REU_LEN
	lda len+1
	sta REU_LEN+1
	jsr reu_dst
	lda #0x80		; C64-adressen staar stille
	sta REU_CTRL
	lda #0x90
	sta REU_CMD
	lda #0
	sta REU_CTRL
	jsr skip1
	jmp advance

; ---------- gentagelse ----------
match:
	cmp #0xc0
	bcs long
	and #0x3f
	clc
	adc #4
	sta len
	sty len+1
	jsr skip1
	jmp 4f
long:
	and #0x1f
	sta len+1
	iny
	lda (upk_src),y
	clc
	adc #4
	sta len
	bcc 5f
	inc len+1
5:	lda #2
	jsr skip
4:	ldy #0
	lda (upk_src),y
	sta off
	iny
	lda (upk_src),y
	sta off+1
	lda #2
	jsr skip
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

; det almindelige: under en side lang og mindst en side bagude
	lda len+1
	bne copy
	lda off+1
	beq copy
	lda #<COPY
	sta REU_C64
	lda #>COPY
	sta REU_C64+1
	lda from
	sta REU_REU
	lda from+1
	sta REU_REU+1
	lda from+2
	sta REU_REU+2
	lda len
	sta REU_LEN
	lda #0
	sta REU_LEN+1
	lda #0x91
	sta REU_CMD
	lda #<COPY
	sta REU_C64
	lda #>COPY
	sta REU_C64+1
	lda len
	sta REU_LEN
	lda #0
	sta REU_LEN+1
	jsr reu_dst
	lda #0x90
	sta REU_CMD
	jmp advance

; hoejst en side ad gangen og hoejst afstanden, saa det laeste er skrevet
copy:
	lda len+1
	beq 6f
	lda #0			; mindst en side tilbage: piece = 256
	sta piece
	lda #1
	sta piece+1
	bne 7f
6:	lda len
	sta piece
	lda #0
	sta piece+1
7:	lda off+1
	bne 9f			; afstanden er mindst en side
	lda piece+1
	bne 8f
	lda off
	cmp piece
	bcs 9f
8:	lda off
	sta piece
	lda #0
	sta piece+1
9:	lda #<COPY
	sta REU_C64
	lda #>COPY
	sta REU_C64+1
	lda from
	sta REU_REU
	lda from+1
	sta REU_REU+1
	lda from+2
	sta REU_REU+2
	lda piece
	sta REU_LEN
	lda piece+1
	sta REU_LEN+1
	lda #0x91
	sta REU_CMD
	lda #<COPY
	sta REU_C64
	lda #>COPY
	sta REU_C64+1
	lda piece
	sta REU_LEN
	lda piece+1
	sta REU_LEN+1
	jsr reu_dst
	lda #0x90
	sta REU_CMD
	clc
	lda from
	adc piece
	sta from
	lda from+1
	adc piece+1
	sta from+1
	bcc 1f
	inc from+2
1:	clc
	lda upk_dst
	adc piece
	sta upk_dst
	lda upk_dst+1
	adc piece+1
	sta upk_dst+1
	bcc 2f
	inc upk_dst+2
2:	sec
	lda len
	sbc piece
	sta len
	lda len+1
	sbc piece+1
	sta len+1
	ora len
	beq 3f
	jmp copy
3:	jmp next

advance:			; upk_dst += len
	clc
	lda upk_dst
	adc len
	sta upk_dst
	lda upk_dst+1
	adc len+1
	sta upk_dst+1
	bcc 1f
	inc upk_dst+2
1:	jmp next

reu_dst:
	lda upk_dst
	sta REU_REU
	lda upk_dst+1
	sta REU_REU+1
	lda upk_dst+2
	sta REU_REU+2
	rts

skip1:	lda #1
skip:				; upk_src += A
	clc
	adc upk_src
	sta upk_src
	bcc 1f
	inc upk_src+1
1:	rts
