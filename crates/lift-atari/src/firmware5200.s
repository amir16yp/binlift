; Replacement firmware for the Atari 5200. Original work; see a5200.rs.
;
; Zero page, as documented for cartridge programmers:
pokmsk = $00            ; shadow of IRQEN
rtclokh = $01           ; frame counter
rtclokl = $02
critic = $03            ; nonzero: the frame interrupt only counts
atract = $04
sdlstl = $05            ; shadows, copied to the hardware every frame
sdlsth = $06
sdmctl = $07
pcolr0 = $08            ; 4 player colours, then 5 playfield colours
paddl0 = $11            ; 8 controller positions

vimirq = $0200
vvblki = $0202
vvblkd = $0204
vdslst = $0206
vkybdi = $0208
vkybdf = $020a
vbreak = $020c
vbrkop = $020e
vserin = $0210
vseror = $0212
vseroc = $0214
vtimr1 = $0216
vtimr2 = $0218
vtimr4 = $021a

colpm0 = $c012
consol = $c01f
dmactl = $d400
chactl = $d401
dlistl = $d402
dlisth = $d403
chbase = $d409
nmien = $d40e
nmist = $d40f
pot0 = $e800
kbcode = $e809
potgo = $e80b
irqst = $e80e
skctl = $e80f

        .org $f800
        .res 1024               ; the character set is filled in by a5200.rs

; Interrupt entry points.
irq:    jmp (vimirq)

nmi:    bit nmist
        bpl frame
        jmp (vdslst)            ; saves the registers itself
frame:  pha
        txa
        pha
        tya
        pha
        sta nmist
        jmp (vvblki)

; Default interrupt handler: find the source, acknowledge it, and pass it on
; with A saved.
sources:
        pha
        lda irqst
        eor #$ff
        and pokmsk
        asl
        bcs break
        asl
        bcs key
        asl
        bcs serin
        asl
        bcs serout
        asl
        bcs serdone
        asl
        bcs timer4
        asl
        bcs timer2
        asl
        bcs timer1
        pla                     ; none: it was a BRK instruction
        jmp (vbrkop)
break:  lda #$7f
        jsr ack
        jmp (vbreak)
key:    lda #$bf
        jsr ack
        jmp (vkybdi)
serin:  lda #$df
        jsr ack
        jmp (vserin)
serout: lda #$ef
        jsr ack
        jmp (vseror)
serdone: lda #$f7
        jsr ack
        jmp (vseroc)
timer4: lda #$fb
        jsr ack
        jmp (vtimr4)
timer2: lda #$fd
        jsr ack
        jmp (vtimr2)
timer1: lda #$fe
        jsr ack
        jmp (vtimr1)
ack:    and pokmsk
        sta irqst
        lda pokmsk
        sta irqst
        rts

return: pla
ignore: rti

; Programs jump to the following two addresses directly.
        .org $fcb2
exit:   pla
        tay
        pla
        tax
        pla
        rti

        .org $fcb8
vblank: inc rtclokl
        bne counted
        inc atract
        inc rtclokh
counted:
        lda critic
        bne exit
        lda sdlstl
        sta dlistl
        lda sdlsth
        sta dlisth
        lda sdmctl
        sta dmactl
        ldx #8
colours: lda pcolr0,x
        sta colpm0,x
        dex
        bpl colours
        ldx #7
pots:   lda pot0,x
        sta paddl0,x
        dex
        bpl pots
        sta potgo
        jmp (vvblkd)

        .org $fd02
; Keypad: pass on the key in A, with all registers saved.
keypad: txa
        pha
        tya
        pha
        lda #0
        sta atract
        lda kbcode
        lsr
        and #$0f
        tax
        lda keys,x
        jmp (vkybdf)
; 0-9, then * # start pause reset
keys:   .byte $ff, $0b, 0, $0a, $0e, 9, 8, 7, $0d, 6, 5, 4, $0c, 3, 2, 1

reset:  sei
        cld
        ldx #$ff
        txs
        lda $bffd               ; diagnostic cartridges start right away
        cmp #$ff
        bne normal
        jmp ($bffe)
normal: lda #0
        tax
clear:  sta $00,x
        sta $0200,x
        sta $0300,x
        sta $c000,x
        sta $d400,x
        sta $e800,x
        inx
        bne clear
        ldx #27
copy:   lda vectors,x
        sta vimirq,x
        dex
        bpl copy
        ldx #4
shades: lda palette,x
        sta pcolr0+4,x
        dex
        bpl shades
        lda #<blank
        sta sdlstl
        lda #>blank
        sta sdlsth
        lda #$22
        sta sdmctl
        lda #$f8
        sta chbase
        lda #2
        sta chactl
        sta skctl
        lda #4                  ; power the controllers
        sta consol
        lda #$40
        sta pokmsk
        sta irqst
        sta nmien
        cli
        jmp ($bffe)
palette: .byte $28, $ca, $94, $46, 0
blank:  .byte $70, $70, $70, $41
        .word blank

        .org $ffd0
vectors: .word sources, vblank, exit, ignore, keypad, exit
        .word return, ignore, return, return, return, return, return, return

        .org $fffa
        .word nmi, reset, irq
