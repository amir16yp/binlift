; Bank 0 of the F8 test, linked at $D000. Computes the colour of the lower
; half in decimal mode.
        .org $d000
        nop
        nop
        nop                     ; the switch in bank 1 ends here
        sed
        clc
        lda #$38
        adc #$48                ; $86
        cld
        sta $81
        jmp leave
        .org $dff0
leave:  bit $fff9               ; continues in bank 1 at $FFF3
        .org $dffc
        .word $d000, $d000
