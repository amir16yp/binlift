# binlift

Lifts executables to LLVM IR that compiles back into a native program.

A ROM goes in, and a folder comes out with LLVM IR, the extracted data, a
runtime library and a build script. The script needs only clang 19 or newer.

| Console | CPU | Cartridges |
| --- | --- | --- |
| Game Boy, Game Boy Color | SM83 | `.gb` and `.gbc` files without bank controller or with MBC1 (also multicarts), MBC2, MBC3 (with its clock), MBC5, MBC6, MBC7 (the d-pad tilts), MMM01, TAMA5, HuC1, HuC3, the Camera's, or Wisdom Tree's |
| Game Boy Advance | ARM7TDMI | All; SRAM, Flash and EEPROM saves |
| PlayStation | MIPS R3000A with GTE | PS-X EXE files and disc images (`.bin`/`.cue`, `.iso`); experimental |
| PlayStation 2 | MIPS R5900 with both vector units | ELF files and disc images (.iso); [experimental](#playstation-2), no commercial game reaches play yet |
| Nintendo 64 | VR4300 (64-bit MIPS III) | `.z64`, `.v64` and `.n64` files; [early](#nintendo-64), Super Mario 64 gets into the game |
| Super Nintendo | 65C816 and SPC700 | `.sfc` and `.smc` files, LoROM, ExLoROM, HiROM and ExHiROM; without coprocessor, or with [a Super FX, SA-1, Cx4, DSP or ST01x](#chips-on-the-cartridge) |
| Sega Master System | Z80 | `.sms` files without mapper (up to 48 KB), or with the Sega, Codemasters, Korean, Korean MSX-style (also Nemesis) or 4 PAK mapper |
| Sega Mega Drive / Genesis | Motorola 68000 and Z80 | `.md`, `.gen`, `.bin` and `.smd` files, larger ones than 4 MB with Super Street Fighter II's bank switching (switched banks are recompiled where a trial run sees code in them, else interpreted); Virtua Racing's SVP included |
| NES | 6502 (2A03) | iNES files with mapper 0-5, 7, 9-11, 13, 16, 18, 19, 21-26, 30, 32-34, 65-71, 73, 75, 76, 78-80, 85-89, 93-95, 101, 113, 118, 119, 140, 146, 152, 154, 159, 184, 206, 232 or 240 |
| Atari 2600 | 6502 | 2K, 4K, F8, F6, F4 (each with or without Superchip), FA, E0, E7, 3F, 3E, F0, EF, DF, BF, UA, 0840, CommaVid; and the Harmony's DPC+, CDF, CDFJ and CDFJ+ |
| Atari 5200 | 6502 | Up to 32K |
| Atari 7800 | 6502 | Up to 48K, and the SuperGame, Activision and Absolute boards, with their RAM; POKEY at `$4000`, `$440` or `$450` |
| Atari Lynx | 65SC02 | LNX files, plain dumps, and programs for RAM (BS93) |
| PC Engine / TurboGrafx-16 / SuperGrafx | HuC6280 | HuCards up to 1 MB, the Street Fighter II mapper and Populous's RAM; either bit order. CDs with a [System Card](#pc-engine-cds) |

```powershell
cargo build --release --workspace
target\release\binlift.exe detect game.gba          # format, ISA, toolchain, transforms
target\release\binlift.exe lift game.gba -o out\game
out\game\build.cmd                                  # or build.sh on macOS and Linux
out\game\game.exe                                   # opens a window
```

The build script compiles with `-O2`. Its arguments are passed to clang after
that, so `build.cmd -O3 -march=native` overrides the level and `build.cmd -g`
keeps it. `-o FILE` sets the output and `-j N` the number of parallel jobs.

`binlift build game.gba -o game.exe` does the lifting and building in one step.
`binlift interp game.gba` runs a ROM without lifting it, as a reference.

## Window and graphics

`--backend` of `binlift build` and `binlift lift` chooses what a 2D or 3D console
program shows its picture with. Only that library is built into the program.

| `--backend` | Window | Graphics card | Needs |
| --- | --- | --- | --- |
| `wgpu` (default) | [winit](https://github.com/rust-windowing/winit), drawn with wgpu | Draws the 3D consoles, and 2D ones as described under [Recompiled programs](#recompiled-programs) | Nothing |
| `minifb` | [minifb](https://github.com/emoon/rust_minifb) | Not used | Nothing |
| `sdl` | [SDL 2](https://libsdl.org) | Not used | SDL 2 installed, to build and to run (`brew install sdl2`) |

```bash
binlift build game.gba --backend sdl -o game
```

Without the graphics card the processor draws everything, which is much slower
for the 3D consoles. Given a folder that was lifted before, `build --backend`
changes its runtime library.

The runtimes that `cargo build --workspace` makes are those of `wgpu`. For
`minifb` and `sdl`, `binlift` runs cargo the first time to build the one it
needs, into `target/backends/`, so this takes the source of `binlift` and Rust.

## In a browser

The 2D consoles (all but PlayStation, PlayStation 2 and Nintendo 64) and some
[32-bit Windows programs](#windows-programs-in-a-browser) can also be built as
WebAssembly. For consoles, that needs the runtimes for
`wasm32` once, and `wasm-ld`, which comes with LLVM:

```powershell
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown -p gba-runtime -p sm83-runtime -p z80-runtime -p mos6502-runtime -p snes-runtime -p megadrive-runtime
target\release\binlift.exe build game.gba --web -o game-web
python -m http.server -d game-web              # then open http://localhost:8000
```

`lift --web` adds `build-web.cmd` (`build-web.sh` on Unix) to the output folder,
beside the native build script. It makes a folder `web` with `game.wasm.gz`, which
holds the program and the game's data, and a small page. Any static web server
will do, over https or on localhost; opening `index.html` from disk will not.
The program runs in a Web Worker on shared memory, so the page installs a
service worker that adds the two headers browsers require for that.

Keys and gamepad buttons are the defaults below; there is no settings menu, and
`settings.json` is not read. Escape quits. Sound starts with the first click or
key press. Saved data is kept in the browser's local storage. Options go in the
address, as in `?args=--mute%20--verbose`. Pictures are drawn by the processor,
and `--link` and PC Engine CDs do not work. A program that uses the
[Super Nintendo's mouse](#optional-hardware) gets it from the mouse over the picture.

### Windows programs in a browser

A 32-bit Windows program is built with its Windows calls answered by a runtime
of its own, `win-web`, with Direct3D 8 and 9 and OpenGL drawn by WebGPU, and
DirectSound played by Web Audio. It has been tried with few games, so expect
another to stop at a function that is not written yet; the page names it.

```sh
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown -p win-web
target/release/binlift build game.exe --web -o game-web
python3 -m http.server -d game-web              # then open http://localhost:8000
```

It needs a clang that can compile for `wasm32` (Apple's cannot; set `$CLANG` if
the one to use is not found) and `wasm-ld`, which comes with LLVM and with Rust
(set `$WASM_LD` if it is not found).

The files that go along are those of the program's folder that the program
names: by name, by a pattern such as `data_%02d.pak`, or by extension. They are
listed in `files.txt` in the output of `lift`. Add others with `--include PATH`,
which takes a file, a folder or a pattern and can be given more than once. When
the program asks for a file of its folder that was left out, the browser's
console says which. The page's icon is the program's.

Files of 4 MB and more are put into the build in pieces of 1 MB, which the
program's worker fetches as it reads them, so a game of gigabytes starts without
downloading them and any static server will do. The DLLs that come with the
program are rebuilt into it and started as Windows would. All of this has to fit
into 512 MB of memory.

Programs in [`metadbs/build-args.json`](#build-arguments) need no `--include`
given by hand.

The folder holds the program and its files, so putting it on a public server
gives them away.

The browser needs WebGPU. A click on Play starts the program, as sound needs
one. A program that reads the mouse through DirectInput gets it from the first
click in the picture until Escape, which the program is given too. What the
program saves is kept in local storage.

Direct3D 9 has shaders of versions 1 to 3, the fixed stages, render targets and
reading back what was drawn. Not there are wireframes (drawn solid), queries
other than for events, additional swap chains, depth textures, vertex blending
and multisampling. `d3dx9_NN.dll` has no replacement; most programs of its time
have D3DX built in. Direct3D 8 has no pixel shaders, and its released textures
and vertex buffers are not freed.

OpenGL is version 3.0 with four texture units, S3TC, cube maps and the texture
environments of `ARB_texture_env_combine` and `ARB_texture_env_dot3`, with all
that 1.5 has: display lists, evaluators, selection and feedback, stipples, 3D
textures, accumulation and reading depths and stencils. Smooth points and lines
are drawn with hard edges, polygon offset moves filled polygons only, and the
front and back buffers are one picture. `wglUseFontBitmaps`,
`wglUseFontOutlines` and `wglSwapMultipleBuffers` are not there.

A depth texture that is asked to be smooth compares four depths and mixes what
comes of them, but not a cube's. An occlusion query says whether anything passed, but
the number may not be that of the samples, as WebGPU does not promise it. Points
do not fade below their threshold size.

Shaders in GLSL 1.10 to 1.30 are translated to WGSL, also under the names of
`ARB_shader_objects`. Planes
of `glClipPlane` cut what a vertex shader that writes `gl_ClipVertex` places, and
`noise` gives smooth numbers of this project's own, not any card's. The translator is this
project's own and has been tried on test programs only, not on a game's shaders.

There are pixel buffers, textures of sRGB, and framebuffer objects by the names
of OpenGL 3.0 and of `EXT_framebuffer_object`, with up to eight colors. Their
a blit copies stencils only of the whole of a buffer to one of its size.
`glLogicOp` works in them, and in the first color alone.

Of OpenGL 3.0 there are GLSL 1.30, vertex array objects, mapping a range of a
buffer, `glClearBuffer*`, `glColorMaski`, whole numbers for attributes and
uniforms, `glGetStringi`, and textures and renderbuffers of floating numbers
(RGBA, RGB, RG and R, of 16 and 32 bits), which are drawn to, sampled and read
back without clamping. `glClearBuffer*` clears them to what is given, while
`glClear` still clamps to 0 to 1. Those of
`R11F_G11F_B10F` and `RGB9_E5` are kept as 16 bits but only take ordinary
floating data. There are arrays of textures of two dimensions, whose layers can
be drawn to and compared with a depth in a shader, arrays of textures of one
dimension, textures read by vertex shaders, and textures of whole
numbers. Whole numbers keep all 32 bits everywhere: in uniforms, attributes,
what passes between shaders, textures, what is drawn, clears, readbacks and
transform feedback. A sampler of them reads the texel that is nearest, of the
largest level only, and takes no samplerCube; textures of them are not
multisampled, get no mipmaps and are blitted only to one of the same format and
size. There are transform feedback,
conditional rendering, discarding of all that is rasterized and blending that is
turned on for some colors alone. Transform feedback draws once more for each
register that it keeps and waits for the result of each draw of the program, so
it is slow, and keeps at most a million vertices a draw.

A multisampled renderbuffer has four samples, whatever number is asked for, or
one if it holds numbers of 32 bits; `GL_SAMPLE_ALPHA_TO_COVERAGE` works with it.
`GL_MULTISAMPLE` cannot be turned off. A window has four samples if its format
was chosen with `wglChoosePixelFormatARB` (`WGL_ARB_multisample`); its depths
are then not read back.

Its extensions are those that games of 2003 look for: vertex buffers
(`ARB_vertex_buffer_object`), vertex and fragment programs
(`ARB_vertex_program`, `ARB_fragment_program`), NVIDIA's register combiners,
vertex array range, fences and fog by distance, and ATI's fragment shaders,
vertex array objects, element arrays and PN triangles. Programs become WGSL.
`GL_EXTENSIONS` names both makers' at once, which no card did, so a program takes
whichever it looks for first. `NV_texture_shader`, `NV_vertex_program`,
and `ATI_envmap_bumpmap` are not there. ATI's were written from their
specifications and compared with the same pictures made by fragment programs, not
with an ATI card.

MIDI, also in streams, is played by a small synthesizer, so its instruments only
resemble those of Windows. The converters of `msacm32` are those for PCM, A-law,
mu-law and both kinds of ADPCM.

`waveOut` plays 8 and 16 bit PCM, and winmm's mixer sets how loud the page is.
The first gamepad is winmm's joystick. The gamma ramp of the screen is applied
to the picture.

GDI draws in software: device contexts, bitmaps and DIB sections, pens, brushes,
shapes, paths, regions and clipping, blits with every raster operation, alpha
blending, gradients, palettes, mappings and world transforms, `WM_PAINT`, and
text in the browser's fonts, so its widths are not exactly those of Windows. Of
GDI+, which works on the same surfaces, there are solid and linear gradient
brushes, pens, shapes, paths, images (BMP, PNG, JPEG, GIF) and text. Metafiles,
printing, glyph outlines and color management are not there, nor in GDI+ path
gradient and texture brushes, curves through points, dashed lines, image color
matrices or saving images.

Of `msvcrt.dll` there are the C functions that the macOS build replaces and the
usual others: memory, strings of both widths, `printf` and `scanf`, files by
stream and by number in text and binary mode, mathematics, sorting, `setjmp` and
`longjmp`, time, and the startup of Microsoft's programs. Console output goes to
the browser's log, nothing is typed, and the only locale is "C". Its C++ classes,
multibyte (`_mbs…`) functions, `_spawn` and `conio` are not there. Newer C
libraries are replaced only where they share these names.

Programs have DirectDraw 1 to 7, drawn by the processor as on macOS, with
Direct3D 1 to 7 on its surfaces, drawn by WebGPU as version 9 is.

Not there otherwise: recording and CDs,
dialog boxes and controls, the clipboard, game controllers through DirectInput
and the network. Exceptions that a program raises end it. DirectShow says at
once that a video is over.

`cargo test -p binlift --test windows_web` rebuilds eight test programs and runs
them in Node; on Windows it also compares two with what Windows itself does. It
is skipped where clang, LLVM's tools, Node or a built `win-web` are missing.

## Output folder

| Path | Contents |
| --- | --- |
| `main.ll`, `code/*.ll` | Lifted code, annotated with the original disassembly |
| `data.c`, `data/*.bin` | The original bytes by address. Edit data, keep the file size, rebuild. Editing machine code here does not change the lifted code |
| `data/decoded/` | Decompressed LZ77, Huffman and run-length resources, for inspection |
| `data/strings.txt`, `manifest.json` | Strings, and an index of everything |
| `runtime/`, `build.*` | What is needed to recompile. Unchanged modules are not rebuilt |

## Databases of known programs

`metadbs` holds what is known about particular programs. binlift looks for it in
the current directory and beside itself.

### Build arguments

`metadbs/build-args.json` has the arguments that a program is built with, by the
SHA-256 of its file, which `detect` prints:

```json
{
  "f1be638f088cca9913bb194d980321a4a8a5b7ee1384858a56fbd60937ac0832": {
    "name": "Tank-O-Box, engine.exe",
    "web": ["--include", "data_00.rar", "--include", "Samples"]
  }
}
```

`lift` and `build` add those of `web` when `--web` is given, and say so. Paths are
relative to the program's folder. Arguments given by hand are added to them; of
an option that takes one value, the one given by hand counts.
`--no-build-args` leaves the database out.

### Symbols

Names from published disassemblies, and from the PDBs of Windows programs, are written into the LLVM IR, as function
names and as comments on the instructions that use them. They change nothing
that the program does.

```powershell
target\release\binlift.exe lift game.smc -o out\game                    # looks in .\metadbs\symbols
target\release\binlift.exe lift game.smc -o out\game --symbols elsewhere
target\release\binlift.exe detect game.smc                              # prints the sha1
```

There is one file per program, `metadbs/symbols/<platform>/<sha1>.json`; the hash is
taken without copier or iNES headers, and of N64 ROMs in `.z64` byte order.
Each symbol has an `addr`, a `kind` (`function`, `code` or `data`), a `name`,
and optionally `space` (`cpu`, the default, or `rom` for a file offset), `size`,
`note` and `mode`. A function with a `mode` (the register widths) is also lifted
where nothing else leads to it.

#### Windows programs

Names come from the program's PDB without being asked for: the one given with
`--pdb`, else the one where the program says it was built, else a file of that
name beside the program. So do those of the PDBs of the DLLs that are lifted with
it. It takes `llvm-pdbutil` on the `PATH`, and a PDB of the same build. Public
symbols name what has no other record, so a stripped PDB helps too. Functions
that a PDB lists are lifted even if nothing else leads to them. A PDB does not
say how large a variable is, so only instructions that name its first byte are
commented.

Names can also be written by hand, in `metadbs/symbols/windows/<sha1>.json`, with
the `sha1` of the program file as `detect` prints it and the addresses that the
file is linked for, also where binlift moves the program. Where both name an
address, these count over the PDB's.

```json
{
  "sha1": "…",
  "symbols": [
    { "addr": "0x401000", "kind": "function", "name": "update" },
    { "addr": "0x403000", "kind": "data", "name": "table", "size": 16 }
  ]
}
```

#### Console games

| Game | Source |
| --- | --- |
| Super Mario World (USA) | [SMWDisX](https://github.com/IsoFrieze/SMWDisX) |
| Super Metroid | [snesrev/sm](https://github.com/snesrev/sm) |
| Zelda: A Link to the Past (USA) | [snesrev/zelda3](https://github.com/snesrev/zelda3) |
| Secret of Mana (USA) | [verdite-project/secret-of-mana-disasm](https://github.com/verdite-project/secret-of-mana-disasm) |
| Final Fantasy III (USA) 1.0 | [everything8215/ff6](https://github.com/everything8215/ff6), code only |

`tools/symbols/import_snes.py` makes these files from clones of the sources.

On the 65816, which variable an operand means depends on registers that the
lifter does not know. It takes the direct page to be 0 and the data bank to show
low memory, which is nearly always so; a name followed by `?` assumes that the
data bank is the program's. Operands are only resolved on the Super Nintendo
and in x86 programs; function names and labels work everywhere.

## Recompiled programs

All consoles have sound. It is played on Windows only so far; `--wav FILE`
records it on any system.

Default keys: arrows, `X` = A, `Z` = B, `A`/`D` = L/R, Enter = Start, Backspace
or right Shift = Select, `F1` = settings, Escape quits. Options: `--headless`,
`--frames N`, `--screenshot FILE`, `--wav FILE`, `--mute`,
`--hold [PLAYER:]BUTTON[@FRAME]`, `--point X,Y[,left][,right][@FRAME]` (the mouse, in percent
of the picture), `--save FILE`, `--settings FILE`, `--configure`, `--software`,
`--hardware`, `--verbose`.

The consoles that draw 3D (PlayStation, PlayStation 2, Nintendo 64) draw with the graphics
card, through [wgpu](https://wgpu.rs) compute shaders, at the console's own
resolution. The picture is still written into the console's video memory, so
programs can read it back.

The 2D consoles that draw a line at a time (SNES, Mega Drive) compose their
pictures on the card too: each line's registers and video memory are recorded
as the program leaves them, and the whole picture is drawn at once. What a
program can read about its sprites is still worked out by the processor. The
Master System, Game Boy, Game Boy Color and Game Boy Advance can do the same
with `--hardware`, but by default the processor draws them, which is no slower
for pictures that small. The NES, the Ataris, the Lynx and the PC Engine are drawn
by the processor only.

Without a usable card, or with `--software`, the processor draws everything. The
pictures are the same either way.

Gamepads work as soon as they are connected, also during the game. The first
one controls player 1, the second player 2 and so on; if there are more than
players, they start over. When one is unplugged, the others keep their players,
and the next one connected takes its place.

| Console | Players |
| --- | --- |
| Super Nintendo, NES, Master System, Mega Drive, Atari 2600, Atari 7800 | 2 |
| Atari 5200, PC Engine | 4 |
| PlayStation, PlayStation 2 | 2 |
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
| PlayStation, PlayStation 2 | B = cross, A = circle, Y = square, X = triangle, L = L1, L2 = L2 |
| Nintendo 64 | L2 = Z; X, Y, Select, R2 = C up, left, down, right; the directions are the stick (`--with dpad`: the d-pad) |

To change keys and gamepad buttons, press `F1` in the game or start it with
`--configure`. "Next player" shows the settings of the other players. Where the
actions do not fit on one page, Left and Right (or the arrows at the top) turn
the page. The menu works with keyboard, mouse and gamepad, and saves to
`settings.json` next to the program (or the `--settings` file), which can also be
written by hand:

The `HUD` button in the same menu turns a performance display on or off; it
takes effect with "Save" and applies to all platforms (`"hud": true` in the
file). It shows the frames per second and the speed relative to the console,
the time the console takes per frame (average and longest) and that as a share
of the time there is, the time to put the picture in the window, how many
instructions per frame had to be interpreted for want of lifted code (average
and most), and how much sound is waiting to be played. The interpreted count
covers the main processor and, where their code is recompiled, the processors on
cartridges, the Nintendo 64's signal processor and the PlayStation 2's I/O processor; the
sound processors that are always interpreted are left out. Frames are the
console's, so a game that draws a new picture only every other one still counts
them all. Screenshots do not include the display.

```json
{
  "hud": false,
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
lifted too where `lift` finds it in the disc's files, and otherwise interpreted,
which is slower.

This has only been tested with a program written for that, not with commercial
games, so expect some not to work. Missing are:

* XA and CD audio, so films play without their sound;
* reverberation, noise, pitch modulation and the sound interrupt;
* analogue controllers, BIOS threads, and BIOS functions that are rarely used,
  which are reported when called;
* cycle-exact timing, the CPU's load delay slot, and the overflow traps of
  `add` and `sub`.

The end-to-end test builds its program with rustc's MIPS backend and needs the
`rust-src` component (`rustup component add rust-src`).

## PlayStation 2

```powershell
target\release\binlift.exe build game.iso -o game.exe  # or an ELF file
game.exe --disc game.iso                               # or name the image like the program
```

The program on the disc that `SYSTEM.CNF` names is lifted; the disc is still
needed to run it. No BIOS image is needed or used.

The runtime provides the kernel's calls, the DMA controller, the timers, the
memory management unit, the graphics synthesizer, both vector units (VU0 in the
program's instructions, and microprograms of VU0 and VU1), the video decoder
(IPU) and the sound processor.

The second processor (the IOP) runs the modules that the disc brings: its
`IOPRP` image and every `.IRX` file, Sony's drivers and the game's own. They are
lifted into the program along with the game. What would come from the console's
boot ROM (the loaders of modules, interrupts, DMA, the heap and the like) is
provided by the runtime, as are the disc drive, the controllers, the memory
cards and the sound processor, with its reverberation and interrupts. On a disc
without an `IOPRP` image the runtime answers the second processor's services
itself.

What the graphics card does: drawing by the graphics synthesizer, antialiasing
included, and, for 16 macroblocks or more at once, the inverse cosine transform
of video and turning it into colours. Reading the video's bit stream, single
macroblocks, vector microprograms and sound are done on the processor.
Microprograms are interpreted, not lifted.

With the disc's modules running, the memory cards are the images `card1.ps2` and
`card2.ps2` in the folder `game.mc` beside the program, or in what `--save`
names. Without them, a card is a folder of ordinary files: `game.mc`, and
`game.mc2` for the second slot.

This has been tested with programs written for that. The one commercial game
tried gets through its controller and memory card prompts, then stays black and
silent. It has not reached play. Missing are:

* whatever that game waits for, which is not yet known;
* modules that are not `.IRX` files on the disc: those packed inside a game's own
  archives, and those only in the boot ROM.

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
self-modifying code. Code that was not found is reported by address.

What is left over when analysis is done, and reads as this program's code
rather than its data, is lifted too, so that the program can go there if
something does lead to it after all. `--no-orphans` turns this off. `binlift
orphans game.exe` lists such code, and what in the file may refer to it.

Packed programs, which hold their code compressed as UPX and kkrunchy leave it,
are unpacked first. No packer is known by name: binlift interprets the program's
own unpacker until it reaches the code it has written, and lifts what is in
memory then, with the imports that were looked up. This covers `.exe` files
whose unpacker only loads libraries, looks up functions and allocates memory.
It does not cover DLLs, or protectors that resist being interpreted; `binlift`
says why a program was not unpacked. Data appended to a packed file is lost.

### On macOS

A 32-bit or 64-bit `.exe` can be rebuilt into a macOS program. There is no Windows layer
to run it on: each call of a Windows function is rewritten in the lifted code
into a call that does the same on macOS, by one LLVM transform per subject.
`binlift detect app.exe` lists them, with the number of calls each changes.

```bash
binlift build app.exe -o app                   # on a Mac, --to macos is the default
binlift lift app.exe -o out/app                # or keep the folder
out/app/build.sh
```

| Option | |
| --- | --- |
| `--api LIST` | Which families to use, such as `win-files,win-crt`. All by default |
| `--identity NAME` | What programs find when they check which system runs them: `libernt` (the default), `windows`, or any product name |
| `--fast-memory` | Let the compiler optimise accesses to memory. Faster, but programs whose threads wait on each other may hang |
| `--keep-flags` | Keep every condition flag up to date across calls and returns. Try it if a program with hand-written code misbehaves |

Condition flags that no code was seen to read after a call or a return are not
written back there. On the Game Boy Advance, lifted code also reads and writes
work RAM and reads the cartridge itself, and calls the runtime only for
hardware and save memory.

The families are in `crates/lift-winapi/src/macos/`. Those for processes,
memory, files, the console, threads, time, text, the C library and random
numbers are LLVM IR. Windows, controls and dialogs, drawing, GDI+, OpenGL,
resources, the registry, locales, the shell, system information, users, COM and
devices are Objective-C, because the frameworks take structures by value. All
are copied into the output's `code/`, where they can be read and changed, and
`imports.txt` says what became of every import. A program that calls a function
that has no replacement ends and names it.

DLLs that come with the program are rebuilt too: those beside the `.exe` that it
imports or names, and those that these need. Each is lifted by itself, into
`libs/` of the output folder, and built as a `.dylib` in a folder named after the
program, `app.libs/`, which has to stay beside it. DLLs that come with Windows
are not among them: their functions are what the families replace. Libraries are
all loaded and their `DllMain` run before the program starts, and their
thread-local variables are not set up.

To support another function, add a line such as
`;= ok DeleteFileW(wpath) = unlink` to a family (`//=` in Objective-C).

The registry is kept in
`~/Library/Application Support/binlift/registry.plist`, or in the file that
`BINLIFT_REGISTRY` names. OpenGL is the system's own, which runs on Metal and
ends at version 4.1.

Standard buttons, text boxes and lists in windows and dialogs are those of
macOS. Common controls such as list views and tree views only take up their
space. Services, COM objects, permissions and devices are reported as missing.

A 32-bit program keeps its memory in a 4 GB window, and the Windows functions it
calls are written in C and Objective-C in `macos/win32/`. Fewer are written than
for 64-bit programs, its own DLLs are not rebuilt, and code that binlift did not
find ends the program with its address. The common x87 and MMX instructions are
compiled to the processor's own, inlined from `lift-x86/src/helpers`; the rest,
and x87 arithmetic at extended precision, are calls into the runtime, which does
it in software. Programs that use the x87 heavily still run several times slower
than on an x86.

Direct3D 8 (32-bit programs) and Direct3D 9 (both) are drawn with Metal:
fixed-function vertices with lighting, highlights, fog and texture coordinate
generation, up to eight texture stages, 2D, cube and volume textures, drawing
into textures, depth and stencil, blending, state blocks, and shaders of models
1 to 3. GDI is available to both widths.

Of Direct3D this is missing: user clip planes, multisampling, depth textures,
mipmaps generated for a texture, occlusion queries, palettes and patches;
`ProcessVertices` does the fixed-function transform only, and `GetDC` on a
surface is for 32-bit programs only. Of GDI: metafiles, printing, paths, scaled
coordinates, patterns of brushes and gradient triangles. Much of what is there
has not been tried by any program.

32-bit programs also have DirectInput 1 to 8 for the keyboard and mouse,
without game controllers, and DirectSound 8 with distance and panning for sounds placed
in space, without doppler shift, cones or effects. `BINLIFT_MUTE=1` silences it.

32-bit programs also have DirectDraw, with Direct3D 1 to 7 on its surfaces;
OpenGL with WGL and GLU, including pixel buffers and multisampling; MIDI, sound
input, the audio codecs and the mixer. Few of these have been tried by anything
but test programs.

The [README](../README.md#windows-programs-on-macos) lists the programs that
have been ported.

Not handled yet: Direct3D 10, 11 and 12, Vulkan, sockets, C++ exceptions and
`longjmp`, and translation of line endings in text files. Linux has no families
yet.

For scripts, `BINLIFT_HIDDEN=1` keeps windows off the screen,
`BINLIFT_SNAPSHOT=file.png` saves a picture of one, and
`BINLIFT_DIALOGS=text` prints message boxes.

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
| `lift-mips` | MIPS I as in the PlayStation, the MIPS III of the Nintendo 64, the PlayStation 2's R5900 and vector units; a branch and its delay slot lift as one instruction |
| `lift-ps1` | PS-X EXE files, disc images and ISO 9660 |
| `lift-ps2`, `ps2-machine`, `ps2-runtime` | PlayStation 2 programs, the console around the CPU, and the library that recompiled programs link to |
| `lift-n64`, `n64-machine`, `n64-runtime` | Nintendo 64 ROMs, the console around the CPU, and the library that recompiled programs link to |
| `ps1-machine`, `ps1-runtime` | The PlayStation hardware and BIOS, and the library that recompiled programs link to |
| `lift-gpu` | Drawing in wgpu compute shaders: a tiled rasterizer for the 3D consoles, a line compositor for the 2D ones |
| `lift-formats` | ELF and PE loaders; recognises Mach-O, NDS and WebAssembly |
| `lift-winapi` | Turns the Windows calls of a lifted program into calls of macOS |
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
| `lift-runtime` | Window, sound, keyboard and gamepad input and their settings for any guest; the window is made with wgpu, minifb or SDL |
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

## Chips on the cartridge

The processors on cartridges are recompiled too. What `lift` cannot find in
their code, or what they run from RAM, is interpreted; `--verbose` on the built
program says how much. `LIFT_CHIP_CHECK=1` runs the interpreter beside the
recompiled code of the Cx4, SVP, DSP, ST01x and Harmony, and reports any
difference.

| Chip | Console | Found by | Tried with |
| --- | --- | --- | --- |
| Super FX | SNES | header | the introductions of Star Fox, Yoshi's Island, Stunt Race FX and Vortex |
| SA-1 | SNES | header | Super Mario RPG, up to the file select; the introduction of Kirby Super Star |
| Cx4 | SNES | header | the introductions of Mega Man X2 and X3 |
| SVP | Mega Drive | header | test cartridge only |
| DSP-1 to DSP-4 | SNES | header and title | test firmware only |
| ST010, ST011, ST018 | SNES | header | test firmware only for the ST018; none for the ST01x |
| DPC+, CDF, CDFJ, CDFJ+ | Atari 2600 | signature of the driver | test cartridges for DPC+ and CDFJ only |

The DSP and ST chips keep their program inside, so they need a firmware dump of
your own. Put it beside the ROM as `dsp1.rom`, `dsp1b.rom`, `dsp2.rom`,
`dsp3.rom`, `dsp4.rom`, `st010.rom`, `st011.rom` (8 KB for a DSP, 52 KB for an
ST01x) or `st018.rom` (160 KB), or append it to the ROM. It becomes part of the
program that is built.

Timing of these chips is approximate. The Harmony's ARM takes the 6507 no time,
and of the ARM it runs only Thumb code, which is what its drivers call.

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
time using the same instruction definitions. (Game Boy Advance routines that the
trial run sees copied from the cartridge to RAM are lifted, and used while RAM
holds the same bytes.) See `lift-llvm` for how calls,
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
`japanese` selects a Japanese console. For the Super Nintendo, `mouse` plugs a mouse
into the first port in place of the controller, `mouse2` one into the second, and `pad` none.
Mario Paint has it by itself. Its hand goes where the pointer of your own mouse is; in other
programs, move that to a corner of the picture once to bring the two together.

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
* PlayStation 2: a card image or a folder for each card, described [above](#playstation-2).

The Mega Drive's EEPROM cartridges are known by their product codes, so a game that is not in the list in
`crates/lift-megadrive/src/eeprom.rs` may not save.

A Game Boy Color program runs in colour; `--with dmg` runs it on an original Game Boy if it can.

## Not supported yet

* Super Nintendo: the S-DD1, SPC7110, OBC1 and S-RTC chips, light guns and
  adapters for more controllers. Instructions, memory, DMA and the picture's lines
  take the time that they should, but the order of accesses within an instruction
  is not kept, and how the SA-1 and the CPU hold each other up is an average.
  Tested with the first minute or so of some commercial games, not with test ROMs.
* Mega Drive: bank switching other than Super Street Fighter II's (as unlicensed cartridges have), add-ons
  such as the CD drive and 32X, interlace, the Master System mode, changes to the
  picture within a line and the SSG-EG envelopes of the FM chip. The FM sound and
  the timing of the CPU, the Z80 and DMA are approximate. Only tested with a
  program written for that, not with commercial games or test ROMs.
* Game Boy: the link cable (a transfer finds nobody there), the infrared port, the Super Game Boy,
  unlicensed bank controllers, the flash memory of the MBC6, the clocks of the HuC3 and TAMA5, the Camera's sensor, changes to the picture within a line, the `HALT` bug, and boot ROMs. Only
  tested with programs written for that, not with commercial games or test ROMs.
* Master System: the Game Gear, the FM sound unit, the light gun and paddles,
  the older TMS9918 video modes, the 224 and 240-line pictures, other
  unlicensed mappers, PAL timing and cycle-exact timing. ROMs without a header are
  identified by how they start. Only tested with a program written for that, not
  with commercial games or test ROMs.
* GBA: the link port, the sound driver in the BIOS, and
  cycle-exact timing.
* NES: other mappers, the sound of the MMC5 and of the VRC6, VRC7, Namco 163 and
  Sunsoft boards, adapters for four players, the light gun, and PAL timing. Most boards are tested only
  by switching their banks, not with games.
* Atari: paddles, analogue positions of the 5200's stick, light guns, the original DPC and FE cartridges, 5200
  bank switching, the 7800's banked RAM, YM2151, Souper and bankset boards, and PAL colours.
* PlayStation: see [above](#playstation).
* PlayStation 2: see [above](#playstation-2).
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
