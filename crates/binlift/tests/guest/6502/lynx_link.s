; Atari Lynx: shows which buttons are held on the console at the other end of
; the cable.
frame = $10
bits = $11
sent = $12
screen = $c000
        .org $0400
        sei
        cld
        ldx #$ff
        txs
        lda #$0c                ; memory instead of the firmware
        sta $fff9
        lda #<irq
        sta $fffe
        lda #>irq
        sta $ffff
        lda #15                 ; pen 1 is white
        sta $fda1
        lda #$ff
        sta $fdb1
        lda #<screen
        sta $fd94
        lda #>screen
        sta $fd95
        lda #9
        sta $fd92
        lda #158
        sta $fd00
        lda #$18
        sta $fd01
        lda #104
        sta $fd08
        lda #$9f
        sta $fd09
        lda #1                  ; 62500 bits per second
        sta $fd10
        lda #$18
        sta $fd11
        lda #$49                ; interrupt when something arrives
        sta $fd8c
        cli

main:   lda frame
        beq main
        stz frame
        lda $fcb0
        beq main
        sta sent
        tay                     ; not both at once: there is only one wire
wait:   dex
        bne wait
        dey
        bne wait
        sta $fd8d
        bra main

irq:    pha
        phx
        phy
        lda $fd81
        sta $fd80
        bit #4
        beq serial
        inc frame
serial: bit #$10
        beq done
        lda $fd8d
        cmp sent                ; we hear ourselves
        beq done
        sta bits
        ldx #8
        ldy #0
next:   lda #0
        asl bits
        bcc zero
        lda #$11
zero:   sta screen+800,y
        iny
        dex
        bne next
done:   ply
        plx
        pla
        rti
