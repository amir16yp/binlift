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

## API calls are replaced before compilation

A program does more than run its own instructions: it asks the system for
windows, graphics, sound and files. binlift settles what answers each of those
calls while it builds, before `clang` compiles anything. A Windows program's
imports, and a Java program's use of the JDK's classes, are bound to replacements
written for the target, such as AppKit and Metal on macOS or WebAssembly and
WebGPU in a browser. Those are compiled and linked into the program together with
its own translated code. A function with no replacement is listed in the build's
output folder, and a program that calls it stops and names it.

Wine, by contrast, loads the unchanged Windows program and provides Windows
underneath it while it runs, and on an Arm Mac also needs the x86 instructions
translated by something like Rosetta. A JVM does the equivalent for Java.
Doing the work ahead of time has these benefits:

- **Nothing to install.** The player needs no Wine, prefix, emulator or Java. A
  few replacements use something else, such as `ffmpeg` for Windows Media audio
  on macOS; the tables below say which.
- **Native processor code.** The program is compiled for the target processor by
  an optimising compiler, with no translation of instructions as it runs.
- **Web pages too.** Running Wine in a browser means emulating a PC and an
  operating system under it. Here the program itself is compiled to
  WebAssembly.
- **Only what the program uses.** There is no copy of a whole Windows or JDK to
  ship and configure.
- **Gaps show early.** The list of missing functions is there when the build
  ends, not first discovered in play.
- **You can change it.** The translated code and the replacements are files you
  can read, edit, debug with ordinary tools and rebuild.

The cost is compatibility. Wine has had decades of work and runs far more
programs; binlift has only the replacements written so far. It also has to find
all of a program's code ahead of time, which is not always possible, and a
program that writes new code as it runs is a poor fit. If you only want to run a
Windows program and Wine runs it, Wine is the easier choice.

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
| Java `.jar` and `.class` files, rebuilt for macOS or the browser | Experimental; only test programs tried |
| PICO-8 `.p8` and `.p8.png` carts, rebuilt for macOS or the browser | Experimental; only test carts tried |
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
| DirectDraw | Yes | Yes | Yes, 1 to 7 |
| Direct3D 1 to 7 | Yes | No | Yes |
| Direct3D 8 | Yes | No | Yes |
| Direct3D 9 | Yes | Yes | Yes |
| OpenGL | The system's, up to 4.1 | The system's, up to 4.1 | 3.0 |
| DirectSound, waveOut, MIDI | Yes | Yes | Yes |
| Windows Media audio, `WMVCore.dll` | Its synchronous reader; needs `ffmpeg` | No | Its synchronous reader; the sounds are converted when building, which needs `ffmpeg` |
| Cabinets, `cabinet.dll` | Unpacks stored and MSZIP files | No | Unpacks stored and MSZIP files |
| DirectInput | 1 to 8: keyboard and mouse | 8: keyboard and mouse | 1 to 8: keyboard and mouse |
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

### Java programs

binlift turns a `.jar` or `.class` file into a native macOS program or a
WebAssembly page, with no Java runtime in the result. The bytecode becomes LLVM
IR. The JDK's classes are replaced by a small library written for this, whose
AWT and Swing are drawn with Metal and Core Text on macOS, and with WebGPU and a
2D canvas in a browser.

```bash
target/release/binlift build game.jar -o game          # on a Mac
target/release/binlift build game.jar --web -o game-web
```

Lifting needs `javac` (JDK 11 or newer), which compiles the library. `--web`
needs a clang that can compile for `wasm32`, and `wasm-ld` or Rust's
`rust-lld`. `--main CLASS` names the class to start, if the file does not.

What there is:

- The language, with lambdas, records, `switch` patterns, exceptions with stack
  traces and garbage collection.
- Threads, `synchronized`, `wait` and `notify`, and much of
  `java.util.concurrent`. One Java thread runs at a time.
- Collections, streams, regular expressions, `java.io`, `java.nio.file` and
  resources. TCP sockets on macOS, and `URL` fetching on both.
- AWT and Swing: drawing with transforms and gradients, images, the common
  components, menus, layouts, the system's dialogs and `BufferStrategy`.
- `JList`, `JTable` (sorting and editing in place) and `JTree`, and text that can
  be selected, cut, copied and pasted.
- `javax.sound.sampled` with WAV files, MP3 and other compressed sound that the
  system or browser decodes, and MIDI: files, sequencing and a synthesizer
  (Apple's General MIDI on macOS, a much plainer one of oscillators in a browser).
- `java.time`, with time zones from the system or browser.
- Reflection: fields, methods and constructors, annotations, generic types and
  `Proxy`. It covers the program's classes, and the public members of the
  library's classes that the program or its C names.
- JNI. On macOS, `System.loadLibrary` loads a `.dylib` from beside the program,
  the current folder or `JAVA_LIBRARY_PATH`. A browser cannot load one, so give
  the C source with `--native file.c` (which also works on macOS) to link it in.
- Library jars: those named by the jar's `Class-Path`, or by `--classpath`.

What is missing: class loading at run time, and members that the JDK's classes
have and the library's do not, which reflection therefore does not list. In a
browser there are no raw sockets and no standard input, files are kept in the
page's storage, pasting works from the keyboard shortcut only, and a program with
threads needs WebAssembly suspension (JSPI), which Chrome has. A program that
uses something missing is still built; `missing.txt` in the lifted folder lists
it, and reaching it throws.

### PICO-8 carts

binlift turns a `.p8` or `.p8.png` cart into a native program or a WebAssembly
page. The cart's Lua becomes LLVM IR, which calls a small runtime written for
this: 16.16 numbers, tables, coroutines, garbage collection, drawing and four
channels of sound. No Lua interpreter and nothing of PICO-8's is in the result;
the font is binlift's own.

```bash
brew install sdl2                               # for the native build
target/release/binlift build game.p8.png -o game
target/release/binlift build game.p8.png --web -o game-web
```

Arrows, Z and X play; P, Enter or Esc opens the pause menu. The mouse, typed
keys and up to two gamepads work where a cart asks for them.

`--web` needs a clang that can compile for `wasm32`, `wasm-ld` or Rust's
`rust-lld`, and a browser with WebAssembly suspension (JSPI), which Chrome has.
Carts that the program names for `load`, `reload` or `cstore` are built in if
they are beside it; `--include CART` adds others. Saved data and what `cstore`
writes are kept by the program, and never written back into a cart.

The sound's waveforms, filters and instruments are approximations, and have not
been compared with PICO-8's. The decoration control code of `print` is skipped,
and the screen modes and memory remapping at `0x5f2c` and `0x5f54` are not
there. Only test carts written for this have been run.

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
| `binlift build FILE -O none` | Compiles without optimisation, for quick rounds while debugging. The default is `-O 2`; `-O max` is the fastest, for this machine only, with full LTO |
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
