; A Master System cartridge of four banks. It shows what it worked out as rows
; of bits at the top of the picture, a stripe that moves half way down, and a
; sprite, and plays a tone of 440 Hz.

vdp_data = $be
vdp_control = $bf
psg = $7f
slot2 = $ffff

frames = $c000
pauses = $c001
results = $c010
in_ram = $c100

        di
        im 1
        ld sp,$dff0
        jp main

org $38
        push af
        in a,(vdp_control)
        rlca
        jr nc,line
        ld a,(frames)
        inc a
        ld (frames),a
        xor a               ; no scrolling at the top
        jr scroll
line:   ld a,8              ; and eight pixels from line 100 on
scroll: out (vdp_control),a
        ld a,$88
        out (vdp_control),a
        pop af
        ei
        ret

org $66
        push af
        ld a,(pauses)
        inc a
        ld (pauses),a
        pop af
        retn

org $100
main:   xor a
        ld (frames),a
        ld (pauses),a

        ; The registers: line interrupts, the tables, and the line counter.
        ld hl,registers
        ld bc,$1200 + vdp_control
        otir

        ; Colours: white for the background, red for sprites.
        ld a,1
        out (vdp_control),a
        ld a,$c0
        out (vdp_control),a
        ld a,$3f
        out (vdp_data),a
        ld a,17
        out (vdp_control),a
        ld a,$c0
        out (vdp_control),a
        ld a,$03
        out (vdp_data),a

        ; Tile 1 is solid.
        ld hl,$4020
        call address
        ld b,8
solid:  ld a,$ff
        out (vdp_data),a
        xor a
        out (vdp_data),a
        out (vdp_data),a
        out (vdp_data),a
        djnz solid

        ; A stripe in column 20 of every row.
        ld hl,$7800 + 40
        ld de,64
        ld b,24
stripe: call address
        ld a,1
        out (vdp_data),a
        xor a
        out (vdp_data),a
        add hl,de
        djnz stripe

        ; One sprite at 120, 100.
        ld hl,$7f00
        call address
        ld a,99
        out (vdp_data),a
        ld a,$d0
        out (vdp_data),a
        ld hl,$7f80
        call address
        ld a,120
        out (vdp_data),a
        ld a,1
        out (vdp_data),a

        ; 440 Hz: a period of 254 sixteenths.
        ld a,$8e
        out (psg),a
        ld a,$0f
        out (psg),a
        ld a,$90
        out (psg),a

        ; Code in two other banks.
        ld a,2
        ld (slot2),a
        call in_bank
        ld (results),a
        ld a,3
        ld (slot2),a
        call in_bank
        ld (results+1),a

        ; A routine copied to RAM.
        ld hl,routine
        ld de,in_ram
        ld bc,routine_end - routine
        ldir
        call in_ram
        ld (results+2),a

        ; Index registers, a search, and decimal arithmetic.
        ld ix,table
        ld a,(ix+0)
        add a,(ix+1)
        daa
        ld hl,table
        ld bc,4
        cpir
        add a,(ix+3)
        ld (results+3),a

        ; The region: what is written to the two TH lines can be read back.
        ld a,$f5
        out ($3f),a
        in a,($dd)
        and $c0
        ld b,a
        ld a,$55
        out ($3f),a
        in a,($dd)
        and $c0
        rrca
        rrca
        or b
        ld (results+7),a

        ; Memory on the cartridge counts the runs.
        ld a,8
        ld ($fffc),a
        ld hl,$8000
        inc (hl)
        ld a,(hl)
        ld (results+6),a
        xor a
        ld ($fffc),a

        ei
wait:   halt
        ld a,(frames)
        cp 5
        jr c,wait

        in a,($dc)
        cpl
        ld (results+4),a
        ld a,(pauses)
        ld (results+5),a

        ; Show the results, a tile for each bit.
        di
        ld ix,results
        ld hl,$7800
        ld c,8
row:    call address
        ld d,(ix+0)
        ld b,8
bit:    xor a
        rlc d
        adc a,0
        out (vdp_data),a
        xor a
        out (vdp_data),a
        djnz bit
        inc ix
        ld de,64
        add hl,de
        dec c
        jr nz,row
        in a,(vdp_control)
        ei
forever:
        halt
        jr forever

; Set where in video memory to write: HL with bit 14 set.
address:
        ld a,l
        out (vdp_control),a
        ld a,h
        out (vdp_control),a
        ret

routine:
        ld a,$40
        add a,7
        ret
routine_end:

table:  db $58,$65,$23,$a0

registers:
        db $14,$80, $60,$81, $ff,$82, $ff,$85, $fb,$86, $00,$87, $00,$88, $00,$89, 99,$8a

org $7ff0
        db $54,$4d,$52,$20,$53,$45,$47,$41
        db 0,0,0,0,0,0,0,$4c

bank 2
in_bank:
        ld a,$5a
        ret

bank 3
        ld a,$a5
        ret
        ds $3ffd,$ff
