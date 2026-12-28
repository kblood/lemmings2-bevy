/* Laser blaster ($5e86, states_a.rs 0x17). v28 = trinnet 0-15 (hvert 16. trin
 * maales straalen op igen), v2a = dens laengde i felter a 8 punkter, -1 foer
 * foerste maaling. Straalen graves med et stempel (maske 10) pr. felt. */
.include "layout.inc"
.include "tribe.inc"

.equ BEAM_MAX, 12

.section ".ovl.states", "a", @progbits
    .byte 0x17
    .word step17, enter17

.section ".text", "ax", @progbits
enter17:
    jsr load_anim
    lda #0
    sta v28
    sta v28+1
    lda #0xff
    sta v2a
    sta v2a+1
    rts

step17:
    inc frame
    lda frame
    and #1
    sta frame
    lda #0
    sta frame+1
    jsr probe
    bne 1f
    lda #0x40
    jmp enter_state
1:  lda #2                  /* straalen: x + hot_x + 2*dir */
    bit dir+1
    bpl 2f
    lda #(-2 & 0xff)
2:  clc
    adc hot_x
    sta beam_dx
    lda #0
    sta beam_n
    lda v28
    ora v28+1
    bne shoot
count:                      /* frie felter opad, hoejst 12 */
    lda #3
    sta beam_k
3:  jsr beam_row
    ldx beam_k
    clc
    adc probe_dy,x
    tay
    lda beam_dx
    clc
    adc probe_dx,x
    jsr point
    jsr solid_at
    bne counted
    dec beam_k
    bpl 3b
    inc beam_n
    jsr beam_row
    tay
    lda #0
    jsr point
    lda t_y+1               /* over banen: feltet foer er det sidste */
    bpl 4f
    dec beam_n
    jmp counted
4:  lda beam_n
    cmp #BEAM_MAX
    bne count
counted:
    lda v2a+1               /* samme laengde som sidst: faerdig */
    bne 5f
    lda v2a
    cmp beam_n
    bne 5f
    jmp enter_walk
5:  lda beam_n
    sta v2a
    lda #0
    sta v2a+1
    sta beam_n
shoot:
    inc v28
    lda v28
    and #15
    sta v28
    lda #0
    sta v28+1
6:  jsr beam_row
    tay
    lda beam_dx
    jsr point
    lda #10
    ldy #0
    jsr queue_stamp
    lda beam_n
    cmp v2a
    beq 7f
    inc beam_n
    bne 6b
7:  rts

/* A = dy til felt nr. beam_n: -17 - 8n */
beam_row:
    lda beam_n
    asl
    asl
    asl
    eor #0xff
    sec
    sbc #16
    rts

.section ".data", "aw", @progbits
probe_dx: .byte 6, 9, 9, 6
probe_dy: .byte 0, 0, 7, 7
beam_dx: .byte 0
beam_n: .byte 0
beam_k: .byte 0
