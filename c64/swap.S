; Kernen og menuerne deler RAM fra KERN til $8800 (link.ld). Ved start, foer bss
; nulstilles, gemmes begge billeder i REU'en; swap_front og swap_kernel henter det,
; der skal bruges. Forbliver i programmet.
.include "layout.inc"

.equ REU_SWAP_KERN,  0x5e0000
.equ REU_SWAP_FRONT, 0x5e8000
.equ REU_SWAP_LOAD,  0x5ec000
.equ REU_SWAP_HIGH,  0x5ed000
.equ REU_SWAP_FX,    0x5ee000

.global swap_front, swap_kernel, loader_in, fx_draw

; .init.050 koeres foer stak og bss (.init.100 og frem)
.section .init.050,"ax",@progbits
	jsr swap_save

; reu_transfer(cmd, c64, reu, len)
.macro swap cmd, c64, reu, len
	lda #<(\c64)
	sta reu_c64
	lda #>(\c64)
	sta reu_c64+1
	lda #<(\reu)
	sta reu_addr
	lda #>(\reu)
	sta reu_addr+1
	lda #((\reu) >> 16)
	sta reu_addr+2
	lda #<(\len)
	sta reu_len
	lda #>(\len)
	sta reu_len+1
	lda #\cmd
	sta reu_cmd
	jsr reu_transfer
.endm

.section .text.swap,"ax",@progbits
swap_save:
	lda #0
	sta 0xDF0A		; begge adresser taeller op (reu.s roerer den ikke)
#ifdef AUTOTEST
	; autoplay koerer uden menuer og med kun 512 KB REU: intet at gemme
	swap 0x91, swap_probe, 0x7f040, 1
	lda swap_probe
	cmp #1
	bne 2f			; for langt til en betinget gren
	rts
2:
#endif
	lda $01			; billedet kan naa ind under BASIC
	pha
	and #$f8
	ora #$36
	sta $01
	swap 0x90, KERN, REU_SWAP_KERN, __kern_size
	swap 0x90, __front_load, REU_SWAP_FRONT, __front_size
	swap 0x90, __load_load, REU_SWAP_LOAD, __load_size
	swap 0x90, __high_load, REU_SWAP_HIGH, __high_size
	swap 0x90, __fx_load, REU_SWAP_FX, __fx_size
	pla
	sta $01
1:	rts

; indlaeseren (load.c) paa $9000 og $C800: hent den, foer den kaldes. Overlayene
; og introens afspiller bruger de samme omraader.
loader_in:
	swap 0x91, 0x9000, REU_SWAP_LOAD, __load_size
	swap 0x91, 0xc800, REU_SWAP_HIGH, __high_size
	rts

; effekterne (fx.c) deler adresser med kernen: hent dem, koer dem, gem det, de
; husker, og hent kernen tilbage (kernen skriver aldrig i sin egen kode)
fx_draw:
	jsr fx_all
	ldx #>REU_SWAP_FX
	lda #0x91
	jsr fx_dma
	jsr fx_main
	lda #<__fx_state
	sta reu_len
	lda #>__fx_state
	sta reu_len+1
	ldx #>REU_SWAP_FX
	lda #0x90
	jsr fx_dma
	jsr fx_all
	ldx #>REU_SWAP_KERN
	lda #0x91
	; A = kommandoen, X = REU-siden i bank $5e; reu_len er sat
fx_dma:
	stx reu_addr+1
	pha
	lda #0
	sta reu_c64
	sta reu_addr
	lda #>KERN
	sta reu_c64+1
	lda #(REU_SWAP_FX >> 16)
	sta reu_addr+2
	pla
	sta reu_cmd
	jmp reu_transfer
fx_all:
	lda #<__fx_size
	sta reu_len
	lda #>__fx_size
	sta reu_len+1
	rts

swap_front:
	lda front_in
	bne 1f
	inc front_in
	swap 0x91, KERN, REU_SWAP_FRONT, __front_size
1:	rts

swap_kernel:
	lda front_in
	beq 1f
	dec front_in
	swap 0x91, KERN, REU_SWAP_KERN, __kern_size
1:	rts

.section .data.swap,"aw",@progbits
front_in:	.byte 0		; prg'en begynder med kernen
#ifdef AUTOTEST
swap_probe:	.byte 0
#endif
