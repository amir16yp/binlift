; Atari 7800: a sprite, characters, and a display list interrupt.
backgrnd = $20
wsync = $24
dpph = $2c
dppl = $30
charbase = $34
ctrl = $3c
        .org $c000
reset:  sei
        cld
        lda #$07
        sta $01
        lda #$7f
        sta ctrl
        ldx #$ff
        txs
        lda #4                  ; 490.6 Hz
        sta $15
        lda #31
        sta $17
        lda #15
        sta $19
        lda #$46                ; palette 0
        sta $21
        lda #$1a                ; palette 1
        sta $26
        lda #$e0
        sta charbase
vblank: bit $28
        bpl vblank
        lda #>zones
        sta dpph
        lda #<zones
        sta dppl
        lda #$40
        sta ctrl
main:   bit $28                 ; wait for the end of the picture
        bmi main
picture: bit $28
        bpl picture
        lda #0
        sta backgrnd
        lda $08                 ; the right button changes the sprite
        ora $0a                 ; of either player
        bpl main
        lda #$c6
        sta $21
        jmp main

nmi:    pha
        lda #$84
        sta wsync
        sta backgrnd
        pla
irq:    rti

; Zones of 8 lines: 4 empty, one of each kind, an interrupt, the rest empty.
zones:  .byte 7, >none, <none, 7, >none, <none, 7, >none, <none, 7, >none, <none
        .byte 7, >sprite, <sprite
        .byte 7, >chars, <chars
        .byte $87, >none, <none
        .byte 7, >none, <none, 7, >none, <none, 7, >none, <none, 7, >none, <none
        .byte 7, >none, <none, 7, >none, <none, 7, >none, <none, 7, >none, <none
        .byte 7, >none, <none, 7, >none, <none, 7, >none, <none, 7, >none, <none
        .byte 7, >none, <none, 7, >none, <none, 7, >none, <none, 7, >none, <none
        .byte 7, >none, <none, 7, >none, <none, 7, >none, <none, 7, >none, <none
        .byte 7, >none, <none, 7, >none, <none, 7, >none, <none, 7, >none, <none
        .byte 7, >none, <none, 7, >none, <none, 7, >none, <none, 7, >none, <none
sprite: .byte $00, $1e, $e0, 40         ; two bytes at 40
none:   .byte 0, 0
chars:  .byte <map, $60, >map, $3d, 80  ; three characters, palette 1, at 80
        .byte 0, 0
map:    .byte $10, 0, $10

; Line n of the graphics is in page $E0 + n, upside down.
        .org $e000
        .byte $55, $55
        .org $e010
        .byte $aa
        .org $e100
        .byte $55, $55
        .org $e110
        .byte $aa
        .org $e700
        .byte $40, $01
        .org $fff8
        .byte $ff, $c7
        .word nmi, reset, irq
