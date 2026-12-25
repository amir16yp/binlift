; Atari Lynx: a program that is sent to memory as a whole.
frame = $10
ticks = $11
bits = $12
screen = $c000
        .org $0400
reset:  sei
        cld
        ldx #$ff
        txs
        lda #$0c                ; memory instead of the firmware
        sta $fff9
        lda #<irq
        sta $fffe
        lda #>irq
        sta $ffff
        ldx #31
colour: lda palette,x
        sta $fda0,x
        dex
        bpl colour
        stz $fd94               ; display
        lda #>screen
        sta $fd95
        lda #9
        sta $fd92
        lda #158                ; 105 lines of 159 microseconds
        sta $fd00
        lda #$18
        sta $fd01
        lda #104
        sta $fd08
        lda #$9f
        sta $fd09

        lda #$80                ; -3 * 7 = -21
        sta $fc92
        lda #$fd
        sta $fc52
        lda #$ff
        sta $fc53
        lda #7
        sta $fc54
        stz $fc55
        lda $fc60
        ldy #0
        jsr show
        stz $fc92               ; 1000 / 7 = 142
        lda #7
        sta $fc56
        lda #$e8
        sta $fc60
        lda #3
        sta $fc61
        stz $fc62
        stz $fc63
        lda $fc52
        ldy #16
        jsr show
        ldx #2                  ; a table in memory
        jsr choose
        ldy #32
        jsr show

        ldx #79                 ; a line for the timer to colour
        lda #$44
line:   sta screen+7200,x          ; line 90
        dex
        bpl line

        stz $fd50               ; 440.1 Hz
        lda #100
        sta $fd20
        lda #1
        sta $fd21
        stz $fd23
        stz $fd27
        lda #141
        sta $fd24
        lda #$1b
        sta $fd25

        lda #249                ; 1000 Hz
        sta $fd04
        lda #$9a
        sta $fd05

        lda #>screen            ; sprites
        stz $fc08
        sta $fc09
        stz $fc0a
        lda #$a0
        sta $fc0b
        stz $fc04
        stz $fc06
        lda #$7f
        sta $fc28
        sta $fc2a
        lda #23                 ; the byte after each sprite
        sta $fc24
        cli

main:   lda frame
        beq main
        stz frame
        ldx #40
        lda $fcb0
        and #$10
        beq stay
        ldx #80
stay:   stx player+7
        lda #<erase
        sta $fc10
        lda #>erase
        sta $fc11
        lda #1
        sta $fc91
        stz $fd90
wait:   stz $fd91
        lda $fc92
        lsr
        bcs wait
        lda player+23           ; what it hit
        beq main
        lda #15                 ; blue and green
        sta $fda3
        bra main

choose: jmp (table,x)
table:  .word one, two
one:    lda #1
        rts
two:    lda #$a5
        rts

; Show the bits of A in line 10 from byte Y on.
show:   sta bits
        ldx #8
next:   asl bits
        bcc zero
        lda #$11
        sta screen+800,y
zero:   iny
        dex
        bne next
        rts

irq:    pha
        lda $fd81
        sta $fd80
        bit #4
        beq timer
        inc frame
timer:  bit #2
        beq done
        inc ticks
        lda ticks
        cmp #100
        bne done
        lda #15
        sta $fda4
done:   pla
        rti

palette: .byte 0, 15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
        .byte 0, $ff, $0f, $f0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0

; Control, collision number, next, data, position, size, pens, collision.
erase:  .byte $00, $90, 0       ; 32 lines of nothing
        .word wall, empty, 0, 40, $1400, $2000
        .byte $00, 0, 0, 0, 0, 0, 0, 0, 0
wall:   .byte $04, $90, 1
        .word player, solid, 84, 44, $0100, $0200
        .byte $03, 0, 0, 0, 0, 0, 0, 0, 0
player: .byte $04, $90, 2
        .word 0, solid, 40, 44, $0200, $0200
        .byte $02, 0, 0, 0, 0, 0, 0, 0, 0
empty:  .byte 3, 0, 0, 0
solid:  .byte 3, $ff, 0, 3, $ff, 0, 3, $ff, 0, 3, $ff, 0
        .byte 3, $ff, 0, 3, $ff, 0, 3, $ff, 0, 3, $ff, 0, 0
