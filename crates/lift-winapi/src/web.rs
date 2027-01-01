//! The browser: what 32-bit programs import is in the runtime library `win-web`,
//! whose sources declare it as the families of other systems do.

use crate::{Family, System};

macro_rules! families {
    ($($name:literal, $file:literal, $what:literal;)*) => {
        &[$(Family {
            name: $name,
            what: $what,
            source: include_str!(concat!("../../win-web/src/", $file)),
            shares: "",
            links: "",
            group: "",
        },)*]
    };
}

pub static WEB32: System = System {
    name: "web",
    narrow: None,
    wide: false,
    prebuilt: true,
    core: "",
    header: ("", ""),
    families: families! {
        "win32-kernel", "kernel.rs", "kernel32 in a browser";
        "win32-files", "files.rs", "files in a browser";
        "win32-text", "text.rs", "text in a browser";
        "win32-user", "user.rs", "user32, gdi32, shell32 and advapi32 in a browser";
        "win32-gdi", "gdi/mod.rs", "gdi32's contexts and objects, drawn on the page";
        "win32-gdi-draw", "gdi/draw.rs", "gdi32's lines, shapes, fills and paths";
        "win32-gdi-blit", "gdi/blit.rs", "blits, bitmaps, DIBs and icons";
        "win32-gdi-text", "gdi/text.rs", "fonts and text";
        "win32-gdi-paint", "gdi/paint.rs", "painting windows, and user32's fills and rectangles";
        "win32-gdiplus", "gdi/plus.rs", "GDI+ on the same surfaces";
        "win32-crt", "crt/mod.rs", "msvcrt: its start and end, memory, the process and the locale";
        "win32-crt-strings", "crt/strings.rs", "msvcrt's strings, characters, numbers in text and sorting";
        "win32-crt-math", "crt/math.rs", "msvcrt's mathematics";
        "win32-crt-stdio", "crt/stdio.rs", "msvcrt's files and formatted text";
        "win32-crt-time", "crt/time.rs", "msvcrt's time";
        // Named as the C library is, as its functions too leave their arguments
        // to the caller.
        "win32-crt-cabinet", "cabinet.rs", "cabinet.dll's unpacking";
        "win32-com", "com.rs", "COM's reference counts";
        "win32-d3d8", "d3d8.rs", "Direct3D 8 to WebGPU";
        "win32-d3d9", "d3d9.rs", "Direct3D 9 to WebGPU";
        "win32-d3dim", "d3dim.rs", "Direct3D 1 to 7, drawn by that of version 9";
        "win32-opengl", "gl.rs", "OpenGL 2.1 to WebGPU";
        "win32-opengl-buffers", "gl/buffers.rs", "OpenGL's buffers, arrays in them, and fences";
        "win32-opengl-combine", "gl/combine.rs", "OpenGL's register combiners of NVIDIA";
        "win32-opengl-patches", "gl/patches.rs", "OpenGL's rounded triangles of ATI";
        "win32-opengl-program", "gl/program.rs", "OpenGL's vertex and fragment programs";
        "win32-opengl-shade", "gl/shade.rs", "OpenGL's fragment shaders of ATI";
        "win32-opengl-ask", "gl/ask.rs", "what OpenGL is asked of its state";
        "win32-opengl-choose", "gl/choose.rs", "OpenGL's selection and feedback";
        "win32-opengl-evaluate", "gl/evaluate.rs", "OpenGL's evaluators";
        "win32-opengl-forms", "gl/forms.rs", "OpenGL's functions in the other types";
        "win32-opengl-lists", "gl/lists.rs", "OpenGL's display lists";
        "win32-opengl-newer", "gl/newer.rs", "what OpenGL 1.4 and 1.5 added";
        "win32-opengl-framebuffers", "gl/framebuffers.rs", "OpenGL's framebuffer objects";
    "win32-opengl-feedback", "gl/feedback.rs", "OpenGL's transform feedback";
        "win32-opengl-shaders", "gl/shaders.rs", "shaders in GLSL, of OpenGL 2.0";
        "win32-opengl-pixels", "gl/pixels.rs", "OpenGL's pixels in the program's memory";
        "win32-opengl-raster", "gl/raster.rs", "OpenGL's pictures without vertices";
        "win32-dsound", "dsound.rs", "DirectSound 8 to Web Audio";
        "win32-dinput", "dinput.rs", "DirectInput 8 in a browser";
        "win32-quartz", "quartz.rs", "COM's classes, and DirectShow that passes videos over";
        "win32-ddraw", "ddraw.rs", "DirectDraw 1 to 7, drawn by the processor into the window";
        "win32-wmv", "wmv.rs", "The Windows Media reader, of sounds converted when building";
        "win32-winmm", "winmm.rs", "winmm's timers";
        "win32-mmio", "mmio.rs", "winmm's files of chunks";
        "win32-exceptions", "eh.rs", "exceptions of 32-bit programs";
        "win32-midi", "midi.rs", "winmm's notes, by a synthesizer";
        "win32-waveout", "waveout.rs", "winmm's waves out, to Web Audio";
        "win32-mixer", "mixer.rs", "winmm's mixer, of the page's volume";
        "win32-joystick", "joystick.rs", "winmm's joysticks, from a gamepad";
        "win32-acm", "acm.rs", "msacm32's converters";
        "win32-net", "net.rs", "Sockets that reach nobody";
        "win32-vista", "vista.rs", "what programs of Windows Vista and 7 ask for";
        "win32-dialog", "dialog.rs", "dialogs from the program's templates";
        "win32-sdl2", "sdl/mod.rs", "SDL 2: its start, errors, time and messages";
        "win32-sdl2-stdlib", "sdl/stdlib.rs", "SDL 2's copy of the C library";
        "win32-sdl2-video", "sdl/video.rs", "SDL 2's window, display and OpenGL";
        "win32-sdl2-render", "sdl/render.rs", "SDL 2's renderer to WebGPU";
        "win32-sdl2-surface", "sdl/surface.rs", "SDL 2's pixels, surfaces, rectangles and BMP files";
        "win32-sdl2-rwops", "sdl/rwops.rs", "SDL 2's streams";
        "win32-sdl2-thread", "sdl/thread.rs", "SDL 2's threads, locks, atomics and timers";
        "win32-sdl2-system", "sdl/system.rs", "SDL 2's system queries, log, hints and libraries";
        "win32-sdl2-events", "sdl/events.rs", "SDL 2's events, keyboard and mouse";
        "win32-sdl2-pad", "sdl/pad.rs", "SDL 2's joystick and game controller";
        "win32-sdl2-audio", "sdl/audio.rs", "SDL 2's sound to Web Audio";
    },
    support: &[],
    // A guest address is an address of the WebAssembly memory.
    base: 0,
    links: "",
    substitutions: |_| &[],
};

/// What `--to web` names: there are 32-bit programs only.
pub static WEB: System = System {
    name: "web",
    narrow: Some(&WEB32),
    wide: true,
    prebuilt: true,
    core: "",
    header: ("", ""),
    families: &[],
    support: &[],
    base: 0,
    links: "",
    substitutions: |_| &[],
};
