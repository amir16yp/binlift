; SuperGrafx: the second video chip shows a red bar behind what the first one
; shows. That is how often the program has been started, which it saves, and the
; other four buttons of the controller.
status = $100
low = $102
high = $103
priority = $108
select = $10e
colour = $402
pad = $1000
mask = $1402
frame = $12
bits = $13
buttons = $14
        .org $e000
reset:
        sei
        csh
        cld
        lda #$ff
        tam #1                  ; hardware
        tax
        lda #$f8
        tam #2                  ; RAM
        txs
        lda #7
        sta mask
        stz $2000
        tii $2000,$2001,$1fff
        lda #$33                ; both chips everywhere
        sta priority
        sta priority+1
        cly
        bsr setup
        lda #1
        sta select
        ldy #$10
        bsr setup

        st0 #0                  ; the bar
        st1 #$40
        st2 #0
        st0 #2
        ldx #32
bar:    st1 #1
        st2 #$11
        dex
        bne bar
        stz select
        bra colours

; Set up the chip whose ports are at Y.
setup:  clx
next:   lda registers,x
        bmi clear
        sta status,y
        inx
        lda registers,x
        sta low,y
        inx
        lda registers,x
        sta high,y
        inx
        bra next
clear:  st0 #0
        st1 #0
        st2 #0
        st0 #2
        ldy #4
        clx
blank:  st1 #0
        st2 #1
        dex
        bne blank
        dey
        bne blank
        st0 #0
        st1 #$10
        st2 #$10
        st0 #2
        ldx #8
row:    st1 #$ff
        st2 #0
        dex
        bne row
        ldx #8
none:   st1 #0
        st2 #0
        dex
        bne none
        rts

colours: lda #1                 ; white
        sta colour
        stz colour+1
        lda #$ff
        sta colour+2
        lda #1
        sta colour+3
        lda #$11                ; red
        sta colour
        stz colour+1
        lda #$38
        sta colour+2
        stz colour+3

        lda #$f7                ; count in the memory for saved games
        tam #4
        lda #$80
        sta $1807
        inc $4010
        lda $4010
        ldy $1803
        inc $4010               ; locked again
        ldx #8
        bsr show
        stz mask
        cli

main:   lda frame
        beq main
        stz frame
        bsr scan
        bsr scan
        lda buttons
        ldx #16
        bsr show
        bra main

scan:   lda #1
        sta pad
        lda #3
        sta pad
        lda #1
        sta pad
        lda pad
        stz pad
        and #15
        bne done                ; directions
        lda pad
        and #15
        sta buttons
done:   rts

show:   sta bits
        txa
        ora #$40
        st0 #0
        sta low
        st2 #0
        st0 #2
        ldx #8
bit:    asl bits
        bcs one
        st1 #0
        st2 #1
        bra shown
one:    st1 #1
        st2 #1
shown:  dex
        bne bit
        rts

irq1:   pha
        lda status
        lda status+$10
        inc frame
        pla
        rti
other:  rti

registers:
        .byte 5, 0, 0
        .byte 7, 0, 0, 8, 0, 0
        .byte 9, 0, 0
        .byte 10, 2, 2, 11, 31, 3
        .byte 12, 2, 15, 13, 223, 0
        .byte 5, $88, 0, $ff
        .org $fff6
        .word other, irq1, other, other, reset
