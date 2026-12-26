; Atari Lynx: a program that keeps loading other code to the same place, and
; changes its own.
frame = $10
page = $11
bits = $12
turn = $13
screen = $c000
sum = screen+1600
        .org $0200
        ldx #$ff
        txs
        lda #$0c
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
        lda #104
        sta $fd08
        lda #$9f
        sta $fd09
        lda #2
        sta $fd8a

        lda #2
        jsr load
        jsr $4000
        ldy #0
        jsr show
        lda #3
        jsr load
        jsr $4000
        ldy #16
        jsr show
        cli

main:   lda frame
        beq main
        stz frame
        inc count+1
count:  lda #0
        and #1
        ora #2
        jsr load
        jsr $4000
        clc
        adc sum
        sta sum

; Change where a call, a jump and two branches go.
        inc turn
        lda turn
        and #1
        tax
        lda lows,x
        sta call+1
        lda highs,x
        sta call+2
        lda ends,x
        sta leave+1
        stx hop+1
        stx skip+1
call:   jsr five
        clc
hop:    bcc on                  ; over the next instruction, every other time
on:     inc
skip:   bra add_up
add_up: inc
        adc sum
        sta sum
leave:  jmp back
back:   bra main
more:   inc sum
        bra main
five:   lda #5
        rts
nine:   lda #9
        rts
lows:   .byte <five,<nine
highs:  .byte >five,>nine
ends:   .byte <back,<more

; Load a page to $4000.
load:   sta page
        ldx #8
shift:  asl page
        lda #0
        rol
        rol
        sta $fd8b
        lda #3
        sta $fd87
        lda #2
        sta $fd87
        dex
        bne shift
read:   lda $fcb2
        sta $4000,x
        inx
        bne read
        rts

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
        inc frame
        pla
        rti
        .res $600-*
