/* lib/shot.s: variablerne (sv) og makroer til dem. De foerste 32 byte af sv
 * er arbejdskopien af en skudpost. Hentes med .include "lib/shot.inc". */
.equ S_X, 0
.equ S_Y, 2
.equ S_AX, 4        /* eller maalet */
.equ S_AY, 6
.equ S_VX, 8
.equ S_VY, 10
.equ S_CX, 12       /* taeller eller fortegn */
.equ S_CY, 14
.equ S_TX, 16       /* spidsen */
.equ S_TY, 18
.equ S_ERR, 20
.equ S_SPD, 22
.equ S_DIR, 24
.equ S_MOV, 26
.equ S_SHOWN, 28
.equ S_TYPE, 30

.equ TH_X, 32       /* kast: sted og fart */
.equ TH_Y, 34
.equ TH_VX, 36
.equ TH_VY, 38
.equ AR_X, 40       /* around: ind og ud */
.equ AR_Y, 42
.equ A_X, 44        /* angle: farten */
.equ A_Y, 46
.equ LX, 48         /* linjen: start/stedet, maal, sidste frie punkt */
.equ LY, 50
.equ LTX, 52
.equ LTY, 54
.equ LFX, 56
.equ LFY, 58
.equ L_DX, 60       /* skal ligge i raekke: dx dy, sx sy, lx ly, ltx lty */
.equ L_DY, 62
.equ L_SX, 64
.equ L_SY, 66
.equ L_LONG, 68
.equ L_SHORT, 70
.equ L_E, 72
.equ L_N, 74
.equ T0, 76
.equ T1, 78
.equ SV_SIZE, 80

/* sv[d] = / += / -= sv[s] (ord) */
.macro MOV d, s
    ldx #\d
    ldy #\s
    jsr mov16
.endm
.macro ADD d, s
    ldx #\d
    ldy #\s
    jsr add16
.endm
.macro SUB d, s
    ldx #\d
    ldy #\s
    jsr sub16
.endm
/* sv[d] += fortegnsbytes k */
.macro ADDI d, k
    ldx #\d
    lda #((\k) & 0xff)
    jsr adds
.endm
/* (t_x, t_y) = (sv[x], sv[y]) */
.macro PUT x, y
    ldx #\x
    ldy #\y
    jsr put_t
.endm

/* billednumre i REU_SHOTFRAMES (image.rs shots()) */
.equ IMG_SPEAR, 0       /* 32 retninger */
.equ IMG_ROPE, 32       /* 32 */
.equ IMG_SPINNER, 64    /* 16 */
.equ IMG_BALL, 80       /* 4 */
.equ IMG_UNPACKED, 84   /* rebkasterens udpakkede */
