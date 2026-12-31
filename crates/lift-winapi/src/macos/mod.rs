//! macOS: its C library, system calls and frameworks.

use crate::{Family, System};

macro_rules! families {
    ($($name:literal, $file:literal $(+ $more:literal)* $(shares $shares:literal)?, $what:literal, $links:literal, $group:literal;)*) => {
        &[$(Family {
            name: $name,
            what: $what,
            source: concat!(include_str!($file) $(, include_str!($more))*),
            shares: concat!($(include_str!($shares))?),
            links: $links,
            group: $group,
        },)*]
    };
}

/// Where the 4 GB that a 32-bit program sees are, as in `win32/guest.h`.
pub const WINDOW: u64 = 0x100_0000_0000;
pub(crate) const CORE32: &str = include_str!("win32/core.c");
pub(crate) const D3D9_CORE: &str = include_str!("d3d9.m");
pub(crate) const GUEST_H: &str = include_str!("win32/guest.h");
/// What `core.ll`'s text functions need when they stand alone.
pub(crate) const SHARED32: &str = include_str!("win32/shared.ll");

pub static MACOS32: System = System {
    name: "macos",
    narrow: None,
    wide: false,
    prebuilt: false,
    core: include_str!("core.ll"),
    header: ("windows_api.h", include_str!("windows_api.h")),
    families: families! {
        "win32-kernel", "win32/kernel.c", "kernel32 for 32-bit programs", "", "";
        "win32-kernel2", "win32/kernel2.c", "more of kernel32 for 32-bit programs", "", "";
        "win32-misc", "win32/misc.c", "processes and questions about the system for 32-bit programs", "", "";
        "win32-crt", "win32/crt.c", "the C library for 32-bit programs", "", "";
        "win32-user", "win32/user.c", "user32, shell32 and advapi32 for 32-bit programs", "", "";
        "win32-gdi", "win32/gdi.m" shares "drawing.m", "GDI for 32-bit programs", "", "";
        "win32-dinput", "win32/dinput.m", "DirectInput 8 for 32-bit programs", "", "";
        "win32-wmv", "win32/wmv.m", "the Windows Media reader, through ffmpeg", "-framework Foundation", "";
        "win32-crt-cabinet", "win32/cabinet.c", "the reading of cabinets", "-lz", "";
        "win32-d3d8", "win32/d3d8.m" + "win32/d3d9.m" + "win32/d3dim.m" shares "d3d9.m", "Direct3D 1 to 9 to Metal for 32-bit programs", "-framework Metal -framework QuartzCore", "";
        "win32-shell", "win32/shell.m", "COM and the rest of the shell for 32-bit programs", "-framework Cocoa", "";
        "win32-winmm", "win32/winmm.m" + "win32/audio.m", "winmm and msacm32 for 32-bit programs", "-framework AudioToolbox -framework AVFoundation -framework CoreMIDI -framework CoreAudio -framework GameController", "";
        "win32-dsound", "win32/dsound.m", "DirectSound 8 for 32-bit programs", "-framework AudioToolbox", "";
        "win32-quartz", "win32/quartz.m", "DirectShow videos, over at once, for 32-bit programs", "", "";
        "win32-ddraw", "win32/ddraw.m", "DirectDraw for 32-bit programs", "", "";
        "win32-opengl", "win32/opengl.m" shares "opengl.m", "OpenGL and WGL for 32-bit programs", "", "";
        "win32-exceptions", "win32/eh.c", "exceptions of 32-bit programs", "", "";
        "win32-more", "win32/more.c", "what is shared with 64-bit programs", "", "";
        "win32-gdiplus", "win32/gdiplus.c" shares "gdiplus.m", "GDI+ for 32-bit programs", "", "";
        "win32-vista", "win32/vista.c", "what programs of Windows Vista and 7 ask for", "", "";
        "win32-sdl2", "win32/sdl2.c" + "win32/sdl2_calls.c", "SDL 2, over the Mac's own, for 32-bit programs", "$(sdl2-config --libs)", "sdl2";
        "win-legacy", "legacy.c", "settings files and the file calls of 16 bits", "", "";
        "win-legacy-shell", "legacy_shell.m", "COM's allocator and streams, and the shell with narrow text", "-framework Cocoa", "";
    },
    support: families! {
        "win-resources", "resources.m", "resources", "", "";
        "win-windows", "windows.m", "windows", "-framework Cocoa -framework QuartzCore", "";
        "win-opengl", "opengl.m", "OpenGL", "-framework OpenGL -framework Cocoa -framework IOSurface -framework CoreText", "";
        "win-drawing", "drawing.m", "GDI", "-framework Cocoa", "";
        "win-controls", "controls.m", "controls", "-framework Cocoa", "";
        "win-registry", "registry.m", "the registry", "-framework Foundation", "";
        "win-text", "text.ll", "text", "", "";
        "win-stdio", "stdio.ll", "formatted text", "", "";
        "win-dialogs", "dialogs.ll", "message boxes", "-framework CoreFoundation", "";
        "win-locale", "locale.m", "how numbers and dates are written", "-framework CoreFoundation", "";
        "win-gdiplus", "gdiplus.m", "GDI+", "-framework Cocoa", "";
        "win-shell", "shell.m", "the shell", "-framework Cocoa", "";
        "win-system", "system.m", "folders, drives and mapped files", "-framework Foundation", "";
        "win-security", "security.m", "the user", "", "";
        "win-com", "com.m", "COM's identifiers, memory and strings", "-framework Foundation", "";
        "win-devices", "devices.m", "devices, sessions, networks and sound", "-framework Cocoa", "";
    },
    base: WINDOW,
    links: "-Wl,-stack_size,0x10000000 -Wl,-dead_strip",
    substitutions: |cpu| match cpu {
        "x86_64" => &[
            ("inode64", "$INODE64"),
            ("va_list", "store { i32, i32, ptr, ptr } { i32 48, i32 176, ptr null, ptr null }, ptr %room\n  %at = getelementptr i8, ptr %room, i64 8\n  store ptr %slots, ptr %at\n  ret ptr %room"),
        ],
        _ => &[("inode64", ""), ("va_list", "ret ptr %slots")],
    },
};

pub static MACOS: System = System {
    name: "macos",
    narrow: Some(&MACOS32),
    wide: true,
    prebuilt: false,
    support: &[],
    core: include_str!("core.ll"),
    header: ("windows_api.h", include_str!("windows_api.h")),
    families: families! {
        "win-process", "process.ll", "modules, environment, errors, handles", "", "";
        "win-legacy", "legacy.c", "settings files and the file calls of 16 bits", "", "";
        "win-legacy-shell", "legacy_shell.m", "COM's allocator and streams, and the shell with narrow text", "-framework Cocoa", "shell";
        "win-extras", "extras.c", "more of the C library, the kernel and the list of processes", "", "";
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
        "win-opengl", "opengl.m", "OpenGL and WGL to macOS's OpenGL, on Metal", "-framework OpenGL -framework Cocoa -framework IOSurface -framework CoreText", "opengl";
        "win-d3d9", "d3d9.m", "Direct3D 9 to Metal", "-framework Metal -framework QuartzCore -framework Cocoa", "d3d9";
        "win-shell", "shell.m", "the shell: paths, folders, opening things and versions", "-framework Cocoa", "shell";
        "win-system", "system.m", "folders, drives, variables and mapped files", "-framework Foundation", "system";
        "win-security", "security.m", "the user and their identifiers", "", "security";
        "win-com", "com.m", "COM's identifiers, memory and strings", "-framework Foundation", "com";
        "win-devices", "devices.m", "devices, sessions, networks and sound", "-framework Cocoa", "devices";
        "win-exceptions", "eh64.c", "exceptions of 64-bit programs", "", "";
        "win-directx", "directx.c", "what DirectX and the sound need besides", "", "windows";
        "win32-winmm", "win32/winmm.m" + "win32/audio.m", "winmm and msacm32 to AudioToolbox, AVFoundation and CoreMIDI", "-framework AudioToolbox -framework AVFoundation -framework CoreMIDI -framework CoreAudio -framework GameController", "windows";
        "win32-dsound", "win32/dsound.m", "DirectSound 8 to AudioToolbox", "-framework AudioToolbox", "windows";
        "win32-dinput", "win32/dinput.m", "DirectInput 8: the keyboard and the mouse", "", "windows";
        "win32-quartz", "win32/quartz.m", "DirectShow videos, over at once", "", "windows";
        "win32-ddraw", "win32/ddraw.m", "DirectDraw, drawn by the processor into the window", "", "windows";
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
