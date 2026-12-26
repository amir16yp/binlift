//! A Nintendo 64 program that uses what the runtime provides, and shows what it
//! computed as rows of bits. Built by `tests/n64.rs` with rustc's MIPS backend.

#![no_std]
#![no_main]
#![feature(asm_experimental_arch)]

use core::arch::{asm, global_asm};
use core::hint::black_box;
use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};

global_asm!(
    r#"
    .set noreorder
    .set noat
    .section .text.start, "ax"
    .globl __start
__start:
    lui $29, 0x8030
    # The floating point unit with 32 registers, interrupts off.
    lui $8, 0x2400
    mtc0 $8, $12
    jal main
    nop

    # Counts what happens: 0 vertical blanks, 1 sound buffers, 2 timer,
    # 3 other exceptions.
    .section .text.handler, "ax"
    .globl on_exception
on_exception:
    lui $26, %hi(COUNTS)
    addiu $26, $26, %lo(COUNTS)
    sw $8, 16($26)
    sw $9, 20($26)
    mfc0 $27, $13
    andi $8, $27, 0x7c
    bnez $8, 4f
    nop
    andi $8, $27, 0x8000
    beqz $8, 1f
    nop
    lw $9, 8($26)
    addiu $9, $9, 1
    sw $9, 8($26)
    mfc0 $8, $11
    lui $9, 0x0010
    addu $8, $8, $9
    mtc0 $8, $11
1:
    lui $8, 0xa430
    lw $27, 8($8)
    andi $9, $27, 8
    beqz $9, 2f
    nop
    lui $8, 0xa440
    sw $0, 16($8)
    lw $9, 0($26)
    addiu $9, $9, 1
    sw $9, 0($26)
2:
    andi $9, $27, 4
    beqz $9, 3f
    nop
    lui $8, 0xa450
    sw $0, 12($8)
    lw $9, 4($26)
    addiu $9, $9, 1
    sw $9, 4($26)
3:
    b 5f
    nop
4:
    lw $9, 12($26)
    addiu $9, $9, 1
    sw $9, 12($26)
    mfc0 $8, $14
    addiu $8, $8, 4
    mtc0 $8, $14
5:
    lw $8, 16($26)
    lw $9, 20($26)
    eret
    "#
);

extern "C" {
    fn on_exception();
}

#[no_mangle]
static mut COUNTS: [u32; 6] = [0; 6];

fn count(n: usize) -> u32 {
    unsafe { read_volatile(addr_of!(COUNTS).cast::<u32>().add(n)) }
}

/// A register of the hardware.
fn write(address: u32, value: u32) {
    unsafe { write_volatile((address | 0xa000_0000) as *mut u32, value) }
}
fn read(address: u32) -> u32 {
    unsafe { read_volatile((address | 0xa000_0000) as *const u32) }
}

const SCREEN: u32 = 0x0010_0000;

fn rect(x: u32, y: u32, w: u32, h: u32, colour: u16) {
    for y in y..y + h {
        for x in x..x + w {
            unsafe { write_volatile((0xa000_0000 + SCREEN + 2 * (y * 320 + x)) as *mut u16, colour) }
        }
    }
}

fn show(row: u32, value: u32) {
    for bit in 0..32 {
        let colour = if value >> (31 - bit) & 1 != 0 { 0xffff } else { 0x4001 };
        rect(8 + bit * 8, 8 + row * 8, 6, 6, colour);
    }
}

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

#[repr(C, align(8))]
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

/// The 64-bit instructions, which this ABI never produces.
#[inline(never)]
fn doublewords(a: u32, b: u32) -> u32 {
    let mut data = Bytes([0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0, 0, 0, 0]);
    let mut out = [0u32; 2];
    unsafe {
        asm!(
            ".set push", ".set mips3", ".set noat",
            "dsll32 $8, {a}, 0",
            "daddu $8, $8, {b}",
            "dmultu $8, $8",
            "mflo $9",
            "mfhi $10",
            "daddu $9, $9, $10",
            "li $10, 1000003",
            "ddivu $zero, $9, $10",
            "mflo $11",
            "mfhi $12",
            "daddu $9, $11, $12",
            // Bytes 3 to 10 of the data, then stored from byte 5 on.
            "ldl $10, 3({p})",
            "ldr $10, 10({p})",
            "daddu $9, $9, $10",
            "sdl $9, 5({p})",
            "sdr $9, 12({p})",
            "ld $11, 0({p})",
            "ld $12, 8({p})",
            "xor $9, $11, $12",
            "sd $9, 0({out})",
            ".set pop",
            a = in(reg) a, b = in(reg) b, p = in(reg) data.0.as_mut_ptr(), out = in(reg) out.as_mut_ptr(),
            out("$8") _, out("$9") _, out("$10") _, out("$11") _, out("$12") _,
        );
        read_volatile(&out[0]) ^ read_volatile(&out[1]).rotate_left(5)
    }
}

#[inline(never)]
fn floating(n: u32) -> u32 {
    let mut single = 0.0f32;
    let mut wide = 1.0f64;
    for i in 1..=n {
        single += 1.0 / i as f32;
        wide = wide * 1.5 - (i as f64) / 7.0;
    }
    let mut v = (single * 100000.0) as i32 as u32;
    v ^= wide as i32 as u32;
    if wide < 0.0 {
        v ^= 0x8000_0000;
    }
    v
}

/// The first word of the data after the program, by DMA from the cartridge.
fn from_cartridge(rom_offset: u32) -> u32 {
    static mut TO: [u64; 2] = [0; 2];
    let to = addr_of_mut!(TO) as u32 & 0x1fff_ffff;
    write(0x0460_0000, to);
    write(0x0460_0004, 0x1000_0000 + rom_offset);
    write(0x0460_000c, 7);
    while read(0x0430_0008) & 16 == 0 {}
    write(0x0460_0010, 2);
    read(to)
}

static mut BLOCK: [u64; 8] = [0; 8];

/// Send commands to the controller interface and read the answers.
fn joybus(commands: &[u8]) -> [u8; 64] {
    let block = addr_of_mut!(BLOCK).cast::<u8>();
    let physical = block as u32 & 0x1fff_ffff;
    let at = (physical | 0xa000_0000) as *mut u8;
    for n in 0..64 {
        let v = match n {
            63 => 1,
            _ => commands.get(n).copied().unwrap_or(if n == commands.len() { 0xfe } else { 0 }),
        };
        unsafe { write_volatile(at.add(n), v) }
    }
    for (register, _) in [(0x0480_0010, 0), (0x0480_0004, 1)] {
        write(0x0480_0000, physical);
        write(register, 0x1fc0_07c0);
        while read(0x0430_0008) & 2 == 0 {}
        write(0x0480_0018, 0);
    }
    core::array::from_fn(|n| unsafe { read_volatile(at.add(n)) })
}

/// Write a block of the EEPROM and read it back.
fn eeprom() -> u32 {
    // Four empty channels, then the memory.
    joybus(&[0, 0, 0, 0, 10, 1, 5, 3, 0xca, 0xfe, 0xf0, 0x0d, 1, 2, 3, 4, 0xff]);
    let answer = joybus(&[0, 0, 0, 0, 2, 8, 4, 3]);
    u32::from_be_bytes([answer[8], answer[9], answer[10], answer[11]])
}

/// A page of RAM seen through the TLB.
fn mapped() -> u32 {
    write(0x0020_0000, 0x600d_cafe);
    unsafe {
        asm!(
            "mtc0 $zero, $0",
            "mtc0 $zero, $5",
            "mtc0 {hi}, $10",
            "mtc0 {lo}, $2",
            "mtc0 {other}, $3",
            "tlbwi",
            hi = in(reg) 0x0040_0000u32,
            lo = in(reg) (0x0020_0000u32 >> 6) | 0x17,
            other = in(reg) 1u32,
        );
        read_volatile(0x0040_0000 as *const u32)
    }
}

/// Clear part of the screen with the graphics processor.
fn fill_rectangle() {
    static mut LIST: [u64; 6] = [0; 6];
    let commands: [u64; 6] = [
        0x3f10_013f_0000_0000 | SCREEN as u64,
        0x2d00_0000_0050_03c0,
        0x2f30_0000_0000_0000,
        0x3700_0000_07c1_07c1,
        // (200, 200) to (209, 207).
        0x3600_0000_0000_0000 | (209u64 << 46) | (207u64 << 34) | (200u64 << 14) | (200u64 << 2),
        0x2900_0000_0000_0000,
    ];
    let list = addr_of_mut!(LIST) as u32 & 0x1fff_ffff;
    for (n, c) in commands.into_iter().enumerate() {
        unsafe { write_volatile(((list | 0xa000_0000) as *mut u64).add(n), c) }
    }
    write(0x0410_0000, list);
    write(0x0410_0004, list + 48);
}

/// Microcode: fetch eight numbers, compute with them in the vector unit, have
/// the graphics processor run a list, and write the results over the numbers.
/// Data memory holds the address of the numbers, then that of the list and its
/// end.
static MICROCODE: [u32; 27] = [
    0x8c02_0000, // lw $2, 0($0)
    0x3401_0010, // li $1, 16
    0x4081_0000, // mtc0 $1, SP_MEM_ADDR
    0x4082_0800, // mtc0 $2, SP_DRAM_ADDR
    0x3403_000f, // li $3, 15
    0x4083_1000, // mtc0 $3, SP_RD_LEN
    0x4004_3000, // mfc0 $4, SP_DMA_BUSY
    0x1480_fffe, // bnez $4, back
    0x0000_0000, // nop
    0xc801_2001, // lqv $v1, 16($0)
    0x4a01_08d0, // vadd $v3, $v1, $v1
    0x4b21_0907, // vmudh $v4, $v1, $v1[1]
    0x4a04_1950, // vadd $v5, $v3, $v4
    0xe805_2002, // sqv $v5, 32($0)
    0x8c05_0004, // lw $5, 4($0)
    0x8c06_0008, // lw $6, 8($0)
    0x4085_4000, // mtc0 $5, DP_START
    0x4086_4800, // mtc0 $6, DP_END
    0x3401_0020, // li $1, 32
    0x4081_0000, // mtc0 $1, SP_MEM_ADDR
    0x4082_0800, // mtc0 $2, SP_DRAM_ADDR
    0x4083_1800, // mtc0 $3, SP_WR_LEN
    0x0000_000d, // break
    0, 0, 0, 0,
];

/// Run the microcode, which also draws a blue triangle.
fn signal_processor() -> u32 {
    static mut NUMBERS: [u64; 2] = [0; 2];
    static mut LIST: [u64; 17] = [0; 17];
    let numbers = addr_of_mut!(NUMBERS) as u32 & 0x1fff_ffff;
    let list = addr_of_mut!(LIST) as u32 & 0x1fff_ffff;
    for (n, pair) in [[100i16, 200], [-300, 400], [20000, -20000], [7, -8]].into_iter().enumerate() {
        write(numbers + 4 * n as u32, (pair[0] as u16 as u32) << 16 | pair[1] as u16 as u32);
    }
    // One cycle a pixel, taking the shade, from (230, 200) 20 wide and high.
    static COMMANDS: [u64; 17] = [
        0x3f10_013f_0000_0000 | SCREEN as u64,
        0x2d00_0000_0050_03c0,
        0x2f00_0000_0000_0000,
        0x3cff_ffff_fffe_793c,
        0x0c80_0000_0000_0000 | (880u64 << 32) | (880 << 16) | 800,
        0x00fa_0000_ffff_0000,
        0x00e6_0000_0000_0000,
        0x00fa_0000_ffff_0000,
        0x0000_0000_00ff_00ff,
        0, 0, 0, 0, 0, 0, 0,
        0x2900_0000_0000_0000,
    ];
    for (n, &c) in COMMANDS.iter().enumerate() {
        unsafe { write_volatile(((list | 0xa000_0000) as *mut u64).add(n), c) }
    }
    // The end of the list of the filled rectangle.
    while read(0x0430_0008) & 32 == 0 {}
    write(0x0430_0000, 0x800);
    for (n, &word) in MICROCODE.iter().enumerate() {
        write(0x0400_1000 + 4 * n as u32, word);
    }
    for (n, word) in [numbers, list, list + 17 * 8].into_iter().enumerate() {
        write(0x0400_0000 + 4 * n as u32, word);
    }
    write(0x0408_0000, 0);
    // Start it, to interrupt when it breaks.
    write(0x0404_0010, 0x105);
    while read(0x0430_0008) & 33 != 33 {}
    write(0x0404_0010, 8);
    write(0x0430_0000, 0x800);
    (0..4).fold(0, |v, n| v ^ read(numbers + 4 * n).rotate_left(3 * n))
}

static mut TONE: [u64; 320] = [0; 320];

fn play_tone() {
    let at = addr_of_mut!(TONE) as u32 & 0x1fff_ffff;
    // A square wave of 32 samples at 32 kHz.
    for n in 0..640u32 {
        let v: u16 = if n % 32 < 16 { 8000 } else { -8000i16 as u16 };
        write(at + 4 * n, (v as u32) << 16 | v as u32);
    }
    write(0x0450_0010, 48_681_812 / 32_000 - 1);
    write(0x0450_0008, 1);
}

fn wait_vblank() {
    let now = count(0);
    while count(0) == now {}
}

#[no_mangle]
pub extern "C" fn main() -> ! {
    // The handler is reached by a jump placed at the vector.
    let handler = black_box(on_exception as *const () as u32);
    write(0x180, 0x3c1a_0000 | handler >> 16);
    write(0x184, 0x375a_0000 | handler & 0xffff);
    write(0x188, 0x0340_0008);
    write(0x18c, 0);

    for (n, v) in [2, SCREEN, 320, 2].into_iter().enumerate() {
        write(0x0440_0000 + 4 * n as u32, v);
    }
    write(0x0440_0024, 108 << 16 | 748);
    write(0x0440_0028, 37 << 16 | 517);
    write(0x0440_0030, 512);
    write(0x0440_0034, 1024);
    rect(0, 0, 320, 240, 1);

    let mut mixed = black_box(0xdead_beef);
    for n in 0..200 {
        mixed = step(black_box(n % 9), mixed);
    }
    let mut through_pointers = black_box(7);
    for n in 0..30 {
        through_pointers = black_box(OPERATIONS[n % 3])(through_pointers + n as u32);
    }
    let values = [
        fibonacci(black_box(17)),
        mixed,
        through_pointers,
        unaligned(),
        divisions(black_box(-123_456_789), black_box(1234)),
        doublewords(black_box(0x0012_3456), black_box(0x789a_bcde)),
        floating(black_box(20)),
        from_cartridge(black_box(0x10_1000)),
        eeprom(),
        mapped(),
    ];
    for (row, &v) in values.iter().enumerate() {
        show(row as u32, v);
    }
    fill_rectangle();
    show(10, signal_processor());
    play_tone();

    // Interrupts of the hardware (lines 2 and 7), from the video and sound.
    write(0x0430_000c, 1 << 7 | 1 << 5);
    unsafe {
        asm!("mtc0 {0}, $11", "mtc0 {1}, $9", in(reg) 0x0008_0000u32, in(reg) 0u32);
        asm!("mtc0 {0}, $12", in(reg) 0x2400_8401u32);
        // A system call and a trap, which the handler steps over.
        asm!("syscall", "teq $zero, $zero");
    }

    let tone = addr_of!(TONE) as u32 & 0x1fff_ffff;
    let mut x = 20;
    loop {
        wait_vblank();
        while read(0x0450_000c) & 0x8000_0000 == 0 {
            write(0x0450_0000, tone);
            write(0x0450_0004, 2560);
        }
        let pad = joybus(&[1, 4, 1]);
        let buttons = u16::from_be_bytes([pad[3], pad[4]]);
        rect(0, 220, 320, 8, 1);
        x = (x as i32 + (pad[5] as i8 / 40) as i32) as u32;
        rect(x, 220, 8, 8, if buttons & 0x8000 != 0 { 0x07c1 } else { 0x003f });
        rect(300, 200, 8, 8, if count(2) > 0 && count(3) == 2 && count(1) > 0 { 0xffff } else { 0xf801 });
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
