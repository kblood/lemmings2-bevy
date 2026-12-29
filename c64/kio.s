; Filer gennem KERNAL'ens serierutiner fra drevet, programmet kom fra (i VICE
; en mappe paa pc'en som drev 8, virtuelle drev). Selve byteloekken er vores egen:
; LOAD gennem $FFD5 giver ca. 9,7 KB/s i VICE, denne ca. 27.
;
; kread():  henter filen kname (klen tegn) til kbuf uden loadadressen, hoejst
;           kpages sider (kbuf staar paa en sidegraense); kend = lige efter
;           sidste byte. 0 = hentet, 1 = filen findes ikke, 2 = drevet svarer
;           ikke, 3 = laesefejl, eller filen er for stor.
; ksave():  gemmer [kbuf, kend) som filen kname. Svaret siger kun, om KERNAL
;           saa en fejl: laes filen igen (load.c), og spoerg kstat hvorfor.
; kstat():  drevets egen besked ("26,WRITE PROTECT ON,..") til kbuf, hoejst 39
;           tegn og et 0. 0 = der var en.
;
; KERNAL venter uden ende i haandtrykket med et drev, der gaar i staa. CIA2's ur
; giver derfor en NMI, naar der ikke er sket noget i 15 sekunder (18 ved 50 Hz);
; saa opgives der med svaret 2.
.global kread, ksave, kstat, kname, klen, kdev, kbuf, kend, kpages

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
ksave:	lda #<save
	ldy #>save
	bne guard
kstat:	lda #<stat
	ldy #>stat
	bne guard
kread:	lda #<read
	ldy #>read
; koerer rutinen med uret slaaet til og turboen fra (seriebussen taaler den ikke;
; registrene laeses og skrives uden virkning, hvor de ikke findes)
guard:	sta 1f+1
	sty 1f+2
	tsx
	stx stack
	ldx #1
0:	lda 0xd030,x
	sta fast,x
	lda $0318,x
	sta vector,x
	lda #0
	sta 0xd030,x
	dex
	bpl 0b
	lda #<alarm
	sta $0318
	lda #>alarm
	sta $0319
	lda $dd0f		; alarmen: kl. 1:00:15,0. Timer B faar lov at loebe
	ora #$80
	sta $dd0f
	lda #$15
	jsr clock
	lda $dd0f
	and #$7f
	sta $dd0f
	jsr kick
	lda $dd0d		; alarmen kan have passet, mens den blev sat
	lda #$84
	sta $dd0d
1:	jsr 0xffff		; (adressen rettes)
leave:	tay
	lda #$7f
	sta $dd0d
	lda $dd0d
	ldx #1
2:	lda vector,x
	sta $0318,x
	lda fast,x
	sta 0xd030,x
	dex
	bpl 2b
	tya
	rts

alarm:	pha
	lda $dd0d
	and #4
	bne 1f			; ellers er det RESTORE-tasten
	pla
	rti
1:	ldx stack
	txs
	lda $dd00		; slip bussen, og glem de aabne filer
	and #$07
	sta $dd00
	ldx #0
	stx $94
	stx $98
	stx $99
	ldx #3
	stx $9a
	lda #2
	cli
	bne leave

kick:	lda #0			; uret tilbage til 1:00:00,0
clock:	ldx #1			; timen standser det, og tiendedelene starter det
	stx $dd0b
	ldx #0
	stx $dd0a
	sta $dd09
	stx $dd08
	rts

stack:	.byte 0
fast:	.byte 0, 0
vector:	.byte 0, 0

; SETNAM og SETLFS; A = sekundaeradresse
named:
	pha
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

; aabner til laesning, som named. C = drevet er der ikke
listen:	jsr named
	jsr $ffc0		; OPEN
	bcs 1f
	ldx #2
	jsr $ffc6		; CHKIN
	lda #0
	sta $90
1:	rts

read:
	lda #0
	jsr listen
	bcs nodrive
	jsr $ffa5		; loadadressen
	lda $90
	bmi nodrive
	bne missing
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
	txa
	pha
	jsr kick
	pla
	tax
	dex
	bne 1b
fail:	lda #3			; ogsaa: filen er for stor
	.byte 0x2c		; springer lda over
nodrive:
	lda #2
	.byte 0x2c
missing:
	lda #1
close:
	pha
	jsr $ffcc		; CLRCHN
	lda #2
	jsr $ffc3		; CLOSE
	pla
	rts
done:
	cmp #0x40		; EOF alene: alt er med
	bne fail
	iny
	sty kend
	lda put+2
	sta kend+1
	tya
	bne 2f
	inc kend+1
2:	lda #0
	beq close

save:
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
	bcs 1f
	lda $90
	and #0xbf
	beq 2f
1:	lda #1
2:	rts

stat:
	lda #0
	sta klen
	lda kbuf
	sta kptr
	lda kbuf+1
	sta kptr+1
	lda #15
	jsr listen
	bcs nodrive
	ldy #0
1:	jsr $ffa5
	ldx $90
	bmi 3f
	cmp #13
	beq 3f
	sta (kptr),y
	iny
	cpy #39
	bcs 3f
	txa
	beq 1b
3:	lda #0
	sta (kptr),y
	cpy #1
	rol			; A = 0: der kom noget
	eor #1
	jmp close
