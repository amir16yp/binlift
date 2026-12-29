//! The IR that lifted code inlines gives what the runtime's helpers give. It is
//! compiled with clang, as lifted programs are.

use lift_x86::helpers::inline::{inline, inlined};
use lift_x86::helpers::{system, vector, PURE, STATE};
use lift_x86::state::{Fpu, State};
use std::io::Write;
use std::mem::offset_of;
use std::process::{Command, Stdio};

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    /// Words with many of the edges.
    fn word(&mut self) -> u64 {
        match self.next() % 6 {
            0 => self.next() % 70,
            1 => 0x8000_7fff_0080_00ff ^ (self.next() & 0x0101_0101_0101_0101),
            _ => self.next(),
        }
    }
}

/// Compile `ir` with `harness` and run it on `input`.
fn run(name: &str, ir: &str, harness: &str, input: &[u8]) -> Vec<u8> {
    let dir = std::env::temp_dir().join(format!("binlift-inline-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("helpers.ll"), ir).unwrap();
    // Windows would end the input at the first byte 0x1A, and change others.
    let binary = r#"
#ifdef _WIN32
#include <fcntl.h>
#include <io.h>
#include <stdio.h>
__attribute__((constructor)) static void binary(void) {
    _setmode(_fileno(stdin), _O_BINARY);
    _setmode(_fileno(stdout), _O_BINARY);
}
#endif
"#;
    std::fs::write(dir.join("harness.c"), format!("{binary}{harness}")).unwrap();
    let clang = std::env::var("CLANG").unwrap_or_else(|_| "clang".into());
    let program = dir.join("harness.exe");
    let built = Command::new(clang)
        .args(["-O2", "-Wno-override-module"])
        // Without it rounding calls `roundeven`, which only the runtime has.
        .args(if cfg!(target_arch = "x86_64") { vec!["-msse4.1"] } else { vec![] })
        .arg(dir.join("helpers.ll"))
        .arg(dir.join("harness.c"))
        .arg("-o")
        .arg(&program)
        .args(if cfg!(windows) { vec![] } else { vec!["-lm"] })
        .status()
        .expect("clang");
    assert!(built.success());
    let mut child = Command::new(&program).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let input = input.to_vec();
    let feed = std::thread::spawn(move || stdin.write_all(&input));
    let output = child.wait_with_output().unwrap();
    feed.join().unwrap().unwrap();
    assert!(output.status.success());
    std::fs::remove_dir_all(&dir).ok();
    output.stdout
}

fn words(bytes: &[u8]) -> Vec<u64> {
    bytes.chunks_exact(8).map(|w| u64::from_le_bytes(w.try_into().unwrap())).collect()
}

#[test]
fn vector_operations() {
    let (function, ir) = inline(PURE).unwrap();
    let ir = ir.replace(&format!("define internal i64 @{function}"), &format!("define i64 @{function}"));
    let harness = r#"
#include <stdio.h>
#include <stdlib.h>
typedef unsigned long long u64;
u64 x86_pure_inline(int, u64, u64, u64, u64);
u64 x86_pure(int code, u64 a, u64 b, u64 c, u64 d) { exit(1); }
int main(void) {
    u64 w[3];
    while (fread(w, 8, 3, stdin) == 3) {
        u64 r = x86_pure_inline((int)w[0], w[1], w[2], 0, 0);
        fwrite(&r, 8, 1, stdout);
    }
    return 0;
}
"#;
    let mut random = Random(0x9e37_79b9_7f4a_7c15);
    let mut cases = vec![];
    for code in inlined() {
        for _ in 0..3000 {
            cases.push((code, random.word(), random.word()));
        }
    }
    let input: Vec<u8> =
        cases.iter().flat_map(|&(c, a, b)| [c as u64, a, b]).flat_map(u64::to_le_bytes).collect();
    let got = words(&run("vector", &ir, harness, &input));
    assert_eq!(got.len(), cases.len());
    for ((code, a, b), got) in cases.into_iter().zip(got) {
        let want = vector::pure(code, a, b, 0, 0);
        assert_eq!(got, want, "{code:?} {a:#x} {b:#x}");
    }
}

/// The bytes of the unit as `x87.c` sees them.
fn image(f: &Fpu) -> [u8; 144] {
    let mut b = [0; 144];
    for (i, r) in f.regs.iter().enumerate() {
        b[16 * i..16 * i + 8].copy_from_slice(&r.0.to_le_bytes());
        b[16 * i + 8..16 * i + 10].copy_from_slice(&r.1.to_le_bytes());
    }
    b[128..130].copy_from_slice(&f.control.to_le_bytes());
    b[130..132].copy_from_slice(&f.status.to_le_bytes());
    b[132] = f.empty;
    b[134..136].copy_from_slice(&f.opcode.to_le_bytes());
    b[136] = f.underflow as u8;
    b
}

/// A register: mostly numbers of few bits close to each other, where rounding
/// is hardest, with zeros and what only the emulator handles among them.
fn register(random: &mut Random, bits: u32) -> (u64, u16) {
    let sign = (random.next() as u16 & 1) << 15;
    let spread = if random.next() & 1 == 0 { 3 } else { 40 };
    let exp = 16383 + (random.next() % (2 * spread)) as u16 - spread as u16;
    let mut sig = random.next() | 1 << 63;
    sig &= !0 << (64 - bits);
    match random.next() % 16 {
        0 => (0, sign),
        1 => (sig & !0 << 60, sign | exp),
        2 => (random.next() | 1 << 63, sign | exp),
        3 => (1 << 63, sign | 0x7fff),
        _ => (sig, sign | exp),
    }
}

fn memory(random: &mut Random) -> u64 {
    let near = |random: &mut Random| (random.next() % 17) as i64 - 8;
    match random.next() % 6 {
        0 => ((near(random) as f32) * 0.375).to_bits() as u64,
        1 => ((near(random) as f64) / 3.0).to_bits(),
        2 => near(random) as u64,
        3 => f32::from_bits(0x3f80_0000 ^ (random.next() as u32 & 0x80ff_ffff)).to_bits() as u64,
        _ => random.next(),
    }
}

#[test]
fn x87_instructions() {
    let (function, ir) = inline(STATE).unwrap();
    let ir = ir.replace(&format!("define internal i64 @{function}"), &format!("define i64 @{function}"));
    let unit = offset_of!(State, fpu);
    let harness = format!(
        r#"
#include <stdio.h>
#include <string.h>
typedef unsigned long long u64;
u64 x86_state_inline(void *, int, u64, u64);
static int fell_back;
u64 x86_state(void *cpu, int operation, u64 a, u64 b) {{ fell_back = 1; return 0; }}
int main(void) {{
    static _Alignas(16) char cpu[{unit} + 144];
    u64 w[2];
    while (fread(w, 8, 2, stdin) == 2 && fread(cpu + {unit}, 1, 144, stdin) == 144) {{
        fell_back = 0;
        u64 r[2];
        r[0] = x86_state_inline(cpu, (int)w[0] << 8, w[1], 0);
        r[1] = !fell_back;
        fwrite(r, 8, 2, stdout);
        fwrite(cpu + {unit}, 1, 144, stdout);
    }}
    return 0;
}}
"#
    );
    // Every register form, and every memory form by the register field.
    let opcodes: Vec<u16> = (0xd8..=0xdfu16)
        .flat_map(|escape| (0..8u16).map(|r| r << 3).chain(0xc0..=0xff).map(move |m| escape << 8 | m))
        .collect();
    let mut random = Random(0x2545_f491_4f6c_dd1d);
    let mut cases = vec![];
    let mut input = vec![];
    for &opcode in &opcodes {
        for _ in 0..600 {
            let mut f = Fpu::default();
            let control = [0x007f, 0x027f, 0x047f, 0x0a7f, 0x0c7f, 0x087f, 0x037f, 0x0e40];
            f.control = control[(random.next() % 8) as usize] | 0x40;
            let bits = if f.control >> 8 & 3 == 0 { 24 } else { 53 };
            f.status = random.next() as u16 & 0x7f20;
            f.empty = if random.next() % 3 == 0 { random.next() as u8 } else { 0 };
            // Room to push on, often.
            if random.next() & 1 == 0 {
                f.empty |= 1 << ((f.top() + 7) & 7);
            }
            for r in &mut f.regs {
                *r = register(&mut random, bits);
            }
            let a = memory(&mut random);
            input.extend([opcode as u64, a].into_iter().flat_map(u64::to_le_bytes));
            input.extend(image(&f));
            cases.push((opcode, a, f));
        }
    }
    let output = run("x87", &ir, &harness, &input);
    assert_eq!(output.len(), cases.len() * 160);
    let mut handled = std::collections::BTreeSet::new();
    for ((opcode, a, f), got) in cases.into_iter().zip(output.chunks(160)) {
        let head = words(&got[..16]);
        if head[1] == 0 {
            // It changed nothing.
            assert_eq!(&got[16..], &image(&f)[..], "{opcode:#x} fell back after writing");
            continue;
        }
        let mut s = State { fpu: f.clone(), ..State::default() };
        let want = system::execute(&mut s, (opcode as u32) << 8, a, 0);
        let context = || format!("{opcode:#06x} a={a:#x} {f:x?}");
        assert_eq!(head[0], want, "{}", context());
        assert_eq!(&got[16..], &image(&s.fpu)[..], "{} gives {:x?}", context(), s.fpu);
        handled.insert(opcode);
    }
    assert!(handled.len() > 250, "{}", handled.len());
}
