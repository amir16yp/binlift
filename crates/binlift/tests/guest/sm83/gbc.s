; A Game Boy Color cartridge without bank controller. Results are shown as
; rows of eight tiles, coloured for a one.

LCDC = $ff40
LY = $ff44
results = $c100

        org $100
        nop
        jp main

        org $104
        db $ce, $ed, $66, $66, $cc, $0d, $00, $0b
        org $143
        db $80                          ; uses colour
        org $147
        db $00, $00, $00

        org $150
main:
        ld sp, $dff0
        ld [results], a                 ; says which console this is

; Banked work RAM.
        ld a, 2
        ldh [$ff70], a
        ld a, $21
        ld [$d000], a
        ld a, 3
        ldh [$ff70], a
        ld a, $43
        ld [$d000], a
        ld a, 2
        ldh [$ff70], a
        ld a, [$d000]
        ld [results+1], a

; Twice the speed, with the same instructions per divider step.
        ld a, 1
        ldh [$ff4d], a
        stop
        ldh a, [$ff4d]
        ld [results+2], a
        ldh [$ff04], a
        ld b, 200
delay:  dec b
        jr nz, delay
        ldh a, [$ff04]
        ld [results+3], a

wait_off:
        ldh a, [LY]
        cp 144
        jr c, wait_off
        xor a
        ldh [LCDC], a

; Tile 1 in the first bank of video memory is colour 3; it gets there with
; general purpose DMA. Tile 1 in the second bank gets there line by line, once
; the picture is on again.
        ld a, $03
        ldh [$ff51], a
        xor a
        ldh [$ff52], a
        ld a, $80
        ldh [$ff53], a
        ld a, $10
        ldh [$ff54], a
        xor a
        ldh [$ff55], a                  ; one block at once

        ld hl, $9800
        ld bc, $0400
clear:  xor a
        ld [hl+], a
        dec bc
        ld a, b
        or c
        jr nz, clear

; Background palette 0: white and red. Palette 1: white and green.
        ld a, $80
        ldh [$ff68], a
        ld hl, palettes
        ld b, 16
colours:
        ld a, [hl+]
        ldh [$ff69], a
        dec b
        jr nz, colours
; Sprite palette 0: colour 3 blue.
        ld a, $86
        ldh [$ff6a], a
        xor a
        ldh [$ff6b], a
        ld a, $7c
        ldh [$ff6b], a

        ld a, 100 + 16
        ld [$fe00], a
        ld a, 120 + 8
        ld [$fe01], a
        ld a, 1
        ld [$fe02], a
        ld a, $08                       ; tile in the second bank
        ld [$fe03], a

        ld a, 1
        ldh [$ff4f], a
        ld a, $10
        ldh [$ff54], a
        ld a, $03
        ldh [$ff51], a
        xor a
        ldh [$ff52], a
        ld a, $80
        ldh [$ff53], a
        ld a, $93
        ldh [LCDC], a
        ld a, $80
        ldh [$ff55], a                  ; one block after the next line
copying:
        ldh a, [$ff55]
        cp $ff
        jr nz, copying
        xor a
        ldh [$ff4f], a

        ld c, 0
rows:   ld a, 1
        ldh [$ffff], a
        xor a
        ldh [$ff0f], a
        halt                            ; with interrupts off, this only waits
        ld b, 0
        ld hl, results
        add hl, bc
        ld d, [hl]
        ld h, b
        ld l, c
        add hl, hl
        add hl, hl
        add hl, hl
        add hl, hl
        add hl, hl
        ld a, h
        add a, $98
        ld h, a
        push hl
        ld e, 8
bits:   sla d
        ld a, 0
        adc a, 0
        ld [hl+], a
        dec e
        jr nz, bits
        pop hl
        ld a, c                         ; odd rows use palette 1
        and 1
        ld d, a
        ld a, 1
        ldh [$ff4f], a
        ld e, 8
attributes:
        ld a, d
        ld [hl+], a
        dec e
        jr nz, attributes
        xor a
        ldh [$ff4f], a
        inc c
        ld a, c
        cp 4
        jr c, rows
done:   halt
        jr done

palettes:
        dw $7fff, 0, 0, $001f, $7fff, 0, 0, $03e0

        org $300
        db $ff, $ff, $ff, $ff, $ff, $ff, $ff, $ff
        db $ff, $ff, $ff, $ff, $ff, $ff, $ff, $ff
