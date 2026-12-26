; Atari Lynx: adds 3 to a word in the cartridge's memory each time it is
; started. Reading ROM moves the counter whose bits 7 and 1 select and clock
; that chip.
word = $10
bits = $12
screen = $c000
        .org $0200
        ldx #$ff
        txs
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

        lda #$12
        sta $fd8a
        jsr select
        lda #$c2                ; read word 5
        ldx #$80
        ldy #9
        jsr send
        lda #2                  ; now it answers
        sta $fd8a
        ldy #16
read:   jsr clock
        lda $fd8b
        and #$10
        cmp #$10
        rol word
        rol word+1
        dey
        bne read
        lda #$12
        sta $fd8a

        clc
        lda word
        adc #3
        sta word
        sta bits
        lda word+1
        adc #0
        sta word+1
        pha
        lda word
        pha
        jsr select
        lda #$98                ; allow writing
        ldx #0
        ldy #9
        jsr send
        jsr select
        lda #$a2                ; write word 5
        ldx #$80
        ldy #9
        jsr send
        plx
        pla
        ldy #16
        jsr send
        jsr select

        ldx #8
        ldy #0
next:   asl bits
        lda #0
        bcc zero
        lda #$11
zero:   sta screen+800,y
        iny
        dex
        bne next
stop:   bra stop

select: lda #3
        sta $fd87
        lda #2
        sta $fd87
        ldx #128
skip:   lda $fcb2
        dex
        bne skip
        rts

; Send the upper Y bits of A and X.
send:   sta word+1
        stx word
bit:    asl word
        rol word+1
        lda #2
        bcc low
        lda #$12
low:    sta $fd8b
        jsr clock
        dey
        bne bit
        rts

clock:  lda $fcb2
        lda $fcb2
        lda $fcb2
        lda $fcb2
        rts
        .res $0600-*
