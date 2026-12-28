/* Surfer (states_a.rs 0x26, enter.rs 0x26): venter paa vinden og drukner, naar
 * v2c's hoeje byte er talt ned. Uden viften staar den stille.
 * Ikke flyttet: viftens skub (wind_side, lib/wind.s i gruppe E), og dermed
 * grenen, hvor figuren flytter sig og hopper op paa en kant. */
.include "layout.inc"
.include "tribe.inc"

.section ".ovl.states", "a", @progbits
    .byte 0x26
    .word step26, enter26

.section ".text", "ax", @progbits
enter26:
    lda #0x26
    jsr load_anim
    ldx #0
    stx v28
    stx v28+1
    stx v2a
    stx v2a+1
    lda #0x2d
    sta v2c+1
    rts

step26:
    lda frame
    cmp #11
    bcs 1f
    inc frame
    rts
1:  dec v2c+1
    bne 2f
    lda #0x5d
    jmp enter_state
2:  inc frame
    lda frame
    cmp #0x14
    bne 3f
    lda #11
    sta frame
3:  rts
