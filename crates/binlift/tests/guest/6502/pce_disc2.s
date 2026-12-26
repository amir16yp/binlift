; Code on a CD that shares its address with that of pce_disc1.s: $a5.
        .org $4000
        ldx #1
        jmp (table,x)
        nop
table:  .byte 0
        .word there
        .res 5
there:  lda #$a5
        rts
