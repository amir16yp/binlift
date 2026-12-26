; A Mega Drive cartridge that shows what it worked out as rows of squares,
; moves a sprite with the controllers and plays two notes.

ctrl = $c00004
data = $c00000
psg = $c00011
z80ram = $a00000
busreq = $a11100
zreset = $a11200
save = $200001

frames = $ff0000            ; vertical blanks seen
sum = $ff0002
ramcode = $ff8000

.org 0
    dc.l $fffe00, start
.org $14
    dc.l by_zero
.org $70
    dc.l hblank
.org $78
    dc.l vblank
.org $84
    dc.l trapped

.org $100
    dc.b "SEGA MEGA DRIVE "
.org $120
    dc.b "TEST                                            "
    dc.b "BINLIFT TEST                                    "
.org $1b0
    dc.b "RA", $f8, $20
    dc.l save, $200fff
.org $1f0
    dc.b "JUE             "

.org $200
start:
    lea regs(pc),a0
    moveq #regs_end-regs-1,d1
setup:
    move.w (a0),ctrl
    addq.l #2,a0
    subq.w #2,d1
    bpl setup
    move.w #0,frames
    ; Clear video memory with a fill.
    move.w #$8f01,ctrl
    move.w #$93ff,ctrl
    move.w #$94ff,ctrl
    move.w #$9780,ctrl
    move.l #$40000080,ctrl
    move.w #0,data
    move.w #$8f02,ctrl
    ; Two solid tiles, by a transfer from the cartridge.
    move.w #$9320,ctrl
    move.w #$9400,ctrl
    move.w #$9500,ctrl
    move.w #$9608,ctrl
    move.w #$9700,ctrl
    move.l #$40200080,ctrl
    ; White, red and the background's blue.
    move.l #$c0020000,ctrl
    move.w #$0eee,data
    move.w #$000e,data
    move.w #$0800,data

    bsr load_sound
    move.b #$40,$a10009
    move.b #$40,$a1000b
    move.w #$2000,sr

    ; 0 and 1: the quotient and remainder of 300 / 7.
    moveq #100,d0
    mulu #3,d0
    divu #7,d0
    moveq #0,d1
    bsr show
    swap d0
    moveq #1,d1
    bsr show

    ; 2: 19 + 28 in decimal.
    moveq #$19,d0
    moveq #$28,d1
    andi.b #$ef,ccr
    abcd d1,d0
    moveq #2,d1
    bsr show

    ; 3: a computed jump.
    move.w #0,sum
    moveq #2,d2
jumping:
    move.w d2,d0
    lsl.w #2,d0
    jmp jumps(pc,d0.w)
jumps:
    bra case0
    bra case1
    bra case2
case0:
    add.w #$10,sum
    bra jumped
case1:
    add.w #$20,sum
    bra jumped
case2:
    add.w #$05,sum
jumped:
    dbra d2,jumping
    move.w sum,d0
    moveq #3,d1
    bsr show

    ; 4: calls through a table of pointers.
    move.w #0,sum
    moveq #8,d2
calling:
    lea calls(pc),a1
    move.l (a1,d2.w),a0
    jsr (a0)
    subq.w #4,d2
    bpl calling
    move.w sum,d0
    moveq #4,d1
    bsr show

    ; 5: two exceptions.
    moveq #0,d7
    trap #1
    moveq #1,d0
    divu #0,d0
    move.w d7,d0
    moveq #5,d1
    bsr show

    ; 6: code that runs from RAM.
    move.l ram_routine,ramcode
    jsr ramcode
    moveq #6,d1
    bsr show

    ; 7: what the sound CPU left, once it has had time.
slept:
    stop #$2000
    cmp.w #5,frames
    bcs slept
    move.w #$0100,busreq
granting:
    btst #0,busreq
    bne granting
    move.b z80ram+$1f00,d0
    move.w #0,busreq
    moveq #7,d1
    bsr show

    ; 8: a tile read back from video memory.
    move.l #$00400000,ctrl
    move.w data,d0
    moveq #8,d1
    bsr show

    ; 9: the version register.
    move.b $a10001,d0
    moveq #9,d1
    bsr show

    ; 10: how many times this cartridge has run before.
    addq.b #1,save
    move.b save,d0
    moveq #10,d1
    bsr show

main:
    stop #$2000
    ; Player 1: right moves the sprite, A sounds the tone generator.
    move.b #$40,$a10003
    nop
    move.b $a10003,d0
    move.b #0,$a10003
    nop
    move.b $a10003,d3
    move.b #$40,$a10005
    nop
    move.b $a10005,d1
    move.w #228,d2
    btst #3,d0
    bne not_right
    move.w #268,d2
not_right:
    btst #5,d1
    bne not_c
    move.w #308,d2
not_c:
    move.l #$58000003,ctrl
    move.w #224,data
    move.w #0,data
    move.w #2,data
    move.w d2,data
    btst #4,d3
    bne silent
    move.b #$8e,psg
    move.b #$0f,psg
    move.b #$90,psg
    bra main
silent:
    move.b #$9f,psg
    bra main

; Show the byte in d0 as eight squares in row d1.
show:
    movem.l d0-d3,-(sp)
    moveq #0,d2
    move.w d1,d2
    addq.w #2,d2
    mulu #$80,d2
    swap d2
    ori.l #$40000003,d2
    move.l d2,ctrl
    moveq #7,d3
bits:
    moveq #0,d2
    lsl.b #1,d0
    bcc.s clear
    moveq #1,d2
clear:
    move.w d2,data
    dbra d3,bits
    movem.l (sp)+,d0-d3
    rts

; Give the Z80 its program and start it.
load_sound:
    move.w #$0100,busreq
    move.w #$0100,zreset
waiting:
    btst #0,busreq
    bne waiting
    lea driver(pc),a0
    lea z80ram,a1
    move.w #driver_end-driver-1,d0
copying:
    move.b (a0)+,(a1)+
    dbra d0,copying
    move.w #0,zreset
    move.w #0,busreq
    move.w #$0100,zreset
    rts

add1:
    add.w #1,sum
    rts
add2:
    add.w #2,sum
    rts
add3:
    add.w #$39,sum
    rts
calls:
    dc.l add1, add2, add3

trapped:
    add.w #$40,d7
    rte
by_zero:
    addq.w #2,d7
    rte

vblank:
    addq.w #1,frames
    move.l #$c0060000,ctrl
    move.w #$0800,data
    rte
hblank:
    move.l #$c0060000,ctrl
    move.w #$00e0,data
    rte

ram_routine:
    moveq #$5a,d0
    rts

regs:
    dc.w $8014, $8174, $8230, $833c, $8407, $856c, $8703, $8a95
    dc.w $8b00, $8c81, $8d37, $8f02, $9001, $9100, $9200
regs_end:

; Z80 code: leave $a5 behind, write pairs of register and value to the FM
; chip up to $ff, and stop.
driver:
    dc.b $3e, $a5, $32, $00, $1f
    dc.b $21, $1a, $00
    dc.b $7e, $fe, $ff, $28, $0b
    dc.b $32, $00, $40, $23, $7e, $32, $01, $40, $23, $18, $f0
    dc.b $18, $fe
    ; A 440 Hz sine on the left and one of 880 Hz on the right.
    dc.b $b0, 7, $b4, $80, $3c, 1, $4c, 0, $5c, $1f, $8c, $0f, $a4, $24, $a0, $3b
    dc.b $b1, 7, $b5, $40, $3d, 1, $4d, 0, $5d, $1f, $8d, $0f, $a5, $2c, $a1, $3b
    dc.b $28, $80, $28, $81, $ff
driver_end:
    .even

.org $1000
    dc.l $11111111, $11111111, $11111111, $11111111, $11111111, $11111111, $11111111, $11111111
    dc.l $22222222, $22222222, $22222222, $22222222, $22222222, $22222222, $22222222, $22222222
.org $8000
