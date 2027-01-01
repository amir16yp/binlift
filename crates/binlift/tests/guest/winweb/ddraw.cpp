// Uses DirectDraw as games do and writes what it finds to report.txt; with a
// window to look at, it ends showing what it drew.
typedef unsigned U;
typedef unsigned short W;
typedef unsigned char B;
#define SC __stdcall
#define API __declspec(dllimport)
struct Rect { int l, t, r, b; };
struct Class { U style; long (SC *proc)(void *, U, U, long); int extra, words; void *instance, *icon, *cursor, *brush; const char *menu, *name; };
struct Message { void *window; U message, w; long l; U time; int x, y; };
struct Format { U size, flags, fourcc, bits, red, green, blue, alpha; };
// DDSURFACEDESC2, which the first DDSURFACEDESC is the start of.
struct Desc {
    U size, flags, height, width;
    int pitch;
    U back_buffers, mipmaps, alpha_bits, reserved;
    B *surface;
    U keys[8];
    Format format;
    U caps, caps2, caps3, caps4, stage;
};
// `DDBLTFX`, which has pointers before its fill color.
struct Fx { U size, fx, rop, rest[sizeof(void *) == 4 ? 17 : 23], fill, more[4]; };
extern "C" {
int _fltused;
API void SC ExitProcess(U);
API void *SC CreateFileA(const char *, U, U, void *, U, U, void *);
API int SC WriteFile(void *, const void *, U, U *, void *);
API int SC CloseHandle(void *);
API U SC GetFileAttributesA(const char *);
API void SC Sleep(U);
API unsigned short SC RegisterClassA(const Class *);
API void *SC CreateWindowExA(U, const char *, const char *, U, int, int, int, int, void *, void *, void *, void *);
API int SC GetMessageA(Message *, void *, U, U);
API long SC DispatchMessageA(const Message *);
API long SC DefWindowProcA(void *, U, U, long);
API U SC GetPixel(void *, int, int);
API U SC SetPixel(void *, int, int, U);
API long SC DirectDrawCreate(const void *, void **, void *);
API long SC DirectDrawCreateEx(const void *, void **, const void *, void *);
API long SC DirectDrawEnumerateA(void *, void *);
API long SC DirectDrawCreateClipper(U, void **, void *);
API long SC CoInitialize(void *);
API int SC ClientToScreen(void *, int *);
API long SC CoCreateInstance(const void *, void *, U, const void *, void **);
}

// Methods are called by their place in the object's table.
template <class... A> static long call(void *object, int method, A... a) {
    typedef long (SC *F)(void *, A...);
    return ((F)(*(void ***)object)[method])(object, a...);
}
enum { QueryInterface, AddRef, Release };
// IDirectDraw
enum { CreateClipper = 4, CreatePalette, CreateSurface, DuplicateSurface, EnumDisplayModes, GetCaps = 11, GetDisplayMode,
    RestoreDisplayMode = 19, SetCooperativeLevel, SetDisplayMode, WaitForVerticalBlank, GetAvailableVidMem };
// IDirectDrawSurface
enum { Blt = 5, BltFast = 7, Flip = 11, GetAttachedSurface, GetColorKey = 16, GetDC, GetPixelFormat = 21, GetSurfaceDesc,
    Lock = 25, ReleaseDC, SetClipper = 28, SetColorKey, SetPalette = 31, Unlock, UpdateOverlay };
enum { SetEntries = 6, SetHWnd = 8 };

static char out[4096];
static U used;
static void say(const char *name, U value) {
    while (*name) out[used++] = *name++;
    out[used++] = ' ';
    for (int i = 28; i >= 0; i -= 4) out[used++] = "0123456789abcdef"[value >> i & 15];
    out[used++] = '\n';
}

static Desc describe() {
    Desc d;
    for (U i = 0; i < sizeof d; i++) ((volatile B *)&d)[i] = 0;
    d.size = sizeof d;
    return d;
}
static void *make(void *draw, U flags, U width, U height, U caps, U backs = 0, const Format *format = nullptr) {
    Desc d = describe();
    d.flags = flags, d.width = width, d.height = height, d.caps = caps, d.back_buffers = backs;
    if (format) d.format = *format;
    void *s = nullptr;
    say("create", call(draw, CreateSurface, &d, &s, (void *)nullptr));
    return s;
}
static void fill(void *s, const Rect *r, U color) {
    Fx fx = {};
    fx.size = sizeof fx, fx.fill = color;
    call(s, Blt, r, (void *)nullptr, (const Rect *)nullptr, 0x400u | 0x1000000u, &fx);
}
static U peek(void *s, int x, int y) {
    Desc d = describe();
    if (call(s, Lock, (void *)nullptr, &d, 0x11u, (void *)nullptr)) return 0xbad0bad0;
    int bytes = d.format.bits / 8;
    U v = 0;
    for (int i = 0; i < bytes; i++) v |= (U)d.surface[y * d.pitch + x * bytes + i] << 8 * i;
    call(s, Unlock, (void *)nullptr);
    return v;
}
static U seen(void *s, int x, int y) {
    void *dc = nullptr;
    if (call(s, GetDC, &dc)) return 0xbad0bad0;
    U c = GetPixel(dc, x, y);
    call(s, ReleaseDC, dc);
    return c;
}

static void *window;
static long SC procedure(void *w, U m, U wp, long lp) { return DefWindowProcA(w, m, wp, lp); }

static int modes, drivers;
static long SC mode_found(Desc *d, void *) {
    if (d->width == 640 && d->height == 480) modes++;
    return 1;
}
static int SC driver_found(void *, const char *, const char *, void *) { return ++drivers; }

static const U iid7[4] = {0x15e65ec0, 0x11d23b9c, 0x60002fb9, 0x5bea9797};

// Everything at one depth of the display.
static void at_depth(void *draw, U bits) {
    say("mode", call(draw, SetDisplayMode, 640u, 480u, bits, 0u, 0u));
    Desc now = describe();
    call(draw, GetDisplayMode, &now);
    say("mode.width", now.width), say("mode.bits", now.format.bits), say("mode.green", now.format.green);

    void *primary = make(draw, 1 | 0x20, 0, 0, 0x200 | 0x8 | 0x10, 1);
    void *back = nullptr;
    U want[4] = {4, 0, 0, 0};
    say("back", call(primary, GetAttachedSurface, want, &back));
    void *palette = nullptr;
    if (bits == 8) {
        static U entries[256];
        for (U i = 0; i < 256; i++) entries[i] = i * 0x010101;
        entries[1] = 0x0000ff, entries[2] = 0x00ff00, entries[3] = 0xff0000;   // red, green, blue
        say("palette", call(draw, CreatePalette, 0x44u, entries, &palette, (void *)nullptr));
        say("palette.set", call(primary, SetPalette, palette));
        call(back, SetPalette, palette);
    }
    U red = bits == 8 ? 1 : bits == 16 ? 0xf800 : 0xff0000;
    U green = bits == 8 ? 2 : bits == 16 ? 0x07e0 : 0x00ff00;
    U blue = bits == 8 ? 3 : bits == 16 ? 0x001f : 0x0000ff;

    Rect all = {0, 0, 640, 480}, box = {10, 10, 50, 50};
    fill(back, &all, blue);
    fill(back, &box, red);
    say("fill", peek(back, 10, 10)), say("fill.out", peek(back, 50, 50));
    say("fill.seen", seen(back, 49, 49)), say("fill.around", seen(back, 9, 9));

    // A sprite whose left half is the key.
    void *sprite = make(draw, 1 | 2 | 4, 16, 16, 0x40);
    Rect left = {0, 0, 8, 16}, right = {8, 0, 16, 16};
    fill(sprite, &left, blue);
    fill(sprite, &right, green);
    U key[2] = {blue, blue}, got[2] = {0, 0};
    say("key", call(sprite, SetColorKey, 8u, key));
    call(sprite, GetColorKey, 8u, got);
    say("key.get", got[0]);
    say("bltfast", call(back, BltFast, 20, 20, sprite, (const Rect *)nullptr, 0x11u));
    say("keyed.through", peek(back, 20, 20)), say("keyed.drawn", peek(back, 28, 20));

    // Stretched, and clipped at the edge.
    Rect large = {100, 100, 132, 132}, off = {632, 472, 664, 504};
    say("stretch", call(back, Blt, &large, sprite, (const Rect *)nullptr, 0x1000000u, (void *)nullptr));
    say("stretch.left", peek(back, 115, 100)), say("stretch.right", peek(back, 116, 131));
    say("edge", call(back, Blt, &off, sprite, (const Rect *)nullptr, 0x1000000u, (void *)nullptr));

    // Drawn through GDI, and read as memory.
    void *dc = nullptr;
    say("getdc", call(back, GetDC, &dc));
    void *twice = nullptr;
    say("getdc.twice", call(back, GetDC, &twice));
    void *held = nullptr;
    call(back, ReleaseDC, dc);
    call(back, GetDC, &held);
    SetPixel(held, 300, 200, 0x00ff00);
    say("releasedc", call(back, ReleaseDC, held));
    say("gdi", peek(back, 300, 200));

    // Written as memory.
    Desc d = describe();
    say("lock", call(back, Lock, (void *)nullptr, &d, 1u, (void *)nullptr));
    say("lock.pitch", d.pitch >= (int)(640 * bits / 8));
    for (int y = 400; y < 440; y++)
        for (int x = 0; x < 640; x++)
            for (U i = 0; i < bits / 8; i++) d.surface[y * d.pitch + x * (bits / 8) + i] = (B)(green >> 8 * i);
    say("unlock", call(back, Unlock, (void *)nullptr));
    say("unlock.twice", call(back, Unlock, (void *)nullptr));

    say("flip", call(primary, Flip, (void *)nullptr, 1u));
    say("flip.front", peek(primary, 10, 10)), say("flip.memory", peek(primary, 0, 400));

    if (bits == 8) {
        static U blues[1] = {0x00ffff};   // index 1 becomes yellow
        say("entries", call(palette, SetEntries, 0u, 1u, 1u, blues));
        say("entries.seen", seen(primary, 10, 10));
    }
    call(sprite, Release);
    call(back, Release);
    say("release", call(primary, Release));
    if (palette) say("palette.left", call(palette, Release));
}

extern "C" void start() {
    if (GetFileAttributesA("report.txt") != 0xffffffff) ExitProcess(2);
    Class c = {};
    c.proc = procedure, c.name = "ddraw";
    RegisterClassA(&c);
    window = CreateWindowExA(0, "ddraw", "DirectDraw", 0x90000000, 0, 0, 640, 480, nullptr, nullptr, nullptr, nullptr);

    say("enumerate", DirectDrawEnumerateA((void *)driver_found, nullptr));
    say("drivers", drivers);

    // The first interface, and the seventh asked of it.
    void *first = nullptr, *draw = nullptr;
    say("create1", DirectDrawCreate(nullptr, &first, nullptr));
    say("query7", call(first, QueryInterface, (const void *)iid7, &draw));
    call(first, Release);
    call(draw, Release);
    say("createex", DirectDrawCreateEx(nullptr, &draw, iid7, nullptr));
    say("level", call(draw, SetCooperativeLevel, window, 0x11u));
    say("modes", call(draw, EnumDisplayModes, 0u, (void *)nullptr, (void *)nullptr, (void *)mode_found));
    say("modes.640", modes);
    U total = 0, free_memory = 0, kind[4] = {0x4000, 0, 0, 0};
    say("vidmem", call(draw, GetAvailableVidMem, kind, &total, &free_memory));
    say("vidmem.total", total);
    static U caps[95] = {380};
    say("caps", call(draw, GetCaps, caps, (void *)nullptr));
    say("caps.blit", caps[1] >> 6 & 1);

    at_depth(draw, 8);
    at_depth(draw, 16);
    at_depth(draw, 32);

    // Of another format than the display's, converted as it is copied.
    Format low = {32, 0x40, 0, 16, 0x7c00, 0x03e0, 0x001f, 0};
    void *from = make(draw, 1 | 2 | 4 | 0x1000, 8, 8, 0x40 | 0x800, 0, &low);
    void *to = make(draw, 1 | 2 | 4, 8, 8, 0x40);
    fill(from, nullptr, 0x7c00);
    call(to, BltFast, 0, 0, from, (const Rect *)nullptr, 0x10u);
    say("convert", peek(to, 7, 7));

    // A clipper of a window, on a windowed primary surface.
    say("restore", call(draw, RestoreDisplayMode));
    say("draw.left", call(draw, Release));
    void *other = nullptr, *clipper = nullptr;
    say("com", CoInitialize(nullptr));
    static const U classid[4] = {0xd7b70ee0, 0x11cf4340, 0xaf0063b0, 0x35cdcf20};
    static const U iid1[4] = {0x6c14db80, 0x11cea733, 0x200021a5, 0x60e50baf};
    say("cocreate", CoCreateInstance(classid, nullptr, 1, iid1, &other));
    say("cocreate.level", call(other, SetCooperativeLevel, window, 8u));
    void *screen = make(other, 1, 0, 0, 0x200);
    say("clipper", DirectDrawCreateClipper(0, &clipper, nullptr));
    say("clipper.window", call(clipper, SetHWnd, 0u, window));
    say("clipper.set", call(screen, SetClipper, clipper));
    say("clipper.left", call(clipper, Release));

    // The picture that stays: red, green and blue bars where the window is on
    // the screen.
    int origin[2] = {0, 0};
    ClientToScreen(window, origin);
    Desc is = describe();
    call(screen, GetSurfaceDesc, &is);
    U colors[3] = {is.format.red, is.format.green, is.format.blue};
    for (int i = 0; i < 3; i++) {
        Rect bar = {origin[0] + i * 640 / 3, origin[1], origin[0] + (i + 1) * 640 / 3, origin[1] + 480};
        fill(screen, &bar, colors[i]);
    }
    say("screen", peek(screen, origin[0], origin[1]) == is.format.red);
    Sleep(50);

    U n = 0;
    void *file = CreateFileA("report.txt", 0x40000000, 0, nullptr, 2, 0x80, nullptr);
    WriteFile(file, out, used, &n, nullptr);
    CloseHandle(file);
    if (GetFileAttributesA("stay.txt") == 0xffffffff) ExitProcess(0);
    Message m;
    while (GetMessageA(&m, nullptr, 0, 0) > 0) DispatchMessageA(&m);
    ExitProcess(0);
}
