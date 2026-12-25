; Code that shares its address with that of lynx_two.s: $33.
        .org $4000
        lda #$30
        jsr add
        rts
add:    clc
        adc #3
        rts
        .res $4400-*
