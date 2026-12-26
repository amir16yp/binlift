; PC Engine: what a System Card does. Plays the music of the first track, and
; loads two programs from the disc that then take turns at the same address.
status = $100
low = $102
high = $103
colour = $402
mask = $1402
lines = $1800
data = $1801
control = $1802
stream = $1808
frame = $12
bits = $13
to = $14
length = $16
command = $20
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
        lda #$80
        tam #4                  ; memory of the drive at $4000
        lda #$68
        tam #8                  ; and of the Super System Card at $6000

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
        lda #1                  ; colour 1 is white
        sta colour
        stz colour+1
        lda #$ff
        sta colour+2
        lda #1
        sta colour+3

        tii read,$2020,6
        lda #227
        ldx #$60
        jsr load
        lda #228
        ldx #$68
        jsr load
        tii play,$2020,10
        jsr music
        tii repeat,$2020,10
        jsr music
        stz mask
        cli

main:   lda frame
        beq main
        stz frame
        tii $6000,$4000,2048
        jsr $4000
        ldx #8
        bsr show
        tii $6800,$4000,2048
        jsr $4000
        ldx #16
        bsr show
        bra main

; Show the bits of A as tiles in row 2 from column X on.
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

; Read sector A to page X.
load:   sta command+3
        stx to+1
        stz to
        lda #6
        jsr send
data1:  lda lines
        and #$f8
        cmp #$c8
        bne data1
        cly
        ldx #8
byte:   lda stream
        sta (to),y
        iny
        bne byte
        inc to+1
        dex
        bne byte
        bra finish

music:  lda #10
        bsr send
finish: lda lines               ; status, and then a message
        and #$f8
        cmp #$d8
        bne finish
        bsr accept
last:   lda lines
        and #$f8
        cmp #$f8
        bne last
accept: lda #$80
        sta control
busy:   lda lines
        and #$40
        bne busy
        stz control
        rts

; Send a command of A bytes.
send:   sta length
        stz lines
        clx
ready:  lda lines
        and #$f8
        cmp #$d0
        bne ready
        lda command,x
        sta data
        bsr accept
        inx
        cpx length
        bne ready
        rts

irq1:   pha
        lda status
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
tile:   .byte $ff, 0, $ff, 0, $ff, 0, $ff, 0, $ff, 0, $ff, 0, $ff, 0, $ff, 0
        .res 16
read:   .byte 8, 0, 0, 0, 1, 0
play:   .byte $d8, 1, 1, 0, 0, 0, 0, 0, 0, $80
repeat: .byte $d9, 1, 2, 0, 0, 0, 0, 0, 0, $80
        .org $fff6
        .word other, irq1, other, other, reset
