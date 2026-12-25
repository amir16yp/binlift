; A jump table, and decimal arithmetic: $77.
        .org $8000
        ldx #2
        jmp (table,x)
table:  .word one, two
one:    cla
        rts
two:    sed
        clc
        lda #$38
        adc #$39
        cld
        rts