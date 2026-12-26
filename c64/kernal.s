; KERNAL-hjælp til at loade en fil fra device 8. Ingen parametre ind og en byte ud,
; så der er ingen ABI-use: navnet og dets længde ligger i k_fname og k_flen, som
; C-koden skriver til. Navnet skal være sat op med SETLFS (logisk 1, device 8,
; sekundær 1 = PRG loades til den adresse der står i filhovedet).
        .global k_namload
        .section .text.k_namload,"ax",@progbits
k_namload:
        lda     #1                ; logisk fil 1
        ldx     #8                ; device 8
        ldy     #1                ; sekundær 1: LOAD ..,8,1
        jsr     $ffba             ; SETLFS
        lda     k_flen
        ldx     k_fname           ; X = lav byte af pointer
        ldy     k_fname+1         ; Y = høj byte
        jsr     $ffc3             ; SETNAM: A = længde, YX = pointer
        jsr     $ffdb             ; LOAD; carry sat ved fejl
        bcc     .lok
        lda     #1
        rts
.lok:   lda     #0
        rts