# binlift

Lifts executables to LLVM IR that compiles back into a native program.

A ROM goes in, and a folder comes out with LLVM IR, the extracted data, a
runtime library and a build script. The script needs only clang 19 or newer.

| Console | CPU | Cartridges |
| --- | --- | --- |
| Game Boy Advance | ARM7TDMI | All; SRAM and Flash saves |
| NES | 6502 (2A03) | iNES files with mapper 0, 1, 2, 3, 4, 7, 11, 34, 66 or 71 |
| Atari 2600 | 6502 | 2K, 4K, F8, F6, F4 (each with or without Superchip), FA, E0, 3F |
| Atari 5200 | 6502 | Up to 32K |
| Atari 7800 | 6502 | Up to 48K, and SuperGame banks; POKEY at `$4000` |

```powershell
cargo build --release --workspace
target\release\binlift.exe detect game.gba          # format, ISA, toolchain, transforms
target\release\binlift.exe lift game.gba -o out\game
out\game\build.cmd                                  # or build.sh on Unix
out\game\game.exe                                   # opens a window
```

The build script compiles with `-O2`. Its arguments are passed to clang after
that, so `build.cmd -O3 -march=native` overrides the level and `build.cmd -g`
keeps it. `-o FILE` sets the output and `-j N` the number of parallel jobs.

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

All consoles have sound. It is played on Windows only so far; `--wav FILE`
records it on any system.

Default keys: arrows, `X` = A, `Z` = B, `A`/`D` = L/R, Enter = Start, Backspace
or right Shift = Select, `F1` = settings, Escape quits. Options: `--headless`,
`--frames N`, `--screenshot FILE`, `--wav FILE`, `--mute`,
`--hold [PLAYER:]BUTTON[@FRAME]`, `--save FILE`, `--settings FILE`, `--configure`, `--verbose`.

Gamepads work as soon as they are connected, also during the game. The first
one controls player 1, the second player 2 and so on; if there are more than
players, they start over. When one is unplugged, the others keep their players,
and the next one connected takes its place.

| Console | Players |
| --- | --- |
| NES, Atari 2600, Atari 7800 | 2 |
| Atari 5200 | 4 |
| Game Boy Advance | 1 |

By default, the d-pad and the left stick move, and the buttons are where they
are on a Super Nintendo controller: the right one is A, the bottom one B, the
top one X and the left one Y. On the Atari 2600, the bottom one fires, too. The
keyboard belongs to player 1 until keys are assigned to others, for example to
play in pairs with one gamepad or none.

Buttons that a console calls something else:

| Console | Buttons |
| --- | --- |
| Atari 2600 | A = fire, Start = the reset switch, Select = the select switch |
| Atari 5200 | A and B = fire, Select = Pause, R = Reset, X = `*`, Y = `#`, L = `1` |
| Atari 7800 | A and B = fire, X = Pause, Start = Reset |

To change keys and gamepad buttons, press `F1` in the game or start it with
`--configure`. "Next player" shows the settings of the other players. The menu
works with keyboard, mouse and gamepad, and saves to `settings.json` next to the
program (or the `--settings` file), which can also be written by hand:

```json
{
  "platforms": {
    "nes": {
      "keys": { "A": ["K", "Space"], "Select": ["RightShift"], "Quit": [] },
      "pad": { "A": ["South"], "B": ["West"] },
      "player2": {
        "keys": { "A": ["NumPad0"] },
        "pad": { "A": ["South"], "B": ["West"] }
      }
    }
  }
}
```

Each guest platform has its own section. Actions are the platform's buttons,
`Settings` and `Quit`; those left out keep their default, and `[]` means none.
Keys are `A`-`Z`, `0`-`9`, `F1`-`F15`, `Up`, `Enter`, `LeftCtrl`, `NumPad0` and
so on, the same on every system. The menu shows the name of any key you press;
the full list is `KEYS` in `crates/lift-runtime/src/window.rs`.

Gamepad buttons are `South`, `East`, `West`, `North` (by position, as makers
disagree on the letters), `Up`, `Down`, `Left`, `Right`, `Start`, `Select`,
`LeftShoulder`, `LeftTrigger`, `LeftStick` (pressing it), `LeftStickUp` and so
on, and the same for the right side.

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
| `lift-6502` | The 6502 and 2A03, with undocumented instructions, and a small assembler |
| `lift-formats` | ELF32 loader; recognises ELF64, PE, Mach-O, NDS and WebAssembly |
| `lift-gba` | GBA ROM format, memory map, embedded data |
| `lift-nes`, `lift-atari` | ROM formats and bank switching of the 6502 consoles, and firmware for the 5200 |
| `lift-analysis` | Code discovery, toolchain detection, transforms |
| `lift-llvm` | LLVM IR output. Its docs describe the execution model |
| `lift-runtime` | Window, sound, keyboard and gamepad input and their settings for any guest, with minifb as the first backend |
| `gba-runtime` | The GBA hardware and BIOS, on top of `lift-runtime` |
| `mos6502-machine` | What all 6502 consoles share: dispatch, exact timing, interrupts |
| `nes-runtime`, `atari-runtime` | The hardware around the CPU, as a `mos6502_machine::Bus` each |
| `mos6502-runtime` | The library that recompiled 6502 programs link to |
| `binlift` | Command line and pipeline |

To add:

* **An ARM extension**: implement `lift_arm::Extension` for the new encodings
  only and list it in front of the existing layers. There is a CLZ example in
  the tests of `lift-arm7tdmi`.
* **An instruction set**: implement `Architecture`, building on
  `lift_core::semantics` for common operations such as add-with-carry.
* **A format or platform**: implement `BinaryFormat` or `Platform`. Its runtime
  passes a `lift_runtime::Controller` to `Host::open`, which gives it input
  settings and the menu. The controller lists the buttons of each player.
* **A graphics library**: implement `lift_runtime::Backend`.

New formats, instruction sets and platforms are registered in
`crates/binlift/src/registry.rs`.

## How it stays correct

Finding all code in a binary is undecidable, so the lifter does not depend on
it. Code that was missed, or that a program copies to RAM, is interpreted at run
time using the same instruction definitions. See `lift-llvm` for how calls,
interrupts and context switches are handled.

With bank switching, one address can hold different code at different times.
`lift_core::banking` describes how banks are told apart; where the lifter cannot
know which one is mapped, the runtime decides.

The end-to-end tests build a GBA program in seven configurations, recompile it,
and compare its output with the same C code compiled directly for the host. They
need `arm-none-eabi-gcc` and `clang`, and are skipped otherwise. For each 6502
console, a small program is assembled and its picture checked against the
hardware's documentation; picture and sound must then be the same interpreted
and recompiled:

```powershell
cargo build --workspace
cargo test --workspace
```

## Not supported yet

* GBA: EEPROM saves, the link port, the sound driver in the BIOS, and
  cycle-exact timing.
* NES: other mappers, adapters for four players, the light gun, and PAL timing.
* Atari: paddles, analogue positions of the 5200's stick, light guns, DPC and E7 cartridges, 5200
  bank switching, and PAL colours.
* The 6502 consoles have only been tested with programs written for that, not
  with commercial games. ROMs without a header are identified by heuristics.
* The Atari 5200 uses a replacement for the original firmware. Games that call
  undocumented parts of the original will not work.
* Playing sound on systems other than Windows.
* Building the output has only been tested on Windows.
