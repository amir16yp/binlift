//! Windows programs rebuilt for the browser. They are compiled here, rebuilt with
//! `binlift build --web` and run by Node with the page's own worker, and what
//! they report is compared with what Windows told them. Needs clang for
//! Windows and WebAssembly targets, LLVM's tools, Node, and win-web built:
//! `cargo build --release --target wasm32-unknown-unknown -p win-web`.

mod shop;

use shop::{guest, run, Shop};
use std::fs;
use std::path::Path;
use std::process::Command;

/// Why the tests cannot be run here, if they cannot.
fn missing() -> Option<String> {
    let runtime = "target/wasm32-unknown-unknown/release/libwin_web.a";
    let runtime = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(runtime);
    if !runtime.exists() {
        return Some("win-web is not built for wasm32".into());
    }
    let tools = [("clang", "--version"), ("lld-link", "--version"), ("llvm-dlltool", "--help"), ("node", "--version")];
    let lacks = |(tool, flag): &(&str, &str)| Command::new(tool).arg(flag).output().is_err();
    if let Some((tool, _)) = tools.iter().find(|t| lacks(t)) {
        return Some(format!("there is no {tool}"));
    }
    let targets = Command::new("clang").arg("--print-targets").output().ok()?;
    (!String::from_utf8_lossy(&targets.stdout).contains("wasm32")).then(|| "clang has no wasm32".into())
}

/// Rebuild a program of the game for the browser and run that. Returns what it
/// logged; what it wrote is in `written`.
fn play(shop: &Shop, program: &str, include: &[&str]) -> String {
    let (web, written) = (shop.0.join("web"), shop.0.join("written"));
    fs::create_dir_all(&written).unwrap();
    let mut build = Command::new(env!("CARGO_BIN_EXE_binlift"));
    build.arg("build").arg(shop.0.join("game").join(program)).args(["--web", "-o"]).arg(&web);
    include.iter().for_each(|i| {
        build.args(["--include", i]);
    });
    run(build.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")));
    run(Command::new("node").arg(guest("winweb/run.js")).arg(web).arg(written))
}

/// Files, DLLs, threads, resources, text, COM and input.
#[test]
fn windows_functions() {
    if let Some(why) = missing() {
        return eprintln!("skipped: {why}");
    }
    let shop = Shop::new("system");
    for (dll, exports, needs) in
        [("two", "two", &[][..]), ("one", "one\none_threads", &["two"][..]), ("three", "three", &[][..])]
    {
        shop.library(dll, &format!("LIBRARY {dll}.dll\nEXPORTS\n{exports}\n"));
        let object = shop.compile(&format!("winweb/{dll}.cpp"));
        shop.link(&format!("{dll}.dll"), &object, needs, &["/dll", "/noimplib", "/entry:start"]);
    }
    let resources = shop.at("system", "res");
    run(Command::new("llvm-rc").arg("/fo").arg(&resources).arg("--").arg(guest("winweb/system.rc")));
    let all = ["kernel32", "user32", "advapi32", "ole32", "dinput8", "ws2_32", "one"];
    shop.link("system.exe", &shop.compile("winweb/system.cpp"), &all, &[resources.to_str().unwrap()]);
    let big: Vec<u8> = (0..(5u32 << 20) + 5).map(|i| (i * 7 + (i >> 12)) as u8).collect();
    fs::write(shop.0.join("game/big.bin"), big).unwrap();

    let expected = fs::read_to_string(guest("winweb/report.txt")).unwrap().replace("\r\n", "\n");
    let (same, input) = expected.split_once("input ").unwrap();
    if cfg!(windows) {
        run(Command::new(shop.0.join("game/system.exe")).current_dir(shop.0.join("game")));
        let native = fs::read_to_string(shop.0.join("game/report.txt")).unwrap();
        for made in ["report.txt", "made.txt"] {
            fs::remove_file(shop.0.join("game").join(made)).unwrap();
        }
        assert_eq!(native, same, "on Windows");
    }
    fs::write(shop.0.join("game/input.txt"), "yes").unwrap();
    let log = play(&shop, "system.exe", &[]);
    assert_eq!(shop.report(), format!("{same}input {input}"), "rebuilt, which logged: {log}");
    assert_eq!(fs::read(shop.0.join("written/made.txt")).unwrap(), b"0123xy6789");
}

/// OpenGL's functions are found by name and say of their state what those of
/// Windows say. What the program draws takes a browser with WebGPU to see.
#[test]
fn opengl() {
    if let Some(why) = missing() {
        return eprintln!("skipped: {why}");
    }
    let shop = Shop::new("opengl");
    shop.link("opengl.exe", &shop.compile("opengl/opengl.cpp"), &["kernel32", "user32", "gdi32"], &[]);
    let log = play(&shop, "opengl.exe", &[]);
    let expected = "window formats 1\nset 1\ncurrent 1\n0 200 0 0 -300 0 0 0 0 0 400 0 100 200 300 100 \n\
        matrix mode 5888\nviewport 1\nbound 1\nwidth of a level 16\nblending 0\nerror 0\n";
    assert_eq!(shop.report(), expected, "{log}");
}

/// Lists, evaluators, selection, pixels and what else few programs use: what
/// needs no picture is as Windows says it.
#[test]
fn rest_of_opengl() {
    if let Some(why) = missing() {
        return eprintln!("skipped: {why}");
    }
    let shop = Shop::new("rest");
    shop.link("rest.exe", &shop.compile("opengl/rest.cpp"), &["kernel32", "user32", "gdi32"], &[]);
    let log = play(&shop, "rest.exe", &[]);
    let expected = fs::read_to_string(guest("opengl/rest.txt")).unwrap().replace("\r\n", "\n");
    assert_eq!(shop.report(), expected, "{log}");
}

/// Buffers, programs for vertices and fragments, combiners and ATI's shaders:
/// what can be asked of them is as Windows says it, and all become shaders.
#[test]
fn extensions_of_opengl() {
    if let Some(why) = missing() {
        return eprintln!("skipped: {why}");
    }
    let shop = Shop::new("more");
    shop.link("more.exe", &shop.compile("opengl/more.cpp"), &["kernel32", "user32", "gdi32"], &[]);
    let log = play(&shop, "more.exe", &[]);
    let expected = fs::read_to_string(guest("opengl/more.txt")).unwrap().replace("\r\n", "\n");
    assert_eq!(shop.report(), expected, "{log}");
    let shaders = log.lines().find_map(|l| l.strip_prefix("shaders: ")).and_then(|n| n.parse::<u32>().ok());
    assert!(shaders.is_some_and(|n| n > 50), "{log}");
}

/// What came after 1.3 is found by name and answers for its state.
#[test]
fn newer_opengl() {
    if let Some(why) = missing() {
        return eprintln!("skipped: {why}");
    }
    let shop = Shop::new("newer");
    shop.link("newer.exe", &shop.compile("opengl/newer.cpp"), &["kernel32", "user32", "gdi32"], &[]);
    let log = play(&shop, "newer.exe", &[]);
    let expected = fs::read_to_string(guest("opengl/newer.txt")).unwrap().replace("\r\n", "\n");
    assert_eq!(shop.report(), expected, "{log}");
}

/// Shaders in GLSL compile, link and answer for their uniforms and attributes.
#[test]
fn shaders_of_opengl() {
    if let Some(why) = missing() {
        return eprintln!("skipped: {why}");
    }
    let shop = Shop::new("shaders");
    shop.link("shaders.exe", &shop.compile("opengl/shaders.cpp"), &["kernel32", "user32", "gdi32"], &[]);
    let log = play(&shop, "shaders.exe", &[]);
    let expected = fs::read_to_string(guest("opengl/shaders.txt")).unwrap().replace("\r\n", "\n");
    assert_eq!(shop.report(), expected, "{log}");
}

/// Framebuffer objects say whether they can be drawn to.
#[test]
fn framebuffers_of_opengl() {
    if let Some(why) = missing() {
        return eprintln!("skipped: {why}");
    }
    let shop = Shop::new("framebuffers");
    shop.link("framebuffers.exe", &shop.compile("opengl/framebuffers.cpp"), &["kernel32", "user32", "gdi32"], &[]);
    let log = play(&shop, "framebuffers.exe", &[]);
    let expected = fs::read_to_string(guest("opengl/framebuffers.txt")).unwrap().replace("\r\n", "\n");
    assert_eq!(shop.report(), expected, "{log}");
}

/// What there is of OpenGL 3.0.
#[test]
fn parts_of_opengl_3() {
    if let Some(why) = missing() {
        return eprintln!("skipped: {why}");
    }
    let shop = Shop::new("three");
    shop.link("three.exe", &shop.compile("opengl/three.cpp"), &["kernel32", "user32", "gdi32"], &[]);
    let log = play(&shop, "three.exe", &[]);
    let expected = fs::read_to_string(guest("opengl/three.txt")).unwrap().replace("\r\n", "\n");
    assert_eq!(shop.report(), expected, "{log}");
}

/// Transform feedback counts what it keeps.
#[test]
fn transform_feedback_of_opengl() {
    if let Some(why) = missing() {
        return eprintln!("skipped: {why}");
    }
    let shop = Shop::new("feedback");
    shop.link("feedback.exe", &shop.compile("opengl/feedback.cpp"), &["kernel32", "user32", "gdi32"], &[]);
    let log = play(&shop, "feedback.exe", &[]);
    let expected = fs::read_to_string(guest("opengl/feedback.txt")).unwrap().replace("\r\n", "\n");
    assert_eq!(shop.report(), expected, "{log}");
}

/// The limits that OpenGL 3.0 asks for are told.
#[test]
fn limits_of_opengl_3() {
    if let Some(why) = missing() {
        return eprintln!("skipped: {why}");
    }
    let shop = Shop::new("rest30");
    shop.link("rest30.exe", &shop.compile("opengl/rest30.cpp"), &["kernel32", "user32", "gdi32"], &[]);
    let log = play(&shop, "rest30.exe", &[]);
    let expected = fs::read_to_string(guest("opengl/rest30.txt")).unwrap().replace("\r\n", "\n");
    assert_eq!(shop.report(), expected, "{log}");
}

/// Timers, messages to threads, files of chunks, converters of sound and streams
/// of notes.
#[test]
fn media() {
    if let Some(why) = missing() {
        return eprintln!("skipped: {why}");
    }
    let shop = Shop::new("media");
    shop.link("media.exe", &shop.compile("winweb/media.cpp"), &["kernel32", "user32"], &[]);
    let expected = fs::read_to_string(guest("winweb/media.txt")).unwrap().replace("\r\n", "\n");
    if cfg!(windows) {
        run(Command::new(shop.0.join("game/media.exe")).current_dir(shop.0.join("game")));
        let native = fs::read_to_string(shop.0.join("game/report.txt")).unwrap();
        // Not every Windows has something to play notes with.
        let same = if native.contains("\nmidi ") { &expected[..] } else { expected.split("midi ").next().unwrap() };
        assert_eq!(native, same, "on Windows");
    }
    let log = play(&shop, "media.exe", &[]);
    assert_eq!(shop.report(), expected, "{log}");
}

/// Every call of the picture test succeeds, and its shaders can be translated.
/// What it draws takes a browser with WebGPU to see.
#[test]
fn direct3d9() {
    if let Some(why) = missing() {
        return eprintln!("skipped: {why}");
    }
    let shop = Shop::new("d3d9");
    shop.link("d3d9.exe", &shop.compile("d3d9/d3d9.cpp"), &["d3d9", "kernel32", "user32"], &[]);
    let log = play(&shop, "d3d9.exe", &[]);
    let shaders = log.lines().find_map(|l| l.strip_prefix("shaders: ")).and_then(|n| n.parse::<u32>().ok());
    assert!(shaders.is_some_and(|n| n > 10), "{log}");
    let report = shop.report();
    let failed: Vec<&str> = report.lines().filter(|l| l.contains("->")).collect();
    assert!(failed.is_empty(), "{failed:#?}");
}

/// GDI draws what it should into a bitmap, as far as pixels tell.
#[test]
fn gdi() {
    if let Some(why) = missing() {
        return eprintln!("skipped: {why}");
    }
    let shop = Shop::new("gdi");
    let object = shop.compile("winweb/gdi.cpp");
    shop.link("game.exe", &object, &["kernel32", "user32", "gdi32", "gdiplus"], &[]);
    fs::copy(guest("winweb/dot.png"), shop.0.join("game/dot.png")).unwrap();
    play(&shop, "game.exe", &["dot.png"]);
    // As Windows has it: colors are `0x00BBGGRR`, those of a DIB's bits the
    // other way round.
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
    assert_eq!(shop.report(), expected);
}

/// msvcrt's text, files, strings, numbers, sorting, jumps and time.
#[test]
fn c_library() {
    if let Some(why) = missing() {
        return eprintln!("skipped: {why}");
    }
    let shop = Shop::new("crt");
    let object = shop.compile("winweb/crt.cpp");
    shop.link("game.exe", &object, &["msvcrt"], &[]);
    let log = play(&shop, "game.exe", &[]);
    assert!(log.contains("printed 1"), "{log}");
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
    assert_eq!(shop.report(), expected, "{log}");
}

/// DirectDraw: surfaces at 8, 16 and 32 bits, as macOS's is asked of them.
#[test]
fn directdraw() {
    if let Some(why) = missing() {
        return eprintln!("skipped: {why}");
    }
    let shop = Shop::new("ddraw");
    shop.link("ddraw.exe", &shop.compile("winweb/ddraw.cpp"), &["ddraw", "ole32", "gdi32", "kernel32", "user32"], &[]);
    let log = play(&shop, "ddraw.exe", &[]);
    let expected = fs::read_to_string(guest("winweb/ddraw.txt")).unwrap().replace("\r\n", "\n");
    assert_eq!(shop.report(), expected, "{log}");
}

/// Direct3D 7, 3 and 1, and DirectInput before version 8.
#[test]
fn direct3d_of_old() {
    if let Some(why) = missing() {
        return eprintln!("skipped: {why}");
    }
    let shop = Shop::new("d3dim");
    shop.link("d3dim.exe", &shop.compile("winweb/d3dim.cpp"), &["ddraw", "dinput", "kernel32", "user32"], &[]);
    let log = play(&shop, "d3dim.exe", &[]);
    let expected = fs::read_to_string(guest("winweb/d3dim.txt")).unwrap().replace("\r\n", "\n");
    // Nothing is drawn without a browser, so what is read from pictures is
    // left out here.
    let drawn = [
        "cleared", "left", "overlap", "right", "depthfill", "inside", "outside", "vb", "lit", "texel.", "background",
        "middle", "immediate", "keyed.", "orange", "corner", "screen.corner", "screen.middle",
    ];
    let asked = |report: &str| {
        let kept = |l: &&str| !drawn.iter().any(|d| l.split(' ').next().is_some_and(|n| n == *d || d.ends_with('.') && n.starts_with(d)));
        report.lines().filter(kept).collect::<Vec<_>>().join("\n")
    };
    assert_eq!(asked(&shop.report()), asked(&expected), "{log}");
}
