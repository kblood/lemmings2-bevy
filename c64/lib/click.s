/* Musens klik paa et objekt (objects.rs touch_object): cellen under musen i
 * forrige trin (kmouse_px/py). C sat, hvis den har en link, der kan klikkes:
 * A = linkens art, click_obj = postens plads fra OBJECTS. Et nyt tryk naar ikke
 * hertil, naar nogen sigter, sigtet er laast, eller det ramte en figur (pc
 * game.rs click); holdes knappen, goer det i naeste trin. */
.include "layout.inc"
.include "tribe.inc"

.equ REU_LINKS, 0x41000
.equ OBJ_BASE, 0xa8fc

.section ".data", "aw", @progbits
.globl click_obj
click_obj: .word 0
lrec: .space 6, 0

.section ".text", "ax", @progbits
.globl click_link
click_link:
    lda kmouse_click
    beq 2f
    lda kmouse_keys
    and #MOUSE_TAKEN
    ora aim_lock
    bne 9f
    lda aiming
    cmp #0xff
    bne 9f
2:  ldx #1
1:  lda kmouse_px,x
    sta t_x,x
    lda kmouse_py,x
    sta t_y,x
    dex
    bpl 1b
    jsr cell_fetch
    lda cell_buf+1
    and #0x18
    cmp #0x18
    bne 9f
    jsr cell_link
    sta lrec             /* * 6 (op til 378) */
    asl
    adc lrec
    asl
    sta reu_addr
    lda #0
    rol
    adc #>REU_LINKS
    sta reu_addr+1
    lda #(REU_LINKS >> 16)
    sta reu_addr+2
    lda #<lrec
    sta reu_c64
    lda #>lrec
    sta reu_c64+1
    lda #6
    sta reu_len
    lda #0
    sta reu_len+1
    lda #0x91
    sta reu_cmd
    jsr reu_transfer
    lda lrec
    ora lrec+1
    ora lrec+2
    ora lrec+3
    beq 9f
    sec
    lda lrec+2
    sbc #<OBJ_BASE
    sta click_obj
    lda lrec+3
    sbc #>OBJ_BASE
    sta click_obj+1
    lda lrec+4
    sec
    rts
9:  clc
    rts
