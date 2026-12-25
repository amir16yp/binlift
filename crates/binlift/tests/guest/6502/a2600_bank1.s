; Bank 1: the display. Every line is timed to the cycle.
vsync = $00
vblank = $01
wsync = $02
colup0 = $06
colupf = $08
colubk = $09
pf1 = $0e
resp0 = $10
grp0 = $1b
        .org $f000
        bit $fff8               ; continues in bank 0 at $D003
start:  sei
        cld
        ldx #$ff
        txs
        lda #0
clear:  sta $00,x
        dex
        bne clear
        sta $80
        lda #$46
        sta $82
        lda #4                  ; 490.6 Hz
        sta $15
        lda #31
        sta $17
        lda #15
        sta $19
frame:  jmp $f000
back:   lda #2
        sta vsync
        sta wsync
        sta wsync
        sta wsync
        lda #0
        sta vsync
        lda #43
        sta $0296               ; 43 * 64 cycles
        lda $82
        sta colup0
        lda #$1e
        sta colupf
        lda #$c4
        sta colubk
        sta wsync
        ldx #8                  ; 44 cycles until the strobe has ended
place:  dex
        bne place
        sta resp0
        lda #$ff
        sta grp0
blank:  lda $0284
        bne blank
        sta wsync
        sta vblank
        ldy #96
upper:  sta wsync
        dey
        bne upper
        lda $81
        sta colubk
        ldy #96
lower:  sta wsync               ; the playfield changes between its two copies
        lda #$f0
        sta pf1
        ldx #5
hold:   dex
        bne hold
        lda $80
        lda #0
        sta pf1
        dey
        bne lower
        lda #2
        sta vblank
        lda $0280               ; right moves on to another player colour
        bmi still
        lda #$0e
        sta $82
still:  lda $0d                 ; and so does the trigger of player 2
        bmi still2
        lda #$1e
        sta $82
still2: ldy #30
rest:   sta wsync
        dey
        bne rest
        jmp frame
        .org $fff3
        jmp back
        .org $fffc
        .word start, start
