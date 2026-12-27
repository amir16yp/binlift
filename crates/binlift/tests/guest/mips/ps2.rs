//! A PlayStation 2 program that uses what the runtime provides, and shows what
//! it computed as rows of bits. Built by `tests/ps2.rs` with rustc's MIPS
//! backend; instructions that only the R5900 has are given as words.

#![no_std]
#![no_main]
#![feature(asm_experimental_arch)]

use core::arch::{asm, global_asm};
use core::hint::black_box;
use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};

global_asm!(
    r#"
    .set noreorder
    .section .text.start, "ax"
    .globl __start
__start:
    lui $29, 0x0030
    jal main
    nop
    "#
);

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[repr(align(16))]
struct Quads<const N: usize>([u64; N]);

static mut PACKET: Quads<1024> = Quads([0; 1024]);
static mut LENGTH: usize = 0;
static mut OTHER: Quads<16> = Quads([0; 16]);
static mut CHAIN: Quads<4> = Quads([0; 4]);
static mut FRAMES: u32 = 0;

unsafe fn syscall(number: i32, a: u32, b: u32, c: u32, d: u32) -> i32 {
    let result;
    asm!("syscall", inlateout("$3") number => _, out("$2") result, in("$4") a, in("$5") b, in("$6") c, in("$7") d);
    result
}

fn write(address: u32, value: u32) {
    unsafe { write_volatile(address as *mut u32, value) }
}
fn read(address: u32) -> u32 {
    unsafe { read_volatile(address as *const u32) }
}
fn write64(address: u32, value: u64) {
    unsafe {
        asm!(".set push", ".set mips3", "ld $8, 0({v})", "sd $8, 0({a})", ".set pop",
             v = in(reg) &value, a = in(reg) address, out("$8") _)
    }
}

/// Add a quadword to the packet.
fn quad(low: u64, high: u64) {
    unsafe {
        let p = addr_of_mut!(PACKET.0).cast::<u64>();
        write_volatile(p.add(LENGTH), low);
        write_volatile(p.add(LENGTH + 1), high);
        LENGTH += 2;
    }
}

/// A register of the graphics synthesizer, as a packet of one.
fn gs(register: u64, value: u64) {
    quad(1 | 1 << 15 | 1 << 60, 0xe);
    quad(value, register);
}

fn dma(channel: u32, address: u32, quads: u32, control: u32) {
    write(channel + 0x10, address);
    write(channel + 0x20, quads);
    write(channel + 0x30, address);
    write(channel, control);
    while read(channel) & 0x100 != 0 {}
}

fn send() {
    unsafe {
        dma(0x1000_a000, addr_of!(PACKET) as u32, LENGTH as u32 / 2, 0x101);
        LENGTH = 0;
    }
}

fn xy(x: u64, y: u64, z: u64) -> u64 {
    x * 16 | (y * 16) << 16 | z << 32
}

fn sprite(x: u64, y: u64, w: u64, h: u64, z: u64, colour: u64) {
    gs(0x00, 6);
    gs(0x01, colour);
    gs(0x05, xy(x, y, z));
    gs(0x05, xy(x + w, y + h, z));
}

fn show(row: u64, value: u32) {
    for bit in 0..32 {
        let colour = if value >> (31 - bit) & 1 != 0 { 0x80ff_ffff } else { 0x8000_0040 };
        sprite(8 + bit * 8, 8 + row * 8, 6, 6, 1, colour);
    }
    send();
}

/// Grey luma and chroma, for the image unit.
static MACROBLOCK: Quads<48> = Quads([0x8080_8080_8080_8080; 48]);
static mut PIXELS: Quads<128> = Quads([0; 128]);

/// Convert a macroblock to colours, from one DMA channel to another.
fn image_unit() -> u32 {
    let pixels = unsafe { addr_of_mut!(PIXELS) }.cast::<u32>();
    write(0x1000_b010, pixels as u32);
    write(0x1000_b020, 64);
    write(0x1000_b000, 0x100);
    write(0x1000_b410, addr_of!(MACROBLOCK) as u32);
    write(0x1000_b420, 24);
    write(0x1000_b400, 0x101);
    write(0x1000_2000, 7 << 28 | 1);
    while read(0x1000_b000) & 0x100 != 0 {}
    unsafe { read_volatile(pixels.add(255)) }
}

#[inline(never)]
fn fibonacci(n: u32) -> u32 {
    if black_box(n) < 2 {
        n
    } else {
        fibonacci(n - 1) + fibonacci(n - 2)
    }
}

fn unaligned() -> u32 {
    let mut bytes = black_box([1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]);
    unsafe {
        let p = bytes.as_mut_ptr();
        let v = p.add(1).cast::<u32>().read_unaligned();
        p.add(7).cast::<u32>().write_unaligned(v);
        let all = p.cast::<[u32; 4]>().read_unaligned();
        black_box(all)[1] ^ all[2].rotate_left(8)
    }
}

/// `paddh` of two quadwords.
fn parallel() -> u32 {
    let a = black_box(Quads([0x0004_0003_0002_0001, 0x0008_0007_0006_0005]));
    let b = black_box(Quads([0x7fff_0030_0020_0010, 0x0080_0070_0060_0050]));
    let mut out = Quads([0u64; 2]);
    unsafe {
        asm!(".word 0x78880000", ".word 0x78a90000", ".word 0x71095108", ".word 0x7cca0000",
             in("$4") a.0.as_ptr(), in("$5") b.0.as_ptr(), in("$6") out.0.as_mut_ptr(),
             out("$8") _, out("$9") _, out("$10") _);
    }
    let [x, y] = black_box(out).0;
    (x ^ x >> 32 ^ y.rotate_left(5) ^ y >> 32) as u32
}

/// `vadd` in the vector unit.
fn vector() -> u32 {
    let a = black_box([1.5f32, 2.0, 3.0, 4.0].map(f32::to_bits));
    let b = black_box([10.0f32, 20.0, 30.0, 40.0].map(f32::to_bits));
    #[repr(align(16))]
    struct Four([u32; 4]);
    let (a, b, mut out) = (Four(a), Four(b), Four([0; 4]));
    unsafe {
        asm!(".word 0xd8810000", ".word 0xd8a20000", ".word 0x4be208e8", ".word 0xf8c30000",
             in("$4") a.0.as_ptr(), in("$5") b.0.as_ptr(), in("$6") out.0.as_mut_ptr());
    }
    black_box(out.0).iter().fold(0, |all, &w| all.rotate_left(7) ^ w)
}

fn floating(n: u32) -> u32 {
    let mut sum = 0.0f32;
    for i in 1..=n {
        sum += 16.0 / black_box(i as i32) as f32;
    }
    let result: u32;
    // The R5900 converts towards zero with `cvt.w.s`.
    unsafe {
        asm!("mtc1 {x}, $f0", "cvt.w.s $f0, $f0", "mfc1 {r}, $f0",
             x = in(reg) (sum * 1000.0).to_bits(), r = out(reg) result, out("$f0") _);
    }
    result
}

/// The second multiplier, and 64-bit shifts and additions.
fn wide(a: u32, b: u32) -> u32 {
    let (low, high): (u32, u32);
    unsafe {
        asm!(".word 0x70855018", ".word 0x70005810",
             in("$4") a, in("$5") b, out("$10") low, out("$11") high);
    }
    let out: u32;
    unsafe {
        asm!(".set push", ".set mips3",
             "dsll32 $8, {a}, 0", "daddu $8, $8, {b}", "daddu $8, $8, $8", "dsrl32 $9, $8, 0",
             "addu {o}, $8, $9", ".set pop",
             a = in(reg) low, b = in(reg) high, o = out(reg) out, out("$8") _, out("$9") _);
    }
    out
}

unsafe extern "C" fn on_vblank(_cause: u32, semaphore: u32) {
    write_volatile(addr_of_mut!(FRAMES), read_volatile(addr_of!(FRAMES)) + 1);
    // iSignalSema
    syscall(-0x43, semaphore, 0, 0, 0);
}

static mut ORDER: u32 = 0;
static mut STACK: Quads<512> = Quads([0; 512]);
static mut THREAD: [u32; 12] = [0; 12];

/// Note that a step was reached.
fn step(n: u32) {
    unsafe { write_volatile(addr_of_mut!(ORDER), read_volatile(addr_of!(ORDER)) * 10 + n) }
}

unsafe extern "C" fn second(n: u32) {
    step(n);
    // SleepThread
    syscall(0x32, 0, 0, 0, 0);
    step(n + 2);
}

unsafe extern "C" fn on_alarm(_id: u32, _ticks: u32, semaphore: u32) {
    syscall(-0x43, semaphore, 0, 0, 0);
}

/// A thread that goes first, sleeps, is woken and ends; then an alarm.
fn threads() -> u32 {
    unsafe {
        let thread = addr_of_mut!(THREAD).cast::<u32>();
        write_volatile(thread.add(1), second as unsafe extern "C" fn(u32) as usize as u32);
        write_volatile(thread.add(2), addr_of!(STACK) as u32);
        write_volatile(thread.add(3), 4096);
    }
    step(1);
    unsafe {
        let id = syscall(0x20, addr_of!(THREAD) as u32, 0, 0, 0) as u32;
        syscall(0x22, id, 2, 0, 0);
        step(3);
        syscall(0x33, id, 0, 0, 0);
        step(5);
        let none = Quads::<2>([1 << 32, 0]);
        let semaphore = syscall(0x40, black_box(&none).0.as_ptr() as u32, 0, 0, 0) as u32;
        syscall(0xfc, 100, on_alarm as unsafe extern "C" fn(u32, u32, u32) as usize as u32, semaphore, 0);
        syscall(0x44, semaphore, 0, 0, 0);
        step(6);
        read_volatile(addr_of!(ORDER))
    }
}

/// What the interface of VU1 takes: a packet that draws a square and a vector
/// for its data memory, and a microprogram that doubles the vector and sends
/// the packet.
static STREAM: Quads<20> = {
    const fn pair(low: u32, high: u32) -> u64 {
        low as u64 | (high as u64) << 32
    }
    let square: [[u64; 2]; 5] = [
        [4 | 1 << 15 | 1 << 60, 0xe],
        [6, 0],
        [0x80ff_00ff, 1],
        [560 * 16 | (200 * 16) << 16 | 60 << 32, 5],
        [576 * 16 | (216 * 16) << 16 | 60 << 32, 5],
    ];
    #[rustfmt::skip]
    let program: [u32; 10] = [
        // lq vf1, 10(vi0)
        0x01e1_000a, 0x0000_02ff,
        // add vf2, vf1, vf1
        0x8000_033c, 0x01e1_08a8,
        // sq vf2, 11(vi0)
        0x03e0_100b, 0x0000_02ff,
        // xgkick vi0, and end.
        0x8000_06fc, 0x4000_02ff,
        0x8000_033c, 0x0000_02ff,
    ];
    let mut words = [0u32; 40];
    words[0] = 0x0100_0101;
    words[1] = 0x6c05_0000;
    let mut n = 0;
    while n < 20 {
        words[2 + n] = (square[n / 4][n / 2 % 2] >> (32 * (n % 2))) as u32;
        n += 1;
    }
    words[22] = 0x6c01_000a;
    words[23] = 2.5f32.to_bits();
    words[27] = 0x4a05_0000;
    let mut n = 0;
    while n < 10 {
        words[28 + n] = program[n];
        n += 1;
    }
    words[38] = 0x1400_0000;
    let mut quads = [0; 20];
    let mut n = 0;
    while n < 20 {
        quads[n] = pair(words[2 * n], words[2 * n + 1]);
        n += 1;
    }
    Quads(quads)
};

#[no_mangle]
extern "C" fn main() -> ! {
    // The display: 640 by 448 from the start of memory.
    write64(0x1200_0000, 1);
    write64(0x1200_0070, 10 << 9);
    write64(0x1200_0080, 3 << 23 | 2559 << 32 | 447 << 44);

    gs(0x4c, 10 << 16);
    gs(0x4e, 150);
    gs(0x18, 0);
    gs(0x40, 639 << 16 | 447 << 48);
    // Clear the picture and the depth buffer.
    gs(0x47, 1 << 16 | 1 << 17);
    sprite(0, 0, 640, 448, 0, 0x8000_0000);
    gs(0x47, 1 << 16 | 2 << 17);
    send();

    show(0, fibonacci(17));
    show(1, unaligned());
    show(2, parallel());
    show(3, vector());
    show(4, floating(20));
    show(5, wide(black_box(123_456), black_box(789_012)));
    show(7, threads());
    dma(0x1000_9000, addr_of!(STREAM) as u32, 10, 0x101);
    show(8, read(0x1100_c0b0));
    show(9, image_unit());

    // Three blanks, waited for on a semaphore that the handler signals.
    let semaphore = Quads::<2>([1 << 32, 0]);
    let id = unsafe {
        let id = syscall(0x40, black_box(&semaphore).0.as_ptr() as u32, 0, 0, 0) as u32;
        syscall(0x10, 2, on_vblank as unsafe extern "C" fn(u32, u32) as usize as u32, 0, id);
        syscall(0x14, 2, 0, 0, 0);
        for _ in 0..3 {
            syscall(0x44, id, 0, 0, 0);
        }
        id
    };
    show(6, unsafe { read_volatile(addr_of!(FRAMES)) });

    // The farther square is behind the nearer one.
    sprite(400, 200, 32, 32, 10, 0x8000_ff00);
    sprite(416, 216, 32, 32, 5, 0x80ff_0000);
    // A shaded triangle, and one blended over it.
    gs(0x00, 3 | 8);
    for (colour, x, y) in [(0x8000_00ff, 100, 300), (0x8000_ff00, 260, 310), (0x80ff_0000, 120, 430)] {
        gs(0x01, colour);
        gs(0x05, xy(x, y, 20));
    }
    gs(0x42, 2 | 2 << 4 | 0x40 << 32 | 1 << 6);
    gs(0x00, 3 | 0x40);
    gs(0x01, 0x8080_8080);
    for (x, y) in [(110, 320), (300, 330), (130, 440)] {
        gs(0x05, xy(x, y, 30));
    }
    gs(0x00, 1);
    gs(0x05, xy(300, 300, 40));
    gs(0x05, xy(380, 340, 40));
    send();

    // A texture of 4 by 4, drawn eight times as large.
    gs(0x50, 0x2800 << 32 | 1 << 48);
    gs(0x52, 4 | 4 << 32);
    gs(0x53, 0);
    quad(4 | 1 << 15 | 2 << 58, 0);
    for row in 0..4u64 {
        let (a, b) = if row & 1 == 0 { (0x8000_00ff, 0x8000_ff00) } else { (0x8000_ff00, 0x8000_00ff) };
        quad(a | b << 32, a | b << 32);
    }
    gs(0x06, 0x2800 | 1 << 14 | 2 << 26 | 2 << 30 | 1 << 34 | 1 << 35);
    gs(0x00, 6 | 0x10 | 0x100);
    gs(0x03, 0);
    gs(0x05, xy(200, 200, 50));
    gs(0x03, 4 * 16 | (4 * 16) << 16);
    gs(0x05, xy(232, 232, 50));
    send();

    // A square sent by a chain of tags that refers to it.
    sprite(500, 200, 16, 16, 50, 0x8000_ffff);
    unsafe {
        let other = addr_of_mut!(OTHER.0).cast::<u64>();
        for n in 0..LENGTH {
            write_volatile(other.add(n), read_volatile(addr_of!(PACKET.0).cast::<u64>().add(n)));
        }
        let chain = addr_of_mut!(CHAIN.0).cast::<u64>();
        write_volatile(chain, LENGTH as u64 / 2 | 3 << 28 | (other as u64) << 32);
        write_volatile(chain.add(2), 7 << 28);
        LENGTH = 0;
        dma(0x1000_a000, chain as u32, 0, 0x105);
    }

    loop {
        unsafe { syscall(0x44, id, 0, 0, 0) };
    }
}
