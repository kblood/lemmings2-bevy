; Egen lille melodi (stemme 1+2) og lydeffekter (stemme 3). Kaldes fra raster-afbrydelsen. Lavet ud fra ../src/sound.s.
.global music, sfx, music_on, note_len

.section .data.sound,"aw",@progbits
sfx:	.byte 0
music_on: .byte 1
note_len: .byte 9		; billeder pr. node (NTSC: 11)
tempo:	.byte 1
pos:	.byte 0
fxtime:	.byte 0
fxhi:	.byte 0
fxstep:	.byte 0
fxwave:	.byte 0
inited:	.byte 0

.section .text.sound,"ax",@progbits
music:  lda inited
        bne 2f
        inc inited
        ldx #24
        lda #0
1:   sta $d400,x
        dex
        bpl 1b
        lda #$0c
        sta $d418
        lda #$09        ; stemme 1: kort anslag
        sta $d405
        lda #$40
        sta $d406
        lda #$00
        sta $d402
        lda #$08
        sta $d403
        lda #$0a        ; stemme 2: bas
        sta $d40c
        lda #$50
        sta $d40d
        lda #$00
        sta $d413
        lda #$f4
        sta $d414
2:   jsr effect
        lda music_on
        beq 9f
        dec tempo
        bne 9f
        lda note_len
        sta tempo
        ldx pos
        lda mel_hi,x
        beq 3f
        lda #$40
        sta $d404
        lda mel_lo,x
        sta $d400
        lda mel_hi,x
        sta $d401
        lda #$41
        sta $d404
3:  lda bas_hi,x
        beq 4f
        lda #$10
        sta $d40b
        lda bas_lo,x
        sta $d407
        lda bas_hi,x
        sta $d408
        lda #$11
        sta $d40b
4:  inx
        txa
        and #31
        sta pos
9:  rts

effect: ldx sfx
        beq 5f
        lda #0
        sta sfx
        sta $d412
        lda fxlen-1,x
        sta fxtime
        lda fxfreq-1,x
        sta fxhi
        lda fxadd-1,x
        sta fxstep
        lda fxw-1,x
        sta fxwave
5:  lda fxtime
        beq 8f
        dec fxtime
        bne 6f
        lda fxwave
        and #$fe
        sta $d412
        rts
6:  lda fxhi
        clc
        adc fxstep
        sta fxhi
        sta $d40f
        lda fxwave
        sta $d412
8:   rts


.section .rodata.sound,"a",@progbits
; evne, hjemme, fald, vundet
fxlen:	.byte 6, 14, 18, 40
fxfreq:	.byte $20, $28, $18, $20
fxadd:	.byte $04, $03, $ff, $02
fxw:	.byte $11, $21, $81, $21
mel_lo:	.byte 237,0,69,218,206,0,218,69,19,0,237,0,69,0,0,0,206,0,17,218,38,0,218,17,206,0,218,19,69,0,0,0
mel_hi:	.byte 21,0,29,32,34,0,32,29,26,0,21,0,29,0,0,0,34,0,39,43,52,0,43,39,34,0,32,26,29,0,0,0
bas_lo:	.byte 81,0,247,0,81,0,247,0,133,0,196,0,81,0,247,0,180,0,10,0,180,0,10,0,133,0,196,0,81,0,81,0
bas_hi:	.byte 7,0,10,0,7,0,10,0,6,0,9,0,7,0,10,0,8,0,13,0,8,0,13,0,6,0,9,0,7,0,7,0
