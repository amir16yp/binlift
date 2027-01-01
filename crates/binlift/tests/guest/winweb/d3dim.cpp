// Draws with Direct3D 7, 3 and 1 as games do, asks DirectInput before version 8
// of its devices, and writes what it finds to report.txt; with a window to look
// at, it ends showing what it drew.
typedef unsigned U;
typedef unsigned short W;
typedef unsigned char B;
#define SC __stdcall
#define API __declspec(dllimport)
struct Rect { int l, t, r, b; };
struct Class { U style; long (SC *proc)(void *, U, U, long); int extra, words; void *instance, *icon, *cursor, *brush; const char *menu, *name; };
struct Message { void *window; U message, w; long l; U time; int x, y; };
struct Format { U size, flags, fourcc, bits, red, green, blue, alpha; };
struct Desc {
    U size, flags, height, width;
    int pitch;
    U back_buffers, mipmaps, alpha_bits, reserved;
    B *surface;
    U keys[8];
    Format format;
    U caps, caps2, caps3, caps4, stage;
};
// Transformed and lit.
struct Screen { float x, y, z, rhw; U color, specular; float u, v; };
struct Colored { float x, y, z; U color; };
struct Normal { float x, y, z, nx, ny, nz; };
struct Material7 { float diffuse[4], ambient[4], specular[4], emissive[4], power; };
struct Material3 { U size; float diffuse[4], ambient[4], specular[4], emissive[4], power; U texture, ramp; };
struct Light7 { U type; float diffuse[4], specular[4], ambient[4], position[3], direction[3], range, falloff, attenuation[3], theta, phi; };
struct View7 { U x, y, width, height; float near_z, far_z; };
struct View2 { U size, x, y, width, height; float clip_x, clip_y, clip_width, clip_height, near_z, far_z; };
struct Buffer { U size, caps, fvf, count; };
struct Execute { U size, flags, caps, bytes; B *data; };
struct Data { U size, vertex_at, vertex_count, at, length, transformed, status[6]; };
struct Pick { B op, pad; W unused; U offset; float z; };

extern "C" {
int _fltused;
API void SC ExitProcess(U);
API void *SC CreateFileA(const char *, U, U, void *, U, U, void *);
API int SC WriteFile(void *, const void *, U, U *, void *);
API int SC CloseHandle(void *);
API U SC GetFileAttributesA(const char *);
API unsigned short SC RegisterClassA(const Class *);
API void *SC CreateWindowExA(U, const char *, const char *, U, int, int, int, int, void *, void *, void *, void *);
API int SC GetMessageA(Message *, void *, U, U);
API long SC DispatchMessageA(const Message *);
API long SC DefWindowProcA(void *, U, U, long);
API long SC DirectDrawCreateEx(const void *, void **, const void *, void *);
API long SC DirectInputCreateA(void *, U, void **, void *);
API long SC DirectInputCreateEx(void *, U, const void *, void **, void *);
}

// Methods are called by their place in the object's table.
template <class... A> static long call(void *object, int method, A... a) {
    typedef long (SC *F)(void *, A...);
    return ((F)(*(void ***)object)[method])(object, a...);
}
enum { QueryInterface, AddRef, Release };
// IDirectDraw
enum { CreateSurface = 6, RestoreDisplayMode = 19, SetCooperativeLevel, SetDisplayMode };
// IDirectDrawSurface
enum { AddAttachedSurface = 3, Blt = 5, Flip = 11, GetAttachedSurface, Lock = 25, SetColorKey = 29, Unlock = 32 };

static const U iid_draw7[4] = {0x15e65ec0, 0x11d23b9c, 0x60002fb9, 0x5bea9797};
static const U iid_draw4[4] = {0x9c59509a, 0x11d139bd, 0xc0004a8c, 0xc530d94f};
static const U iid_d3d[4] = {0x3bba0080, 0x11cf2421, 0xaa001aa3, 0x5633b900};
static const U iid_d3d3[4] = {0xbb223240, 0x11d0e72b, 0xaa00b4a9, 0x3e99c000};
static const U iid_d3d7[4] = {0xf5049e77, 0x11d24861, 0xa00007a4, 0xa82906c9};
static const U iid_hal[4] = {0x84e63de0, 0x11cf46aa, 0x00006f81, 0x6e1520c0};
static const U iid_texture2[4] = {0x93281502, 0x11d08cf8, 0xa000ab89, 0x294105c9};
static const U guid_keyboard[4] = {0x6f1d2b61, 0x11cfd5a0, 0x4544c7bf, 0x00005453};
static const U guid_mouse[4] = {0x6f1d2b60, 0x11cfd5a0, 0x4544c7bf, 0x00005453};
static const U iid_input7[4] = {0x9a4cb684, 0x4d39236d, 0x3f3e9d8e, 0x9b0e2bd8};

static char out[4096];
static U used;
static void say(const char *name, U value) {
    while (*name) out[used++] = *name++;
    out[used++] = ' ';
    for (int i = 28; i >= 0; i -= 4) out[used++] = "0123456789abcdef"[value >> i & 15];
    out[used++] = '\n';
}
static void clear_memory(void *at, U size) {
    for (U i = 0; i < size; i++) ((volatile B *)at)[i] = 0;
}
static Desc describe() {
    Desc d;
    clear_memory(&d, sizeof d);
    d.size = sizeof d;
    return d;
}
static const Format rgb = {32, 0x40, 0, 32, 0xff0000, 0xff00, 0xff, 0};
static const Format depth = {32, 0x400, 0, 16, 0, 0xffff, 0, 0};

static void *make(void *draw, U width, U height, U caps, const Format *format) {
    Desc d = describe();
    d.flags = 1 | 2 | 4 | 0x1000, d.width = width, d.height = height, d.caps = caps, d.format = *format;
    void *s = nullptr;
    say("create", call(draw, CreateSurface, &d, &s, (void *)nullptr));
    return s;
}
static U peek(void *s, int x, int y) {
    Desc d = describe();
    if (call(s, Lock, (void *)nullptr, &d, 0x11u, (void *)nullptr)) return 0xbad0bad0;
    int bytes = d.format.bits / 8;
    U v = 0;
    for (int i = 0; i < bytes; i++) v |= (U)d.surface[y * d.pitch + x * bytes + i] << 8 * i;
    call(s, Unlock, (void *)nullptr);
    return bytes == 4 ? v & 0xffffff : v;
}
static void poke(void *s, int width, int height, U (*color)(int, int)) {
    Desc d = describe();
    if (call(s, Lock, (void *)nullptr, &d, 0x21u, (void *)nullptr)) return;
    for (int y = 0; y < height; y++)
        for (int x = 0; x < width; x++) ((U *)(d.surface + y * d.pitch))[x] = color(x, y);
    call(s, Unlock, (void *)nullptr);
}
// Four squares, and magenta which is keyed out where that is asked for.
static U squares(int x, int y) { return x < 4 ? (y < 4 ? 0xff0000 : 0x00ff00) : (y < 4 ? 0x0000ff : 0xff00ff); }

// A triangle strip of a rectangle.
static void rectangle(Screen *v, float l, float t, float r, float b, float z, U color) {
    for (int i = 0; i < 4; i++) {
        v[i].x = i & 1 ? r : l, v[i].y = i & 2 ? b : t, v[i].z = z, v[i].rhw = 1;
        v[i].color = color, v[i].specular = 0;
        v[i].u = i & 1 ? 1.0f : 0.0f, v[i].v = i & 2 ? 1.0f : 0.0f;
    }
}

static int devices, formats;
static long SC device_found(const char *, const char *, void *, void *) { return ++devices, 1; }
static long SC format_found(Format *, void *) { return ++formats, 1; }

static void version7() {
    void *draw = nullptr, *d3d = nullptr, *device = nullptr;
    say("createex", DirectDrawCreateEx(nullptr, &draw, iid_draw7, nullptr));
    say("level", call(draw, SetCooperativeLevel, (void *)nullptr, 8u));
    say("d3d7", call(draw, QueryInterface, (const void *)iid_d3d7, &d3d));
    say("devices", call(d3d, 3, (void *)device_found, (void *)nullptr));
    say("devices.some", devices > 0);
    say("zformats", call(d3d, 6, (const void *)iid_hal, (void *)format_found, (void *)nullptr));
    say("zformats.some", formats > 0);

    void *target = make(draw, 64, 64, 0x40 | 0x2000, &rgb);
    void *z = make(draw, 64, 64, 0x20000, &depth);
    say("attach", call(target, AddAttachedSurface, z));
    say("device", call(d3d, 4, (const void *)iid_hal, target, &device));
    if (!device) return;
    call(device, 20, 22u, 1u);   // no culling
    call(device, 20, 137u, 0u);  // no lighting

    say("clear", call(device, 10, 0u, (void *)nullptr, 3u, 0x0000ffu, 1.0f, 0u));
    say("cleared", peek(target, 32, 32));

    Screen v[4];
    call(device, 5);
    rectangle(v, 0, 0, 40, 64, 0.5f, 0xffff0000);
    say("draw", call(device, 25, 5u, 0x1c4u, v, 4u, 0u));
    rectangle(v, 24, 0, 64, 64, 0.8f, 0xff00ff00);
    call(device, 25, 5u, 0x1c4u, v, 4u, 0u);
    call(device, 6);
    say("left", peek(target, 10, 32));
    say("overlap", peek(target, 32, 32));
    say("right", peek(target, 52, 32));

    // A fill of the depth buffer lets what was behind come through.
    struct Fx { U size, fx, rop, rest[17], fill, more[4]; } fx;
    clear_memory(&fx, sizeof fx);
    fx.size = sizeof fx, fx.fill = 0xffff;
    call(z, Blt, (void *)nullptr, (void *)nullptr, (void *)nullptr, 0x2000000u | 0x1000000u, &fx);
    call(device, 5);
    call(device, 25, 5u, 0x1c4u, v, 4u, 0u);
    call(device, 6);
    say("depthfill", peek(target, 32, 32));

    // Transformed by the device.
    static const float identity[16] = {1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1};
    static const float half[16] = {0.5f, 0, 0, 0, 0, 0.5f, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1};
    for (U which = 1; which <= 3; which++) call(device, 11, which, identity);
    call(device, 11, 1u, half);
    call(device, 10, 0u, (void *)nullptr, 3u, 0u, 1.0f, 0u);
    static const Colored corners[4] = {{-1, 1, 0.5f, 0xffffff00}, {1, 1, 0.5f, 0xffffff00}, {-1, -1, 0.5f, 0xffffff00}, {1, -1, 0.5f, 0xffffff00}};
    static const W list[6] = {0, 1, 2, 2, 1, 3};
    call(device, 5);
    say("indexed", call(device, 26, 4u, 0x42u, corners, 4u, list, 6u, 0u));
    call(device, 6);
    say("inside", peek(target, 32, 32));
    say("outside", peek(target, 8, 8));

    // Vertices transformed into a buffer.
    void *source = nullptr, *made = nullptr;
    Buffer plain = {16, 0, 0x42, 4}, screen = {16, 0, 0x1c4, 4};
    say("buffer", call(d3d, 5, &plain, &source, 0u));
    call(d3d, 5, &screen, &made, 0u);
    Colored *fill = nullptr;
    call(source, 3, 0u, &fill, (U *)nullptr);
    for (int i = 0; i < 4; i++) fill[i] = corners[i];
    call(source, 4);
    say("process", call(made, 5, 1u, 0u, 4u, source, 0u, device, 0u));
    Screen *got = nullptr;
    call(made, 3, 0u, &got, (U *)nullptr);
    say("processed.x", (U)got[0].x);
    say("processed.y", (U)got[0].y);
    call(made, 4);
    call(device, 10, 0u, (void *)nullptr, 3u, 0u, 1.0f, 0u);
    call(device, 5);
    say("drawvb", call(device, 31, 5u, made, 0u, 4u, 0u));
    call(device, 6);
    say("vb", peek(target, 32, 32));

    // Lit from the front.
    Material7 m;
    clear_memory(&m, sizeof m);
    m.diffuse[1] = m.diffuse[3] = 1;
    Light7 light;
    clear_memory(&light, sizeof light);
    light.type = 3, light.diffuse[0] = light.diffuse[1] = light.diffuse[2] = 1, light.direction[2] = 1;
    call(device, 11, 1u, identity);
    call(device, 16, &m);
    call(device, 18, 0u, &light);
    call(device, 44, 0u, 1u);
    call(device, 20, 137u, 1u);
    static const Normal facing[4] = {{-1, 1, 0.5f, 0, 0, -1}, {1, 1, 0.5f, 0, 0, -1}, {-1, -1, 0.5f, 0, 0, -1}, {1, -1, 0.5f, 0, 0, -1}};
    call(device, 10, 0u, (void *)nullptr, 3u, 0u, 1.0f, 0u);
    call(device, 5);
    call(device, 25, 5u, 0x12u, facing, 4u, 0u);
    call(device, 6);
    say("lit", peek(target, 32, 32));
    call(device, 20, 137u, 0u);

    // A texture of the program's pixels.
    void *texture = make(draw, 8, 8, 0x1000, &rgb);
    poke(texture, 8, 8, squares);
    say("settexture", call(device, 35, 0u, texture));
    call(device, 37, 0u, 1u, 2u);
    call(device, 37, 0u, 2u, 2u);
    call(device, 10, 0u, (void *)nullptr, 3u, 0u, 1.0f, 0u);
    rectangle(v, 0, 0, 64, 64, 0.5f, 0xffffffff);
    call(device, 5);
    call(device, 25, 5u, 0x1c4u, v, 4u, 0u);
    call(device, 6);
    say("texel.00", peek(target, 16, 16));
    say("texel.10", peek(target, 48, 16));
    say("texel.01", peek(target, 16, 48));
    say("texel.11", peek(target, 48, 48));
    call(device, 35, 0u, (void *)nullptr);

    // A state block gives back what was.
    U block = 0, value = 0;
    call(device, 20, 22u, 1u);
    say("block", call(device, 42, 1u, &block));
    call(device, 20, 22u, 3u);
    say("apply", call(device, 39, block));
    call(device, 21, 22u, &value);
    say("restored", value);
    call(device, 41, block);

    say("device.left", call(device, Release));
    call(texture, Release);
    call(target, Release);
    call(z, Release);
    call(made, Release);
    call(source, Release);
    call(d3d, Release);
    call(draw, Release);
}

static void version3() {
    void *seven = nullptr, *draw = nullptr, *d3d = nullptr, *device = nullptr, *view = nullptr, *material = nullptr;
    DirectDrawCreateEx(nullptr, &seven, iid_draw7, nullptr);
    say("draw4", call(seven, QueryInterface, (const void *)iid_draw4, &draw));
    call(draw, SetCooperativeLevel, (void *)nullptr, 8u);
    say("d3d3", call(draw, QueryInterface, (const void *)iid_d3d3, &d3d));
    void *target = make(draw, 64, 64, 0x40 | 0x2000, &rgb);
    say("device3", call(d3d, 8, (const void *)iid_hal, target, &device, (void *)nullptr));
    if (!device) return;
    say("viewport", call(d3d, 6, &view, (void *)nullptr));
    say("addviewport", call(device, 5, view));
    View2 area = {44, 0, 0, 64, 64, -1, 1, 2, 2, 0, 1};
    say("setviewport", call(view, 17, &area));
    call(device, 12, view);

    // The background is the color of a material.
    call(d3d, 5, &material, (void *)nullptr);
    Material3 m;
    clear_memory(&m, sizeof m);
    m.size = sizeof m, m.diffuse[0] = m.diffuse[1] = m.diffuse[3] = 1;
    U handle = 0;
    call(material, 3, &m);
    say("handle", call(material, 5, device, &handle));
    call(view, 8, handle);
    Rect all = {0, 0, 64, 64};
    say("viewclear", call(view, 12, 1u, &all, 1u));
    say("background", peek(target, 32, 32));

    call(device, 22, 22u, 1u);
    Screen v[4];
    rectangle(v, 8, 8, 56, 56, 0.5f, 0xff00ffff);
    call(device, 9);
    say("draw3", call(device, 28, 5u, 0x1c4u, v, 4u, 0u));
    say("begin", call(device, 16, 4u, 0x1c4u, 0u));
    rectangle(v, 0, 0, 16, 16, 0.5f, 0xffffffff);
    for (int i = 0; i < 3; i++) call(device, 18, &v[i]);
    say("end", call(device, 20, 0u));
    call(device, 10);
    say("middle", peek(target, 32, 32));
    say("immediate", peek(target, 3, 3));

    // A texture with a color that is left out.
    void *texture = make(draw, 8, 8, 0x1000, &rgb), *face = nullptr;
    poke(texture, 8, 8, squares);
    U key[2] = {0xff00ff, 0xff00ff};
    call(texture, SetColorKey, 8u, key);
    say("texture2", call(texture, QueryInterface, (const void *)iid_texture2, &face));
    say("settexture3", call(device, 38, 0u, face));
    call(device, 22, 41u, 1u);
    call(view, 12, 1u, &all, 1u);
    rectangle(v, 0, 0, 64, 64, 0.5f, 0xffffffff);
    call(device, 9);
    call(device, 28, 5u, 0x1c4u, v, 4u, 0u);
    call(device, 10);
    say("keyed.drawn", peek(target, 16, 16));
    say("keyed.left", peek(target, 48, 48));
    call(device, 38, 0u, (void *)nullptr);
    call(face, Release);

    call(device, Release);
    call(view, Release);
    call(material, Release);
    call(texture, Release);
    call(target, Release);
    call(d3d, Release);
    call(draw, Release);
    call(seven, Release);
}

// Execute buffers.
static void version1() {
    void *seven = nullptr, *draw = nullptr, *d3d = nullptr, *device = nullptr, *view = nullptr, *buffer = nullptr;
    DirectDrawCreateEx(nullptr, &seven, iid_draw7, nullptr);
    call(seven, QueryInterface, (const void *)iid_draw4, &draw);
    call(draw, SetCooperativeLevel, (void *)nullptr, 8u);
    say("d3d1", call(draw, QueryInterface, (const void *)iid_d3d, &d3d));
    void *target = make(draw, 64, 64, 0x40 | 0x2000, &rgb);
    say("device1", call(target, QueryInterface, (const void *)iid_hal, &device));
    if (!device) return;
    call(d3d, 7, &view, (void *)nullptr);
    call(device, 9, view);
    struct { U size, x, y, width, height; float sx, sy, mx, my, near_z, far_z; } area = {44, 0, 0, 64, 64, 32, 32, 1, 1, 0, 1};
    call(view, 5, &area);

    Execute d = {sizeof(Execute), 1, 0, 1024, nullptr};
    say("execute.buffer", call(device, 6, &d, &buffer, (void *)nullptr));
    say("lock", call(buffer, 4, &d));
    Screen *v = (Screen *)d.data;
    Screen shape[3] = {{32, 4, 0.5f, 1, 0xffff8000, 0, 0, 0}, {60, 60, 0.5f, 1, 0xffff8000, 0, 0, 0}, {4, 60, 0.5f, 1, 0xffff8000, 0, 0, 0}};
    for (int i = 0; i < 3; i++) v[i] = shape[i];
    U *w = (U *)(d.data + 96), n = 0;
    w[n++] = 8 | 8 << 8 | 1 << 16, w[n++] = 22, w[n++] = 1;                  // no culling
    w[n++] = 9 | 16 << 8 | 1 << 16, w[n++] = 2, w[n++] = 0, w[n++] = 3, w[n++] = 0;  // copy the vertices
    U triangle = n * 4;
    w[n++] = 3 | 8 << 8 | 1 << 16, w[n++] = 0 | 1 << 16, w[n++] = 2;
    w[n++] = 11;
    call(buffer, 5);
    Data data = {sizeof(Data), 0, 3, 96, n * 4, 0, {}};
    say("setdata", call(buffer, 6, &data));
    call(target, Blt, (void *)nullptr, (void *)nullptr, (void *)nullptr, 0u, (void *)nullptr);
    call(device, 19);
    say("execute", call(device, 8, buffer, view, 1u));
    call(device, 20);
    say("orange", peek(target, 32, 40));
    say("corner", peek(target, 4, 4));

    Rect point = {32, 40, 33, 41};
    U count = 0;
    Pick records[4];
    say("pick", call(device, 12, buffer, view, 0u, &point));
    call(device, 13, &count, (Pick *)nullptr);
    say("picks", count);
    if (count && count <= 4) {
        call(device, 13, &count, records);
        say("pick.at", records[0].offset - triangle);
    }

    call(buffer, Release);
    call(view, Release);
    say("device1.left", call(device, Release));
    call(target, Release);
    call(d3d, Release);
    call(draw, Release);
    call(seven, Release);
}

static int found;
static int SC input_found(const void *, void *) { return ++found, 1; }

static void input() {
    void *old = nullptr, *seven = nullptr, *keyboard = nullptr, *mouse = nullptr;
    say("input", DirectInputCreateA(nullptr, 0x500, &old, nullptr));
    say("input.devices", call(old, 4, 0u, (void *)input_found, (void *)nullptr, 1u));
    say("input.found", found);
    say("keyboard", call(old, 3, (const void *)guid_keyboard, &keyboard, (void *)nullptr));
    U caps[11] = {44};
    call(keyboard, 3, caps);
    say("keyboard.kind", caps[2] & 0xff);
    say("input7", DirectInputCreateEx(nullptr, 0x700, iid_input7, &seven, nullptr));
    static const U iid_device7[4] = {0x57d7c6bc, 0x11d32356, 0xc0009d8e, 0x79aeeb4f};
    say("mouse", call(seven, 9, (const void *)guid_mouse, (const void *)iid_device7, &mouse, (void *)nullptr));
    caps[0] = 44;
    call(mouse, 3, caps);
    say("mouse.kind", caps[2] & 0xff);
    say("format", call(mouse, 11, (const void *)nullptr));
    say("acquire", call(mouse, 7));
    int state[4];
    say("state", call(mouse, 9, 16u, state));
    call(mouse, 8);
    call(mouse, Release);
    call(keyboard, Release);
    call(seven, Release);
    call(old, Release);
}

static void *window;
static long SC procedure(void *w, U m, U wp, long lp) { return DefWindowProcA(w, m, wp, lp); }

// The picture that stays: a triangle of three colors on a screen of 16 bits,
// drawn to the back buffer and flipped.
static void show() {
    void *draw = nullptr, *d3d = nullptr, *device = nullptr, *primary = nullptr, *back = nullptr;
    DirectDrawCreateEx(nullptr, &draw, iid_draw7, nullptr);
    call(draw, SetCooperativeLevel, window, 0x11u);
    say("screen.mode", call(draw, SetDisplayMode, 640u, 480u, 16u, 0u, 0u));
    Desc d = describe();
    d.flags = 1 | 0x20, d.caps = 0x200 | 0x2000 | 0x10 | 0x8, d.back_buffers = 1;
    say("screen.primary", call(draw, CreateSurface, &d, &primary, (void *)nullptr));
    U caps[4] = {4, 0, 0, 0};
    say("screen.back", call(primary, GetAttachedSurface, caps, &back));
    call(draw, QueryInterface, (const void *)iid_d3d7, &d3d);
    say("screen.device", call(d3d, 4, (const void *)iid_hal, back, &device));
    if (!device) return;
    call(device, 20, 22u, 1u);
    call(device, 20, 137u, 0u);
    call(device, 20, 7u, 0u);
    Screen v[3] = {{320, 40, 0.5f, 1, 0xffff0000, 0, 0, 0}, {600, 440, 0.5f, 1, 0xff00ff00, 0, 0, 0}, {40, 440, 0.5f, 1, 0xff0000ff, 0, 0, 0}};
    for (int i = 0; i < 2; i++) {
        call(device, 10, 0u, (void *)nullptr, 1u, 0x202040u, 1.0f, 0u);
        call(device, 5);
        call(device, 25, 4u, 0x1c4u, v, 3u, 0u);
        call(device, 6);
        say("screen.flip", call(primary, Flip, (void *)nullptr, 1u));
    }
    say("screen.corner", peek(primary, 2, 2));
    say("screen.middle", peek(primary, 320, 300) != peek(primary, 2, 2));
}

extern "C" void start() {
    if (GetFileAttributesA("report.txt") != 0xffffffff) ExitProcess(2);
    Class c = {};
    c.proc = procedure, c.name = "d3dim";
    RegisterClassA(&c);
    window = CreateWindowExA(0, "d3dim", "Direct3D", 0x90000000, 0, 0, 640, 480, nullptr, nullptr, nullptr, nullptr);

    version7();
    version3();
    version1();
    input();
    show();

    U n = 0;
    void *file = CreateFileA("report.txt", 0x40000000, 0, nullptr, 2, 0x80, nullptr);
    WriteFile(file, out, used, &n, nullptr);
    CloseHandle(file);
    if (GetFileAttributesA("stay.txt") == 0xffffffff) ExitProcess(0);
    Message m;
    while (GetMessageA(&m, nullptr, 0, 0) > 0) DispatchMessageA(&m);
    ExitProcess(0);
}
