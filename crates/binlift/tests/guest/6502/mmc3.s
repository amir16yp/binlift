; MMC3: 32K in 8K banks. A scanline interrupt changes the backdrop.
        .org $8000
        .byte "bank 0"
        .org $a000
        lda #$2a                ; bank 1, called from bank 3
        jmp done                ; tells which window the bank is for
done:   rts
        .org $c000
        .byte "bank 2"
        .org $e000
reset:  sei
        cld
        ldx #$ff
        txs
        lda #$40
        sta $4017
        lda #0
        sta $2000
        sta $2001
        lda #$10                ; a sample from bank 3, over and over
        sta $4015
        lda #$4f
        sta $4010
        lda #$80                ; at $E000
        sta $4012
        lda #1
        sta $4013
        lda #0
        sta $4015
        lda #$10
        sta $4015
        lda #7                  ; bank 1 at $A000
        sta $8000
        lda #1
        sta $8001
warm1:  bit $2002
        bpl warm1
warm2:  bit $2002
        bpl warm2
        jsr $a000
        sta $10
        lda #$90                ; sprites and background apart
        sta $2000
        lda #$1e
        sta $2001
        cli
main:   jmp main

nmi:    pha
        lda #$3f
        sta $2006
        lda #0
        sta $2006
        lda #$01
        sta $2007
        lda #0
        sta $2006
        sta $2006
        sta $2005
        sta $2005
        lda #$1e                ; the interrupt turned it off
        sta $2001
        lda #99                 ; interrupt after 100 lines
        sta $c000
        sta $c001
        sta $e000
        sta $e001
        pla
        rti

irq:    pha
        sta $e000
        lda #0
        sta $2001
        lda #$3f
        sta $2006
        lda #0
        sta $2006
        lda $10
        sta $2007
        pla
        rti
        .org $fffa
        .word nmi, reset, irq
