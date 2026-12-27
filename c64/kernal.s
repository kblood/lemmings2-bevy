; KERNAL-hjælp til at loade en fil fra device 8. Ingen parametre ind og en byte ud,
; så der er ingen ABI-use: navnet og dets længde ligger i k_fname og k_flen, som
; C-koden skriver til. Navnet skal være sat op med SETLFS (logisk 1, device 8,
; sekundær 1 = PRG loades til den adresse der står i filhovedet).
        .global k_namload, k_chrv
        ; k_chrv er et nulside-celle-symbol, saa lda k_chrv bliver lda $80,
        ; og C-koden skriver til cellen via en peger (PLAN-C64 runde 28).
        k_chrv = $0080
        .section .text.k_namload,"ax",@progbits
k_namload:
        lda     #1                ; logisk fil 1
        ldx     #8                ; device 8
        ldy     #1                ; sekundær 1: LOAD ..,8,1
        jsr     $ffba             ; SETLFS
        lda     k_flen
        ldx     #<k_fname         ; X = lav byte af filnavnsadresse
        ldy     #>k_fname         ; Y = høj byte
        jsr     $ffbd             ; SETNAM: A = længde, YX = pointer
        lda     #0                ; A=0: load (A<>0 er verify, og så skrives intet)
        jsr     $ffd5             ; LOAD; carry sat ved fejl
        bcc     .lok
        lda     #1
        rts
.lok:   lda     #0
        rts; k_diropen: åbn kommandokanalen (15,8,15), så CHRIN kan læse drevets filliste
        .global k_diropen
        .section .text.k_diropen,"ax",@progbits
k_diropen:
        lda     #15
        ldx     #8
        ldy     #15
        jsr     $ffba
        rts
; k_chrin: læn én byte fra det åbne kanal; returnerer den i A
        .global k_chrin
        .section .text.k_chrin,"ax",@progbits
k_chrin:
        jsr     $ffcf             ; CHRIN
        rts
; k_chrou: skriv A til skærmen via KERNAL (CHROUT); parameter i A via k_chrv
        .global k_chrou
        .section .text.k_chrou,"ax",@progbits
k_chrou:
        lda     k_chrv
        jsr     $ffcc
        rts
; k_readst: KERNAL's READST: status for det seneste I/O-kald
        .global k_readst
        .section .text.k_readst,"ax",@progbits
k_readst:
        jsr     $ffe4
        rts
