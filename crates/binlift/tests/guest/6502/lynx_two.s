; The other one: $a5.
        .org $4000
        ldx #5
        lda #$a0
loop:   inc
        dex
        bne loop
        rts
        .res $4400-*
