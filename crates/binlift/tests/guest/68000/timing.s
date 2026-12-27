; A long run of instructions, and a frame interrupt that colours the screen
; with how far it had got. It only matches the interpreter if recompiled code
; is interrupted at the same instruction.
ctrl = $c00004
data = $c00000

.org 0
    dc.l $fffe00, start
.org $78
    dc.l vblank
.org $100
    dc.b "SEGA MEGA DRIVE "
.org $1f0
    dc.b "JUE             "

.org $200
start:
    move.w #$8004,ctrl
    move.w #$8164,ctrl
    move.w #$8f02,ctrl
    moveq #0,d0
    move.w #$2000,sr
again:
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    addq.w #2,d0
    bra again

vblank:
    move.l #$c0000000,ctrl
    move.w d0,data
    rte
.org $1000
    nop
