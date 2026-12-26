# binlift

Lifts executables to LLVM IR that compiles back into a native program.

A ROM goes in, and a folder comes out with LLVM IR, the extracted data, a
runtime library and a build script. The script needs only clang 19 or newer.

| Console | CPU | Cartridges |
| --- | --- | --- |
| Game Boy, Game Boy Color | SM83 | `.gb` and `.gbc` files without bank controller or with MBC1, MBC2, MBC3 (with its clock) or MBC5 |
| Game Boy Advance | ARM7TDMI | All; SRAM, Flash and EEPROM saves |
| PlayStation | MIPS R3000A with GTE | PS-X EXE files and disc images (`.bin`/`.cue`, `.iso`); experimental |
| Nintendo 64 | VR4300 (64-bit MIPS III) | `.z64`, `.v64` and `.n64` files; [early](#nintendo-64), Super Mario 64 gets into the game |
| Super Nintendo | 65C816 and SPC700 | `.sfc` and `.smc` files, LoROM, HiROM and ExHiROM, without coprocessor |
| Sega Master System | Z80 | `.sms` files without mapper (up to 48 KB), or with the Sega or Codemasters mapper |
| Sega Mega Drive / Genesis | Motorola 68000 and Z80 | `.md`, `.gen`, `.bin` and `.smd` files up to 4 MB |
| NES | 6502 (2A03) | iNES files with mapper 0, 1, 2, 3, 4, 7, 11, 34, 66 or 71 |
| Atari 2600 | 6502 | 2K, 4K, F8, F6, F4 (each with or without Superchip), FA, E0, 3F |
| Atari 5200 | 6502 | Up to 32K |
| Atari 7800 | 6502 | Up to 48K, and SuperGame banks; POKEY at `$4000` |
| Atari Lynx | 65SC02 | LNX files, plain dumps, and programs for RAM (BS93) |
| PC Engine / TurboGrafx-16 / SuperGrafx | HuC6280 | HuCards up to 1 MB, and the Street Fighter II mapper; either bit order. CDs with a [System Card](#pc-engine-cds) |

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
`--hold [PLAYER:]BUTTON[@FRAME]`, `--save FILE`, `--settings FILE`, `--configure`, `--software`, `--verbose`.

The consoles that draw 3D (PlayStation, Nintendo 64) draw with the graphics
card, through [wgpu](https://wgpu.rs) compute shaders, at the console's own
resolution. The picture is still written into the console's video memory, so
programs can read it back. Without a usable card, or with `--software`, the
processor draws. The pictures are the same either way.

Gamepads work as soon as they are connected, also during the game. The first
one controls player 1, the second player 2 and so on; if there are more than
players, they start over. When one is unplugged, the others keep their players,
and the next one connected takes its place.

| Console | Players |
| --- | --- |
| Super Nintendo, NES, Master System, Mega Drive, Atari 2600, Atari 7800 | 2 |
| Atari 5200, PC Engine | 4 |
| PlayStation | 2 |
| Nintendo 64 | 4 |
| Game Boy, Game Boy Color, Game Boy Advance, Atari Lynx | 1 |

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
| Atari Lynx | L = Option 1, R = Option 2, Start = Pause |
| Master System | B = button 1, A = button 2, Start = Pause, Select = Reset |
| Mega Drive | Y = A, B = B, A = C; with `--with six-buttons` L, X, R = X, Y, Z and Select = Mode |
| PC Engine | A = I, B = II, Start = Run; with `--with six-buttons` X, Y, L, R = III to VI |
| PlayStation | B = cross, A = circle, Y = square, X = triangle, L = L1, L2 = L2 |
| Nintendo 64 | L2 = Z; X, Y, Select, R2 = C up, left, down, right; the directions are the stick (`--with dpad`: the d-pad) |

To change keys and gamepad buttons, press `F1` in the game or start it with
`--configure`. "Next player" shows the settings of the other players. Where the
actions do not fit on one page, Left and Right (or the arrows at the top) turn
the page. The menu works with keyboard, mouse and gamepad, and saves to
`settings.json` next to the program (or the `--settings` file), which can also be
written by hand:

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

## PlayStation

```powershell
target\release\binlift.exe lift game.cue -o out\game    # or a .bin, .iso or PS-X EXE
out\game\build.cmd
out\game\slus_005_94.exe --disc game.cue                 # or name the image like the program
```

The program on the disc that `SYSTEM.CNF` names is lifted; the disc is still
needed to run it. No BIOS image is needed or used: the runtime provides the
calls itself. Code that a game loads from the disc while it runs (overlays) is
not lifted but interpreted, which is slower.

This has only been tested with a program written for that, not with commercial
games, so expect some not to work. Missing are:

* XA and CD audio, so films play without their sound;
* reverberation, noise and the sound interrupt;
* analogue controllers, BIOS threads, and BIOS functions that are rarely used,
  which are reported when called;
* cycle-exact timing, the CPU's load delay slot, and the overflow traps of
  `add` and `sub`.

The end-to-end test builds its program with rustc's MIPS backend and needs the
`rust-src` component (`rustup component add rust-src`).

## Nintendo 64

```powershell
target\release\binlift.exe build game.z64 -o game.exe
```

The megabyte that the console's boot code copies to RAM is lifted; code that a
program loads later (overlays) is interpreted. No PIF ROM is needed. The
cartridge is built into the program.

Provided are the VR4300 with its floating point unit and TLB, the signal
processor (RSP) and graphics processor (RDP), the video interface, sound output,
cartridge and controller DMA, the timer and interrupts, four controllers, a
Controller Pak in the first one, and EEPROM, SRAM and FlashRAM saves
(`--with eeprom16k` for the larger EEPROM).

The RSP interprets whatever microcode the program loads, including its vector
unit, so graphics and sound come from the game's own code. The RDP draws
triangles and rectangles with shading, textures in the console's formats, the
colour combiner, the blender and the depth buffer. Its pictures are not exact to
the console's.

Missing are:

* in the RDP: anti-aliasing, mipmaps, dithering and noise, chroma keys and YUV
  textures (which some games use for video);
* boot code that loads the program in another way, such as libdragon's;
* Rumble and Transfer Paks, PAL timing, delivery of TLB misses and the FPU's
  exceptions, and cycle-exact timing.

The only commercial game tried is Super Mario 64 (US), which was run without a
window from the title screen into the castle grounds; much of its code is loaded
later and therefore interpreted. Expect problems with other games. Otherwise it
has been tested with unit tests of the two processors and with a program written
for that. The test (`cargo test -p binlift --test n64`) builds it with rustc and
needs the `rust-src` component.

## Windows executables
A 32-bit or 64-bit `.exe` is rebuilt into one that runs:

```powershell
target\release\binlift.exe lift app.exe -o out\app    # writes the folder
out\app\build.cmd -o app2.exe                         # app2.exe and app_lifted.dll
target\release\binlift.exe build app.exe -o app2.exe  # both steps at once
```

The folder holds the lifted code, a patched copy of the program in `image/`, and
a build script for the program's width. `app2.exe` is the original with its data,
imports and resources where they were and its code no longer executable; the
lifted code is in the DLL. Keep the two together, along with anything the
original loads from beside itself, such as `.mui` files (renamed to match). The
x86 instructions covered are those from the 8086 to desktop Skylake.

32-bit programs need the runtime built for them once:

```powershell
rustup target add i686-pc-windows-msvc
cargo build --release -p pe-runtime --target i686-pc-windows-msvc
```

Not handled yet: DLLs, exceptions thrown through lifted
code, the `LOCK` prefix (programs whose threads share data can misbehave), and
packed or self-modifying code. Code that was not found is reported by address.

## Experimental: finding pointers

The first stage of widening a 32-bit Windows program to 64 bits. It is only a
report: it changes nothing and produces no 64-bit program, and `--undo all` does
not include it.

```powershell
target\release\binlift.exe lift app.exe -o out\app --undo find-pointers [--pdb app.pdb]
```

`find-pointers.txt` says for each 4-byte load and global whether it is a pointer,
a number, both (the evidence conflicts) or unproven, with a type name if known.

| Evidence | Used for |
| --- | --- |
| Relocation table | Which constants and globals are addresses |
| Windows and C signatures, read from the SDK headers with clang | Arguments and results of imports |
| Registers, stack slots, globals, fields and calls | Carrying types from where they are known |
| C++ vtables and MSVC type names | Object pointers in methods |
| PDB (`llvm-pdbutil`) | Types of globals and parameters |

It is a guess from evidence, not a proof. Values that are equal share a type, so
one wrong link can turn a large group into "both": on 32-bit calculator, without
symbols, that is about a sixth of the loads. Local variables' symbols and runtime
tracing are not used.

## Bootable discs

A bootable x86 CD image becomes assembly that can be edited and rebuilt. This is
for recompiling a system as it is, not for porting it.

```powershell
target\release\binlift.exe lift dos.iso -o out\dos   # needs nasm
out\dos\build.cmd -o dos2.iso
```

| Path | Contents |
| --- | --- |
| `src/<area>/<file>/main.asm` | One folder per binary: the boot sector, the floppy it boots from, and the disc |
| `src/.../llvm/` | For 32 and 64-bit programs, their LLVM IR as well |
| `files/` | Everything else, as it was |
| `binaries.txt` | What each binary is and how much of it was read as code |

Unedited, the rebuilt image is identical to the original. An edited file may grow
only as far as the space it already has. Branches use labels, so instructions can
move within a binary, but addresses held in data or immediates are plain numbers:
inserting bytes can break them. Lines like `mov_ bp, sp` are the other encoding
of `mov bp, sp`; bytes that were not recognised as code stay as `db`.

Cabinet files are not unpacked, so the binaries inside them (most of Windows 95)
are not lifted. Only ISO 9660 discs with an El Torito boot record are read. The
assembly goes into the rebuilt image for Windows programs too; their LLVM output
needs a newer Windows than the one on such discs.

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
| `lift-6502` | The 6502 and 2A03, with undocumented instructions, the 65SC02 and HuC6280, and a small assembler |
| `lift-x86` | x86 from the 8086 to Skylake, in real, protected and long mode |
| `lift-mips` | MIPS I as in the PlayStation, the MIPS III of the Nintendo 64; a branch and its delay slot lift as one instruction |
| `lift-ps1` | PS-X EXE files, disc images and ISO 9660 |
| `lift-n64`, `n64-machine`, `n64-runtime` | Nintendo 64 ROMs, the console around the CPU, and the library that recompiled programs link to |
| `ps1-machine`, `ps1-runtime` | The PlayStation hardware and BIOS, and the library that recompiled programs link to |
| `lift-gpu` | The tiled rasterizer in wgpu compute shaders that the 3D consoles share |
| `lift-formats` | ELF and PE loaders; recognises Mach-O, NDS and WebAssembly |
| `pe-runtime` | The glue between lifted x86 code and Windows |
| `lift-gba` | GBA ROM format, memory map, embedded data |
| `lift-sm83`, `lift-gb` | The Game Boy's CPU with a small assembler, and its cartridge formats |
| `gb-runtime`, `sm83-runtime` | The Game Boy and Game Boy Color around the CPU, and the library that recompiled programs link to |
| `lift-65816`, `lift-snes` | The Super Nintendo's CPU with a small assembler, and its cartridge formats |
| `snes-machine`, `snes-runtime` | The Super Nintendo around the CPU, including its sound processor, and the library that recompiled programs link to |
| `lift-z80`, `lift-sms` | The Z80 with a small assembler, and the Master System's cartridge format and mappers |
| `sms-runtime`, `z80-runtime` | The Master System around the CPU, and the library that recompiled programs link to |
| `lift-m68k`, `lift-megadrive` | The Mega Drive's CPU, a 68000 with a small assembler, and its cartridge format |
| `megadrive-machine`, `megadrive-runtime` | The Mega Drive around the CPU, including its sound processor, and the library that recompiled programs link to |
| `lift-nes`, `lift-atari` | ROM formats and bank switching of the 6502 consoles, and firmware for the 5200 |
| `lift-lynx`, `lift-pce` | ROM formats of the Atari Lynx, with its encrypted loader, and the PC Engine |
| `lift-analysis` | Code discovery, toolchain detection, transforms |
| `lift-llvm` | LLVM IR output. Its docs describe the execution model |
| `lift-runtime` | Window, sound, keyboard and gamepad input and their settings for any guest, with minifb as the first backend |
| `gba-runtime` | The GBA hardware and BIOS, on top of `lift-runtime` |
| `mos6502-machine` | What all 6502 consoles share: dispatch, exact timing, interrupts |
| `nes-runtime`, `atari-runtime`, `lynx-runtime`, `pce-runtime` | The hardware around the CPU, as a `mos6502_machine::Bus` each |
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

## Super Nintendo

```powershell
target\release\binlift.exe build game.sfc -o game.exe
```

The width of the 65C816's registers changes what its instructions mean, so the
same address is lifted once for each width it runs with. As with the Lynx,
`lift` first runs the program to find code (`--observe N`). The sound processor
is always interpreted, and no boot ROM of it is needed.

`cargo test -p binlift --test snes` checks a program written for it: picture,
sound, interrupts, DMA, controllers and save memory, interpreted and
recompiled.

## Sega Mega Drive

```powershell
target\release\binlift.exe build game.md -o game.exe
```

`lift` first runs the program to find where its computed jumps lead
(`--observe N`). The Z80, which mostly drives the sound, is always interpreted.
No boot ROM is needed. The region comes from the cartridge header; `--with pal`,
`ntsc` or `japanese` overrides it, and `--with six-buttons` connects the newer
controllers.

`cargo test -p binlift --test megadrive` checks a program written for it:
picture, sound, interrupts, DMA, controllers and save memory, interpreted and
recompiled.

## How it stays correct

Finding all code in a binary is undecidable, so the lifter does not depend on
it. Code that was missed, or that a program copies to RAM, is interpreted at run
time using the same instruction definitions. See `lift-llvm` for how calls,
interrupts and context switches are handled.

With bank switching, one address can hold different code at different times.
`lift_core::banking` describes how banks are told apart; where the lifter cannot
know which one is mapped, the runtime decides.

Much code can only be told apart from data by running it. So for most consoles
`lift` also makes a trial run of 7200 pictures (`--observe N` changes that, 0
turns it off): it watches the demonstration first, then plays, and lifts what it
saw. This covers the NES, Atari consoles, PC Engine, Game Boy, GBA, Super
Nintendo, Master System and Mega Drive.

An Atari Lynx cartridge does not say where its code will be: programs load it
from there to RAM by themselves. So `lift` first runs the program for 7200
pictures (`--observe N` changes that), pressing buttons now and then, and lifts
the code that it finds in memory. What a program loads later, such as further
levels with code of their own, is interpreted. Where a program changes the
operands of its instructions, the lifted code reads them from memory; where it
changes the opcode, the instruction is interpreted. A higher `N` finds more.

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

### PC Engine CDs

The console runs a disc with the program on its System Card, so that is what you
recompile, and the disc goes with it. You need the ROM of the card. The program is
run for some time to find the code that it loads from the disc, as described above.

```
binlift build syscard3.pce --disc game.cue --observe 3600 -o game.exe
game.exe --disc game.cue                 # or name the sheet game.cue, beside the program
```

The drive has the memory of a Super System Card and an Arcade Card.

### Optional hardware

`--with NAME` adds or selects hardware. For the PC Engine that is `six-buttons`,
`supergrafx` (chosen by itself if the program seems to need it), `pc-engine` (never
a SuperGrafx) and `japanese`. Many games do not work with six buttons. For the Master System,
`japanese` selects a Japanese console.

`--link N` runs up to four Atari Lynx consoles side by side, connected by a ComLynx
cable. Player 2 has the second console, and so on.

Games save to the `.sav` file beside the program: battery-backed memory on the NES and Super Nintendo,
EEPROM on the Lynx, cartridge memory on the Master System, cartridge memory or EEPROM on the Mega Drive, the 2 KB of a
CD-ROM drive on the PC Engine, cartridge memory and clock on the Game Boy, SRAM, Flash or EEPROM on the Game Boy
Advance, and EEPROM, SRAM, FlashRAM and the Controller Pak on the Nintendo 64. A program run with `binlift interp`
keeps saves only with `--save FILE`.

The PlayStation keeps them differently:

* PlayStation: the `.sav` file is the memory card in the first slot and `.2.sav` the one in the second, in the
  usual 128 KB layout of raw card images.

The Mega Drive's EEPROM cartridges are known by their product codes, so a game that is not in the list in
`crates/lift-megadrive/src/eeprom.rs` may not save.

A Game Boy Color program runs in colour; `--with dmg` runs it on an original Game Boy if it can.

## Not supported yet

* Super Nintendo: cartridges with a coprocessor (Super FX, SA-1, DSP and others), the
  mouse and light guns, changes to the picture within a line, and interlace.
  Sound is interpolated differently from the original and timing is not
  cycle-exact. Only tested with a program written for that, not with commercial
  games or test ROMs.
* Mega Drive: cartridges over 4 MB (which switch banks), add-ons
  such as the CD drive and 32X, interlace, the Master System mode, changes to the
  picture within a line and the SSG-EG envelopes of the FM chip. The FM sound and
  the timing of the CPU, the Z80 and DMA are approximate. Only tested with a
  program written for that, not with commercial games or test ROMs.
* Game Boy: the link cable (a transfer finds nobody there), the infrared port, the Super Game Boy,
  other bank controllers, changes to the picture within a line, the `HALT` bug, and boot ROMs. Only
  tested with programs written for that, not with commercial games or test ROMs.
* Master System: the Game Gear, the FM sound unit, the light gun and paddles,
  the older TMS9918 video modes, the 224 and 240-line pictures, the Korean
  mappers, PAL timing and cycle-exact timing. ROMs without a header are
  identified by how they start. Only tested with a program written for that, not
  with commercial games or test ROMs.
* GBA: the link port, the sound driver in the BIOS, and
  cycle-exact timing.
* NES: other mappers, adapters for four players, the light gun, and PAL timing.
* Atari: paddles, analogue positions of the 5200's stick, light guns, DPC and E7 cartridges, 5200
  bank switching, and PAL colours.
* PlayStation: see [above](#playstation).
* Nintendo 64: see [above](#nintendo-64).
* PC Engine: the graphics on some music discs (CD+G), and discs as anything but
  `.cue` sheets with `BINARY` or `WAVE` files. Six-button controllers follow a
  description from memory, not a measured one.
* The 6502 consoles have only been tested with programs written for that, not
  with commercial games. ROMs without a header are identified by heuristics.
* The Atari 5200 and Lynx use a replacement for the original firmware. Games that call
  undocumented parts of the original will not work.
* Playing sound on systems other than Windows.
* Building the output has only been tested on Windows.
