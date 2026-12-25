; Atari 5200: text, a display list interrupt, a player, and the firmware.
        .org $a000
start:  lda #<list
        sta $05
        lda #>list
        sta $06
        lda #<frame
        ldx #>frame
        sta $0204
        stx $0205
        lda #<split
        ldx #>split
        sta $0206
        stx $0207
        lda #<key
        ldx #>key
        sta $020a
        stx $020b
        lda #$46                ; player 0
        sta $08
        lda #$0e                ; text brightness, and its background
        sta $0d
        lda #$94
        sta $0e
        lda #0
        sta $10
        lda #$ff
        sta $c00d
        lda #100
        sta $c000
        lda #1
        sta $c01b
        lda #63                 ; 499.4 Hz
        sta $e800
        lda #$af
        sta $e801
        lda #0
        sta $e808
        lda #$c0
        sta $d40e
main:   jmp main

frame:  lda $c011               ; the trigger of player 2 selects their keypad
        lsr
        bcs first
        lda #5
        sta $c01f
first:  lda $11                 ; move by the stick
        lsr
        clc
        adc #43
        sta $c000
        jmp $fcb2

split:  pha
        lda #$c6
        sta $d40a
        sta $c01a
        pla
        rti

key:    cmp #$0c                ; START
        bne other
        lda #$1a
        sta $08
other:  jmp $fcb2

list:   .byte $70, $70, $70, $42
        .word text
        .byte $82, $02, $41
        .word list
text:   .byte 40, 41            ; "HI"
        .res 118
        .org $bffc
        .byte 0, 0
        .word start
