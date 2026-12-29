// Draws a grid of small pictures with Direct3D 9, each with something else of it,
// and writes the grid to picture.bin and what it was told to report.txt. The same
// program runs on Windows and recompiled, and the files should agree.
#include "d3d9.hpp"
#include "shaders.h"

extern "C" {
int _fltused;
__declspec(dllimport) Direct3D *SC Direct3DCreate9(U);
__declspec(dllimport) void SC ExitProcess(U);
__declspec(dllimport) void SC Sleep(U);
__declspec(dllimport) void *SC GetModuleHandleA(const char *);
__declspec(dllimport) void *SC CreateFileA(const char *, U, U, void *, U, U, void *);
__declspec(dllimport) int SC WriteFile(void *, const void *, U, U *, void *);
__declspec(dllimport) int SC CloseHandle(void *);
__declspec(dllimport) W SC RegisterClassA(const void *);
__declspec(dllimport) void *SC CreateWindowExA(U, const char *, const char *, U, int, int, int, int, void *, void *, void *, void *);
__declspec(dllimport) long SC DefWindowProcA(void *, U, U, long);
__declspec(dllimport) int SC PeekMessageA(void *, void *, U, U, U);
__declspec(dllimport) long SC DispatchMessageA(const void *);
void *__cdecl memset(void *p, int v, U n) { for (volatile B *b = (B *)p; n--;) *b++ = (B)v; return p; }
void *__cdecl memcpy(void *p, const void *q, U n) { volatile B *b = (B *)p; const B *c = (const B *)q; while (n--) *b++ = *c++; return p; }
}

enum { WIDTH = 512, HEIGHT = 384, CELL = 64 };
enum { ARGB = 21, XRGB = 22, D24S8 = 75 };
static Direct3D *d3d;
static Device *dev;
static StateBlock *start_state;
static Surface *back, *depth;
static Texture *checks, *normals, *mips;
static int cell;
static Rect cell_rect;

// ---- The report ------------------------------------------------------------------

static char report[65536];
static U written;
static void text(const char *s) { while (*s) report[written++] = *s++; }
static void hex(U v) {
    for (int i = 28; i >= 0; i -= 4) report[written++] = "0123456789abcdef"[v >> i & 15];
    report[written++] = ' ';
}
static void line(const char *name, U a, U b = 0, U c = 0) { text(name); text(" "); hex(a), hex(b), hex(c); text("\n"); }
static void save(const char *name, const void *data, U size) {
    void *f = CreateFileA(name, 0x40000000, 0, 0, 2, 0x80, 0);
    U n;
    WriteFile(f, data, size, &n, 0);
    CloseHandle(f);
}
static void check(H result, const char *what) { if (result < 0) line(what, result, cell); }
#define DO(x) check((x), #x)

static U bits(float f) { union { float f; U u; } v; v.f = f; return v.u; }

// ---- Helpers ----------------------------------------------------------------------

static void rs(U what, U value) { DO(dev->SetRenderState(what, value)); }
static void ss(U n, U what, U value) { DO(dev->SetSamplerState(n, what, value)); }
static void ts(U n, U what, U value) { DO(dev->SetTextureStageState(n, what, value)); }
static void smooth(U n, U mip = 0) { ss(n, 5, 2), ss(n, 6, 2), ss(n, 7, mip); }
static void clamped(U n) { ss(n, 1, 3), ss(n, 2, 3), ss(n, 3, 3); }

struct Screen { float x, y, z, w; U color; float u, v; };       // FVF 0x144
struct Plain { float x, y, z, u, v; };                           // FVF 0x102
enum { SCREEN = 0x144, PLAIN = 0x102 };

// The whole cell, or a part of it, in pixels.
static void quad(U color = ~0u, float u = 1, float v = 1, float z = 0.5f, float inset = 0, U color2 = 0) {
    float x0 = cell_rect.left + inset, y0 = cell_rect.top + inset, x1 = cell_rect.right - inset, y1 = cell_rect.bottom - inset;
    if (!color2) color2 = color;
    Screen q[4] = {{x0, y0, z, 1, color, 0, 0}, {x1, y0, z, 1, color2, u, 0}, {x0, y1, z, 1, color, 0, v}, {x1, y1, z, 1, color2, u, v}};
    // To the corners of pixels, whose centres are at whole numbers.
    for (int i = 0; i < 4; i++) q[i].x -= 0.5f, q[i].y -= 0.5f;
    DO(dev->SetFVF(SCREEN));
    DO(dev->DrawPrimitiveUP(5, 2, q, sizeof *q));
}
// The same between -1 and 1, for shaders.
static void plain(float s = 1, float z = 0.5f) {
    Plain q[4] = {{-s, s, z, 0, 0}, {s, s, z, 1, 0}, {-s, -s, z, 0, 1}, {s, -s, z, 1, 1}};
    DO(dev->SetFVF(PLAIN));
    DO(dev->DrawPrimitiveUP(5, 2, q, sizeof *q));
}
static void next() {
    cell++;
    DO(start_state->Apply());
    DO(dev->SetRenderTarget(0, back));
    for (int i = 1; i < 4; i++) dev->SetRenderTarget(i, 0);
    DO(dev->SetDepthStencilSurface(depth));
    long x = cell % 8 * CELL, y = cell / 8 * CELL;
    cell_rect = {x, y, x + CELL, y + CELL};
    Viewport v = {(U)x, (U)y, CELL, CELL, 0, 1};
    DO(dev->SetViewport(&v));
    DO(dev->SetScissorRect(&cell_rect));
}
static Texture *texture(U width, U height, U levels, U usage, U format, U pool = 1) {
    Texture *t = 0;
    DO(dev->CreateTexture(width, height, levels, usage, format, pool, &t, 0));
    return t;
}
static Surface *top(Texture *t) {
    Surface *s;
    DO(t->GetSurfaceLevel(0, &s));
    s->Release();
    return s;
}
static Unknown *vs(const unsigned *code) { Unknown *s = 0; DO(dev->CreateVertexShader(code, &s)); return s; }
static Unknown *ps(const unsigned *code) { Unknown *s = 0; DO(dev->CreatePixelShader(code, &s)); return s; }
// Each is made when it is first used.
template <const unsigned *code> static void use_vs() { static Unknown *made; if (!made) made = vs(code); DO(dev->SetVertexShader(made)); }
template <const unsigned *code> static void use_ps() { static Unknown *made; if (!made) made = ps(code); DO(dev->SetPixelShader(made)); }
#define VS(name) use_vs<name>()
#define PS(name) use_ps<name>()

static const float IDENTITY[16] = {1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1};
static void matrix(U which, float x, float y, float z) {
    float m[16];
    memcpy(m, IDENTITY, sizeof m);
    m[12] = x, m[13] = y, m[14] = z;
    DO(dev->SetTransform(which, m));
}
static void perspective() {
    float p[16] = {2, 0, 0, 0, 0, 2, 0, 0, 0, 0, 1.1f, 1, 0, 0, -1.1f, 0};
    DO(dev->SetTransform(3, p));
}
static void only_texture() { ts(0, 1, 2), ts(0, 4, 2); }

template <class T> static void fill(Texture *t, U level, U size, T (*color)(U, U)) {
    Locked l;
    DO(t->LockRect(level, &l, 0, 0));
    for (U y = 0; y < size; y++) for (U x = 0; x < size; x++) ((T *)((B *)l.bits + y * l.pitch))[x] = color(x, y);
    DO(t->UnlockRect(level));
}

// ---- What is drawn ---------------------------------------------------------------------

struct Corner { float x, y, z, nx, ny, nz; };
static void sphere_like() {
    // An eighth-turned bump: four triangles whose normals differ.
    const Corner c[5] = {{0, 0, 2, 0, 0, -1}, {-1, 1, 3, -.6f, .6f, -.52f}, {1, 1, 3, .6f, .6f, -.52f}, {1, -1, 3, .6f, -.6f, -.52f}, {-1, -1, 3, -.6f, -.6f, -.52f}};
    const W i[12] = {0, 1, 2, 0, 2, 3, 0, 3, 4, 0, 4, 1};
    DO(dev->SetFVF(0x12));
    DO(dev->DrawIndexedPrimitiveUP(4, 0, 5, 4, i, 101, c, sizeof *c));
}

static void fixed_function() {
    next(); // colors, and the edges of pixels
    quad(0xffff0000, 1, 1, .5f, 3, 0xff00ff80);
    next(); // texels where the pixels are
    DO(dev->SetTexture(0, checks));
    only_texture();
    quad(~0u, 1, 1);
    next(); // lights
    perspective();
    rs(137, 1), rs(29, 1), rs(139, 0xff101820);
    Material m = {{.8f, .6f, .4f, 1}, {1, 1, 1, 1}, {1, 1, 1, 1}, {0, 0, .1f, 0}, 12};
    DO(dev->SetMaterial(&m));
    Light l = {};
    l.type = 3, l.diffuse = {1, 1, 1, 1}, l.specular = {.5f, .5f, .5f, 1}, l.direction[0] = 1, l.direction[1] = -1, l.direction[2] = 1;
    DO(dev->SetLight(0, &l));
    DO(dev->LightEnable(0, 1));
    Light p = {};
    p.type = 1, p.diffuse = {0, .5f, 1, 1}, p.position[0] = 1, p.position[1] = -1, p.position[2] = 1, p.range = 10, p.a0 = 1, p.a1 = .1f;
    DO(dev->SetLight(1, &p));
    DO(dev->LightEnable(1, 1));
    sphere_like();
    DO(dev->LightEnable(0, 0));
    DO(dev->LightEnable(1, 0));
    next(); // several stages, with the factor and the second result
    DO(dev->SetTexture(0, checks));
    DO(dev->SetTexture(1, normals));
    rs(60, 0x80ff8040);
    ts(0, 1, 13), ts(0, 2, 2), ts(0, 3, 3);
    ts(1, 1, 7), ts(1, 2, 2), ts(1, 3, 1), ts(1, 11, 0), ts(1, 4, 2);
    ts(2, 1, 26), ts(2, 26, 0x23), ts(2, 2, 1), ts(2, 3, 0);
    quad(0xff4060a0);
    next(); // a product of vectors
    DO(dev->SetTexture(0, normals));
    ts(0, 1, 24), ts(0, 2, 2), ts(0, 3, 0);
    quad(0xffc0c0ff);
    next(); // coordinates made and turned
    perspective();
    DO(dev->SetTexture(0, checks));
    ts(0, 1, 2), ts(0, 11, 0x20000), ts(0, 24, 2);
    smooth(0);
    float turn[16] = {.5f, .2f, 0, 0, -.2f, .5f, 0, 0, 0, 0, 1, 0, .3f, .1f, 0, 1};
    DO(dev->SetTransform(16, turn));
    rs(137, 0);
    sphere_like();
    next(); // fog by distance for each pixel
    rs(28, 1), rs(34, 0xff2040ff), rs(35, 3), rs(36, bits(.1f)), rs(37, bits(.9f));
    {
        const Screen q[4] = {{(float)cell_rect.left, (float)cell_rect.top, 0, 1, ~0u}, {(float)cell_rect.right, (float)cell_rect.top, 1, 1, ~0u},
            {(float)cell_rect.left, (float)cell_rect.bottom, 0, 1, ~0u}, {(float)cell_rect.right, (float)cell_rect.bottom, 1, 1, ~0u}};
        DO(dev->SetFVF(SCREEN));
        DO(dev->DrawPrimitiveUP(5, 2, q, sizeof *q));
    }
    next(); // flat colors, lines and fans
    rs(9, 1);
    quad(0xffff0000, 1, 1, .5f, 8, 0xff0000ff);
    {
        float x = (float)cell_rect.left, y = (float)cell_rect.top;
        const Screen f[6] = {{x + 32, y + 32, .4f, 1, 0xffffff00}, {x + 14, y + 20, .4f, 1, 0xff00ff00}, {x + 40, y + 12, .4f, 1, 0xff00ffff},
            {x + 52, y + 32, .4f, 1, 0xffff00ff}, {x + 40, y + 50, .4f, 1, 0xffffffff}, {x + 16, y + 46, .4f, 1, 0xff808080}};
        const W i[6] = {0, 1, 2, 3, 4, 5};
        DO(dev->DrawPrimitiveUP(6, 2, f, sizeof *f));
        DO(dev->DrawIndexedPrimitiveUP(6, 0, 6, 4, i, 101, f, sizeof *f));
    }
}

static Texture *all_formats[12];
static void formats() {
    next();
    static const struct { U format, size; } F[12] = {{23, 2}, {25, 2}, {26, 2}, {50, 1}, {51, 2}, {28, 1}, {35, 4}, {34, 4}, {60, 2}, {81, 2}, {111, 2}, {114, 4}};
    for (int i = 0; i < 12; i++) {
        Texture *t = all_formats[i] = texture(8, 8, 1, 0, F[i].format);
        if (!t) continue;
        Locked l;
        DO(t->LockRect(0, &l, 0, 0));
        for (int y = 0; y < 8; y++) for (U x = 0; x < 8 * F[i].size; x++) ((B *)l.bits)[y * l.pitch + x] = (B)(x * 37 + y * 29 + 11);
        if (i >= 10) for (int y = 0; y < 8; y++) for (int x = 0; x < 8; x++) {
            if (i == 10) ((W *)((B *)l.bits + y * l.pitch))[x] = (W)(0x3400 + x * 0x100 + y * 0x10);
            else ((float *)((B *)l.bits + y * l.pitch))[x] = (x + y) / 14.f;
        }
        DO(t->UnlockRect(0));
        Rect whole = cell_rect;
        cell_rect = {whole.left + i % 4 * 16, whole.top + i / 4 * 16, whole.left + i % 4 * 16 + 16, whole.top + i / 4 * 16 + 16};
        DO(dev->SetTexture(0, t));
        only_texture();
        quad();
        cell_rect = whole;
    }
    next(); // blocks
    static const U DXT[3] = {0x31545844, 0x33545844, 0x35545844};
    rs(27, 1), rs(19, 5), rs(20, 6);
    for (int i = 0; i < 3; i++) {
        Texture *t = texture(16, 16, 1, 0, DXT[i]);
        Locked l;
        DO(t->LockRect(0, &l, 0, 0));
        U n = i ? 16 : 8;
        for (U b = 0; b < 16; b++) {
            B *p = (B *)l.bits + b / 4 * l.pitch + b % 4 * n;
            for (U k = 0; k < n; k++) p[k] = (B)(b * 53 + k * 91 + (k * k * 7));
        }
        DO(t->UnlockRect(0));
        DO(dev->SetTexture(0, t));
        only_texture();
        Rect whole = cell_rect;
        cell_rect = {whole.left + i * 20, whole.top + i * 20, whole.left + i * 20 + 24, whole.top + i * 20 + 24};
        quad();
        cell_rect = whole;
        DO(dev->SetTexture(0, 0));
        t->Release();
    }
}

static void programmable() {
    static const float M[20] = {.8f, .1f, 0, 0, -.1f, .8f, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 1, .7f, .4f, 1};
    next(); // version 2
    VS(vs_plain), PS(ps_modulate);
    DO(dev->SetVertexShaderConstantF(0, M, 5));
    DO(dev->SetTexture(0, checks));
    smooth(0);
    plain();
    next(); // loops and constants by index
    VS(vs_loop), PS(ps_color3);
    float table[32];
    for (int i = 0; i < 32; i++) table[i] = (i * 7 % 10) / 10.f;
    int n[4] = {4, 0, 1, 0}, flip = 1;
    float index[4] = {2, 0, 0, 0};
    DO(dev->SetVertexShaderConstantF(10, table, 8));
    DO(dev->SetVertexShaderConstantF(0, index, 1));
    DO(dev->SetVertexShaderConstantI(0, n, 1));
    DO(dev->SetVertexShaderConstantB(0, &flip, 1));
    plain();
    next(); // where a pixel is, which side, and branches
    VS(vs_plain3), PS(ps_place);
    float origin[4] = {(float)cell_rect.left, (float)cell_rect.top, 0, 0};
    DO(dev->SetPixelShaderConstantF(0, origin, 1));
    DO(dev->SetTexture(0, checks));
    rs(22, 1);
    plain();
    {
        const Plain back_side[3] = {{-.8f, -.8f, .5f, 0, 0}, {0, .5f, .5f, 1, 0}, {.8f, -.8f, .5f, 0, 1}};
        DO(dev->DrawPrimitiveUP(4, 1, back_side, sizeof *back_side));
    }
    next(); // derivatives
    VS(vs_plain3), PS(ps_derivative);
    DO(dev->SetTexture(0, mips));
    smooth(0, 1);
    plain();
    next(); // division, bias and dropped pixels
    DO(dev->SetTransform(3, IDENTITY));
    PS(ps_kill);
    DO(dev->SetTexture(0, mips));
    smooth(0, 1);
    plain();
    next(); // version 1
    VS(vs_one), PS(ps_one);
    DO(dev->SetVertexShaderConstantF(0, IDENTITY, 4));
    static const float C[8] = {1, .5f, .25f, .5f, .2f, .6f, 1, 1};
    DO(dev->SetVertexShaderConstantF(6, C, 2));
    DO(dev->SetTexture(0, normals));
    plain();
    next(); // version 1.4
    PS(ps_four);
    DO(dev->SetTexture(0, normals));
    DO(dev->SetTexture(2, checks));
    smooth(2);
    plain();
    next(); // coordinates bent by a texture
    VS(vs_one), PS(ps_bump);
    DO(dev->SetVertexShaderConstantF(0, IDENTITY, 4));
    DO(dev->SetTexture(0, all_formats[8]));
    DO(dev->SetTexture(1, checks));
    ts(1, 7, bits(.3f)), ts(1, 8, bits(.1f)), ts(1, 9, bits(-.1f)), ts(1, 10, bits(.2f));
    smooth(0), smooth(1);
    plain();
    next(); // branches of version 3 in assembler
    VS(vs_plain3), PS(ps_flow);
    plain();
}

static U cube_color(U face) { static const U C[6] = {0xffff0000, 0xff00ffff, 0xff00ff00, 0xffff00ff, 0xff0000ff, 0xffffff00}; return C[face]; }
static CubeTexture *cube;
static void shapes() {
    next(); // a cube
    DO(dev->CreateCubeTexture(8, 1, 0, ARGB, 1, &cube, 0));
    for (U f = 0; f < 6; f++) {
        Locked l;
        DO(cube->LockRect(f, 0, &l, 0, 0));
        for (U y = 0; y < 8; y++) for (U x = 0; x < 8; x++) ((U *)((B *)l.bits + y * l.pitch))[x] = x + y < 6 ? cube_color(f) : 0xff202020 * (y / 2 + 1);
        DO(cube->UnlockRect(f, 0));
    }
    PS(ps_cube);
    DO(dev->SetTexture(0, cube));
    plain();
    next(); // a volume, of which only a part is locked
    VolumeTexture *volume;
    DO(dev->CreateVolumeTexture(8, 8, 4, 1, 0, ARGB, 1, &volume, 0));
    LockedBox l;
    DO(volume->LockBox(0, &l, 0, 0));
    for (U z = 0; z < 4; z++) for (U y = 0; y < 8; y++) for (U x = 0; x < 8; x++)
        ((U *)((B *)l.bits + z * l.slice + y * l.row))[x] = 0xff000000 | z * 80 << 16 | y * 32 << 8 | x * 32;
    DO(volume->UnlockBox(0));
    Box part = {2, 2, 6, 6, 1, 3};
    DO(volume->LockBox(0, &l, &part, 0));
    for (U z = 0; z < 2; z++) for (U y = 0; y < 4; y++) for (U x = 0; x < 4; x++) ((U *)((B *)l.bits + z * l.slice + y * l.row))[x] = 0xffffffff;
    DO(volume->UnlockBox(0));
    PS(ps_volume);
    DO(dev->SetTexture(0, volume));
    smooth(0), clamped(0);
    plain();
    volume->Release();
    next(); // one matrix over three stages
    VS(vs_one), PS(ps_matrix);
    DO(dev->SetVertexShaderConstantF(0, IDENTITY, 4));
    DO(dev->SetTexture(0, normals));
    DO(dev->SetTexture(3, cube));
    plain();
}

static void targets() {
    Texture *a = texture(32, 32, 1, 1, ARGB, 0), *b = texture(32, 32, 1, 1, ARGB, 0), *wide = texture(32, 32, 1, 1, 113, 0);
    next(); // two at once
    DO(dev->SetRenderTarget(0, top(a)));
    DO(dev->SetRenderTarget(1, top(b)));
    DO(dev->SetDepthStencilSurface(0));
    DO(dev->Clear(0, 0, 1, 0xff102030, 1, 0));
    PS(ps_two);
    plain(.75f);
    cell--, next();
    DO(dev->SetTexture(0, a));
    only_texture();
    Rect whole = cell_rect;
    cell_rect.right -= 32;
    quad();
    cell_rect.left += 32, cell_rect.right += 32;
    DO(dev->SetTexture(0, b));
    quad();
    cell_rect = whole;
    next(); // colors beyond 1
    DO(dev->SetRenderTarget(0, top(wide)));
    DO(dev->SetDepthStencilSurface(0));
    PS(ps_wide);
    plain();
    cell--, next();
    PS(ps_unwide);
    DO(dev->SetTexture(0, wide));
    plain();
    next(); // copies that are scaled, and filled parts
    Rect half = {4, 4, 28, 20}, there = {cell_rect.left + 4, cell_rect.top + 4, cell_rect.right - 4, cell_rect.top + 40}, small = {2, 2, 12, 12};
    DO(dev->ColorFill(top(b), &small, 0xffff8000));
    DO(dev->StretchRect(top(b), &half, back, &there, 2));
    there.top += 40, there.bottom = there.top + 16, there.right = there.left + 24;
    DO(dev->StretchRect(top(b), &half, back, &there, 1));
    next(); // to the program and back
    Surface *memory;
    DO(dev->CreateOffscreenPlainSurface(32, 32, ARGB, 2, &memory, 0));
    DO(dev->GetRenderTargetData(top(b), memory));
    Texture *copy = texture(32, 32, 1, 0, ARGB, 0);
    Locked l;
    DO(memory->LockRect(&l, 0, 0));
    for (int y = 0; y < 32; y++) for (int x = 0; x < 32; x++) ((U *)((B *)l.bits + y * l.pitch))[x] ^= x > y ? 0x00ffffff : 0;
    DO(memory->UnlockRect());
    DO(dev->UpdateSurface(memory, 0, top(copy), 0));
    Rect corner = {0, 0, 8, 8};
    long to[2] = {20, 4};
    DO(dev->UpdateSurface(memory, &corner, top(copy), to));
    DO(dev->SetTexture(0, copy));
    only_texture();
    quad();
    DO(dev->SetTexture(0, 0));
    memory->Release(), copy->Release();
    next(); // smaller levels made by themselves
    Texture *made = texture(64, 64, 0, 0x401, ARGB, 0);
    DO(dev->SetRenderTarget(0, top(made)));
    DO(dev->SetDepthStencilSurface(0));
    DO(dev->SetTexture(0, checks));
    only_texture();
    cell_rect = {0, 0, 64, 64};
    quad();
    cell--, next();
    DO(dev->SetTexture(0, made));
    only_texture();
    smooth(0, 1);
    quad(~0u, 8, 8);
    DO(dev->SetTexture(0, 0));
    made->Release();
    next(); // gamma when read and when written
    DO(dev->SetTexture(0, mips));
    only_texture();
    ss(0, 11, 1);
    Rect w = cell_rect;
    cell_rect.right -= 32;
    quad();
    ss(0, 11, 0), rs(194, 1);
    cell_rect.left += 32, cell_rect.right += 32;
    quad();
    rs(27, 1), rs(19, 2), rs(20, 2);
    DO(dev->SetTexture(0, 0));
    ts(0, 1, 3), ts(0, 4, 3);
    cell_rect = w, cell_rect.top += 40;
    quad(0xff303030);
    rs(194, 0);
    a->Release(), b->Release(), wide->Release();
}

static void outputs() {
    next(); // alpha apart from color
    DO(dev->Clear(0, 0, 1, 0x40206080, 1, 0));
    rs(27, 1), rs(19, 14), rs(20, 15), rs(193, 0xff80c040);
    quad(0xffffffff, 1, 1, .5f, 6);
    rs(171, 3), rs(19, 2), rs(20, 2);
    quad(0xff404040, 1, 1, .5f, 20);
    next(); // which colors are written
    rs(168, 5);
    quad(0xffffffff, 1, 1, .5f, 4);
    rs(168, 10);
    quad(0xff80ff80, 1, 1, .5f, 16);
    next(); // both sides on the stencil
    DO(dev->Clear(0, 0, 6, 0, 1, 1));
    rs(52, 1), rs(185, 1), rs(22, 1), rs(168, 0), rs(55, 7), rs(188, 3), rs(57, 9);
    {
        float x = (float)cell_rect.left, y = (float)cell_rect.top;
        const Screen t[6] = {{x + 4, y + 4, .5f, 1}, {x + 60, y + 4, .5f, 1}, {x + 4, y + 60, .5f, 1}, {x + 60, y + 60, .5f, 1}, {x + 60, y + 10, .5f, 1}, {x + 10, y + 60, .5f, 1}};
        DO(dev->SetFVF(SCREEN));
        DO(dev->DrawPrimitiveUP(4, 1, t, sizeof *t));
        const Screen r[3] = {t[3], t[4], t[5]};
        DO(dev->DrawPrimitiveUP(4, 1, r, sizeof *r));
    }
    rs(168, 15), rs(55, 1), rs(188, 1), rs(185, 0), rs(56, 3), rs(57, 2);
    quad(0xff00ff00);
    rs(57, 9);
    quad(0xffff00ff);
    next(); // depth from a shader, and slopes
    DO(dev->Clear(0, 0, 2, 0, .5f, 0));
    PS(ps_depth);
    quad(0xff0080ff);
    DO(dev->SetPixelShader(0));
    rs(195, bits(-.2f));
    quad(0xffff0000, 1, 1, .6f, 20);
    rs(195, bits(.2f));
    quad(0xffffff00, 1, 1, .1f, 28);
    next(); // alpha
    DO(dev->SetTexture(0, checks));
    only_texture();
    rs(15, 1), rs(25, 5), rs(24, 0x80);
    quad();
    next(); // parts of the target
    Rect s = {cell_rect.left + 10, cell_rect.top + 10, cell_rect.left + 40, cell_rect.top + 30};
    DO(dev->SetScissorRect(&s));
    rs(174, 1);
    quad(0xff00c0c0);
    DO(dev->Clear(0, 0, 1, 0xffc000c0, 1, 0));
    rs(174, 0);
    Rect parts[2] = {{s.left, s.top + 30, s.left + 10, s.top + 40}, {s.left + 20, s.top + 30, s.left + 100, s.top + 40}};
    DO(dev->Clear(2, parts, 1, 0xffffff00, 1, 0));
    next(); // planes that cut
    perspective();
    const float cut[4] = {1, .5f, 0, .2f}, cut2[4] = {0, 1, 0, .5f};
    DO(dev->SetClipPlane(0, cut));
    DO(dev->SetClipPlane(2, cut2));
    rs(152, 5), rs(137, 0);
    sphere_like();
}

static void vertices() {
    next(); // points as pictures
    perspective();
    DO(dev->SetTexture(0, checks));
    only_texture();
    rs(156, 1), rs(157, 1), rs(154, bits(.5f)), rs(160, bits(1)), rs(158, 0), rs(137, 0);
    const float points[3][3] = {{-.5f, .5f, 2}, {.6f, .2f, 3}, {0, -1, 4}};
    DO(dev->SetFVF(2));
    DO(dev->DrawPrimitiveUP(1, 3, points, 12));
    next(); // instances
    static const Element E[] = {{0, 0, 2, 0, 0, 0}, {0, 12, 1, 0, 5, 0}, {1, 0, 3, 0, 5, 1}, {1, 16, 4, 0, 10, 0}, {0xff, 0, 17, 0, 0, 0}};
    Unknown *declaration;
    DO(dev->CreateVertexDeclaration(E, &declaration));
    Buffer *corners, *places, *indices;
    void *p;
    DO(dev->CreateVertexBuffer(80 + 40, 8, 0, 1, &corners, 0));
    DO(corners->Lock(0, 0, &p, 0));
    static const Plain Q[4] = {{-1, 1, 0, 0, 0}, {1, 1, 0, 1, 0}, {-1, -1, 0, 0, 1}, {1, -1, 0, 1, 1}};
    memcpy((B *)p + 40, Q, 80);
    DO(corners->Unlock());
    DO(dev->CreateVertexBuffer(20 * 9, 0x208, 0, 0, &places, 0));
    DO(places->Lock(0, 0, &p, 0x2000));
    for (int i = 0; i < 9; i++) {
        float *f = (float *)p + 5 * i;
        f[0] = (i % 3 - 1) * .6f, f[1] = (i / 3 - 1) * .6f, f[2] = .1f + i * .02f, f[3] = .2f, ((U *)f)[4] = 0xff000000 | i * 28 << 16 | 0x80ff - i * 0x1010;
    }
    DO(places->Unlock());
    DO(dev->CreateIndexBuffer(20, 8, 101, 1, &indices, 0));
    DO(indices->Lock(0, 0, &p, 0));
    static const W I[8] = {9, 9, 0, 1, 2, 2, 1, 3};
    memcpy(p, I, 16);
    DO(indices->Unlock());
    DO(dev->SetVertexDeclaration(declaration));
    DO(dev->SetStreamSource(0, corners, 40, 20));
    DO(dev->SetStreamSource(1, places, 0, 20));
    DO(dev->SetStreamSourceFreq(0, 0x40000000 | 9));
    DO(dev->SetStreamSourceFreq(1, 0x80000000 | 1));
    DO(dev->SetIndices(indices));
    VS(vs_instance);
    DO(dev->DrawIndexedPrimitive(4, 0, 0, 4, 2, 2));
    DO(dev->SetStreamSourceFreq(0, 1));
    DO(dev->SetStreamSourceFreq(1, 1));
    declaration->Release();
    next(); // a buffer written while it is used
    Buffer *moving;
    DO(dev->CreateVertexBuffer(28 * 4 * 8, 0x208, SCREEN, 0, &moving, 0));
    DO(dev->SetFVF(SCREEN));
    DO(dev->SetStreamSource(0, moving, 0, 28));
    for (int i = 0; i < 24; i++) {
        U at = i % 8 * 4;
        // The first time around in order, then all anew, then in place.
        DO(moving->Lock(at * 28, 112, &p, i % 8 == 0 && i < 16 ? 0x2000 : i < 16 ? 0x1000 : 0));
        float x = cell_rect.left + i % 6 * 10.f, y = cell_rect.top + i / 6 * 14.f;
        U c = 0xff000000 | (i * 10) << 16 | (255 - i * 10) << 8 | (i & 1) * 255;
        const Screen q[4] = {{x, y, .5f, 1, c}, {x + 9, y, .5f, 1, c}, {x, y + 12, .5f, 1, c}, {x + 9, y + 12, .5f, 1, c}};
        memcpy(p, q, sizeof q);
        DO(moving->Unlock());
        DO(dev->DrawPrimitive(5, at, 2));
    }
    DO(dev->SetStreamSource(0, 0, 0, 0));
    moving->Release();
    next(); // types of elements
    struct Mixed { float x, y; short n[2]; W h[2]; U packed; B b[4]; };
    static const Element T[] = {{0, 0, 1, 0, 0, 0}, {0, 8, 9, 0, 3, 0}, {0, 12, 15, 0, 5, 1}, {0, 16, 4, 0, 5, 0}, {0, 20, 5, 0, 2, 0}, {0xff, 0, 17, 0, 0, 0}};
    DO(dev->CreateVertexDeclaration(T, &declaration));
    DO(dev->SetVertexDeclaration(declaration));
    VS(vs_types);
    const Mixed mixed[4] = {{-1, 1, {-32767, 0}, {0, 0}, 0, {0, 0, 0, 0}}, {1, 1, {32767, 0}, {0, 0x3800}, 0xffff0000, {0, 0, 255, 0}},
        {-1, -1, {0, 0}, {0, 0x3c00}, 0xff00ff00, {0, 0, 128, 0}}, {1, -1, {16000, 0}, {0, 0x3400}, 0xff0000ff, {0, 0, 30, 0}}};
    DO(dev->DrawPrimitiveUP(5, 2, mixed, sizeof *mixed));
    declaration->Release();
    next(); // a texture in the stage of vertices
    VS(vs_fetch), PS(ps_color3);
    DO(dev->SetTexture(257, all_formats[11]));
    clamped(257);
    plain();
    next(); // fog from a shader
    VS(vs_fog);
    rs(28, 1), rs(34, 0xff0000ff);
    plain();
    next(); // lines
    {
        float x = (float)cell_rect.left, y = (float)cell_rect.top;
        const Screen l[5] = {{x + 5, y + 5, .5f, 1, ~0u}, {x + 55, y + 5, .5f, 1, 0xffff0000}, {x + 55, y + 55, .5f, 1, 0xff00ff00}, {x + 5, y + 55, .5f, 1, 0xff0000ff}, {x + 5, y + 10, .5f, 1, ~0u}};
        DO(dev->SetFVF(SCREEN));
        DO(dev->DrawPrimitiveUP(3, 4, l, sizeof *l));
        DO(dev->DrawPrimitiveUP(2, 1, l + 1, 2 * sizeof *l));
    }
    corners->Release(), places->Release(), indices->Release();
}

static void sampling() {
    next(); // beyond the edges
    DO(dev->SetTexture(0, checks));
    only_texture();
    ss(0, 1, 2), ss(0, 2, 3);
    Rect w = cell_rect;
    cell_rect.bottom -= 32;
    quad(~0u, 3, 2);
    cell_rect.top += 32, cell_rect.bottom += 32;
    ss(0, 1, 4), ss(0, 2, 1), ss(0, 4, 0xffff0080);
    quad(~0u, 3, 2);
    cell_rect = w;
    next(); // levels
    DO(dev->SetTexture(0, mips));
    only_texture();
    ss(0, 7, 1);
    cell_rect.bottom -= 48;
    for (int i = 0; i < 4; i++) {
        if (i == 1) ss(0, 8, bits(1));
        if (i == 2) ss(0, 8, bits(-1)), ss(0, 7, 2);
        if (i == 3) ss(0, 8, 0), ss(0, 9, 2);
        quad(~0u, 4, 1);
        cell_rect.top += 16, cell_rect.bottom += 16;
    }
}

static void blocks() {
    next(); // states that were recorded
    StateBlock *recorded;
    DO(dev->BeginStateBlock());
    DO(dev->SetTexture(0, checks));
    ts(0, 1, 5);
    rs(27, 1), rs(19, 2), rs(20, 2);
    DO(dev->EndStateBlock(&recorded));
    quad(0xff204060, 1, 1, .5f, 4);
    DO(recorded->Apply());
    quad(0xff606000, 1, 1, .5f, 16);
    DO(dev->SetTexture(0, normals));
    DO(recorded->Capture());
    DO(dev->SetTexture(0, 0));
    DO(recorded->Apply());
    BaseTexture *t;
    DO(dev->GetTexture(0, &t));
    line("captured", t == normals, t ? t->Release() : 0);
    recorded->Release();
}

// ---- What is reported -------------------------------------------------------------------------

static void states() {
    static const B R[] = {7, 8, 9, 14, 15, 16, 19, 20, 22, 23, 24, 25, 26, 27, 28, 29, 34, 35, 36, 37, 38, 48, 52, 53, 54, 55, 56, 57, 58, 59, 60, 128, 136, 137, 139,
        140, 141, 142, 143, 145, 146, 147, 148, 151, 152, 154, 155, 156, 157, 158, 159, 160, 161, 162, 163, 165, 167, 168, 170, 171, 172, 173, 174, 175,
        176, 178, 179, 180, 181, 182, 183, 184, 185, 186, 187, 188, 189, 190, 191, 192, 193, 194, 195, 198, 206, 207, 208, 209};
    U v = 0;
    for (U i = 0; i < sizeof R; i++) dev->GetRenderState(R[i], &v), line("state", R[i], v);
    for (U n = 0; n < 2; n++) for (U i = 1; i < 33; i++) if (i <= 11 || (i >= 22 && i != 25 && i != 23 && i <= 28) || i == 32) dev->GetTextureStageState(n, i, &v), line("stage", n, i, v);
    for (U n = 0; n < 258; n += 257) for (U i = 1; i < 14; i++) dev->GetSamplerState(n, i, &v), line("sampler", n, i, v);
    Viewport p;
    DO(dev->GetViewport(&p));
    line("viewport", p.width, p.height, bits(p.far));
    Rect r;
    DO(dev->GetScissorRect(&r));
    line("scissor", r.right, r.bottom);
    float m[16];
    DO(dev->GetTransform(256, m));
    line("world", bits(m[0]), bits(m[1]), bits(m[15]));
    U o, s;
    Buffer *b;
    DO(dev->GetStreamSource(0, &b, &o, &s));
    line("stream", (U)b, o, s);
    dev->GetStreamSourceFreq(1, &v), line("frequency", v);
}

static void objects() {
    Texture *t = texture(20, 12, 0, 0, ARGB);
    SurfaceDesc d;
    line("levels", t->GetLevelCount(), t->GetType());
    DO(t->GetLevelDesc(1, &d));
    line("level", d.format, d.width, d.height), line("level", d.type, d.usage, d.pool);
    Surface *s;
    DO(t->GetSurfaceLevel(1, &s));
    line("surface", s->AddRef(), s->Release(), s->GetType());
    Locked l, k;
    DO(t->LockRect(0, &l, 0, 0));
    DO(t->UnlockRect(0));
    Rect r = {3, 2, 9, 9};
    DO(t->LockRect(0, &k, &r, 0));
    line("rect", l.pitch, (B *)k.bits - (B *)l.bits);
    DO(t->UnlockRect(0));
    // A texture that is set is kept, though the program gives it up.
    DO(dev->SetTexture(3, t));
    line("left", s->Release(), t->Release());
    BaseTexture *g;
    DO(dev->GetTexture(3, &g));
    line("got", g == t, g->GetLevelCount(), g->Release());
    DO(dev->SetTexture(3, 0));
    line("invalid", dev->SetRenderTarget(0, 0), dev->CreateTexture(0, 8, 1, 0, ARGB, 1, &t, 0), dev->GetRenderTarget(1, &s));
    Query *q = 0;
    DO(dev->CreateQuery(8, &q));
    int done = 0;
    DO(q->Issue(1));
    while (q->GetData(&done, 4, 1) == 1) {}
    line("query", done, q->GetType(), q->GetDataSize());
    line("released", q->Release());
    U pixels = 0;
    Unknown *shader = ps(ps_flow);
    line("shader", shader->Release());
    line("formats", d3d->CheckDeviceFormat(0, 1, XRGB, 1, 3, 113), d3d->CheckDeviceFormat(0, 1, XRGB, 0, 3, 0x35545844), d3d->CheckDeviceFormat(0, 1, XRGB, 2, 1, D24S8));
    line("mode", d3d->GetAdapterCount(), pixels);
}

static U check_color(U x, U y) { return (x / 8 + y / 8) & 1 ? 0xff000000 | x * 4 << 16 | y * 4 << 8 : 0x40ffffff - x * 0x10000; }
static U normal_color(U x, U y) { return 0x80000000 + (x * 7 << 24 & 0x7f000000) | x * 8 << 16 | y * 8 << 8 | 0xff - (x + y) * 2; }
static U level_red(U x, U y) { return (x ^ y) & 4 ? 0xffc04020 : 0xff602010; }
static U level_green(U, U) { return 0xff20c040; }
static U level_blue(U, U) { return 0xff2040c0; }
static U level_gray(U, U) { return 0xff909090; }

extern "C" void SC start() {
    struct { U style; long(SC *proc)(void *, U, U, long); int a, b; void *instance, *icon, *cursor, *brush; const char *menu, *name; } c = {};
    c.proc = DefWindowProcA, c.instance = GetModuleHandleA(0), c.name = "d3d9test";
    RegisterClassA(&c);
    void *window = CreateWindowExA(0, "d3d9test", "Direct3D 9", 0x10000000 | 0x80000000, 0, 0, WIDTH, HEIGHT, 0, 0, c.instance, 0);
    d3d = Direct3DCreate9(32);
    Parameters p = {WIDTH, HEIGHT, XRGB, 1, 0, 0, 1, window, 1, 1, D24S8, 0, 0, 0};
    if (!d3d || d3d->CreateDevice(0, 1, window, 0x40, &p, &dev) < 0) {
        save("report.txt", "no device\n", 10);
        ExitProcess(1);
    }
    states();
    objects();
    DO(dev->GetBackBuffer(0, 0, 0, &back));
    DO(dev->GetDepthStencilSurface(&depth));
    checks = texture(64, 64, 1, 0, ARGB), normals = texture(32, 32, 1, 0, ARGB), mips = texture(32, 32, 4, 0, ARGB);
    fill(checks, 0, 64, check_color), fill(normals, 0, 32, normal_color);
    fill(mips, 0, 32, level_red), fill(mips, 1, 16, level_green), fill(mips, 2, 8, level_blue), fill(mips, 3, 4, level_gray);
    rs(137, 0), rs(22, 1);
    DO(dev->CreateStateBlock(1, &start_state));
    DO(dev->BeginScene());
    DO(dev->Clear(0, 0, 7, 0xff404850, 1, 0));
    cell = -1;
    fixed_function();
    formats();
    programmable();
    shapes();
    targets();
    outputs();
    vertices();
    sampling();
    blocks();
    DO(start_state->Apply());
    DO(dev->SetRenderTarget(0, back));
    DO(dev->EndScene());
    line("cells", cell + 1);
    static U picture[WIDTH * HEIGHT];
    Surface *memory;
    DO(dev->CreateOffscreenPlainSurface(WIDTH, HEIGHT, XRGB, 2, &memory, 0));
    DO(dev->GetRenderTargetData(back, memory));
    Locked l;
    DO(memory->LockRect(&l, 0, 0x10));
    for (U y = 0; y < HEIGHT; y++) memcpy(picture + y * WIDTH, (B *)l.bits + y * l.pitch, WIDTH * 4);
    DO(memory->UnlockRect());
    memory->Release();
    DO(dev->Present(0, 0, 0, 0));
    save("picture.bin", picture, sizeof picture);
    save("report.txt", report, written);
    ExitProcess(0);
}
