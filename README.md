# binlift

**binlift turns old console games and Windows programs into native programs for
modern computers, without needing their source code.**

You give it a compiled program, such as a Game Boy Advance ROM or a Windows
`.exe`. It translates the machine code inside into
[LLVM IR](https://llvm.org/docs/LangRef.html), a readable, portable form of code
that `clang` can compile. The result is a program you can run, and a folder of
code you can read, change and rebuild.

This is called *static recompilation*.

```text
game.gba ──► binlift lift ──► folder with LLVM IR, ──► clang ──► game.exe
                              data, runtime, script
```

## Why

Compiled software is tied to the machine it was made for. When only the binary
is left, the usual choices are to emulate that machine, or to spend months or
years rewriting the program by hand. binlift automates a middle way:

- **Run it natively.** The program's own code is compiled for your processor by
  an optimising compiler, instead of being decoded again each time it runs.
- **Study it.** The output is annotated with the original disassembly, and can
  use function and variable names from published disassemblies.
- **Change it.** Edit the lifted code or the extracted data, and rebuild.
- **Move it.** The same lifted game can be built for the desktop or, for 2D
  consoles, for the browser. Windows programs can be rebuilt for macOS, and,
  experimentally, [for the browser](#windows-programs-in-a-browser).

## What works

binlift is experimental. How far a program gets depends on the platform, and
most console support has been tested with small programs written for that purpose
rather than with commercial games.

| Input | State |
| --- | --- |
| Game Boy, Game Boy Color, Game Boy Advance | Supported |
| NES, Super Nintendo | Supported, including several cartridge chips |
| Master System, Mega Drive / Genesis | Supported |
| Atari 2600, 5200, 7800, Lynx | Supported |
| PC Engine / TurboGrafx-16, SuperGrafx | Supported; CDs need a System Card ROM |
| PlayStation | Experimental |
| Nintendo 64 | Early; Super Mario 64 gets into the game |
| PlayStation 2 | Experimental; no commercial game reaches play yet |
| Windows `.exe`, rebuilt for Windows | 32-bit and 64-bit, with [limits](docs/REFERENCE.md#windows-executables) |
| Windows `.exe`, rebuilt for macOS | 32-bit and 64-bit, with [limits](docs/REFERENCE.md#on-macos) |
| Windows `.exe`, rebuilt for the browser | Experimental; 32-bit only, [a few games tried](#games-tried) |
| Bootable x86 CD images | Become assembly that can be edited and rebuilt |

### Windows programs on macOS

binlift turns a Windows `.exe` into a native macOS program, without Wine or an
emulator. The program's x86 instructions are translated ahead of time into code
for your Mac's processor, Arm on Apple silicon, and its calls to Windows are
replaced with macOS equivalents: AppKit for windows and controls, Metal for
Direct3D, the system's OpenGL and Core Audio for sound.

```bash
target/release/binlift build game.exe -o game   # on a Mac
./game                                          # run it beside the game's files
```

A 32-bit program that uses SDL 2 is built against the Mac's own, in place of
its `SDL2.dll`: install it first with `brew install sdl2`.

Another program may stop at a Windows function that has no replacement yet, or
at code that binlift did not find; the message says which. The
[reference](docs/REFERENCE.md#on-macos) has the details.

### Windows programs in a browser

`--web` turns a 32-bit Windows program into a page: the program becomes
WebAssembly, Direct3D 8 and 9 and OpenGL are drawn with WebGPU, and DirectSound
is played with Web Audio. The build puts the program in
`game.wasm.gz`, which the page unpacks as it loads.

```bash
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown -p win-web
target/release/binlift build game.exe --web -o game-web
python3 -m http.server -d game-web              # then open http://localhost:8000
```

This needs a clang that can compile for `wasm32`, which Apple's cannot, and a
browser with WebGPU. The files of the game's folder that the program names go
into the page, and `--include PATH` adds others. For programs listed in
[`metadbs/build-args.json`](docs/REFERENCE.md#build-arguments), the right
arguments are added by themselves. The
[reference](docs/REFERENCE.md#windows-programs-in-a-browser) has the details.

### What a Windows program may use

| The program uses | macOS, 32-bit | macOS, 64-bit | Browser (32-bit) |
| --- | --- | --- | --- |
| Windows, messages, files, threads | Yes | Yes | Yes, in one window that fills the page |
| Dialogs and controls | Yes | Yes | Modal dialogs from the program's resources, with buttons, check boxes, text and progress bars; no typing into fields. Message boxes are only shown as a line of text |
| The C library, `msvcrt.dll` | Yes | Yes | Yes, its C functions; not its C++ classes |
| GDI drawing | Yes | Yes | Yes, without metafiles or printing; Uniscribe for left-to-right text only |
| GDI+ | Yes | Yes | Shapes, paths, images and text |
| DirectDraw | Yes | Yes | Only reports video memory; draws nothing |
| Direct3D 1 to 7 | Yes | No | No |
| Direct3D 8 | Yes | No | Yes |
| Direct3D 9 | Yes | Yes | Yes |
| OpenGL | The system's, up to 4.1 | The system's, up to 4.1 | 1.3 |
| DirectSound, waveOut, MIDI | Yes | Yes | Yes |
| Windows Media audio, `WMVCore.dll` | Its synchronous reader; needs `ffmpeg` | No | Its synchronous reader; the sounds are converted when building, which needs `ffmpeg` |
| Cabinets, `cabinet.dll` | Unpacks stored and MSZIP files | No | Unpacks stored and MSZIP files |
| DirectInput | Keyboard and mouse | Keyboard and mouse | Keyboard and mouse |
| Game controllers through winmm | Yes | Yes | The first gamepad |
| SDL 2 | The Mac's own, in place of `SDL2.dll` | No replacement | Yes, in place of `SDL2.dll` |
| DirectShow videos | Passed over | No | Passed over |
| Functions of Windows Vista and 7 | The same as the browser | No | Those Purble Place asks for; its edition and parental-control checks always allow |
| Networking | No | No | No; programs are told nobody answers |
| Direct3D 10 and later, Vulkan | No | No | No |

"Yes" means that replacements exist, not that every function or effect is there.
Many have only been tried by test programs.

### Games tried

The games tried get in-game, but some might crash at certain points.

| Program | macOS | Browser |
| --- | --- | --- |
| Call of Duty (2003), single player | Works | Gets in-game |
| Tank-O-Box | Works | Gets in-game |
| Grand Theft Auto: San Andreas | Works | Gets in-game |
| 3D Pinball for Windows, with its installer | Works | Gets in-game; installer not tried |
| Purble Place | Not listed | Gets in-game |
| [LiberNT](https://github.com/LiberNT/LiberNT)'s default programs, such as Paint, Notepad and Calculator | Work | Not listed |

"Not listed" means that no result is recorded here, not that it fails.

The [full reference](docs/REFERENCE.md) lists the supported cartridge types and
[what is missing](docs/REFERENCE.md#not-supported-yet).

## Quick start

You need [Rust](https://rustup.rs) and clang 19 or newer.

```bash
cargo build --release --workspace
```

The commands below are for macOS and Linux. On Windows, use
`target\release\binlift.exe`, and `build.cmd` instead of `build.sh`.

**Rebuild a game in one step:**

```bash
target/release/binlift build game.gba -o game
./game
```

A console game shows its picture with wgpu. `--backend minifb` or
`--backend sdl` builds it with
[another library instead](docs/REFERENCE.md#window-and-graphics).

**Or keep the code, to read or change it:**

```bash
target/release/binlift lift game.gba -o out/game
out/game/build.sh
```

**Rebuild a Windows program for macOS, on a Mac:**

```bash
target/release/binlift build app.exe -o app
```

| Command | What it does |
| --- | --- |
| `binlift detect FILE` | Says what the file is and which options apply to it |
| `binlift lift FILE -o DIR` | Writes the lifted code, data and build script |
| `binlift build FILE -o PROGRAM` | Lifts and compiles in one step |
| `binlift interp FILE` | Runs a ROM without lifting it, for comparison |

In a rebuilt game, the arrow keys move, `X` is A, `Z` is B, Enter is Start and
`F1` opens the settings. Gamepads work too. Games can also be
[built for the browser](docs/REFERENCE.md#in-a-browser).

## What you get

| Path | Contents |
| --- | --- |
| `main.ll`, `code/*.ll` | The program's code as LLVM IR, with the original disassembly as comments |
| `data.c`, `data/` | The program's original bytes, which you can edit |
| `manifest.json`, `data/strings.txt` | An index of everything, and the text that was found |
| `runtime/` | The library that stands in for the original hardware |
| `build.cmd` or `build.sh` | Compiles it all again; needs only clang |

This is the layout for console games. Windows programs and disc images
[differ a little](docs/REFERENCE.md#windows-executables).

## How it works

1. **Load.** binlift recognises the file format and the processor it was made for.
2. **Find the code.** It follows jumps, calls and jump tables from the entry
   point. For most consoles it also makes a trial run, to see code that cannot be
   found by reading alone.
3. **Translate.** Each instruction becomes LLVM IR with the same effect.
4. **Connect.** A console game is linked to a runtime that provides the console's
   graphics, sound, input and saves. For a Windows program on macOS or in a
   browser, each supported Windows call becomes code that does the same there.
5. **Compile.** clang turns the result into a native program, or WebAssembly.

## Finding code

A program does not always say where its code is. binlift follows what it can,
and for Windows programs it also **lifts code that nothing is found to lead to**,
so that fewer programs stop on code that was missed.

It looks in stages, from certain to judged:

1. **Followed:** the entry point, functions that the file lists, calls, jumps
   and jump tables.
2. **Pointed at:** tables of functions, pointers in data and the tables of
   exception handlers.
3. **Guessed:** bytes that are set off and begin as functions do.
4. **Left over (Windows programs):** of the rest, whatever decodes cleanly,
   ends properly and reads more like the program's own code than its data.

In a Windows rebuild, for macOS or the browser, what any stage finds is compiled
in, and a jump or call worked out while the program runs can reach it. It needs
no known caller. `--no-orphans` leaves out the fourth stage.

This is not a promise that all code is found. A program may make or unpack code
while it runs, and a judgment about bytes can be wrong either way. A Windows
rebuild that goes to code it does not have stops and reports the address. In
console games, such code is interpreted instead; the interpreter and the
translator share the same instruction definitions.

To list code that nothing was known to lead to, grouped into islands of
functions that call one another, with what in the file may refer to each:

```bash
target/release/binlift orphans app.exe
```

## Good to know

- **Sound** in rebuilt console games plays only on Windows so far. Elsewhere,
  `--wav FILE` records it.
- **Console builds** have been tested mainly on Windows.
- **Windows programs on macOS** end with a message that names the function when
  they call one that has no replacement yet.
- **Not included:** games, console firmware or other copyrighted programs. Use
  files that you have the right to use, and note that a rebuilt program contains
  the original's code and data.

## Development

binlift is written in Rust. Processors, file formats, platforms and runtimes are
separate crates under `crates/`, so new ones can be added without changing the
rest. The [crate overview](docs/REFERENCE.md#crates) says what each does and how to extend
them.

```bash
cargo build --workspace
cargo test --workspace
```

Some tests need `clang` and `arm-none-eabi-gcc`, and are skipped without them.
