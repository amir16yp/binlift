; Bank 1: the same entry point, but it calls back into the fixed bank.
        .org $8000
        lda #$0f
        jsr $ffe0               ; "helper" in nes_main.s
        rts
        .org $bfff
        .byte 0
