; Bank 0 of the UxROM test, at $8000: sums a table of its own.
        .org $8000
        ldx #4
        lda #0
        clc
sum:    adc table-1,x
        dex
        bne sum
        rts
table:  .byte 1, 2, 4, $70      ; $77
        .org $bfff
        .byte 0
