//! Windows programs rebuilt for macOS: the programs that test the browser's
//! runtime, which say what Windows told them, so that both do the same.

#![cfg(target_os = "macos")]

mod shop;

use shop::{guest, run, Shop};
use std::fs;
use std::path::Path;
use std::process::Command;

/// Rebuild a program of the game for macOS and run it there. It writes its
/// report beside itself.
fn play(shop: &Shop, program: &str) {
    let native = shop.0.join("game/rebuilt");
    let mut build = Command::new(env!("CARGO_BIN_EXE_binlift"));
    build.arg("build").arg(shop.0.join("game").join(program)).arg("-o").arg(&native);
    run(build.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")));
    run(Command::new(native).current_dir(shop.0.join("game")));
}

fn report(shop: &Shop) -> String {
    fs::read_to_string(shop.0.join("game/report.txt")).unwrap().replace("\r\n", "\n")
}

#[test]
fn gdi() {
    let shop = Shop::new("mac-gdi");
    let object = shop.compile("winweb/gdi.cpp");
    shop.link("game.exe", &object, &["kernel32", "user32", "gdi32", "gdiplus"], &[]);
    fs::copy(guest("winweb/dot.png"), shop.0.join("game/dot.png")).unwrap();
    play(&shop, "game.exe");
    let expected = [
        ("white", 0xffffff),
        ("rect.edge", 0),
        ("rect.inside", 0x0000ff),
        ("rect.last", 0),
        ("rect.beyond", 0xffffff),
        ("dib.red", 0xff0000),
        ("line.first", 0),
        ("line.last", 0xffffff),
        ("ellipse.middle", 0x0000ff),
        ("ellipse.corner", 0xffffff),
        ("ellipse.top", 0),
        ("pixel", 0x00ff00),
        ("xor", 0xff00ff),
        ("blit", 0x0000ff),
        ("blit.not", 0xffff00),
        ("stretch", 0x0000ff),
        ("region", 3),
        ("clip.in", 0),
        ("clip.between", 0xffffff),
        ("origin", 0xff0000),
        ("dib.top", 0x0000ff),
        ("dib.bottom", 0x00ff00),
        ("mono.set", 0xffffff),
        ("mono.clear", 0xff0000),
        ("alpha", 0x7f7f7f),
        ("transparent", 0xffffff),
        ("flood", 0x0000ff),
        ("getdibits", 0x0100ff),
        ("text.wide", 1),
        ("text.drawn", 1),
        // GDI+, whose colors are `0xRRGGBB`: red half over white, and a picture
        // read from a file, whose size the runtime tells.
        ("plus.bitmap", 0),
        ("plus.half", 0xff7f7f),
        ("plus.outside", 0xffffff),
        ("plus.ellipse", 0xff7f7f),
        ("plus.file", 0),
        ("plus.width", 8),
    ];
    let expected: String = expected.iter().map(|(name, value)| format!("{name} {value:06x}\n")).collect();
    assert_eq!(report(&shop), expected);
}

#[test]
fn c_library() {
    let shop = Shop::new("mac-crt");
    let object = shop.compile("winweb/crt.cpp");
    shop.link("game.exe", &object, &["msvcrt"], &[]);
    play(&shop, "game.exe");
    let expected: &[(&str, u32)] = &[
        ("sprintf.length", 41),
        ("sprintf", 1),
        ("vsprintf", 1),
        ("snprintf.cut", 0xffff_ffff),
        ("swprintf", 8),
        ("wcslen", 8),
        ("sscanf.count", 4),
        ("sscanf.number", -42i32 as u32),
        ("sscanf.hex", 31),
        ("sscanf.word", 1),
        ("sscanf.real", 25),
        ("sscanf.none", 0xffff_ffff),
        ("file.binary", 12),
        ("file.end", 1),
        ("file.size", 12),
        ("file.line", 1),
        ("file.ungetc", 1),
        ("fscanf", 2),
        ("fscanf.word", 1),
        ("open.read", 5),
        ("remove", 0),
        ("fopen.gone", 1),
        ("errno", 2),
        ("realloc", 1),
        ("strupr", 1),
        ("stricmp", 0),
        ("strcpy_s.small", 34),
        ("strtok", 0x61_6263),
        ("strrchr", 1),
        ("strtol", 0x7fff_ffff),
        ("atoi64", 1),
        ("atof", 500),
        ("pow", 1024),
        ("sqrt", 320),
        ("frexp", 4),
        ("sinf", 1000),
        ("ftol", 5_000_000_000u64 as u32),
        ("qsort", 0x1_2579),
        ("bsearch", 3),
        // The first of Windows's numbers after `srand(1)`.
        ("rand", 41),
        ("longjmp", 0x72),
        ("strftime", 1),
        ("mkgmtime", 1_000_000_000),
        ("getenv", 1),
    ];
    let expected: String = expected.iter().map(|(n, v)| format!("{n} {v:08x}\n")).collect();
    assert_eq!(report(&shop), expected);
}

#[test]
fn media() {
    let shop = Shop::new("mac-media");
    shop.link("media.exe", &shop.compile("winweb/media.cpp"), &["kernel32", "user32"], &[]);
    play(&shop, "media.exe");
    assert_eq!(report(&shop), fs::read_to_string(guest("winweb/media.txt")).unwrap().replace("\r\n", "\n"));
}

// The rest of what the browser's tests ask of OpenGL is answered by Apple's
// driver, which differs: it has no register combiners of NVIDIA's.
#[test]
fn opengl() {
    let shop = Shop::new("mac-opengl");
    shop.link("opengl.exe", &shop.compile("opengl/opengl.cpp"), &["kernel32", "user32", "gdi32"], &[]);
    play(&shop, "opengl.exe");
    let expected = "window formats 1\nset 1\ncurrent 1\n0 200 0 0 -300 0 0 0 0 0 400 0 100 200 300 100 \n\
        matrix mode 5888\nviewport 1\nbound 1\nwidth of a level 16\nblending 0\nerror 0\n";
    assert_eq!(report(&shop), expected);
}

/// SDL 2, whose `SDL2.dll` the Mac's own stands in for, without a screen or a
/// speaker.
#[test]
fn sdl() {
    let shop = Shop::new("mac-sdl");
    let exports = "SDL_Init SDL_Quit SDL_GetError SDL_SetError SDL_CreateWindow SDL_GetWindowSize SDL_GetWindowSurface SDL_UpdateWindowSurface SDL_CreateRGBSurfaceWithFormat SDL_FillRect SDL_UpperBlit SDL_FreeSurface SDL_MapRGB SDL_CreateSoftwareRenderer SDL_SetRenderDrawColor SDL_RenderClear SDL_CreateTexture SDL_LockTexture SDL_UnlockTexture SDL_RenderCopy SDL_RenderPresent SDL_PushEvent SDL_PollEvent SDL_AddEventWatch SDL_CreateThread SDL_WaitThread SDL_CreateMutex SDL_LockMutex SDL_UnlockMutex SDL_CreateSemaphore SDL_SemWait SDL_SemPost SDL_AddTimer SDL_RemoveTimer SDL_Delay SDL_RWFromFile SDL_WriteLE32 SDL_ReadBE32 SDL_RWclose SDL_SaveBMP_RW SDL_LoadBMP_RW SDL_malloc SDL_free SDL_strdup SDL_snprintf SDL_qsort SDL_sqrt SDL_OpenAudioDevice SDL_PauseAudioDevice SDL_CloseAudioDevice";
    shop.library("sdl2", &format!("LIBRARY SDL2.dll\nEXPORTS\n{}\n", exports.replace(' ', "\n")));
    shop.link("sdl.exe", &shop.compile("winweb/sdl.cpp"), &["sdl2", "kernel32"], &[]);
    // SAFETY: the tests are run one at a time.
    unsafe {
        std::env::set_var("SDL_VIDEODRIVER", "dummy");
        std::env::set_var("SDL_AUDIODRIVER", "dummy");
    }
    play(&shop, "sdl.exe");
    assert_eq!(report(&shop), fs::read_to_string(guest("winweb/sdl.txt")).unwrap().replace("\r\n", "\n"));
}

/// DirectDraw: surfaces at 8, 16 and 32 bits, as the browser's runtime is asked
/// of them.
#[test]
fn directdraw() {
    let shop = Shop::new("mac-ddraw");
    shop.link("ddraw.exe", &shop.compile("winweb/ddraw.cpp"), &["ddraw", "ole32", "gdi32", "kernel32", "user32"], &[]);
    // SAFETY: the tests are run one at a time.
    unsafe { std::env::set_var("BINLIFT_HIDDEN", "1") };
    play(&shop, "ddraw.exe");
    assert_eq!(report(&shop), fs::read_to_string(guest("winweb/ddraw.txt")).unwrap().replace("\r\n", "\n"));
}

/// Direct3D 7, 3 and 1, and DirectInput before version 8.
#[test]
fn direct3d_of_old() {
    let shop = Shop::new("mac-d3dim");
    shop.link("d3dim.exe", &shop.compile("winweb/d3dim.cpp"), &["ddraw", "dinput", "kernel32", "user32"], &[]);
    // SAFETY: the tests are run one at a time.
    unsafe { std::env::set_var("BINLIFT_HIDDEN", "1") };
    play(&shop, "d3dim.exe");
    assert_eq!(report(&shop), fs::read_to_string(guest("winweb/d3dim.txt")).unwrap().replace("\r\n", "\n"));
}
