/* Platformer ($8a8c, states_b.rs 0x22) og slutbilledet 0x7c (ti billeder).
 * v2e: trin tilbage. */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x22
    .word step22, enter22
    .byte 0x7c
    .word step7c, enter7c

.section ".text", "ax", @progbits
/* faar figuren evnen i 0x7c, staar den allerede klar til naeste trin */
enter22:
    ldx state
    stx from
    jsr load_anim
    lda #(-9 & 0xff)
    ldy #(-6 & 0xff)
    jsr hot
    lda #11
    sta v2e
    lda #0
    sta v2e+1
    lda from
    cmp #0x7c
    bne 1f
    lda #12
    sta v2e
    lda #0x15
    sta frame
1:  rts

enter7c:
    jsr load_anim
    lda #(-9 & 0xff)
    ldy #(-7 & 0xff)
    /* fald igennem */
/* A = hot_x til hoejre; til venstre er den Y */
hot:
    bit dir+1
    bpl 1f
    tya
1:  sta hot_x
    rts

step7c:
    jsr probe
    bne 1f
    jmp enter_fall
1:  inc frame
    lda frame
    cmp #10
    bcc 2f
    jmp enter_walk
2:  rts

step22:
    inc frame
    lda frame
    cmp #0x26
    bcc 1f
    lda v2e
    bne 2f
    dec v2e+1
2:  dec v2e
    lda v2e
    ora v2e+1
    bne 3f
    lda #0x7c
    jmp enter_state
3:  lda #0x16
    sta frame
1:  lda frame
    cmp #10
    bne 4f
    /* laeg trinet; en vaeg foran stopper */
    lda #(-4 & 0xff)
    ldy #(-10 & 0xff)
    jsr side
    ldy #(-8 & 0xff)
    jsr point
    jsr platform
    lda #6
    ldy #(-2 & 0xff)
    bne wall
4:  cmp #28
    bne 5f
    lda v2e+1
    bne 1f
    lda v2e
    cmp #4
    bcs 1f
    lda #0x10
    jsr snd
1:
    lda #(-5 & 0xff)
    ldy #(-9 & 0xff)
    jsr side
    ldy #(-6 & 0xff)
    jsr point
    jsr platform
    lda #5
    ldy #0
wall:
    jsr point_dir
    jsr solid_at
    beq 9f
    lda #0
    jmp enter_state
5:  cmp #14
    bne 6f
    jsr beside
    jmp up
6:  cmp #15
    bne 7f
    jmp up
7:  ldx #7
8:  cmp walks,x
    beq 10f
    dex
    bpl 8b
9:  rts
10: jsr beside
    /* fast jord i (x - venstre, y - 1)? */
    lda #0
    bit dir+1
    bpl 11f
    lda #0xff
11: ldy #(-1 & 0xff)
    jsr point
    jsr solid_at
    beq 9b
    lda #0x7c
    jmp enter_state

/* A = dx til hoejre, Y = dx til venstre: A efter retningen */
side:
    bit dir+1
    bpl 1f
    tya
1:  rts

platform:
    ldy #0
    lda #MASK_PLATFORM
    jmp queue_stamp

.section ".rodata", "a", @progbits
walks: .byte 16, 18, 19, 20, 29, 31, 33, 35

.section ".data", "aw", @progbits
from: .byte 0
