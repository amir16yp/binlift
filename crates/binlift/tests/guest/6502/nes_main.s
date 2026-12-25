; The fixed bank. Results are shown as rows of tiles, one per bit.
        .org $c000
reset:  sei
        cld
        ldx #$ff
        txs
        lda #$40
        sta $4017
        lda #0
        sta $2000
        sta $2001
        sta $20
        bit $2002
warm1:  bit $2002
        bpl warm1
warm2:  bit $2002
        bpl warm2

        lda #1                  ; 440 Hz
        sta $4015
        lda #$bf
        sta $4000
        lda #$fd
        sta $4002
        lda #0
        sta $4003

        ; Tile 0 empty, tile 1 solid, and an empty name table.
        lda #0
        sta $2006
        sta $2006
        ldx #16
        jsr fill
        lda #$ff
        ldx #8
        jsr fill
        lda #0
        ldx #8
        jsr fill
        lda #$20
        sta $2006
        lda #0
        sta $2006
        ldy #4
        ldx #0
clear:  jsr fill
        dey
        bne clear

        lda #$3f
        sta $2006
        lda #0
        sta $2006
        ldx #0
colours: lda palette,x
        sta $2007
        inx
        cpx #32
        bne colours

        ; The same call reaches a different routine in each bank.
        lda #0
        jsr select
        jsr $8000
        sta $10
        lda #1
        jsr select
        jsr $8000
        sta $11
        lda #2
        jsr engine
        .word case0, case1, case2
back:
        lda #$20                ; row 2: three results
        sta $2006
        lda #$40
        sta $2006
        ldx #0
show:   lda $10,x
        ldy #8
bits:   asl
        pha
        lda #0
        rol
        sta $2007
        pla
        dey
        bne bits
        inx
        cpx #3
        bne show
        lda #$20                ; row 7: a bar for sprite 0 to hit
        sta $2006
        lda #$e0
        sta $2006
        lda #1
        ldx #32
        jsr fill
        lda #$21                ; row 10, column 5: moved by the split
        sta $2006
        lda #$45
        sta $2006
        lda #1
        sta $2007

        lda #$ff
        ldx #0
hide:   sta $0200,x
        inx
        bne hide
        lda #50
        sta $0200
        lda #1
        sta $0201
        lda #0
        sta $0202
        lda #100
        sta $0203
        lda #$80
        sta $2000
        lda #$1e
        sta $2001

main:   lda $20
wait:   cmp $20
        beq wait
        bit $2002               ; the flag is still set from the last frame
over:   bit $2002
        bvs over
hit:    bit $2002
        bvc hit
        lda #3
        sta $2005
        lda #0
        sta $2005
        jmp main

nmi:    pha
        txa
        pha
        lda #2
        sta $4014
        lda #0
        sta $2005
        sta $2005
        inc $20
        lda #1                  ; A moves the sprite
        sta $4016
        lda #0
        sta $4016
        lda $4016
        lsr
        bcc idle
        lda #140
        sta $0203
idle:   lda $4017               ; and so does A of player 2
        lsr
        bcc idle2
        lda #180
        sta $0203
idle2:  pla
        tax
        pla
irq:    rti

fill:   sta $2007
        dex
        bne fill
        rts

select: tax
        sta banks,x             ; the ROM must agree with the value
        rts
banks:  .byte 0, 1, 2

engine: asl
        tay
        pla
        sta $04
        pla
        sta $05
        iny
        lda ($04),y
        sta $06
        iny
        lda ($04),y
        sta $07
        jmp ($0006)
case0:  lda #1
        bne store
case1:  lda #2
        bne store
case2:  lda #$a5
store:  sta $12
        jmp back

palette: .byte $0f, $30, $16, $2a, $0f, 0, 0, 0, $0f, 0, 0, 0, $0f, 0, 0, 0
        .byte $0f, $12, 0, 0, $0f, 0, 0, 0, $0f, 0, 0, 0, $0f, 0, 0, 0

        .org $ffe0
helper: eor #$3c                ; $33
        rts
        .org $fffa
        .word nmi, reset, irq
