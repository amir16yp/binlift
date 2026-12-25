; Atari Lynx: the second part of the loader, which the encrypted first one
; reads from the cartridge. Loads the program from page 1.
        .org $fb68
        lda #1
        jsr $fe00               ; the firmware selects the page
        ldx #0
        ldy #4
copy:   lda $fcb2
to:     sta $0200,x
        inx
        bne copy
        inc to+2
        dey
        bne copy
        jmp $0200
        .res $fbff-*
