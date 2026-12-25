# binlift

Lifts executables to LLVM IR that compiles back into a native program.

The first supported target is the Game Boy Advance: a ROM goes in, and a folder
comes out with LLVM IR, the extracted data, a runtime library and a build
script. The script needs only clang 19 or newer.

```powershell
cargo build --release --workspace
target\release\binlift.exe detect game.gba          # format, ISA, toolchain, transforms
target\release\binlift.exe lift game.gba -o out\game
out\game\build.cmd                                  # or build.sh on Unix
out\game\game.exe                                   # opens a window
```

`binlift build game.gba -o game.exe` does the lifting and building in one step.
`binlift interp game.gba` runs a ROM without lifting it, as a reference.

## Output folder

| Path | Contents |
| --- | --- |
| `main.ll`, `code/*.ll` | Lifted code, annotated with the original disassembly |
| `data.c`, `data/*.bin` | The original bytes by address. Edit data, keep the file size, rebuild. Editing machine code here does not change the lifted code |
| `data/decoded/` | Decompressed LZ77, Huffman and run-length resources, for inspection |
| `data/strings.txt`, `manifest.json` | Strings, and an index of everything |
| `runtime/`, `build.*` | What is needed to recompile. Unchanged modules are not rebuilt |

## Recompiled programs

Keys: arrows, `X` = A, `Z` = B, `A`/`D` = L/R, Enter = Start, Backspace =
Select, Escape quits. Options: `--headless`, `--frames N`, `--screenshot FILE`,
`--hold BUTTON[@FRAME]`, `--save FILE`, `--verbose`.

`--verbose` lists where execution left the lifted code and had to be
interpreted. If an address there is in ROM, pass it to `lift --entry` (set bit 0
for Thumb code) to have it lifted.

## Undoing compiler transforms

Optional and off by default. These rewrites change how the output reads, not
what it does, and help when it is decompiled further. Use `--undo all` or a
comma-separated list.

| Name | Effect |
| --- | --- |
| `literal-pools` | Constant pool loads become constants |
| `call-veneers` | Calls through `_call_via_rX` and similar become indirect calls |
| `constants` | Constants propagate within blocks; fixed computed branches become direct |
| `dead-flags` | Condition flag updates nobody reads disappear |

Jump tables are always recovered, since finding code depends on it.

## Crates

| Crate | Role |
| --- | --- |
| `lift-core` | IR, evaluator, shared semantics, and the plug-in traits |
| `lift-arm` | The 32-bit ARM family. Every instruction is defined once, in layers |
| `lift-arm7tdmi` | Selects the layers that make up an ARM7TDMI |
| `lift-formats` | ELF32 loader; recognises ELF64, PE, Mach-O, NDS and WebAssembly |
| `lift-gba` | GBA ROM format, memory map, embedded data |
| `lift-analysis` | Code discovery, toolchain detection, transforms |
| `lift-llvm` | LLVM IR output. Its docs describe the execution model |
| `lift-runtime` | Window and input for any guest, with minifb as the first backend |
| `gba-runtime` | The GBA hardware and BIOS, on top of `lift-runtime` |
| `binlift` | Command line and pipeline |

To add:

* **An ARM extension**: implement `lift_arm::Extension` for the new encodings
  only and list it in front of the existing layers. There is a CLZ example in
  the tests of `lift-arm7tdmi`.
* **An instruction set**: implement `Architecture`, building on
  `lift_core::semantics` for common operations such as add-with-carry.
* **A format or platform**: implement `BinaryFormat` or `Platform`.
* **A graphics library**: implement `lift_runtime::Backend`.

New formats, instruction sets and platforms are registered in
`crates/binlift/src/registry.rs`.

## How it stays correct

Finding all code in a binary is undecidable, so the lifter does not depend on
it. Code that was missed, or that a program copies to RAM, is interpreted at run
time using the same instruction definitions. See `lift-llvm` for how calls,
interrupts and context switches are handled.

The end-to-end tests build a GBA program in seven configurations, recompile it,
and compare its output with the same C code compiled directly for the host. They
need `arm-none-eabi-gcc` and `clang`, and are skipped otherwise:

```powershell
cargo build --workspace
cargo test --workspace
```

## Not supported yet

* Sound output, EEPROM saves, the link port and cycle-exact timing on the GBA.
* Instruction sets other than ARM7TDMI.
* Building the output has only been tested on Windows.
