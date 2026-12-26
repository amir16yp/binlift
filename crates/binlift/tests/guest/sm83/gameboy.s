; An MBC1 cartridge with battery for the original Game Boy. Results are shown
; as rows of eight tiles, black for a one.

LCDC = $ff40
LY = $ff44
results = $c100         ; one byte for each row
vblanks = $c110
timers = $c111

        org $40
        jp on_vblank
        org $50
        jp on_timer

        org $100
        nop
        jp main

        org $104
        db $ce, $ed, $66, $66, $cc, $0d, $00, $0b
        org $134
        db $4c, $49, $46, $54           ; "LIFT"
        org $147
        db $03, $01, $02                ; MBC1+RAM+BATTERY, 64K ROM, 8K RAM

        org $150
main:
        ld sp, $dff0
        xor a
        ld [vblanks], a
        ld [timers], a

; The same address in two banks.
        ld a, 1
        ld [$2000], a
        call $4000
        ld [results], a
        ld hl, $2000
        ld [hl], 2                      ; a bank switch through a register
        call $4000
        ld [results+1], a

; Decimal arithmetic.
        ld a, $19
        add a, $28
        daa
        ld [results+2], a

; A jump table.
        ld a, 2
        call pick
        ld [results+3], a

; Timing: the divider after a loop of known length.
        ldh [$ff04], a
        ld b, 200
delay:  dec b
        jr nz, delay
        ldh a, [$ff04]
        ld [results+5], a

; Battery-backed memory counts the runs.
        ld a, $0a
        ld [$0000], a
        ld a, [$a000]
        inc a
        ld [$a000], a
        ld [results+7], a

; The picture is turned off between frames.
wait_off:
        ldh a, [LY]
        cp 144
        jr c, wait_off
        xor a
        ldh [LCDC], a

        ld hl, $8000                    ; tile 0 blank, tile 1 black
        ld b, 16
        xor a
blank:  ld [hl+], a
        dec b
        jr nz, blank
        ld b, 16
        dec a
black:  ld [hl+], a
        dec b
        jr nz, black

        ld hl, $9800
        ld bc, $0400
clear:  xor a
        ld [hl+], a
        dec bc
        ld a, b
        or c
        jr nz, clear
        ld bc, $0400                    ; the window's map is all black
fill:   ld a, 1
        ld [hl+], a
        dec bc
        ld a, b
        or c
        jr nz, fill

; One sprite, sent with DMA from a routine in high RAM.
        ld hl, $c000
        ld b, 160
        xor a
no_sprites:
        ld [hl+], a
        dec b
        jr nz, no_sprites
        ld hl, $c000
        ld a, 116
        ld [hl+], a
        ld a, 128
        ld [hl+], a
        ld a, 1
        ld [hl+], a
        ld hl, dma_code
        ld c, $80
        ld b, 10
copy:   ld a, [hl+]
        ldh [c], a
        inc c
        dec b
        jr nz, copy
        call $ff80

        ld a, $e4
        ldh [$ff47], a                  ; background shades
        ldh [$ff48], a                  ; sprite shades
        ld a, 128
        ldh [$ff4a], a                  ; window: lower right
        ld a, 87
        ldh [$ff4b], a
        ld a, $f3
        ldh [LCDC], a

; Sound: 880 Hz on the left, 440 Hz on the right.
        ld a, $80
        ldh [$ff26], a
        ld a, $77
        ldh [$ff24], a
        ld a, $21
        ldh [$ff25], a
        ld a, $80
        ldh [$ff11], a
        ldh [$ff16], a
        ld a, $f0
        ldh [$ff12], a
        ldh [$ff17], a
        ld a, $d6
        ldh [$ff13], a
        ld a, $86
        ldh [$ff14], a
        ld a, $6b
        ldh [$ff18], a
        ld a, $87
        ldh [$ff19], a

; Five timer interrupts, then ten vertical blanks.
        ld a, $c0
        ldh [$ff06], a
        ldh [$ff05], a
        ld a, 5
        ldh [$ff07], a
        xor a
        ldh [$ff0f], a
        ld a, 4
        ldh [$ffff], a
        ei
tick:   halt
        ld a, [timers]
        cp 5
        jr c, tick
        di
        xor a
        ldh [$ff07], a
        ld [vblanks], a
        ldh [$ff0f], a
        ld a, 1
        ldh [$ffff], a
        ei
frames: halt
        ld a, [vblanks]
        cp 10
        jr c, frames
        ld [results+4], a

; Buttons.
        ld a, $10
        ldh [$ff00], a
        ldh a, [$ff00]
        ld [results+6], a

        ld c, 0
rows:   ld b, 0
        ld hl, results
        add hl, bc
        ld a, [hl]
        ld d, a
        ld h, b                         ; row * 32 + $9800
        ld l, c
        add hl, hl
        add hl, hl
        add hl, hl
        add hl, hl
        add hl, hl
        ld a, h
        add a, $98
        ld h, a
        halt                            ; write while the picture is not drawn
        ld e, 8
bits:   sla d
        ld a, 0
        adc a, 0
        ld [hl+], a
        dec e
        jr nz, bits
        inc c
        ld a, c
        cp 8
        jr c, rows
done:   halt
        jr done

on_vblank:
        push af
        ld a, [vblanks]
        inc a
        ld [vblanks], a
        pop af
        reti

on_timer:
        push af
        ld a, [timers]
        inc a
        ld [timers], a
        pop af
        reti

pick:   cp 3
        ret nc
        add a, a
        ld hl, table
        add a, l
        ld l, a
        adc a, h
        sub l
        ld h, a
        ld a, [hl+]
        ld h, [hl]
        ld l, a
        jp hl
table:  dw first, second, third
first:  ld a, $11
        ret
second: ld a, $22
        ret
third:  ld a, $c3
        ret

dma_code:
        db $3e, $c0             ; ld a, $c0
        db $e0, $46             ; ldh [$ff46], a
        db $3e, $28             ; ld a, 40
        db $3d                  ; dec a
        db $20, $fd             ; jr nz, -3
        db $c9                  ; ret

        bank 1
        org $4000
        ld a, $5a
        ret

        bank 2
        org $4000
        ld a, $a5
        ret
