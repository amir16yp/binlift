//! A PlayStation program that uses what games use, and shows what it computed
//! as rows of bits. Built by `tests/ps1.rs` with rustc's MIPS backend.

#![no_std]
#![no_main]
#![feature(asm_experimental_arch)]

use core::arch::{asm, global_asm};
use core::hint::black_box;
use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};

global_asm!(
    r#"
    .set noreorder
    .macro bios name, table, function
    .globl \name
\name:
    li $10, \table
    jr $10
    li $9, \function
    .endm
    bios bios_open_event, 0xb0, 0x08
    bios bios_enable_event, 0xb0, 0x0c
    bios bios_init_pad, 0xb0, 0x12
    bios bios_start_pad, 0xb0, 0x13
    bios bios_return_from_exception, 0xb0, 0x17
    bios bios_hook_entry_int, 0xb0, 0x19
    bios bios_open, 0xb0, 0x32
    bios bios_read, 0xb0, 0x34
    bios bios_printf, 0xa0, 0x3f

    .globl enter_critical_section
enter_critical_section:
    li $4, 1
    syscall
    jr $31
    nop
    .globl exit_critical_section
exit_critical_section:
    li $4, 2
    syscall
    jr $31
    nop

    # Rotate and translate V0, and project it. Returns SXY2.
    .globl gte_project
gte_project:
    li $8, 0x1000
    .word 0x48c80000        # ctc2 $8, RT11RT12
    .word 0x48c81000        # ctc2 $8, RT22RT23
    .word 0x48c82000        # ctc2 $8, RT33
    .word 0x48c02800        # ctc2 $0, TRX
    .word 0x48c03000        # ctc2 $0, TRY
    li $8, 1000
    .word 0x48c83800        # ctc2 $8, TRZ
    lui $8, 160
    .word 0x48c8c000        # ctc2 $8, OFX
    lui $8, 120
    .word 0x48c8c800        # ctc2 $8, OFY
    li $8, 500
    .word 0x48c8d000        # ctc2 $8, H
    .word 0x48840000        # mtc2 $4, VXY0
    .word 0x48800800        # mtc2 $0, VZ0
    nop
    .word 0x4a180001        # rtps
    .word 0x48027000        # mfc2 $2, SXY2
    nop
    jr $31
    nop
    "#
);

extern "C" {
    fn bios_open_event(class: u32, spec: u32, mode: u32, handler: extern "C" fn()) -> u32;
    fn bios_enable_event(event: u32) -> u32;
    fn bios_init_pad(first: *mut u8, size: u32, second: *mut u8, size2: u32) -> u32;
    fn bios_start_pad() -> u32;
    fn bios_return_from_exception() -> !;
    fn bios_hook_entry_int(buffer: *const u32);
    fn bios_open(path: *const u8, mode: u32) -> i32;
    fn bios_read(file: i32, to: *mut u8, size: u32) -> i32;
    fn bios_printf(format: *const u8, ...);
    fn enter_critical_section() -> u32;
    fn exit_critical_section();
    fn gte_project(xy: u32) -> u32;
}

fn write(address: u32, value: u32) {
    unsafe { write_volatile(address as *mut u32, value) }
}
fn read(address: u32) -> u32 {
    unsafe { read_volatile(address as *const u32) }
}
fn write16(address: u32, value: u16) {
    unsafe { write_volatile(address as *mut u16, value) }
}

const GP0: u32 = 0x1f80_1810;
const GP1: u32 = 0x1f80_1814;
const I_STAT: u32 = 0x1f80_1070;
const I_MASK: u32 = 0x1f80_1074;

fn gpu(words: &[u32]) {
    words.iter().for_each(|&w| write(GP0, w));
}

fn rect(x: u32, y: u32, w: u32, h: u32, colour: u32) {
    gpu(&[0x6000_0000 | colour, y << 16 | x, h << 16 | w]);
}

// Interrupts.

static mut VBLANKS: u32 = 0;
static mut EVENTS: u32 = 0;
static mut JUMP: [u32; 12] = [0; 12];
static mut STACK: [u32; 512] = [0; 512];

extern "C" fn on_vblank_event() {
    unsafe { write_volatile(addr_of_mut!(EVENTS), read_volatile(addr_of!(EVENTS)) + 1) }
}

extern "C" fn on_interrupt() -> ! {
    unsafe {
        if read(I_STAT) & 1 != 0 {
            write_volatile(addr_of_mut!(VBLANKS), read_volatile(addr_of!(VBLANKS)) + 1);
        }
        write(I_STAT, 0);
        bios_return_from_exception()
    }
}

fn wait_vblank() {
    let now = unsafe { read_volatile(addr_of!(VBLANKS)) };
    while unsafe { read_volatile(addr_of!(VBLANKS)) } == now {}
}

// Computations.

#[inline(never)]
fn fibonacci(n: u32) -> u32 {
    if n < 2 {
        n
    } else {
        fibonacci(n - 1).wrapping_add(fibonacci(n - 2))
    }
}

/// Dense enough for a jump table.
#[inline(never)]
fn step(kind: u32, v: u32) -> u32 {
    match kind {
        0 => v.wrapping_add(0x1234),
        1 => v.rotate_left(7),
        2 => v ^ 0xa5a5_a5a5,
        3 => v.wrapping_mul(2_654_435_761),
        4 => v / 3,
        5 => (v as i32 >> 3) as u32,
        6 => v.wrapping_sub(99),
        7 => v % 1001 + (v << 11),
        _ => !v,
    }
}

fn double(v: u32) -> u32 {
    v.wrapping_mul(2)
}
fn square(v: u32) -> u32 {
    v.wrapping_mul(v)
}
fn negate(v: u32) -> u32 {
    v.wrapping_neg()
}
static OPERATIONS: [fn(u32) -> u32; 3] = [double, square, negate];

#[repr(C, align(4))]
struct Bytes([u8; 16]);

#[inline(never)]
fn unaligned() -> u32 {
    let mut b = Bytes([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]);
    let p = black_box(b.0.as_mut_ptr());
    unsafe {
        let v = p.add(1).cast::<u32>().read_unaligned();
        p.add(7).cast::<u32>().write_unaligned(v);
        p.add(6).cast::<u32>().read_unaligned() ^ p.add(9).cast::<u32>().read_unaligned().rotate_left(8)
    }
}

#[inline(never)]
fn divisions(a: i32, b: i32) -> u32 {
    let wide = (a as i64 * b as i64) as u64;
    ((a / b) as u32) << 16 ^ (a % b) as u32 ^ (wide >> 32) as u32 ^ wide as u32
}

fn results() -> [u32; 8] {
    let mut mixed = black_box(0xdead_beef);
    for n in 0..200 {
        mixed = step(black_box(n % 9), mixed);
    }
    let mut through_pointers = black_box(7);
    for n in 0..30 {
        through_pointers = black_box(OPERATIONS[n % 3])(through_pointers + n as u32);
    }
    [
        fibonacci(black_box(17)),
        mixed,
        through_pointers,
        unaligned(),
        divisions(black_box(-123_456_789), black_box(1234)),
        unsafe { gte_project(black_box(-200i16 as u16 as u32) << 16 | 100) },
        0,
        0,
    ]
}

fn show(row: u32, value: u32) {
    for bit in 0..32 {
        let colour = if value >> (31 - bit) & 1 != 0 { 0xff_ffff } else { 0x40_0000 };
        rect(8 + bit * 8, 8 + row * 8, 6, 6, colour);
    }
}

// Drawing.

fn draw_shapes() {
    // A shaded triangle.
    gpu(&[0x3000_00ff, 100 << 16 | 20, 0x0000_ff00, 100 << 16 | 80, 0x00ff_0000, 160 << 16 | 50]);
    // A 16x16 texture of 15 bit colours at (640, 0): a checkerboard.
    gpu(&[0xa000_0000, 640, 16 << 16 | 16]);
    for n in 0..128u32 {
        let (x, y) = (n % 8 * 2, n / 8);
        let colour = |x: u32| if (x / 4 + y / 4) % 2 == 0 { 0x001f } else { 0x03e0 };
        gpu(&[colour(x) | colour(x + 1) << 16]);
    }
    // Texture page at x = 640, 15 bit, then a textured rectangle.
    gpu(&[0xe100_050a, 0x7d00_0000, 100 << 16 | 100, 0]);
    // A list of two rectangles, sent by DMA.
    static mut LIST: [u32; 8] = [0; 8];
    unsafe {
        let list = addr_of_mut!(LIST).cast::<u32>();
        let second = list.add(4) as u32 & 0xff_ffff;
        let words = [3 << 24 | second, 0x6000_ffff, 100 << 16 | 130, 10 << 16 | 10, 3 << 24 | 0xff_ffff, 0x60ff_00ff, 100 << 16 | 150, 10 << 16 | 10];
        for (n, w) in words.into_iter().enumerate() {
            write_volatile(list.add(n), w);
        }
        write(0x1f80_10f0, read(0x1f80_10f0) | 8 << 8);
        write(0x1f80_10a0, list as u32 & 0xff_ffff);
        write(0x1f80_10a8, 0x0100_0401);
    }
}

fn play_tone() {
    write16(0x1f80_1daa, 0xc000);
    write16(0x1f80_1d80, 0x3fff);
    write16(0x1f80_1d82, 0x3fff);
    // One looping block: 14 samples up, 14 down.
    write16(0x1f80_1da6, 0x1000 / 8);
    let block: [u16; 8] = [0x0700, 0x7777, 0x7777, 0x7777, 0x9977, 0x9999, 0x9999, 0x9999];
    block.iter().for_each(|&w| write16(0x1f80_1da8, w));
    for (offset, value) in [(0, 0x2000), (2, 0x2000), (4, 0x1000), (6, 0x1000 / 8), (8, 0x000f), (10, 0)] {
        write16(0x1f80_1c00 + offset, value);
    }
    write16(0x1f80_1d88, 1);
}

// The disc.

const CD: u32 = 0x1f80_1800;

fn cd_read8(port: u32) -> u8 {
    unsafe { read_volatile((CD + port) as *const u8) }
}
fn cd_write8(port: u32, v: u8) {
    unsafe { write_volatile((CD + port) as *mut u8, v) }
}

/// Wait for a response of the drive and acknowledge it.
fn cd_wait() -> u8 {
    cd_write8(0, 1);
    loop {
        let flags = cd_read8(3) & 7;
        if flags != 0 {
            cd_write8(3, 7);
            cd_write8(0, 0);
            return flags;
        }
    }
}

fn cd_command(command: u8, params: &[u8]) -> u8 {
    cd_write8(0, 0);
    params.iter().for_each(|&p| cd_write8(2, p));
    cd_write8(1, command);
    cd_wait()
}

/// The first word of `DATA.BIN`, once through the BIOS and once by commanding
/// the drive.
fn from_disc() -> [u32; 2] {
    let file = unsafe { bios_open(b"cdrom:\\DATA.BIN;1\0".as_ptr(), 1) };
    if file < 0 {
        return [0; 2];
    }
    let mut first = [0u32; 1];
    unsafe { bios_read(file, first.as_mut_ptr().cast(), 4) };
    cd_write8(0, 1);
    cd_write8(2, 0x1f);
    // The file is in sector 24, that is 00:02:24.
    cd_command(0x02, &[0x00, 0x02, 0x24]);
    cd_command(0x06, &[]);
    while cd_wait() != 1 {}
    cd_write8(0, 0);
    cd_write8(3, 0x80);
    static mut SECTOR: [u32; 512] = [0; 512];
    let to = addr_of_mut!(SECTOR) as u32;
    write(0x1f80_10f0, read(0x1f80_10f0) | 8 << 12);
    write(0x1f80_10b0, to & 0xff_ffff);
    write(0x1f80_10b4, 1 << 16 | 512);
    write(0x1f80_10b8, 0x1100_0000);
    cd_command(0x09, &[]);
    cd_wait();
    [first[0], read(to + 4)]
}

static mut PADS: [[u8; 34]; 2] = [[0xff; 34]; 2];

#[no_mangle]
#[link_section = ".text.start"]
pub extern "C" fn __start() -> ! {
    write(GP1, 0);
    write(GP1, 0x0800_0001);
    write(GP1, 0x0600_0000 | 0x260 | 0xc60 << 12);
    write(GP1, 0x0700_0000 | 16 | 256 << 10);
    write(GP1, 0x0500_0000);
    write(GP1, 0x0300_0000);
    gpu(&[0xe100_0400, 0xe300_0000, 0xe400_0000 | 239 << 10 | 319, 0xe500_0000]);
    gpu(&[0x0200_0000, 0, 240 << 16 | 320]);

    unsafe {
        enter_critical_section();
        let jump = addr_of_mut!(JUMP).cast::<u32>();
        write_volatile(jump, on_interrupt as *const () as u32);
        write_volatile(jump.add(1), addr_of!(STACK) as u32 + 2000);
        bios_hook_entry_int(jump);
        let event = bios_open_event(0xf200_0003, 2, 0x1000, on_vblank_event);
        bios_enable_event(event);
        let pads = addr_of_mut!(PADS).cast::<u8>();
        bios_init_pad(pads, 34, pads.add(34), 34);
        bios_start_pad();
        write(I_MASK, 1);
        exit_critical_section();
    }

    let mut values = results();
    [values[6], values[7]] = from_disc();
    for (row, &v) in values.iter().enumerate() {
        show(row as u32, v);
    }
    unsafe { bios_printf(b"fib %d, %08x\n\0".as_ptr(), values[0], values[1]) };
    draw_shapes();
    play_tone();

    let mut x = [20u32, 20];
    loop {
        wait_vblank();
        rect(0, 200, 320, 24, 0);
        for player in 0..2 {
            let pad = unsafe { addr_of!(PADS).cast::<u8>().add(34 * player) };
            let buttons = unsafe { !u16::from_le_bytes([read_volatile(pad.add(2)), read_volatile(pad.add(3))]) };
            // Right and left move; cross changes the colour.
            x[player] += (buttons >> 5 & 1) as u32 * 2;
            x[player] -= (buttons >> 7 & 1) as u32 * 2;
            let colour = if buttons & 1 << 14 != 0 { 0x00_ff00 } else { 0x00_00ff };
            rect(x[player], 200 + 12 * player as u32, 8, 8, colour);
        }
        // Both ways of hearing of a vertical blank count alike.
        let same = unsafe { read_volatile(addr_of!(EVENTS)) == read_volatile(addr_of!(VBLANKS)) };
        rect(300, 200, 8, 8, if same { 0xff_ffff } else { 0x00_00ff });
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
