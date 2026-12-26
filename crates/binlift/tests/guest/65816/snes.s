; A Super Nintendo program for the end-to-end test: a LoROM of 32K with 2K of
; save memory. The picture shows results as rows of squares, one per bit.

frames = $10
ram_code = $1000
map = $0400

.org $8000
reset:
    sei
    clc
    xce                 ; native mode
    rep #$10
    .i16
    ldx #$1fff
    txs
    lda #$8f
    sta $2100           ; blank while setting up
    stz frames
    stz $420c

; Clear VRAM with a DMA from one byte.
    lda #$80
    sta $2115
    ldx #$0000
    stx $2116
    lda #$09            ; two registers, fixed source
    sta $4300
    lda #$18
    sta $4301
    ldx #zero
    stx $4302
    stz $4304
    ldx #$0000          ; all 64K
    stx $4305
    lda #$01
    sta $420b

; Tile 1 of the background and tile 0 of the sprites are solid.
    ldx #$1010
    stx $2116
    lda #$01
    sta $4300
    ldx #solid
    stx $4302
    ldx #32
    stx $4305
    lda #$01
    sta $420b
    ldx #$2000
    stx $2116
    ldx #solid
    stx $4302
    ldx #32
    stx $4305
    lda #$01
    sta $420b

; Colours.
    stz $2121
    stz $2122           ; 0: dark blue
    lda #$40
    sta $2122
    lda #$ff            ; 1: white
    sta $2122
    lda #$7f
    sta $2122
    lda #129
    sta $2121
    lda #$1f            ; the sprite: red
    sta $2122
    stz $2122

; All sprites out of sight.
    stz $2102
    stz $2103
    ldx #$0080
sprites:
    lda #$f0
    sta $2104
    sta $2104
    stz $2104
    stz $2104
    dex
    bne sprites
    ldx #$0020
high:
    stz $2104
    dex
    bne high

    lda #$01            ; mode 1
    sta $2105
    lda #$04            ; map at $0400
    sta $2107
    lda #$01            ; tiles at $1000
    sta $210b
    lda #$ff            ; scrolled up a line, to start at the top
    sta $210e
    sta $210e
    lda #$01            ; sprite tiles at $2000
    sta $2101
    lda #$11            ; BG1 and sprites
    sta $212c

; 0: the hardware multiplies.
    lda #12
    sta $4202
    lda #11
    sta $4203
    nop
    nop
    nop
    lda $4216
    ldx #map+64
    jsr show

; 1: a subroutine that returns with a wide accumulator.
    jsr widen
    .a16
    lda #$5a00
    xba
    sep #$20
    .a8
    ldx #map+96
    jsr show

; 2: a jump table.
    ldx #$0002
    jsr (table,x)
    ldx #map+128
    jsr show

; 3: decimal arithmetic.
    sed
    lda #$19
    clc
    adc #$28
    cld
    ldx #map+160
    jsr show

; 4: a block move.
    rep #$30
    .a16
    ldx #pattern
    ldy #$0200
    lda #3
    mvn $00,$7e
    sep #$20
    .a8
    phk
    plb
    lda $7e0203
    ldx #map+192
    jsr show

; 5: code copied to RAM, which cannot be lifted.
    rep #$30
    .a16
    ldx #routine
    ldy #ram_code
    lda #routine_end-routine-1
    mvn $00,$7e
    sep #$20
    .a8
    phk
    plb
    lda #$41
    jsl $7e1000
    ldx #map+224
    jsr show

; 6: a counter in the save memory.
    lda $700000
    inc a
    sta $700000
    ldx #map+256
    jsr show

    jsr sound

; Dim from line 200 on, by HDMA.
    stz $4310           ; one register
    stz $4311           ; $2100
    ldx #dim
    stx $4312
    stz $4314
    lda #$02
    sta $420c

    lda #150            ; an interrupt at line 150
    sta $4209
    stz $420a
    lda #$0f
    sta $2100
    lda #$a1            ; NMI, line interrupt, controllers
    sta $4200
    cli
main:
    wai
    bra main

widen:
    rep #$20
    rts

table:
    .dw first, second
first:
    lda #$11
    rts
second:
    lda #$a5
    rts

; Show A as eight squares at the map address in X.
show:
    sta $00
    stx $2116
    ldy #$0008
squares:
    asl $00
    lda #$00
    rol a
    sta $2118
    stz $2119
    dey
    bne squares
    rts

routine:
    inc a
    rtl
routine_end:

; Send the sound program with the boot program's protocol and start it.
sound:
    rep #$20
    .a16
hello:
    lda $2140
    cmp #$bbaa
    bne hello
    sep #$30
    .a8
    .i8
    stz $2142
    lda #$02
    sta $2143
    lda #$01
    sta $2141
    lda #$cc
    sta $2140
begun:
    cmp $2140
    bne begun
    ldx #$00
send:
    lda blob,x
    sta $2141
    txa
    sta $2140
sent:
    cmp $2140
    bne sent
    inx
    cpx #blob_end-blob
    bne send
    lda #$10            ; the program starts at $0210
    sta $2142
    lda #$02
    sta $2143
    stz $2141
    txa
    clc
    adc #$02
    sta $2140
started:
    cmp $2140
    bne started
    rep #$10
    .i16
    rts

nmi:
    rep #$30
    .a16
    pha
    phx
    sep #$20
    .a8
    lda $4210
    inc frames
    stz $2121           ; the sky is blue again
    stz $2122
    lda #$40
    sta $2122
    lda #100            ; the sprite: at 100, moved by the pads
    ldx $4218
    cpx #$0100          ; right
    bne not_right
    lda #140
not_right:
    ldx $421a
    cpx #$0080          ; A of the second pad
    bne place
    lda #180
place:
    stz $2102
    stz $2103
    sta $2104
    lda #100
    sta $2104
    stz $2104
    lda #$30
    sta $2104
    rep #$30
    .a16
    plx
    pla
    rti

irq:
    sep #$20
    .a8
    pha
    lda $4211
    stz $2121           ; green below
    lda #$e0
    sta $2122
    lda #$03
    sta $2122
    pla
    rti

dim:
    .db 127, $0f, 73, $0f, 100, $07, 0
zero:
    .dw 0
solid:
    .dw $00ff, $00ff, $00ff, $00ff, $00ff, $00ff, $00ff, $00ff
    .fill 16, 0
pattern:
    .db 1, 2, 3, $3c

; The sound unit's memory from $0200: the directory of samples, a sample, and
; the program that plays it in a loop.
blob:
    .dw $0204, $0204
    .db $b3, $77, $77, $77, $77, $99, $99, $99, $99     ; a square wave
    .fill 3, 0
    ; mov $f2,#register   mov $f3,#value
    .db $8f, $6c, $f2, $8f, $20, $f3    ; on, no echo
    .db $8f, $5d, $f2, $8f, $02, $f3    ; the directory
    .db $8f, $00, $f2, $8f, $7f, $f3    ; volume
    .db $8f, $01, $f2, $8f, $7f, $f3
    .db $8f, $02, $f2, $8f, $85, $f3    ; pitch: 440 Hz
    .db $8f, $03, $f2, $8f, $03, $f3
    .db $8f, $07, $f2, $8f, $7f, $f3    ; a constant envelope
    .db $8f, $0c, $f2, $8f, $7f, $f3
    .db $8f, $1c, $f2, $8f, $7f, $f3
    .db $8f, $4c, $f2, $8f, $01, $f3    ; start
    .db $2f, $fe                        ; bra to itself
blob_end:

.org $ffc0
    ; "BINLIFT TEST", padded to 21 bytes
    .db 66, 73, 78, 76, 73, 70, 84, 32, 84, 69, 83, 84
    .fill 9, 32
    .db $20, $02, $05, $01, $01, $00, $00
    .dw $1234, $edcb
.org $ffea
    .dw nmi, 0, irq
.org $fffc
    .dw reset, 0
