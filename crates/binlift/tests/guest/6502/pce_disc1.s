; Code on a CD that shares its address with that of pce_disc2.s: $33.
        .org $4000
        lda #$30
        jsr add
        rts
add:    clc
        adc #3
        rts
