//! macOS: its C library, system calls and frameworks.

use crate::{Family, System};

macro_rules! families {
    ($($name:literal, $file:literal, $what:literal, $links:literal, $group:literal;)*) => {
        &[$(Family {
            name: $name,
            what: $what,
            source: include_str!($file),
            links: $links,
            group: $group,
        },)*]
    };
}

pub static MACOS: System = System {
    name: "macos",
    core: include_str!("core.ll"),
    header: ("windows_api.h", include_str!("windows_api.h")),
    families: families! {
        "win-process", "process.ll", "modules, environment, errors, handles", "", "";
        "win-memory", "memory.ll", "heaps and virtual memory to malloc and mmap", "", "";
        "win-files", "files.ll", "files and directories to POSIX calls", "", "";
        "win-console", "console.ll", "the console to the terminal", "", "";
        "win-threads", "threads.ll", "threads, locks and events to pthreads", "", "";
        "win-time", "time.ll", "clocks, dates and sleeping", "", "";
        "win-text", "text.ll", "UTF-16, code pages and character types", "", "";
        "win-crt", "crt.ll", "the C library: startup, strings, numbers, maths", "", "";
        "win-stdio", "stdio.ll", "streams and formatted text", "", "";
        "win-resources", "resources.m", "strings, messages and other resources", "", "";
        "win-random", "random.ll", "random numbers to arc4random", "", "";
        "win-dialogs", "dialogs.ll", "message boxes to CoreFoundation alerts", "-framework CoreFoundation", "";
        "win-locale", "locale.m", "how numbers and dates are written", "-framework CoreFoundation", "";
        "win-registry", "registry.m", "the registry to a property list", "-framework Foundation", "registry";
        "win-windows", "windows.m", "windows, input, menus and the clipboard to AppKit", "-framework Cocoa -framework QuartzCore", "windows";
        "win-drawing", "drawing.m", "GDI to CoreGraphics and CoreText", "-framework Cocoa", "windows";
        "win-controls", "controls.m", "standard controls, dialogs, menus and accelerators to AppKit", "-framework Cocoa", "windows";
        "win-gdiplus", "gdiplus.m", "GDI+ to CoreGraphics", "-framework Cocoa", "windows";
        "win-opengl", "opengl.m", "OpenGL and WGL to macOS's OpenGL, on Metal", "-framework OpenGL -framework Cocoa", "opengl";
        "win-shell", "shell.m", "the shell: paths, folders, opening things and versions", "-framework Cocoa", "shell";
        "win-system", "system.m", "folders, drives, variables and mapped files", "-framework Foundation", "system";
        "win-security", "security.m", "the user and their identifiers", "", "security";
        "win-com", "com.m", "COM's identifiers, memory and strings", "-framework Foundation", "com";
        "win-devices", "devices.m", "devices, sessions, networks and sound", "-framework Cocoa", "devices";
    },
    // macOS keeps 0x10_0000_0000 to 0x70_0000_0000 for graphics, and puts
    // programs, stacks and heaps below that or far above this.
    base: 0x100_0000_0000,
    links: "-Wl,-stack_size,0x10000000 -Wl,-dead_strip",
    substitutions: |cpu| match cpu {
        // The names of the calls with 64-bit inode numbers, and how a
        // `va_list` is made from the address of the arguments.
        "x86_64" => &[
            ("inode64", "$INODE64"),
            ("va_list", "store { i32, i32, ptr, ptr } { i32 48, i32 176, ptr null, ptr null }, ptr %room\n  %at = getelementptr i8, ptr %room, i64 8\n  store ptr %slots, ptr %at\n  ret ptr %room"),
        ],
        _ => &[("inode64", ""), ("va_list", "ret ptr %slots")],
    },
};
