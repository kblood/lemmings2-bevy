; Filer gennem KERNAL'ens serierutiner fra drevet, programmet kom fra (i VICE
; en mappe paa pc'en som drev 8, virtuelle drev). Selve byteloekken er vores egen:
; LOAD gennem $FFD5 giver ca. 9,7 KB/s i VICE, denne ca. 27.
;
; kread():  henter filen kname (klen tegn) til kbuf uden loadadressen, hoejst
;           kpages sider (kbuf staar paa en sidegraense). 0 = hentet.
; ksave():  gemmer [kbuf, kend) som filen kname. 0 = gemt.
.global kread, ksave, kname, klen, kdev, kbuf, kend, kpages

.include "imag.inc"
.equ kptr, __rc2

.section .bss.kio,"aw",@nobits
kname:	.zero 2
klen:	.zero 1
kdev:	.zero 1
kbuf:	.zero 2
kend:	.zero 2
kpages:	.zero 1

.section .text.kio,"ax",@progbits
; SETNAM og SETLFS; A = sekundaeradresse
named:
	pha
	lda 0xd030		; seriebussen taaler ingen turbo; registrene laeses og
	sta fast30		; skrives uden virkning, hvor de ikke findes
	lda 0xd031
	sta fast31
	lda #0
	sta 0xd030
	sta 0xd031
	lda #0
	sta $9d			; ingen "SEARCHING FOR"
	lda klen
	ldx kname
	ldy kname+1
	jsr $ffbd
	pla
	tay
	lda #2
	ldx kdev
	jmp $ffba

kread:
	lda #0
	jsr named
	jsr $ffc0		; OPEN
	bcs fail
	ldx #2
	jsr $ffc6		; CHKIN
	bcs fail
	lda #0
	sta $90
	jsr $ffa5		; loadadressen
	lda $90
	bne fail
	jsr $ffa5
	lda $90
	bne fail
	lda kbuf
	sta put+1
	lda kbuf+1
	sta put+2
	ldx kpages
	ldy #0
1:	jsr $ffa5
put:	sta 0xffff,y		; (adressen rettes)
	lda $90
	bne done
	iny
	bne 1b
	inc put+2
	dex
	bne 1b
	beq fail		; filen er for stor
done:
	cmp #0x40		; EOF alene: alt er med
	bne fail
	jsr close
	lda #0
	rts
fail:
	jsr close
	lda #1
	rts

close:
	jsr $ffcc		; CLRCHN
	lda #2
	jsr $ffc3		; CLOSE
quick:	lda fast30
	sta 0xd030
	lda fast31
	sta 0xd031
	rts
fast30:	.byte 0
fast31:	.byte 0

ksave:
	lda #1
	jsr named
	lda kbuf
	sta kptr
	lda kbuf+1
	sta kptr+1
	lda #0
	sta $90
	lda #kptr
	ldx kend
	ldy kend+1
	jsr $ffd8		; SAVE
	php
	jsr quick
	plp
	bcs 1f
	lda $90
	and #0xbf
	beq 2f
1:	lda #1
2:	rts
