; PC Engine: the first bank, which is always at $E000. The video chip is used
; through a mirror, as its first address looks like one in the zero page.
status = $100
low = $102
high = $103
colour = $402
sound = $800
timer = $c00
pad = $1000
mask = $1402
ack = $1403
flags = $12
buttons = $13
ticks = $15
        .org $e000
reset:  sei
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

        clx                     ; video registers
next:   lda registers,x
        bmi clear
        sta status
        inx
        lda registers,x
        sta low
        inx
        lda registers,x
        sta high
        inx
        bra next

clear:  st0 #0                  ; the map: tile $100 everywhere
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
        st0 #0                  ; tile $101
        st1 #$10
        st2 #$10
        st0 #2
        tia tile,low,32
        st0 #0                  ; a sprite pattern
        st1 #0
        st2 #$14
        st0 #2
        ldx #16
solid:  st1 #$ff
        st2 #$ff
        dex
        bne solid
        st0 #0
        st1 #0
        st2 #$7f
        st0 #2
        tia sprite,low,8

        st0 #0                  ; column 5
        st1 #5
        st2 #0
        st0 #5
        st2 #8                  ; in steps of 32
        st0 #2
        ldx #32
column: st1 #1
        st2 #$11
        dex
        bne column
        st0 #5
        st2 #0

        lda #$11                ; colours
        sta colour
        stz colour+1
        lda #$ff
        sta colour+2
        lda #1
        sta colour+3
        lda #$21
        sta colour
        lda #1
        sta colour+1
        lda #$38
        sta colour+2
        stz colour+3

        lda #1                  ; two banks in the same window
        tam #$10
        jsr $8000
        ldx #8
        bsr show
        lda #2
        tam #$10
        jsr $8000
        ldx #16
        bsr show
        smb0 $11
        smb2 $11
        smb5 $11
        smb7 $11
        lda $11
        ldx #24
        bsr show

        stz sound               ; 440.4 Hz
        lda #$ff
        sta sound+1
        sta sound+5
        lda #254
        sta sound+2
        stz sound+3
        ldx #32
        cla
wave:   sta sound+6
        cpx #17
        bne same
        lda #31
same:   dex
        bne wave
        lda #$9f
        sta sound+4

        lda #6                  ; 999 Hz
        sta timer
        lda #1
        sta timer+1
        stz mask
        cli
main:   bra main

; Show the bits of A as tiles in row 2 from column X on.
show:   pha
        txa
        ora #$40
        st0 #0
        sta low
        st2 #0
        st0 #2
        pla
        ldx #8
bits:   asl
        bcs one
        st1 #0
        st2 #1
        bra shown
one:    st1 #1
        st2 #$11
shown:  dex
        bne bits
        rts

irq1:   pha
        lda status
        sta flags
        bbr2 flags,blanked
        st0 #7                  ; scroll the rest
        st1 #4
        st2 #0
blanked: bbr5 flags,out
        st0 #7
        st1 #0
        st2 #0
        lda #1
        sta pad
        lda #3
        sta pad
        lda #1
        sta pad
        stz pad
        lda pad
        sta buttons
        lda #1                  ; the second controller
        sta pad
        stz pad
        lda pad
        sta buttons+1
        bbs0 buttons,second
        lda #140+32
        bsr move
second: bbs0 buttons+1,out
        lda #180+32
        bsr move
out:    pla
irq2:   rti

move:   st0 #0
        st1 #1
        st2 #$7f
        st0 #2
        sta low
        st2 #0
        rts

tiq:    pha
        sta ack
        inc ticks
        lda ticks
        cmp #100
        bne early
        stz colour              ; the border turns green
        lda #1
        sta colour+1
        lda #$c0
        sta colour+2
        lda #1
        sta colour+3
early:  pla
        rti

registers:
        .byte 5, 0, 0
        .byte 6, $40+100, 0
        .byte 7, 0, 0, 8, 0, 0
        .byte 9, 0, 0
        .byte 10, 2, 2, 11, 31, 3
        .byte 12, 2, 15, 13, 223, 0
        .byte 15, $10, 0
        .byte 19, 0, $7f
        .byte 5, $cc, 0, $ff
tile:   .byte $ff, 0, $ff, 0, $ff, 0, $ff, 0, $ff, 0, $ff, 0, $ff, 0, $ff, 0
        .res 16
sprite: .word 50+64, 100+32, $a0, $82
        .org $fff6
        .word irq2, irq1, tiq, irq2, reset