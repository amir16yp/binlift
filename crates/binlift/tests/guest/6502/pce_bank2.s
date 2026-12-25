; Arithmetic on memory instead of A: $33.
        .org $8000
        lda #$31
        sta $10
        ldx #$10
        cla
        set
        ora #2
        beq wrong
        lda $10
wrong:  rts