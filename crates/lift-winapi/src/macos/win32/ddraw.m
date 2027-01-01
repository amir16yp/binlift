// DirectDraw 1 to 7. Surfaces are memory of the program,
// drawn and copied by the processor. What becomes of the primary surface is
// shown in the program's window.
//
// There is no hardware behind it: overlays and the gamma ramp are worked into
// the picture as it is shown, and Direct3D on these surfaces is in d3dim.m.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include "guest.h"

extern _Thread_local void *bl_cpu __asm("_bl.cpu");
extern uint64_t bl_callback(void *cpu, uint64_t f, uint64_t a, uint64_t b, uint64_t c, uint64_t d) __asm("_bl.callback");

typedef struct { int left, top, right, bottom; } rect;
typedef struct { int x, y; } point;

extern uint64_t w_GetDC(uint64_t);
extern int w_ReleaseDC(uint64_t, uint64_t);
extern uint64_t w_CreateCompatibleDC(uint64_t);
extern int w_DeleteDC(uint64_t);
extern uint64_t w_CreateDIBSection(uint64_t, const void *, uint32_t, void **, uint64_t, uint32_t);
extern uint64_t w_SelectObject(uint64_t, uint64_t);
extern int w_DeleteObject(uint64_t);
extern int w_StretchDIBits(uint64_t, int, int, int, int, int, int, int, int, const void *, const void *, uint32_t, uint32_t);
extern int w_GetClientRect(uint64_t, rect *);
extern int w_ClientToScreen(uint64_t, point *);
extern int w_SetWindowPos(uint64_t, uint64_t, int, int, int, int, uint32_t);
extern int w_ShowWindow(uint64_t, int);
extern int w_GetSystemMetrics(int);
extern void w_fill_screen(uint64_t, int, int);

#define OK 0
#define E_NOINTERFACE_ 0x80004002
#define UNSUPPORTED 0x80004001
#define INVALID 0x80070057
#define NOMEMORY 0x8007000e
#define NOCOLORKEY 0x887600d7
#define NOTFOUND 0x887600ff
#define NOCLIPPER 0x88760238
#define NOPALETTE 0x8876023c
#define NOTOVERLAY 0x88760244
#define NOTFLIPPABLE 0x88760246
#define NOTLOCKED 0x88760248
#define NODC 0x8876024a
#define DCTAKEN 0x8876026c

// Capabilities of surfaces.
#define BACKBUFFER 0x4
#define COMPLEX 0x8
#define FLIP 0x10
#define FRONTBUFFER 0x20
#define OFFSCREENPLAIN 0x40
#define OVERLAY 0x80
#define PRIMARY 0x200
#define SYSTEMMEMORY 0x800
#define TEXTURE 0x1000
#define VIDEOMEMORY 0x4000
#define VISIBLE 0x8000
#define ZBUFFER 0x20000
#define LOCALVIDMEM 0x10000000
#define MIPMAP 0x400000
// DDSCAPS2: a cube map, and which of its faces.
#define CUBEMAP 0x200
#define CUBE_FACES 0xfc00

#define VIDEO_MEMORY (256u << 20)

// DDPIXELFORMAT
struct format { uint32_t size, flags, fourcc, bits, red, green, blue, alpha; };
// DDSURFACEDESC, and DDSURFACEDESC2 as far as they agree; the second has 16
// bytes of capabilities and a texture stage after them.
struct description {
    uint32_t size, flags, height, width;
    int32_t pitch;
    uint32_t back_buffers, mipmaps, alpha_bits, reserved;
    guest surface;
    uint32_t keys[8];
    struct format format;
    uint32_t caps;
};

// What the program holds: a table of functions and the object behind it.
struct face { guest table, object; };

// The sizes of DDSURFACEDESC and DDSURFACEDESC2, which hold a pointer.
#define DESC1 (sizeof(guest) == 4 ? 108u : 120u)
#define DESC2 (sizeof(guest) == 4 ? 124u : 136u)
// Which number of 32 bits of a structure of effects, for 32-bit and for 64-bit
// programs: the pointers in them move what follows.
#define AT(narrow, wide) (sizeof(guest) == 4 ? (narrow) : (wide))
struct object { int refs, kind; struct face *faces[10]; };
enum { DRAW = 1, SURFACE, PALETTE, CLIPPER };

struct draw {
    struct object o;
    guest window;
    uint32_t level;
    struct surface *primary, *surfaces;
};
struct palette { struct object o; uint32_t caps, entries[256]; };
struct clipper { struct object o; guest window; uint32_t *region, region_size; };
struct private { uint8_t tag[16]; void *data; uint32_t size; struct private *next; };
// How much of what is copied shows, as the DDBLT_ALPHA and DDOVER_ALPHA flags
// say it: one value for all of it, or that of each of its pixels, or those of
// another surface; and the same for what it is copied onto, whose alpha says
// how much of it stays. The source's is first.
struct surface;
struct blend { uint32_t flags; float constant[2], edge; struct surface *alpha[2]; };

struct surface {
    struct object o;
    struct draw *draw;
    struct surface *next;           // among all of its DirectDraw
    struct surface *attached[8];    // flip chain, mipmaps and depth
    bool owned[8];
    uint32_t caps, caps2, flags, width, height, pitch, size;
    struct format format;
    uint8_t *bits;
    bool own_bits, locked;
    uint32_t keys[4][2], keyed;     // destination overlay and blit, source the same
    struct palette *palette;
    struct clipper *clipper;
    uint64_t dc, bitmap, bitmap_was;
    uint32_t *dc_bits, *dc_was;   // what GDI draws on, and what it was
    struct private *private;
    uint32_t priority, lod, uniqueness;
    // Of an overlay: the surface it lies on, which part of it goes where, the
    // flags and keys it was shown with, and what is over what.
    struct surface *on;
    rect from, to;
    uint32_t over_flags, over_keys[2][2];
    struct blend over_blend;
    int overlay_x, overlay_y, order;
    bool visible;
    void *d3d;
};

// The display as the program has set it, and the screen it is part of.
static struct { uint32_t width, height, bits, refresh; bool set; } mode = {1920, 1080, 32, 60, false};
// The mode that the program has not changed: that of the screen.
static void desktop(void) {
    mode.width = w_GetSystemMetrics(0), mode.height = w_GetSystemMetrics(1), mode.bits = 32, mode.set = false;
}

// ---- Objects --------------------------------------------------------------------

enum {
    DRAW1, DRAW2, DRAW4, DRAW7, SURFACE1, SURFACE2, SURFACE3, SURFACE4, SURFACE7,
    PALETTE_FACE, CLIPPER_FACE, COLORS_FACE, GAMMA_FACE, FACES
};
static const struct interface { const char *name; const char *methods; int slot; } interfaces[FACES] = {
#define SURFACE_METHODS "QueryInterface AddRef Release AddAttachedSurface AddOverlayDirtyRect Blt BltBatch BltFast " \
    "DeleteAttachedSurface EnumAttachedSurfaces EnumOverlayZOrders Flip GetAttachedSurface GetBltStatus GetCaps GetClipper " \
    "GetColorKey GetDC GetFlipStatus GetOverlayPosition GetPalette GetPixelFormat GetSurfaceDesc Initialize IsLost Lock " \
    "ReleaseDC Restore SetClipper SetColorKey SetOverlayPosition SetPalette Unlock UpdateOverlay UpdateOverlayDisplay " \
    "UpdateOverlayZOrder"
#define SURFACE2_METHODS SURFACE_METHODS " GetDDInterface PageLock PageUnlock"
#define SURFACE4_METHODS SURFACE2_METHODS " SetSurfaceDesc SetPrivateData GetPrivateData FreePrivateData " \
    "GetUniquenessValue ChangeUniquenessValue"
#define DRAW_METHODS "QueryInterface AddRef Release Compact CreateClipper CreatePalette CreateSurface DuplicateSurface " \
    "EnumDisplayModes EnumSurfaces FlipToGDISurface GetCaps GetDisplayMode GetFourCCCodes GetGDISurface " \
    "GetMonitorFrequency GetScanLine GetVerticalBlankStatus Initialize RestoreDisplayMode SetCooperativeLevel " \
    "SetDisplayMode WaitForVerticalBlank"
#define DRAW4_METHODS DRAW_METHODS " GetAvailableVidMem GetSurfaceFromDC RestoreAllSurfaces TestCooperativeLevel GetDeviceIdentifier"
    {"IDirectDraw", DRAW_METHODS, 0},
    {"IDirectDraw2", DRAW_METHODS " GetAvailableVidMem", 1},
    {"IDirectDraw4", DRAW4_METHODS, 2},
    {"IDirectDraw7", DRAW4_METHODS " StartModeTest EvaluateMode", 3},
    {"IDirectDrawSurface", SURFACE_METHODS, 0},
    {"IDirectDrawSurface2", SURFACE2_METHODS, 1},
    {"IDirectDrawSurface3", SURFACE2_METHODS " SetSurfaceDesc", 2},
    {"IDirectDrawSurface4", SURFACE4_METHODS, 3},
    {"IDirectDrawSurface7", SURFACE4_METHODS " SetPriority GetPriority SetLOD GetLOD", 4},
    {"IDirectDrawPalette", "QueryInterface AddRef Release GetCaps GetEntries Initialize SetEntries", 0},
    {"IDirectDrawClipper", "QueryInterface AddRef Release GetClipList GetHWnd Initialize IsClipListChanged SetClipList SetHWnd", 0},
    {"IDirectDrawColorControl", "QueryInterface AddRef Release GetColorControls SetColorControls", 5},
    {"IDirectDrawGammaControl", "QueryInterface AddRef Release GetGammaRamp SetGammaRamp", 6},
};

static guest table_of(int which) {
    static guest tables[FACES];
    if (tables[which]) return tables[which];
    char methods[1024], name[128];
    snprintf(methods, sizeof methods, "%s", interfaces[which].methods);
    guest t[64];
    int n = 0;
    char *rest = methods, *method;
    while ((method = strsep(&rest, " "))) {
        if (!*method) continue;
        snprintf(name, sizeof name, "%s_%s", interfaces[which].name, method);
        t[n] = bl_named(name);
        if (!t[n]) fprintf(stderr, "ddraw: no entry for %s\n", name);
        n++;
    }
    guest *copy = guest_malloc(n * sizeof *copy);
    memcpy(copy, t, n * sizeof *copy);
    return tables[which] = bl_guest(copy);
}
// The interface `which` of an object, as the program's address.
static guest face_of(struct object *o, int which) {
    struct face **f = &o->faces[interfaces[which].slot];
    if (!*f) {
        *f = guest_calloc(1, sizeof **f);
        (*f)->table = table_of(which), (*f)->object = bl_guest(o);
    }
    return bl_guest(*f);
}
static void *behind(const struct face *f) { return f ? H(f->object) : NULL; }
static void *new_object(size_t size, int kind) {
    struct object *o = guest_calloc(1, size);
    o->refs = 1, o->kind = kind;
    return o;
}
static void drop(struct object *o) {
    for (int i = 0; i < 10; i++) guest_free(o->faces[i]);
    guest_free(o);
}
static int release(struct object *o);
static void forget(const struct draw *d);

static struct draw *draw_new(void) { return new_object(sizeof(struct draw), DRAW); }
static struct palette *palette_new(uint32_t caps, const uint32_t *entries) {
    struct palette *p = new_object(sizeof *p, PALETTE);
    p->caps = caps;
    if (entries) memcpy(p->entries, entries, (caps & 1 ? 16 : caps & 2 ? 4 : caps & 0x100 ? 2 : 256) * 4);
    return p;
}

// ---- Pixels ---------------------------------------------------------------------

static struct format format_of(uint32_t bits) {
    struct format f = {32, 0x40, 0, bits, 0, 0, 0, 0};
    if (bits == 8) f.flags |= 0x20;
    else if (bits == 15) f.bits = 16, f.red = 0x7c00, f.green = 0x3e0, f.blue = 0x1f;
    else if (bits == 16) f.red = 0xf800, f.green = 0x7e0, f.blue = 0x1f;
    else f.red = 0xff0000, f.green = 0xff00, f.blue = 0xff;
    return f;
}
static bool compressed(const struct format *f) { return f->flags & 4 && (f->fourcc & 0xffffff) == 0x545844; }   // DXTn
#define YUY2 0x32595559u
#define YVYU 0x55595659u
#define UYVY 0x59565955u
#define YV12 0x32315659u
#define I420 0x30323449u
static bool planar(const struct format *f) { return f->flags & 4 && (f->fourcc == YV12 || f->fourcc == I420); }
static bool packed(const struct format *f) { return f->flags & 4 && (f->fourcc == YUY2 || f->fourcc == YVYU || f->fourcc == UYVY); }
static bool video(const struct format *f) { return planar(f) || packed(f); }
static uint32_t pitch_of(const struct format *f, uint32_t width) {
    if (planar(f)) return (width + 3) & ~3u;
    if (packed(f)) return (width * 2 + 3) & ~3u;
    if (compressed(f)) return (width + 3) / 4 * (f->fourcc >> 24 == '1' ? 8 : 16);
    uint32_t bits = f->bits ? f->bits : 16;
    return (width * bits + 31) / 32 * 4;
}
static uint32_t rows_of(const struct format *f, uint32_t height) {
    if (planar(f)) return height + (height + 1) / 2;   // the brightness, then both colors
    return compressed(f) ? (height + 3) / 4 : height;
}
static int bytes_of(const struct surface *s) {
    return s->format.bits >= 8 && !compressed(&s->format) && !video(&s->format) ? (s->format.bits + 7) / 8 : 0;
}
static uint32_t get_pixel(const uint8_t *p, int bytes) {
    uint32_t v = 0;
    memcpy(&v, p, bytes);
    return v;
}
static void put_pixel(uint8_t *p, int bytes, uint32_t v) { memcpy(p, &v, bytes); }

static int shift_of(uint32_t mask) { return mask ? __builtin_ctz(mask) : 0; }
static uint32_t part_of(uint32_t v, uint32_t mask) {
    if (!mask) return 0;
    uint32_t most = mask >> shift_of(mask);
    return ((v & mask) >> shift_of(mask)) * 255 / most;
}
static uint32_t into(uint32_t part, uint32_t mask) {
    if (!mask) return 0;
    return ((part * (mask >> shift_of(mask)) + 127) / 255) << shift_of(mask);
}
static uint32_t convert(uint32_t v, const struct surface *from, const struct surface *to) {
    const struct format *a = &from->format, *b = &to->format;
    if (a->bits == b->bits && a->red == b->red && a->green == b->green) return v;
    uint32_t r, g, bl, al = 255;
    if (a->bits == 8) {
        uint32_t e = from->palette ? from->palette->entries[v & 255] : (v & 255) * 0x010101;
        r = e & 255, g = e >> 8 & 255, bl = e >> 16 & 255;
    } else {
        r = part_of(v, a->red), g = part_of(v, a->green), bl = part_of(v, a->blue);
        if (a->flags & 1) al = part_of(v, a->alpha);
    }
    if (b->bits == 8) return v & 255;
    return into(r, b->red) | into(g, b->green) | into(bl, b->blue) | (b->flags & 1 ? into(al, b->alpha) : 0);
}

static uint32_t clamped(int v) { return v < 0 ? 0 : v > 255 ? 255 : v; }
// Video has one brightness for each pixel and colors for two or four (BT.601).
static uint32_t from_yuv(int y, int u, int v) {
    int c = 298 * (y - 16), d = u - 128, e = v - 128;
    return clamped((c + 409 * e + 128) >> 8) << 16 | clamped((c - 100 * d - 208 * e + 128) >> 8) << 8 | clamped((c + 516 * d + 128) >> 8);
}
// A pixel of any format as 0xRRGGBB.
static uint32_t color_at(const struct surface *s, const uint8_t *bits, int x, int y) {
    const struct format *f = &s->format;
    if (packed(f)) {
        const uint8_t *p = bits + y * s->pitch + (x & ~1) * 2;
        if (f->fourcc == UYVY) return from_yuv(p[x & 1 ? 3 : 1], p[0], p[2]);
        return from_yuv(p[x & 1 ? 2 : 0], p[f->fourcc == YUY2 ? 1 : 3], p[f->fourcc == YUY2 ? 3 : 1]);
    }
    if (planar(f)) {
        uint32_t half = s->pitch / 2;
        const uint8_t *first = bits + s->pitch * s->height, *second = first + half * ((s->height + 1) / 2);
        size_t at = (size_t)(y / 2) * half + x / 2;
        int v = f->fourcc == YV12 ? first[at] : second[at], u = f->fourcc == YV12 ? second[at] : first[at];
        return from_yuv(bits[y * s->pitch + x], u, v);
    }
    int bytes = bytes_of(s);
    if (!bytes) return 0;
    uint32_t v = get_pixel(bits + y * s->pitch + x * bytes, bytes);
    if (f->bits == 8) {
        uint32_t e = s->palette ? s->palette->entries[v] : v * 0x010101u;
        return (e & 255) << 16 | (e & 0xff00) | (e >> 16 & 255);
    }
    return part_of(v, f->red) << 16 | part_of(v, f->green) << 8 | part_of(v, f->blue);
}

// The palette of a surface of 8 bits, or else the screen's.
static const struct palette *colors_for(const struct surface *s) {
    if (s->palette) return s->palette;
    return s->draw && s->draw->primary ? s->draw->primary->palette : NULL;
}
static uint32_t nearest(const struct palette *p, uint32_t color) {
    if (!p) return color >> 16 & 255;
    uint32_t best = 0, least = ~0u;
    for (int i = 0; i < 256; i++) {
        uint32_t e = p->entries[i];
        int r = (int)(e & 255) - (int)(color >> 16 & 255), g = (int)(e >> 8 & 255) - (int)(color >> 8 & 255),
            b = (int)(e >> 16 & 255) - (int)(color & 255);
        uint32_t far = r * r + g * g + b * b;
        if (far < least) least = far, best = i;
    }
    return best;
}

static uint16_t ramp[3][256];
static bool ramp_set, ramp_used;   // the second when it changes anything

// ---- Showing --------------------------------------------------------------------

// The overlays that lie on a surface, the lowest first.
static int overlays_on(const struct surface *s, struct surface **to) {
    int n = 0;
    for (struct surface *o = s->draw ? s->draw->surfaces : NULL; o && n < 32; o = o->next) {
        if (!(o->caps & OVERLAY) || !o->visible || o->on != s) continue;
        int at = n++;
        while (at && to[at - 1]->order > o->order) to[at] = to[at - 1], at--;
        to[at] = o;
    }
    return n;
}
static bool keyed(uint32_t v, const uint32_t key[2]) { return v >= key[0] && v <= key[1]; }

// `fx` has, for the edge, the destination and the source, a depth in bits and
// then a value or a surface.
// `at` has where the depths and then where the values are, of the edge, the
// destination and the source.
static struct blend blend_of(uint32_t flags, const uint32_t *fx, const int at[6]) {
    int edge = at[0], dest = at[1], source = at[2];
    struct blend b = {flags & 0x1ff, {1, 1}, 1, {NULL, NULL}};
    if (!fx) {
        b.flags &= ~0x15au;   // nothing to take values from
        return b;
    }
    #define OF(depth, value) ((float)fx[value] / ((1u << (fx[depth] >= 1 && fx[depth] <= 16 ? fx[depth] : 8)) - 1))
    if (flags & 0x10) b.edge = OF(edge, at[3]);
    if (flags & 0x02) b.constant[1] = OF(dest, at[4]);
    if (flags & 0x40) b.constant[0] = OF(source, at[5]);
    #undef OF
    guest surface = 0;
    if (flags & 0x08) memcpy(&surface, fx + at[4], sizeof surface), b.alpha[1] = surface ? behind(H(surface)) : NULL;
    if (flags & 0x100) memcpy(&surface, fx + at[5], sizeof surface), b.alpha[0] = surface ? behind(H(surface)) : NULL;
    return b;
}
// The alpha that a pixel of a surface has, from 0 to 1; 1 if it has none.
static float alpha_at(const struct surface *s, const uint8_t *bits, int x, int y) {
    if (!s || x < 0 || y < 0 || x >= (int)s->width || y >= (int)s->height) return 1;
    int depth = s->format.bits, bytes = bytes_of(s);
    if (depth < 8 && depth > 0) {
        int at = x * depth, max = (1 << depth) - 1;
        return (float)(bits[y * s->pitch + at / 8] >> (8 - depth - at % 8) & max) / max;
    }
    if (depth == 8 && !s->palette) return bits[y * s->pitch + x] / 255.0f;
    if (!bytes || !(s->format.flags & 1) || !s->format.alpha) return 1;
    uint32_t v = get_pixel(bits + y * s->pitch + x * bytes, bytes), mask = s->format.alpha;
    int low = __builtin_ctz(mask);
    return (float)((v & mask) >> low) / (mask >> low);
}
// Two colors of 0xRRGGBB, the first showing by what the flags say.
static uint32_t blended(const struct blend *b, const struct surface *s, const uint8_t *from, int sx, int sy, const struct surface *d,
                        const uint8_t *onto, int dx, int dy, uint32_t over, uint32_t under, const uint32_t *key) {
    float a = 1, kept = 0;
    if (b->flags & 0x40) a = b->constant[0];
    else if (b->flags & 0x100) a = b->alpha[0] ? alpha_at(b->alpha[0], b->alpha[0]->bits, sx, sy) : 1;
    else if (b->flags & 0x20) a = alpha_at(s, from, sx, sy);
    if (b->flags & 0x80) a = 1 - a;
    if (b->flags & 0x0f) {
        if (b->flags & 0x02) kept = b->constant[1];
        else if (b->flags & 0x08) kept = b->alpha[1] ? alpha_at(b->alpha[1], b->alpha[1]->bits, dx, dy) : 0;
        else kept = d->format.flags & 1 ? alpha_at(d, onto, dx, dy) : 0;
        if (b->flags & 0x04) kept = 1 - kept;
        a *= 1 - kept;
    }
    // Next to what the key leaves out, the edge's value counts too.
    if (b->flags & 0x10 && key && bytes_of(s))
        for (int i = 0; i < 4; i++) {
            int x = sx + (i == 0) - (i == 1), y = sy + (i == 2) - (i == 3);
            if (x < 0 || y < 0 || x >= (int)s->width || y >= (int)s->height) continue;
            if (keyed(get_pixel(from + y * s->pitch + x * bytes_of(s), bytes_of(s)), key)) {
                a *= b->edge;
                break;
            }
        }
    uint32_t out = 0;
    for (int shift = 0; shift < 24; shift += 8)
        out |= (uint32_t)((over >> shift & 255) * a + (under >> shift & 255) * (1 - a) + 0.5f) << shift;
    return out;
}
// The picture as the screen has it, 32 bits a pixel: the surface, what lies on
// it, and the gamma ramp over both.
static uint32_t *composed(const struct surface *s, struct surface **over, int count) {
    uint32_t *out = malloc((size_t)s->width * s->height * 4);
    if (!out) return NULL;
    for (uint32_t y = 0; y < s->height; y++)
        for (uint32_t x = 0; x < s->width; x++) out[y * s->width + x] = color_at(s, s->bits, x, y);
    for (int i = 0; i < count; i++) {
        struct surface *o = over[i];
        bl_d3d_sync(o, 0);
        rect to = o->to, from = o->from;
        int tw = to.right - to.left, th = to.bottom - to.top, fw = from.right - from.left, fh = from.bottom - from.top;
        if (tw <= 0 || th <= 0 || fw <= 0 || fh <= 0) continue;
        // Keys given with the call come before those of the surfaces.
        const uint32_t *under = o->over_flags & 0x800 ? o->over_keys[0] : o->over_flags & 0x400 && s->keyed & 1 ? s->keys[0] : NULL;
        const uint32_t *own = o->over_flags & 0x2000 ? o->over_keys[1] : o->over_flags & 0x1000 && o->keyed & 4 ? o->keys[2] : NULL;
        bool mirror_x = o->over_flags & 0x40000000, mirror_y = o->over_flags & 0x20000000;
        for (int y = 0; y < th; y++) {
            int dy = to.top + y, sy = from.top + (int64_t)(mirror_y ? th - 1 - y : y) * fh / th;
            if (dy < 0 || dy >= (int)s->height || sy < 0 || sy >= (int)o->height) continue;
            for (int x = 0; x < tw; x++) {
                int dx = to.left + x, sx = from.left + (int64_t)(mirror_x ? tw - 1 - x : x) * fw / tw;
                if (dx < 0 || dx >= (int)s->width || sx < 0 || sx >= (int)o->width) continue;
                if (under && bytes_of(s) && !keyed(get_pixel(s->bits + dy * s->pitch + dx * bytes_of(s), bytes_of(s)), under)) continue;
                if (own && bytes_of(o) && keyed(get_pixel(o->bits + sy * o->pitch + sx * bytes_of(o), bytes_of(o)), own)) continue;
                uint32_t c = color_at(o, o->bits, sx, sy);
                if (o->over_blend.flags)
                    c = blended(&o->over_blend, o, o->bits, sx, sy, s, s->bits, dx, dy, c, out[dy * s->width + dx], own);
                out[dy * s->width + dx] = c;
            }
        }
    }
    if (ramp_used)
        for (size_t i = 0; i < (size_t)s->width * s->height; i++)
            out[i] = (uint32_t)(ramp[0][out[i] >> 16 & 255] >> 8) << 16 | (ramp[1][out[i] >> 8 & 255] & 0xff00) | ramp[2][out[i] & 255] >> 8;
    return out;
}

static guest window_of(const struct surface *s) {
    if (s->clipper && s->clipper->window) return s->clipper->window;
    return s->draw ? s->draw->window : 0;
}
// Put the primary surface into the window.
static void show(struct surface *s) {
    if (!(s->caps & PRIMARY) || !bytes_of(s)) return;
    bl_d3d_sync(s, 0);
    uint64_t window = window_of(s);
    rect client;
    if (!window || !w_GetClientRect(window, &client) || client.right <= 0 || client.bottom <= 0) return;
    struct {
        uint32_t size;
        int32_t width, height;
        uint16_t planes, bits;
        uint32_t compression, image, x, y, used, important;
        uint32_t colors[256];
    } info = {40, (int)s->width, -(int)s->height, 1, (uint16_t)(s->format.bits)};
    if (s->format.bits == 8) {
        for (int i = 0; i < 256; i++) {
            uint32_t e = s->palette ? s->palette->entries[i] : i * 0x010101u;
            info.colors[i] = (e & 255) << 16 | (e & 0xff00) | (e >> 16 & 255);
        }
    } else if (s->format.bits == 16 || s->format.bits == 32) {
        info.compression = 3;
        info.colors[0] = s->format.red, info.colors[1] = s->format.green, info.colors[2] = s->format.blue;
    }
    const void *pixels = s->bits;
    uint32_t *made = NULL;
    struct surface *over[32];
    int count = overlays_on(s, over);
    if ((count || ramp_used) && (made = composed(s, over, count))) {
        pixels = made;
        info.bits = 32, info.compression = 0;
    }
    bool full = s->draw && s->draw->level & 0x10;
    int w = client.right - client.left, h = client.bottom - client.top;
    uint64_t dc = w_GetDC(window);
    if (full) {
        w_StretchDIBits(dc, 0, 0, w, h, 0, 0, s->width, s->height, pixels, &info, 0, 0xcc0020);
    } else {
        // Windowed: the primary surface is the screen, and the window shows its part.
        point at = {0, 0};
        w_ClientToScreen(window, &at);
        int x = at.x < 0 ? 0 : at.x, y = at.y < 0 ? 0 : at.y;
        int across = (int)s->width - x < w ? (int)s->width - x : w, down = (int)s->height - y < h ? (int)s->height - y : h;
        if (across > 0 && down > 0)
            w_StretchDIBits(dc, x - at.x, y - at.y, across, down, x, y, across, down, pixels, &info, 0, 0xcc0020);
    }
    w_ReleaseDC(window, dc);
    free(made);
}
static void changed(struct surface *s) {
    s->uniqueness++;
    if (s->caps & PRIMARY) show(s);
    else if (s->caps & OVERLAY && s->visible && s->on) show(s->on);
}

// ---- Surfaces -------------------------------------------------------------------

static struct surface *surface_new(struct draw *d, uint32_t width, uint32_t height, const struct format *f, uint32_t caps) {
    struct surface *s = new_object(sizeof *s, SURFACE);
    s->draw = d, s->width = width, s->height = height, s->format = *f, s->caps = caps;
    s->pitch = pitch_of(f, width);
    s->size = s->pitch * rows_of(f, height);
    s->bits = guest_pages(0, s->size ? s->size : 1);
    s->own_bits = true;
    if (!s->bits) {
        drop(&s->o);
        return NULL;
    }
    memset(s->bits, 0, s->size);
    if (d) s->next = d->surfaces, d->surfaces = s;
    return s;
}
static void attach(struct surface *to, struct surface *s, bool owned) {
    for (int i = 0; i < 8; i++)
        if (!to->attached[i]) {
            to->attached[i] = s, to->owned[i] = owned;
            return;
        }
}
static void close_dc(struct surface *s) {
    if (!s->dc) return;
    w_SelectObject(s->dc, s->bitmap_was);
    w_DeleteObject(s->bitmap);
    w_DeleteDC(s->dc);
    s->dc = s->bitmap = 0;
    free(s->dc_was);
    s->dc_was = NULL;
}
static void surface_free(struct surface *s) {
    bl_d3d_gone(s);
    struct surface *under = s->visible ? s->on : NULL;
    s->visible = false;
    if (s->draw) {
        for (struct surface **p = &s->draw->surfaces; *p; p = &(*p)->next)
            if (*p == s) {
                *p = s->next;
                break;
            }
        if (s->draw->primary == s) s->draw->primary = NULL;
        // Nothing may go on pointing at it.
        for (struct surface *o = s->draw->surfaces; o; o = o->next)
            for (int i = 0; i < 2; i++)
                if (o->over_blend.alpha[i] == s) o->over_blend.alpha[i] = NULL;
        for (struct surface *o = s->draw->surfaces; o; o = o->next)
            if (o->on == s) o->on = NULL, o->visible = false;
        for (struct surface *o = s->draw->surfaces; o; o = o->next)
            for (int i = 0; i < 8; i++)
                if (o->attached[i] == s) o->attached[i] = NULL;
    }
    close_dc(s);
    for (int i = 0; i < 8; i++)
        if (s->attached[i] && s->owned[i]) {
            struct surface *a = s->attached[i];
            s->attached[i] = NULL;
            release(&a->o);
        }
    if (s->palette) release(&s->palette->o);
    if (s->clipper) release(&s->clipper->o);
    while (s->private) {
        struct private *p = s->private;
        s->private = p->next;
        free(p->data);
        free(p);
    }
    if (s->own_bits) guest_release(s->bits);
    drop(&s->o);
    if (under) show(under);
}
static int release(struct object *o) {
    int left = --o->refs;
    if (left) return left;
    if (o->kind == SURFACE) surface_free((struct surface *)o);
    else if (o->kind == CLIPPER) {
        guest_free(((struct clipper *)o)->region);
        drop(o);
    } else if (o->kind == DRAW) {
        struct draw *d = (struct draw *)o;
        // The surfaces that the program still holds no longer belong to it.
        for (struct surface *s = d->surfaces; s; s = s->next) s->draw = NULL;
        forget(d);
        if (d->level & 0x10) desktop();
        drop(o);
    } else {
        drop(o);
    }
    return 0;
}

static void describe(const struct surface *s, struct description *to) {
    uint32_t size = to->size == DESC2 ? DESC2 : DESC1;
    memset(to, 0, size);
    to->size = size;
    to->flags = 1 | 2 | 4 | 0x1000 | (compressed(&s->format) ? 0x80000 : 8);
    to->height = s->height, to->width = s->width;
    to->pitch = compressed(&s->format) ? (int)s->size : (int)s->pitch;
    for (int i = 0; i < 4; i++) to->keys[2 * i] = s->keys[i][0], to->keys[2 * i + 1] = s->keys[i][1];
    if (s->keyed & 1) to->flags |= 0x2000;
    if (s->keyed & 2) to->flags |= 0x4000;
    if (s->keyed & 4) to->flags |= 0x8000;
    if (s->keyed & 8) to->flags |= 0x10000;
    to->format = s->format;
    to->caps = s->caps;
    if (size == DESC2) (&to->caps)[1] = s->caps2;
    int back = 0;
    for (int i = 0; i < 8; i++)
        if (s->attached[i] && s->attached[i]->caps & FLIP) back = 1;
    if (back && s->caps & (FRONTBUFFER | PRIMARY)) {
        to->flags |= 0x20;
        for (const struct surface *a = s;;) {
            const struct surface *next = NULL;
            for (int i = 0; i < 8; i++)
                if (a->attached[i] && a->attached[i]->caps & FLIP && a->attached[i] != s) next = a->attached[i];
            if (!next || to->back_buffers > 6) break;
            to->back_buffers++, a = next;
        }
    }
    if (s->caps & MIPMAP) {
        to->flags |= 0x20000;
        to->mipmaps = 1;
        for (const struct surface *a = s;;) {
            const struct surface *next = NULL;
            for (int i = 0; i < 8; i++)
                if (a->attached[i] && a->attached[i]->caps & MIPMAP && !((a->attached[i]->caps2 ^ a->caps2) & CUBE_FACES))
                    next = a->attached[i];
            if (!next) break;
            to->mipmaps++, a = next;
        }
    }
}

// The smaller surfaces that follow a texture, each half the one before.
static void add_mipmaps(struct surface *s, const struct description *what, uint32_t caps) {
    if (!(caps & MIPMAP && (caps & COMPLEX || what->flags & 0x20000))) return;
    uint32_t levels = what->flags & 0x20000 ? what->mipmaps : 16, w = s->width, h = s->height;
    struct surface *last = s;
    for (uint32_t n = 1; n < levels && (w > 1 || h > 1); n++) {
        w = w > 1 ? w / 2 : 1, h = h > 1 ? h / 2 : 1;
        struct surface *m = surface_new(s->draw, w, h, &s->format, caps);
        if (!m) break;
        m->caps2 = s->caps2;
        attach(last, m, true);
        last = m;
    }
}
static int create_surface(struct draw *d, const struct description *what, struct surface **to) {
    *to = NULL;
    uint32_t size = what->size, flags = what->flags;
    if (size != DESC1 && size != DESC2) return INVALID;
    uint32_t caps = flags & 1 ? what->caps : OFFSCREENPLAIN, caps2 = size == DESC2 ? (&what->caps)[1] : 0;
    struct format format = format_of(mode.bits);
    if (flags & 0x1000) format = what->format;
    else if (caps & ZBUFFER) {
        format = (struct format){32, 0x400, 0, flags & 0x40 ? what->mipmaps : 16};
        format.green = format.bits >= 32 ? 0xffffffff : (1u << format.bits) - 1;
    }
    uint32_t width = flags & 4 ? what->width : mode.width, height = flags & 2 ? what->height : mode.height;
    if (caps & PRIMARY) {
        width = mode.width, height = mode.height, format = format_of(mode.bits);
        caps |= VISIBLE | FRONTBUFFER;
    }
    if (!width || !height || width > 16384 || height > 16384) return INVALID;
    if (!(caps & SYSTEMMEMORY)) caps |= VIDEOMEMORY | LOCALVIDMEM;
    struct surface *s = surface_new(d, width, height, &format, caps);
    if (!s) return NOMEMORY;
    s->caps2 = caps2;
    // Memory that the program already has.
    if (flags & 0x800 && what->surface) {
        guest_release(s->bits);
        s->bits = H(what->surface), s->own_bits = false;
        if (flags & 8) s->pitch = what->pitch, s->size = s->pitch * rows_of(&format, height);
    }
    for (int i = 0; i < 4; i++)
        if (flags & (0x2000u << i)) s->keys[i][0] = what->keys[2 * i], s->keys[i][1] = what->keys[2 * i + 1], s->keyed |= 1u << i;
    if (flags & 0x20 && what->back_buffers) {
        struct surface *last = s;
        s->caps |= FLIP;
        for (uint32_t n = 0; n < what->back_buffers && n < 6; n++) {
            uint32_t c = (s->caps & ~(PRIMARY | VISIBLE | FRONTBUFFER)) | (n ? 0 : BACKBUFFER);
            struct surface *b = surface_new(d, width, height, &format, c);
            if (!b) break;
            attach(last, b, true);
            last = b;
        }
    }
    if (caps2 & CUBEMAP && caps2 & CUBE_FACES) {
        // The first face is the surface; the others hang from it, and each has
        // smaller ones of its own.
        bool top = true;
        for (uint32_t face = 0x400; face <= 0x8000; face <<= 1) {
            if (!(caps2 & face)) continue;
            struct surface *one = top ? s : surface_new(d, width, height, &format, s->caps);
            if (!one) break;
            one->caps2 = (caps2 & ~CUBE_FACES) | face;
            memcpy(one->keys, s->keys, sizeof one->keys), one->keyed = s->keyed;
            add_mipmaps(one, what, caps);
            if (!top) attach(s, one, true);
            top = false;
        }
    } else {
        add_mipmaps(s, what, caps);
    }
    if (caps & PRIMARY && d) d->primary = s;
    *to = s;
    return OK;
}

// ---- Blits ----------------------------------------------------------------------

static bool clip(rect *r, const struct surface *s) {
    if (r->left < 0) r->left = 0;
    if (r->top < 0) r->top = 0;
    if (r->right > (int)s->width) r->right = s->width;
    if (r->bottom > (int)s->height) r->bottom = s->height;
    return r->right > r->left && r->bottom > r->top;
}
static void fill(struct surface *s, rect r, uint32_t value) {
    int bytes = bytes_of(s);
    if (!bytes || !clip(&r, s)) return;
    for (int y = r.top; y < r.bottom; y++) {
        uint8_t *p = s->bits + y * s->pitch + r.left * bytes;
        for (int x = r.left; x < r.right; x++, p += bytes) put_pixel(p, bytes, value);
    }
}
// Copy `from` to `to`, stretched to fit, with the pixels of one key left out or
// of the other alone written.
static int copy(struct surface *d, rect to, struct surface *s, rect from, const uint32_t *source_key,
                const uint32_t *dest_key, bool mirror_x, bool mirror_y) {
    int tw = to.right - to.left, th = to.bottom - to.top, fw = from.right - from.left, fh = from.bottom - from.top;
    if (tw <= 0 || th <= 0 || fw <= 0 || fh <= 0) return OK;
    if (compressed(&d->format) || compressed(&s->format)) {
        if (d->size == s->size && d->format.fourcc == s->format.fourcc) memmove(d->bits, s->bits, d->size);
        return OK;
    }
    int db = bytes_of(d), sb = bytes_of(s);
    if (video(&s->format) || video(&d->format)) {
        // The same format at the same size is bytes; video to colors is decoded.
        if (d->format.fourcc == s->format.fourcc && tw == fw && th == fh) {
            if (d->size == s->size && tw == (int)d->width && th == (int)d->height) memmove(d->bits, s->bits, d->size);
            else if (packed(&d->format))
                for (int y = 0; y < th; y++)
                    memmove(d->bits + (to.top + y) * d->pitch + (to.left & ~1) * 2,
                            s->bits + (from.top + y) * s->pitch + (from.left & ~1) * 2, (tw & ~1) * 2);
            else return UNSUPPORTED;
            return OK;
        }
        if (!db || d->format.bits == 8) return UNSUPPORTED;
        for (int y = 0; y < th; y++)
            for (int x = 0; x < tw; x++) {
                int dx = to.left + x, dy = to.top + y;
                int sx = from.left + (int64_t)x * fw / tw, sy = from.top + (int64_t)y * fh / th;
                if (dx < 0 || dy < 0 || dx >= (int)d->width || dy >= (int)d->height) continue;
                if (sx < 0 || sy < 0 || sx >= (int)s->width || sy >= (int)s->height) continue;
                uint32_t c = color_at(s, s->bits, sx, sy);
                put_pixel(d->bits + dy * d->pitch + dx * db, db,
                          into(c >> 16, d->format.red) | into(c >> 8 & 255, d->format.green) | into(c & 255, d->format.blue)
                              | (d->format.flags & 1 ? d->format.alpha : 0));
            }
        return OK;
    }
    if (!db || !sb) return UNSUPPORTED;
    // A copy of the source, in case the two overlap.
    uint8_t *taken = NULL, *src = s->bits;
    if (d == s) taken = malloc(s->size), memcpy(taken, s->bits, s->size), src = taken;
    for (int y = 0; y < th; y++) {
        int dy = to.top + y;
        if (dy < 0 || dy >= (int)d->height) continue;
        int sy = from.top + (int64_t)(mirror_y ? th - 1 - y : y) * fh / th;
        if (sy < 0 || sy >= (int)s->height) continue;
        for (int x = 0; x < tw; x++) {
            int dx = to.left + x;
            if (dx < 0 || dx >= (int)d->width) continue;
            int sx = from.left + (int64_t)(mirror_x ? tw - 1 - x : x) * fw / tw;
            if (sx < 0 || sx >= (int)s->width) continue;
            uint32_t v = get_pixel(src + sy * s->pitch + sx * sb, sb);
            if (source_key && keyed(v, source_key)) continue;
            uint8_t *p = d->bits + dy * d->pitch + dx * db;
            if (dest_key && !keyed(get_pixel(p, db), dest_key)) continue;
            put_pixel(p, db, convert(v, s, d));
        }
    }
    free(taken);
    return OK;
}

static rect whole(const struct surface *s) { return (rect){0, 0, (int)s->width, (int)s->height}; }

// `copy`, with the source showing only as far as its alpha says.
static int copy_blended(struct surface *d, rect to, struct surface *s, rect from, const uint32_t *source_key,
                        const uint32_t *dest_key, bool mirror_x, bool mirror_y, const struct blend *b) {
    int tw = to.right - to.left, th = to.bottom - to.top, fw = from.right - from.left, fh = from.bottom - from.top;
    int db = bytes_of(d), sb = bytes_of(s);
    if (tw <= 0 || th <= 0 || fw <= 0 || fh <= 0) return OK;
    if (!db || d->format.bits == 8 || compressed(&d->format) || compressed(&s->format) || video(&d->format)) return UNSUPPORTED;
    uint8_t *taken = NULL, *src = s->bits;
    if (d == s) taken = malloc(s->size), memcpy(taken, s->bits, s->size), src = taken;
    for (int y = 0; y < th; y++) {
        int dy = to.top + y, sy = from.top + (int64_t)(mirror_y ? th - 1 - y : y) * fh / th;
        if (dy < 0 || dy >= (int)d->height || sy < 0 || sy >= (int)s->height) continue;
        for (int x = 0; x < tw; x++) {
            int dx = to.left + x, sx = from.left + (int64_t)(mirror_x ? tw - 1 - x : x) * fw / tw;
            if (dx < 0 || dx >= (int)d->width || sx < 0 || sx >= (int)s->width) continue;
            if (source_key && sb && keyed(get_pixel(src + sy * s->pitch + sx * sb, sb), source_key)) continue;
            uint8_t *p = d->bits + dy * d->pitch + dx * db;
            uint32_t was = get_pixel(p, db);
            if (dest_key && !keyed(was, dest_key)) continue;
            uint32_t c = blended(b, s, src, sx, sy, d, d->bits, dx, dy, color_at(s, src, sx, sy), color_at(d, d->bits, dx, dy), source_key);
            put_pixel(p, db, into(c >> 16, d->format.red) | into(c >> 8 & 255, d->format.green) | into(c & 255, d->format.blue)
                                 | (d->format.flags & 1 ? was & d->format.alpha : 0));
        }
    }
    free(taken);
    return OK;
}

//= i32 IDirectDrawSurface_Blt|IDirectDrawSurface2_Blt|IDirectDrawSurface3_Blt|IDirectDrawSurface4_Blt|IDirectDrawSurface7_Blt(ptr, ptr, ptr, ptr, i32, ptr) = x_surface_Blt
int x_surface_Blt(struct face *f, const rect *to, struct face *from, const rect *area, uint32_t flags, const uint32_t *fx) {
    struct surface *d = behind(f), *s = behind(from);
    rect r = to ? *to : whole(d);
    if (s) bl_d3d_sync(s, 0);
    // A depth buffer is kept by Direct3D, so filling it is its business.
    if (flags & 0x2000000 && fx) bl_d3d_fill_depth(d, fx[AT(20, 26)]);
    bl_d3d_sync(d, 1);
    // Windowed programs draw on the primary surface where the clipper's window is.
    if (flags & 0x400) {          // fill with a color
        if (!fx) return INVALID;
        fill(d, r, fx[AT(20, 26)]);
    } else if (flags & 0x2000000) {  // fill depth
        if (!fx) return INVALID;
        fill(d, r, fx[AT(20, 26)]);
    } else if (s) {
        rect a = area ? *area : whole(s);
        const uint32_t *source_key = NULL, *dest_key = NULL;
        if (flags & 0x8000) source_key = s->keys[3];
        if (flags & 0x10000 && fx) source_key = fx + AT(23, 30);
        if (flags & 0x2000) dest_key = d->keys[1];
        if (flags & 0x4000 && fx) dest_key = fx + AT(21, 28);
        uint32_t effects = flags & 0x800 && fx ? fx[1] : 0;
        int result;
        if (flags & 0x1ff) {
            static const int narrow[6] = {13, 16, 18, 14, 17, 19}, wide[6] = {16, 19, 22, 17, 20, 24};
            struct blend b = blend_of(flags, fx, AT(narrow, wide));
            for (int i = 0; i < 2; i++)
                if (b.alpha[i]) bl_d3d_sync(b.alpha[i], 0);
            result = copy_blended(d, r, s, a, source_key, dest_key, effects & 2, effects & 4, &b);
        } else {
            result = copy(d, r, s, a, source_key, dest_key, effects & 2, effects & 4);
        }
        if (result) return result;
    } else if (flags & 0x20000) {    // a raster operation that needs no source
        if (!fx) return INVALID;
        if (fx[2] == 0x42) fill(d, r, 0);
        else if (fx[2] == 0xff0062) fill(d, r, 0xffffffff);
    }
    changed(d);
    return OK;
}
//= i32 IDirectDrawSurface_BltFast|IDirectDrawSurface2_BltFast|IDirectDrawSurface3_BltFast|IDirectDrawSurface4_BltFast|IDirectDrawSurface7_BltFast(ptr, i32, i32, ptr, ptr, i32) = x_surface_BltFast
int x_surface_BltFast(struct face *f, int x, int y, struct face *from, const rect *area, uint32_t flags) {
    struct surface *d = behind(f), *s = behind(from);
    if (!s) return INVALID;
    rect a = area ? *area : whole(s), r = {x, y, x + a.right - a.left, y + a.bottom - a.top};
    bl_d3d_sync(s, 0), bl_d3d_sync(d, 1);
    int result = copy(d, r, s, a, flags & 1 ? s->keys[3] : NULL, flags & 2 ? d->keys[1] : NULL, false, false);
    changed(d);
    return result;
}
// DDBLTBATCH: destination area, source, source area, flags, effects.
// DDBLTBATCH
struct batched { guest to, from, area; uint32_t flags; guest fx; };
//= i32 IDirectDrawSurface_BltBatch|IDirectDrawSurface2_BltBatch|IDirectDrawSurface3_BltBatch|IDirectDrawSurface4_BltBatch|IDirectDrawSurface7_BltBatch(ptr, ptr, i32, i32) = x_surface_BltBatch
int x_surface_BltBatch(struct face *f, const struct batched *batch, uint32_t count, uint32_t flags) {
    for (uint32_t i = 0; i < count; i++, batch++) {
        int r = x_surface_Blt(f, batch->to ? H(batch->to) : NULL, batch->from ? H(batch->from) : NULL, batch->area ? H(batch->area) : NULL,
                              batch->flags, batch->fx ? H(batch->fx) : NULL);
        if (r) return r;
    }
    return OK;
}

// ---- Surface methods ------------------------------------------------------------

static int surface_face(const struct face *f) {
    for (int i = SURFACE1; i <= SURFACE7; i++)
        if (f->table == table_of(i)) return i;
    return SURFACE1;
}
static int draw_face(const struct face *f) {
    for (int i = DRAW1; i <= DRAW7; i++)
        if (f->table == table_of(i)) return i;
    return DRAW1;
}

// Every object answers to its interfaces.
static int query(struct object *o, const uint32_t *iid, guest *to) {
    *to = 0;
    static const struct { uint32_t first; int kind, face; } known[] = {
        {0x6c14db80, DRAW, DRAW1}, {0xb3a6f3e0, DRAW, DRAW2}, {0x9c59509a, DRAW, DRAW4}, {0x15e65ec0, DRAW, DRAW7},
        {0x6c14db81, SURFACE, SURFACE1}, {0x57805885, SURFACE, SURFACE2}, {0xda044e00, SURFACE, SURFACE3},
        {0x0b2b8630, SURFACE, SURFACE4}, {0x06675a80, SURFACE, SURFACE7},
        {0x6c14db84, PALETTE, PALETTE_FACE}, {0x6c14db85, CLIPPER, CLIPPER_FACE},
        {0x4b9f0ee0, SURFACE, COLORS_FACE}, {0x69c11c3e, SURFACE, GAMMA_FACE},
    };
    if (o->kind == DRAW || o->kind == SURFACE) {
        int result = bl_d3d_query(o, o->kind == SURFACE, iid, to);
        if (result != 1) return result;
    }
    int face = -1;
    for (size_t i = 0; i < sizeof known / sizeof *known; i++)
        if (known[i].first == iid[0] && known[i].kind == o->kind) face = known[i].face;
    static const int plain[] = {0, DRAW1, SURFACE1, PALETTE_FACE, CLIPPER_FACE};
    if (!iid[0] && iid[3] == 0x46000000) face = plain[o->kind];   // IUnknown
    if (face < 0) {
        // IDirectDraw3 is IDirectDraw2 with one more method that nothing uses.
        if (iid[0] == 0x618f8ad4 && o->kind == DRAW) face = DRAW4;
        else {
            fprintf(stderr, "ddraw: interface %08x is not implemented\n", iid[0]);
            return E_NOINTERFACE_;
        }
    }
    o->refs++;
    *to = face_of(o, face);
    return OK;
}

//= i32 IDirectDrawSurface_QueryInterface|IDirectDrawSurface2_QueryInterface|IDirectDrawSurface3_QueryInterface|IDirectDrawSurface4_QueryInterface|IDirectDrawSurface7_QueryInterface(ptr, ptr, ptr) = x_com_QueryInterface
//= i32 IDirectDraw_QueryInterface|IDirectDraw2_QueryInterface|IDirectDraw4_QueryInterface|IDirectDraw7_QueryInterface(ptr, ptr, ptr) = x_com_QueryInterface
//= i32 IDirectDrawPalette_QueryInterface|IDirectDrawClipper_QueryInterface|IDirectDrawColorControl_QueryInterface|IDirectDrawGammaControl_QueryInterface(ptr, ptr, ptr) = x_com_QueryInterface
int x_com_QueryInterface(struct face *f, const uint32_t *iid, guest *to) { return query(behind(f), iid, to); }
//= i32 IDirectDrawSurface_AddRef|IDirectDrawSurface2_AddRef|IDirectDrawSurface3_AddRef|IDirectDrawSurface4_AddRef|IDirectDrawSurface7_AddRef(ptr) = x_com_AddRef
//= i32 IDirectDraw_AddRef|IDirectDraw2_AddRef|IDirectDraw4_AddRef|IDirectDraw7_AddRef(ptr) = x_com_AddRef
//= i32 IDirectDrawPalette_AddRef|IDirectDrawClipper_AddRef|IDirectDrawColorControl_AddRef|IDirectDrawGammaControl_AddRef(ptr) = x_com_AddRef
int x_com_AddRef(struct face *f) { return ++((struct object *)behind(f))->refs; }
//= i32 IDirectDrawSurface_Release|IDirectDrawSurface2_Release|IDirectDrawSurface3_Release|IDirectDrawSurface4_Release|IDirectDrawSurface7_Release(ptr) = x_com_Release
//= i32 IDirectDraw_Release|IDirectDraw2_Release|IDirectDraw4_Release|IDirectDraw7_Release(ptr) = x_com_Release
//= i32 IDirectDrawPalette_Release|IDirectDrawClipper_Release|IDirectDrawColorControl_Release|IDirectDrawGammaControl_Release(ptr) = x_com_Release
int x_com_Release(struct face *f) { return release(behind(f)); }

//= i32 IDirectDrawSurface_AddAttachedSurface|IDirectDrawSurface2_AddAttachedSurface|IDirectDrawSurface3_AddAttachedSurface|IDirectDrawSurface4_AddAttachedSurface|IDirectDrawSurface7_AddAttachedSurface(ptr, ptr) = x_surface_AddAttachedSurface
int x_surface_AddAttachedSurface(struct face *f, struct face *other) {
    struct surface *s = behind(f), *a = behind(other);
    if (!a) return INVALID;
    a->o.refs++;
    attach(s, a, true);
    return OK;
}
//= i32 IDirectDrawSurface_DeleteAttachedSurface|IDirectDrawSurface2_DeleteAttachedSurface|IDirectDrawSurface3_DeleteAttachedSurface|IDirectDrawSurface4_DeleteAttachedSurface|IDirectDrawSurface7_DeleteAttachedSurface(ptr, i32, ptr) = x_surface_DeleteAttachedSurface
int x_surface_DeleteAttachedSurface(struct face *f, uint32_t flags, struct face *other) {
    struct surface *s = behind(f), *a = behind(other);
    int result = NOTFOUND;
    for (int i = 0; i < 8; i++)
        if (s->attached[i] && (!a || s->attached[i] == a)) {
            struct surface *gone = s->attached[i];
            s->attached[i] = NULL;
            if (s->owned[i]) release(&gone->o);
            result = OK;
        }
    return result;
}
//= i32 IDirectDrawSurface_GetAttachedSurface|IDirectDrawSurface2_GetAttachedSurface|IDirectDrawSurface3_GetAttachedSurface|IDirectDrawSurface4_GetAttachedSurface|IDirectDrawSurface7_GetAttachedSurface(ptr, ptr, ptr) = x_surface_GetAttachedSurface
int x_surface_GetAttachedSurface(struct face *f, const uint32_t *caps, guest *to) {
    struct surface *s = behind(f);
    *to = 0;
    for (int i = 0; i < 8; i++) {
        struct surface *a = s->attached[i];
        // Where the program asks for memory, or for what every one of a chain
        // has, any surface with the rest will do.
        uint32_t want = caps[0] & ~(VIDEOMEMORY | LOCALVIDMEM);
        // A face of a cube map is asked for by name; without one, what is
        // asked for is of the same face.
        uint32_t face = surface_face(f) >= SURFACE4 ? caps[1] & CUBE_FACES : 0;
        if (a && (a->caps & want) == want && (face ? a->caps2 & face : !((a->caps2 ^ s->caps2) & CUBE_FACES) || !a->caps2)) {
            a->o.refs++;
            *to = face_of(&a->o, surface_face(f));
            return OK;
        }
    }
    return NOTFOUND;
}
static void enumerate_one(struct surface *s, int face, guest callback, guest context) {
    uint32_t size = face >= SURFACE4 ? DESC2 : DESC1;
    struct description *d = guest_calloc(1, DESC2);
    d->size = size;
    describe(s, d);
    s->o.refs++;
    bl_callback(bl_cpu, callback, face_of(&s->o, face), bl_guest(d), context, 0);
    guest_free(d);
}
//= i32 IDirectDrawSurface_EnumAttachedSurfaces|IDirectDrawSurface2_EnumAttachedSurfaces|IDirectDrawSurface3_EnumAttachedSurfaces|IDirectDrawSurface4_EnumAttachedSurfaces|IDirectDrawSurface7_EnumAttachedSurfaces(ptr, i64, i64) = x_surface_EnumAttachedSurfaces
int x_surface_EnumAttachedSurfaces(struct face *f, guest context, guest callback) {
    struct surface *s = behind(f);
    for (int i = 0; i < 8; i++)
        if (s->attached[i]) enumerate_one(s->attached[i], surface_face(f), callback, context);
    return OK;
}
// DDENUMOVERLAYZ: from the back 0, or from the front 1.
//= i32 IDirectDrawSurface_EnumOverlayZOrders|IDirectDrawSurface2_EnumOverlayZOrders|IDirectDrawSurface3_EnumOverlayZOrders|IDirectDrawSurface4_EnumOverlayZOrders|IDirectDrawSurface7_EnumOverlayZOrders(ptr, i32, i64, i64) = x_surface_EnumOverlayZOrders
int x_surface_EnumOverlayZOrders(struct face *f, uint32_t flags, guest context, guest callback) {
    struct surface *all[32];
    int n = overlays_on(behind(f), all);
    for (int i = 0; i < n; i++) enumerate_one(all[flags & 1 ? n - 1 - i : i], surface_face(f), callback, context);
    return OK;
}

// The pixels go round the chain: what was behind is now in front.
//= i32 IDirectDrawSurface_Flip|IDirectDrawSurface2_Flip|IDirectDrawSurface3_Flip|IDirectDrawSurface4_Flip|IDirectDrawSurface7_Flip(ptr, ptr, i32) = x_surface_Flip
int x_surface_Flip(struct face *f, struct face *target, uint32_t flags) {
    struct surface *s = behind(f), *over = behind(target), *chain[8] = {s};
    int n = 1;
    while (n < 8) {
        struct surface *next = NULL;
        for (int i = 0; i < 8; i++) {
            struct surface *a = chain[n - 1]->attached[i];
            if (a && a->caps & FLIP && a != s) next = a;
        }
        if (!next) break;
        chain[n++] = next;
    }
    if (n < 2) return NOTFLIPPABLE;
    for (int i = 0; i < n; i++) bl_d3d_sync(chain[i], 1), chain[i]->uniqueness++;
    if (over) bl_d3d_sync(over, 1), over->uniqueness++;
    if (over) {
        uint8_t *bits = s->bits;
        bool own = s->own_bits;
        s->bits = over->bits, s->own_bits = over->own_bits;
        over->bits = bits, over->own_bits = own;
    } else {
        uint8_t *first = chain[0]->bits;
        bool own = chain[0]->own_bits;
        for (int i = 0; i + 1 < n; i++) chain[i]->bits = chain[i + 1]->bits, chain[i]->own_bits = chain[i + 1]->own_bits;
        chain[n - 1]->bits = first, chain[n - 1]->own_bits = own;
    }
    changed(s);
    return OK;
}
//= i32 IDirectDrawSurface_GetBltStatus|IDirectDrawSurface2_GetBltStatus|IDirectDrawSurface3_GetBltStatus|IDirectDrawSurface4_GetBltStatus|IDirectDrawSurface7_GetBltStatus(ptr, i32) = x_surface_Status
//= i32 IDirectDrawSurface_GetFlipStatus|IDirectDrawSurface2_GetFlipStatus|IDirectDrawSurface3_GetFlipStatus|IDirectDrawSurface4_GetFlipStatus|IDirectDrawSurface7_GetFlipStatus(ptr, i32) = x_surface_Status
int x_surface_Status(struct face *f, uint32_t flags) { return OK; }
//= i32 IDirectDrawSurface_GetCaps|IDirectDrawSurface2_GetCaps|IDirectDrawSurface3_GetCaps|IDirectDrawSurface4_GetCaps|IDirectDrawSurface7_GetCaps(ptr, ptr) = x_surface_GetCaps
int x_surface_GetCaps(struct face *f, uint32_t *to) {
    struct surface *s = behind(f);
    to[0] = s->caps;
    if (surface_face(f) >= SURFACE4) to[1] = s->caps2, to[2] = 0, to[3] = 0;
    return OK;
}
//= i32 IDirectDrawSurface_GetClipper|IDirectDrawSurface2_GetClipper|IDirectDrawSurface3_GetClipper|IDirectDrawSurface4_GetClipper|IDirectDrawSurface7_GetClipper(ptr, ptr) = x_surface_GetClipper
int x_surface_GetClipper(struct face *f, guest *to) {
    struct surface *s = behind(f);
    *to = 0;
    if (!s->clipper) return NOCLIPPER;
    s->clipper->o.refs++;
    *to = face_of(&s->clipper->o, CLIPPER_FACE);
    return OK;
}
//= i32 IDirectDrawSurface_SetClipper|IDirectDrawSurface2_SetClipper|IDirectDrawSurface3_SetClipper|IDirectDrawSurface4_SetClipper|IDirectDrawSurface7_SetClipper(ptr, ptr) = x_surface_SetClipper
int x_surface_SetClipper(struct face *f, struct face *c) {
    struct surface *s = behind(f);
    struct clipper *clipper = behind(c), *was = s->clipper;
    if (clipper) clipper->o.refs++;
    s->clipper = clipper;
    if (was) release(&was->o);
    return OK;
}
// DDCKEY_DESTBLT 2, DESTOVERLAY 4, SRCBLT 8, SRCOVERLAY 0x10
static int key_of(uint32_t flags) { return flags & 4 ? 0 : flags & 2 ? 1 : flags & 0x10 ? 2 : flags & 8 ? 3 : -1; }
//= i32 IDirectDrawSurface_GetColorKey|IDirectDrawSurface2_GetColorKey|IDirectDrawSurface3_GetColorKey|IDirectDrawSurface4_GetColorKey|IDirectDrawSurface7_GetColorKey(ptr, i32, ptr) = x_surface_GetColorKey
int x_surface_GetColorKey(struct face *f, uint32_t flags, uint32_t *to) {
    struct surface *s = behind(f);
    int k = key_of(flags);
    if (k < 0 || !to) return INVALID;
    if (!(s->keyed & 1u << k)) return NOCOLORKEY;
    to[0] = s->keys[k][0], to[1] = s->keys[k][1];
    return OK;
}
//= i32 IDirectDrawSurface_SetColorKey|IDirectDrawSurface2_SetColorKey|IDirectDrawSurface3_SetColorKey|IDirectDrawSurface4_SetColorKey|IDirectDrawSurface7_SetColorKey(ptr, i32, ptr) = x_surface_SetColorKey
int x_surface_SetColorKey(struct face *f, uint32_t flags, const uint32_t *key) {
    struct surface *s = behind(f);
    int k = key_of(flags);
    if (k < 0) return INVALID;
    if (!key) {
        s->keyed &= ~(1u << k);
        return OK;
    }
    s->keys[k][0] = key[0], s->keys[k][1] = flags & 1 ? key[1] : key[0];
    s->keyed |= 1u << k;
    return OK;
}
//= i32 IDirectDrawSurface_GetDC|IDirectDrawSurface2_GetDC|IDirectDrawSurface3_GetDC|IDirectDrawSurface4_GetDC|IDirectDrawSurface7_GetDC(ptr, ptr) = x_surface_GetDC
int x_surface_GetDC(struct face *f, guest *to) {
    struct surface *s = behind(f);
    *to = 0;
    if (s->dc) return DCTAKEN;
    if (!bytes_of(s)) return UNSUPPORTED;
    bl_d3d_sync(s, 1);
    // GDI draws on a bitmap of 32 bits whatever the surface is, as not all of
    // it draws on the other depths.
    struct {
        uint32_t size;
        int32_t width, height;
        uint16_t planes, bits;
        uint32_t compression, image, x, y, used, important;
    } info = {40, (int)s->width, -(int)s->height, 1, 32};
    size_t n = (size_t)s->width * s->height;
    void *bits = NULL;
    s->dc = w_CreateCompatibleDC(0);
    s->bitmap = w_CreateDIBSection(s->dc, &info, 0, &bits, 0, 0);
    s->dc_was = bits ? malloc(n * 4) : NULL;
    if (!s->dc_was) {
        if (s->bitmap) w_DeleteObject(s->bitmap);
        w_DeleteDC(s->dc);
        s->dc = s->bitmap = 0;
        return NODC;
    }
    s->dc_bits = bits;
    const struct palette *colors = colors_for(s);
    for (uint32_t y = 0; y < s->height; y++)
        for (uint32_t x = 0; x < s->width; x++) {
            uint32_t c;
            if (s->format.bits == 8) {
                uint32_t i = s->bits[y * s->pitch + x], e = colors ? colors->entries[i] : i * 0x010101u;
                c = (e & 255) << 16 | (e & 0xff00) | (e >> 16 & 255);
            } else {
                c = color_at(s, s->bits, x, y);
            }
            s->dc_bits[y * s->width + x] = s->dc_was[y * s->width + x] = c;
        }
    s->bitmap_was = w_SelectObject(s->dc, s->bitmap);
    *to = s->dc;
    return OK;
}
//= i32 IDirectDrawSurface_ReleaseDC|IDirectDrawSurface2_ReleaseDC|IDirectDrawSurface3_ReleaseDC|IDirectDrawSurface4_ReleaseDC|IDirectDrawSurface7_ReleaseDC(ptr, i32) = x_surface_ReleaseDC
int x_surface_ReleaseDC(struct face *f, uint32_t dc) {
    struct surface *s = behind(f);
    if (!s->dc || (uint32_t)s->dc != dc) return NODC;
    // Only what was drawn on goes back, so that the rest keeps its bits.
    int bytes = bytes_of(s);
    const struct palette *colors = colors_for(s);
    for (uint32_t y = 0; y < s->height; y++)
        for (uint32_t x = 0; x < s->width; x++) {
            uint32_t c = s->dc_bits[y * s->width + x] & 0xffffff;
            if (c == s->dc_was[y * s->width + x]) continue;
            uint32_t v = s->format.bits == 8 ? nearest(colors, c)
                : into(c >> 16, s->format.red) | into(c >> 8 & 255, s->format.green) | into(c & 255, s->format.blue)
                    | (s->format.flags & 1 ? s->format.alpha : 0);
            put_pixel(s->bits + y * s->pitch + x * bytes, bytes, v);
        }
    close_dc(s);
    changed(s);
    return OK;
}
//= i32 IDirectDrawSurface_GetOverlayPosition|IDirectDrawSurface2_GetOverlayPosition|IDirectDrawSurface3_GetOverlayPosition|IDirectDrawSurface4_GetOverlayPosition|IDirectDrawSurface7_GetOverlayPosition(ptr, ptr, ptr) = x_surface_GetOverlayPosition
int x_surface_GetOverlayPosition(struct face *f, int *x, int *y) {
    struct surface *s = behind(f);
    if (!(s->caps & OVERLAY)) return NOTOVERLAY;
    *x = s->overlay_x, *y = s->overlay_y;
    return OK;
}
//= i32 IDirectDrawSurface_SetOverlayPosition|IDirectDrawSurface2_SetOverlayPosition|IDirectDrawSurface3_SetOverlayPosition|IDirectDrawSurface4_SetOverlayPosition|IDirectDrawSurface7_SetOverlayPosition(ptr, i32, i32) = x_surface_SetOverlayPosition
int x_surface_SetOverlayPosition(struct face *f, int x, int y) {
    struct surface *s = behind(f);
    if (!(s->caps & OVERLAY)) return NOTOVERLAY;
    s->to = (rect){x, y, x + s->to.right - s->to.left, y + s->to.bottom - s->to.top};
    s->overlay_x = x, s->overlay_y = y;
    if (s->visible && s->on) show(s->on);
    return OK;
}
static int new_order = 1, lowest_order = -1;
//= i32 IDirectDrawSurface_UpdateOverlay|IDirectDrawSurface2_UpdateOverlay|IDirectDrawSurface3_UpdateOverlay|IDirectDrawSurface4_UpdateOverlay|IDirectDrawSurface7_UpdateOverlay(ptr, ptr, ptr, ptr, i32, ptr) = x_surface_UpdateOverlay
int x_surface_UpdateOverlay(struct face *f, const rect *from, struct face *on, const rect *to, uint32_t flags, const uint32_t *fx) {
    struct surface *s = behind(f), *under = behind(on);
    if (!(s->caps & OVERLAY)) return NOTOVERLAY;
    struct surface *was = s->on;
    if (flags & 0x200) {                 // hide
        s->visible = false;
        if (was) show(was);
        return OK;
    }
    if (under) s->on = under;
    if (!s->on) return INVALID;
    s->from = from ? *from : whole(s);
    s->to = to ? *to : whole(s->on);
    s->overlay_x = s->to.left, s->overlay_y = s->to.top;
    // Keys: DDOVERLAYFX has that of what is under at 8, its own at 10, and the
    // effects at 12, of which the two mirrorings are kept in the flags.
    s->over_flags = flags & ~0x60000000u;
    static const int narrow[6] = {1, 4, 6, 2, 5, 7}, wide[6] = {1, 4, 8, 2, 6, 10};
    s->over_blend = blend_of(flags, fx, AT(narrow, wide));
    if (fx && flags & 0x800) s->over_keys[0][0] = fx[AT(8, 12)], s->over_keys[0][1] = fx[AT(9, 13)];
    if (fx && flags & 0x2000) s->over_keys[1][0] = fx[AT(10, 14)], s->over_keys[1][1] = fx[AT(11, 15)];
    if (fx && flags & 0x80000) s->over_flags |= (fx[AT(12, 16)] & 2 ? 0x40000000 : 0) | (fx[AT(12, 16)] & 4 ? 0x20000000 : 0);
    if (flags & 0x4000) {                // show
        if (!s->visible) s->order = new_order++;
        s->visible = true;
    }
    if (was && was != s->on) show(was);
    if (s->visible) show(s->on);
    return OK;
}
//= i32 IDirectDrawSurface_UpdateOverlayDisplay|IDirectDrawSurface2_UpdateOverlayDisplay|IDirectDrawSurface3_UpdateOverlayDisplay|IDirectDrawSurface4_UpdateOverlayDisplay|IDirectDrawSurface7_UpdateOverlayDisplay(ptr, i32) = x_surface_UpdateOverlayDisplay
int x_surface_UpdateOverlayDisplay(struct face *f, uint32_t flags) {
    struct surface *s = behind(f);
    if (!(s->caps & OVERLAY)) return NOTOVERLAY;
    if (s->visible && s->on) show(s->on);
    return OK;
}
// DDOVERZ: to the front 0, to the back 1, one forward 2, one back 3, before 4 or behind 5 another.
//= i32 IDirectDrawSurface_UpdateOverlayZOrder|IDirectDrawSurface2_UpdateOverlayZOrder|IDirectDrawSurface3_UpdateOverlayZOrder|IDirectDrawSurface4_UpdateOverlayZOrder|IDirectDrawSurface7_UpdateOverlayZOrder(ptr, i32, ptr) = x_surface_UpdateOverlayZOrder
int x_surface_UpdateOverlayZOrder(struct face *f, uint32_t flags, struct face *other) {
    struct surface *s = behind(f), *o = behind(other);
    if (!(s->caps & OVERLAY)) return NOTOVERLAY;
    // Orders are kept far apart, so there is room between two.
    if (flags == 0) s->order = new_order++;
    else if (flags == 1) s->order = lowest_order--;
    else if ((flags == 4 || flags == 5) && o) s->order = o->order;
    if (s->on) {
        struct surface *all[32];
        int n = overlays_on(s->on, all), at = 0;
        while (at < n && all[at] != s) at++;
        int with = -1;
        if (flags == 2 && at + 1 < n) with = at + 1;
        if (flags == 3 && at > 0) with = at - 1;
        for (int i = 0; (flags == 4 || flags == 5) && i < n; i++)
            if (all[i] == o && (flags == 4 ? i > at : i < at)) with = i;
        if (with >= 0 && at < n) {
            struct surface *moved = all[at];
            for (int i = at; i != with; i += with > at ? 1 : -1) all[i] = all[i + (with > at ? 1 : -1)];
            all[with] = moved;
            for (int i = 0; i < n; i++) all[i]->order = i + 1;
            if (new_order <= n) new_order = n + 1;
        }
        show(s->on);
    }
    return OK;
}
//= i32 IDirectDrawSurface_AddOverlayDirtyRect|IDirectDrawSurface2_AddOverlayDirtyRect|IDirectDrawSurface3_AddOverlayDirtyRect|IDirectDrawSurface4_AddOverlayDirtyRect|IDirectDrawSurface7_AddOverlayDirtyRect(ptr, ptr) = x_surface_AddOverlayDirtyRect
int x_surface_AddOverlayDirtyRect(struct face *f, const rect *r) { return OK; }

//= i32 IDirectDrawSurface_GetPalette|IDirectDrawSurface2_GetPalette|IDirectDrawSurface3_GetPalette|IDirectDrawSurface4_GetPalette|IDirectDrawSurface7_GetPalette(ptr, ptr) = x_surface_GetPalette
int x_surface_GetPalette(struct face *f, guest *to) {
    struct surface *s = behind(f);
    *to = 0;
    if (!s->palette) return NOPALETTE;
    s->palette->o.refs++;
    *to = face_of(&s->palette->o, PALETTE_FACE);
    return OK;
}
//= i32 IDirectDrawSurface_SetPalette|IDirectDrawSurface2_SetPalette|IDirectDrawSurface3_SetPalette|IDirectDrawSurface4_SetPalette|IDirectDrawSurface7_SetPalette(ptr, ptr) = x_surface_SetPalette
int x_surface_SetPalette(struct face *f, struct face *p) {
    struct surface *s = behind(f);
    struct palette *palette = behind(p), *was = s->palette;
    if (palette) palette->o.refs++;
    s->palette = palette;
    if (was) release(&was->o);
    changed(s);
    return OK;
}
//= i32 IDirectDrawSurface_GetPixelFormat|IDirectDrawSurface2_GetPixelFormat|IDirectDrawSurface3_GetPixelFormat|IDirectDrawSurface4_GetPixelFormat|IDirectDrawSurface7_GetPixelFormat(ptr, ptr) = x_surface_GetPixelFormat
int x_surface_GetPixelFormat(struct face *f, struct format *to) {
    *to = ((struct surface *)behind(f))->format;
    return OK;
}
//= i32 IDirectDrawSurface_GetSurfaceDesc|IDirectDrawSurface2_GetSurfaceDesc|IDirectDrawSurface3_GetSurfaceDesc|IDirectDrawSurface4_GetSurfaceDesc|IDirectDrawSurface7_GetSurfaceDesc(ptr, ptr) = x_surface_GetSurfaceDesc
int x_surface_GetSurfaceDesc(struct face *f, struct description *to) {
    if (!to) return INVALID;
    describe(behind(f), to);
    return OK;
}
//= i32 IDirectDrawSurface_Initialize|IDirectDrawSurface2_Initialize|IDirectDrawSurface3_Initialize|IDirectDrawSurface4_Initialize|IDirectDrawSurface7_Initialize(ptr, ptr, ptr) = x_surface_Initialize
int x_surface_Initialize(struct face *f, void *draw, const void *what) { return 0x88760005; }   // already initialized
//= i32 IDirectDrawSurface_IsLost|IDirectDrawSurface2_IsLost|IDirectDrawSurface3_IsLost|IDirectDrawSurface4_IsLost|IDirectDrawSurface7_IsLost(ptr) = x_surface_Restore
//= i32 IDirectDrawSurface_Restore|IDirectDrawSurface2_Restore|IDirectDrawSurface3_Restore|IDirectDrawSurface4_Restore|IDirectDrawSurface7_Restore(ptr) = x_surface_Restore
int x_surface_Restore(struct face *f) { return OK; }
//= i32 IDirectDrawSurface_Lock|IDirectDrawSurface2_Lock|IDirectDrawSurface3_Lock|IDirectDrawSurface4_Lock|IDirectDrawSurface7_Lock(ptr, ptr, ptr, i32, i64) = x_surface_Lock
int x_surface_Lock(struct face *f, const rect *r, struct description *to, uint32_t flags, int64_t event) {
    struct surface *s = behind(f);
    if (!to) return INVALID;
    bl_d3d_sync(s, !(flags & 0x10));   // DDLOCK_READONLY
    describe(s, to);
    uint8_t *at = s->bits;
    if (r) at += r->top * s->pitch + r->left * (packed(&s->format) ? 2 : planar(&s->format) ? 1 : bytes_of(s));
    to->flags |= 0x800;
    to->surface = bl_guest(at);
    s->locked = true;
    return OK;
}
//= i32 IDirectDrawSurface_Unlock|IDirectDrawSurface2_Unlock|IDirectDrawSurface3_Unlock|IDirectDrawSurface4_Unlock|IDirectDrawSurface7_Unlock(ptr, ptr) = x_surface_Unlock
int x_surface_Unlock(struct face *f, const void *what) {
    struct surface *s = behind(f);
    if (!s->locked) return NOTLOCKED;
    s->locked = false;
    changed(s);
    return OK;
}
//= i32 IDirectDrawSurface2_GetDDInterface|IDirectDrawSurface3_GetDDInterface|IDirectDrawSurface4_GetDDInterface|IDirectDrawSurface7_GetDDInterface(ptr, ptr) = x_surface_GetDDInterface
int x_surface_GetDDInterface(struct face *f, guest *to) {
    struct surface *s = behind(f);
    *to = 0;
    if (!s->draw) return INVALID;
    s->draw->o.refs++;
    int face = surface_face(f);
    *to = face_of(&s->draw->o, face == SURFACE7 ? DRAW7 : face == SURFACE4 ? DRAW4 : DRAW1);
    return OK;
}
//= i32 IDirectDrawSurface2_PageLock|IDirectDrawSurface3_PageLock|IDirectDrawSurface4_PageLock|IDirectDrawSurface7_PageLock(ptr, i32) = x_surface_Status
//= i32 IDirectDrawSurface2_PageUnlock|IDirectDrawSurface3_PageUnlock|IDirectDrawSurface4_PageUnlock|IDirectDrawSurface7_PageUnlock(ptr, i32) = x_surface_Status
//= i32 IDirectDrawSurface3_SetSurfaceDesc|IDirectDrawSurface4_SetSurfaceDesc|IDirectDrawSurface7_SetSurfaceDesc(ptr, ptr, i32) = x_surface_SetSurfaceDesc
int x_surface_SetSurfaceDesc(struct face *f, const struct description *what, uint32_t flags) {
    struct surface *s = behind(f);
    bl_d3d_sync(s, 1), bl_d3d_gone(s);
    if (what->flags & 4) s->width = what->width;
    if (what->flags & 2) s->height = what->height;
    if (what->flags & 0x1000) s->format = what->format;
    if (what->flags & 8) s->pitch = what->pitch;
    s->size = s->pitch * rows_of(&s->format, s->height);
    if (what->flags & 0x800) {
        if (s->own_bits) guest_release(s->bits);
        s->bits = H(what->surface), s->own_bits = false;
    }
    return OK;
}
static struct private **find_private(struct surface *s, const uint8_t *tag) {
    struct private **p = &s->private;
    while (*p && memcmp((*p)->tag, tag, 16)) p = &(*p)->next;
    return p;
}
//= i32 IDirectDrawSurface4_FreePrivateData|IDirectDrawSurface7_FreePrivateData(ptr, ptr) = x_surface_FreePrivateData
int x_surface_FreePrivateData(struct face *f, const uint8_t *tag) {
    struct private **p = find_private(behind(f), tag), *gone = *p;
    if (!gone) return NOTFOUND;
    *p = gone->next;
    free(gone->data);
    free(gone);
    return OK;
}
//= i32 IDirectDrawSurface4_SetPrivateData|IDirectDrawSurface7_SetPrivateData(ptr, ptr, ptr, i32, i32) = x_surface_SetPrivateData
int x_surface_SetPrivateData(struct face *f, const uint8_t *tag, const void *data, uint32_t size, uint32_t flags) {
    struct surface *s = behind(f);
    x_surface_FreePrivateData(f, tag);
    struct private *p = calloc(1, sizeof *p);
    memcpy(p->tag, tag, 16);
    // A pointer to an object is kept as the pointer.
    p->size = flags & 1 ? sizeof(guest) : size;
    p->data = malloc(p->size ? p->size : 1);
    if (flags & 1) {
        guest g = bl_guest(data);
        memcpy(p->data, &g, sizeof g);
    } else {
        memcpy(p->data, data, size);
    }
    p->next = s->private, s->private = p;
    return OK;
}
//= i32 IDirectDrawSurface4_GetPrivateData|IDirectDrawSurface7_GetPrivateData(ptr, ptr, ptr, ptr) = x_surface_GetPrivateData
int x_surface_GetPrivateData(struct face *f, const uint8_t *tag, void *to, uint32_t *room) {
    struct private *p = *find_private(behind(f), tag);
    if (!p) return NOTFOUND;
    uint32_t have = *room;
    *room = p->size;
    if (have < p->size) return 0x88760234;   // more data
    memcpy(to, p->data, p->size);
    return OK;
}
//= i32 IDirectDrawSurface4_GetUniquenessValue|IDirectDrawSurface7_GetUniquenessValue(ptr, ptr) = x_surface_GetUniquenessValue
int x_surface_GetUniquenessValue(struct face *f, uint32_t *to) {
    *to = ((struct surface *)behind(f))->uniqueness;
    return OK;
}
//= i32 IDirectDrawSurface4_ChangeUniquenessValue|IDirectDrawSurface7_ChangeUniquenessValue(ptr) = x_surface_ChangeUniquenessValue
int x_surface_ChangeUniquenessValue(struct face *f) {
    ((struct surface *)behind(f))->uniqueness++;
    return OK;
}
//= i32 IDirectDrawSurface7_SetPriority(ptr, i32)
int x_IDirectDrawSurface7_SetPriority(struct face *f, uint32_t v) {
    ((struct surface *)behind(f))->priority = v;
    return OK;
}
//= i32 IDirectDrawSurface7_GetPriority(ptr, ptr)
int x_IDirectDrawSurface7_GetPriority(struct face *f, uint32_t *to) {
    *to = ((struct surface *)behind(f))->priority;
    return OK;
}
//= i32 IDirectDrawSurface7_SetLOD(ptr, i32)
int x_IDirectDrawSurface7_SetLOD(struct face *f, uint32_t v) {
    ((struct surface *)behind(f))->lod = v;
    return OK;
}
//= i32 IDirectDrawSurface7_GetLOD(ptr, ptr)
int x_IDirectDrawSurface7_GetLOD(struct face *f, uint32_t *to) {
    *to = ((struct surface *)behind(f))->lod;
    return OK;
}

// ---- Color and gamma controls ---------------------------------------------------

static uint32_t colors[10] = {40, 0x7f, 750, 10000, 0, 10000, 5, 1, 1, 0};
//= i32 IDirectDrawColorControl_GetColorControls(ptr, ptr)
int x_IDirectDrawColorControl_GetColorControls(struct face *f, uint32_t *to) {
    memcpy(to, colors, sizeof colors);
    return OK;
}
//= i32 IDirectDrawColorControl_SetColorControls(ptr, ptr)
int x_IDirectDrawColorControl_SetColorControls(struct face *f, const uint32_t *from) {
    memcpy(colors + 1, from + 1, sizeof colors - 4);
    return OK;
}
//= i32 IDirectDrawGammaControl_GetGammaRamp(ptr, i32, ptr)
int x_IDirectDrawGammaControl_GetGammaRamp(struct face *f, uint32_t flags, void *to) {
    if (!ramp_set)
        for (int i = 0; i < 256; i++) ramp[0][i] = ramp[1][i] = ramp[2][i] = i * 257;
    ramp_set = true;
    memcpy(to, ramp, sizeof ramp);
    return OK;
}
//= i32 IDirectDrawGammaControl_SetGammaRamp(ptr, i32, ptr)
int x_IDirectDrawGammaControl_SetGammaRamp(struct face *f, uint32_t flags, const void *from) {
    struct surface *s = behind(f);
    memcpy(ramp, from, sizeof ramp);
    ramp_set = true, ramp_used = false;
    for (int c = 0; c < 3; c++)
        for (int i = 0; i < 256; i++)
            if (ramp[c][i] >> 8 != i) ramp_used = true;
    // It is of the screen: what is there now changes at once.
    if (s->draw && s->draw->primary) show(s->draw->primary);
    return OK;
}

// ---- Palettes -------------------------------------------------------------------

//= i32 IDirectDrawPalette_GetCaps(ptr, ptr)
int x_IDirectDrawPalette_GetCaps(struct face *f, uint32_t *to) {
    *to = ((struct palette *)behind(f))->caps;
    return OK;
}
//= i32 IDirectDrawPalette_GetEntries(ptr, i32, i32, i32, ptr)
int x_IDirectDrawPalette_GetEntries(struct face *f, uint32_t flags, uint32_t from, uint32_t count, uint32_t *to) {
    struct palette *p = behind(f);
    if (from > 256 || count > 256 - from) return INVALID;
    memcpy(to, p->entries + from, 4 * count);
    return OK;
}
static struct surface *primary_with(const struct palette *p);
//= i32 IDirectDrawPalette_SetEntries(ptr, i32, i32, i32, ptr)
int x_IDirectDrawPalette_SetEntries(struct face *f, uint32_t flags, uint32_t from, uint32_t count, const uint32_t *entries) {
    struct palette *p = behind(f);
    if (from > 256 || count > 256 - from) return INVALID;
    memcpy(p->entries + from, entries, 4 * count);
    struct surface *s = primary_with(p);
    if (s) show(s);
    return OK;
}
//= i32 IDirectDrawPalette_Initialize(ptr, ptr, i32, ptr)
int x_IDirectDrawPalette_Initialize(struct face *f, void *draw, uint32_t flags, const void *entries) { return 0x88760005; }

// ---- Clippers -------------------------------------------------------------------

static int new_clipper(guest *to) {
    struct clipper *c = new_object(sizeof *c, CLIPPER);
    *to = face_of(&c->o, CLIPPER_FACE);
    return OK;
}
//= i32 DirectDrawCreateClipper(i32, ptr, ptr)
int x_DirectDrawCreateClipper(uint32_t flags, guest *to, void *outer) { return new_clipper(to); }
//= i32 IDirectDrawClipper_GetClipList(ptr, ptr, ptr, ptr)
int x_IDirectDrawClipper_GetClipList(struct face *f, const rect *within, uint8_t *to, uint32_t *size) {
    struct clipper *c = behind(f);
    if (!size) return INVALID;
    if (!c->window && c->region) {
        if (to && *size >= c->region_size) memcpy(to, c->region, c->region_size);
        *size = c->region_size;
        return OK;
    }
    if (!c->window) return 0x887600cd;   // no clip list
    rect r;
    point at = {0, 0};
    w_GetClientRect(c->window, &r);
    w_ClientToScreen(c->window, &at);
    r.left += at.x, r.right += at.x, r.top += at.y, r.bottom += at.y;
    if (!to) {
        *size = 48;
        return OK;
    }
    if (*size < 48) return 0x88760236;   // region too small
    // RGNDATA of one rectangle.
    uint32_t header[4] = {32, 1, 1, 16};
    memcpy(to, header, 16);
    memcpy(to + 16, &r, 16);
    memcpy(to + 32, &r, 16);
    *size = 48;
    return OK;
}
//= i32 IDirectDrawClipper_GetHWnd(ptr, ptr)
int x_IDirectDrawClipper_GetHWnd(struct face *f, guest *to) {
    *to = ((struct clipper *)behind(f))->window;
    return OK;
}
//= i32 IDirectDrawClipper_Initialize(ptr, ptr, i32)
int x_IDirectDrawClipper_Initialize(struct face *f, void *draw, uint32_t flags) { return 0x88760005; }
//= i32 IDirectDrawClipper_IsClipListChanged(ptr, ptr)
int x_IDirectDrawClipper_IsClipListChanged(struct face *f, uint32_t *to) {
    *to = 0;
    return OK;
}
//= i32 IDirectDrawClipper_SetClipList(ptr, ptr, i32)
int x_IDirectDrawClipper_SetClipList(struct face *f, const uint32_t *from, uint32_t flags) {
    struct clipper *c = behind(f);
    guest_free(c->region);
    c->region = NULL, c->region_size = 0;
    if (from) {
        c->region_size = 32 + 16 * from[2];
        c->region = guest_malloc(c->region_size);
        memcpy(c->region, from, c->region_size);
    }
    return OK;
}
//= i32 IDirectDrawClipper_SetHWnd(ptr, i32, i64)
int x_IDirectDrawClipper_SetHWnd(struct face *f, uint32_t flags, guest window) {
    ((struct clipper *)behind(f))->window = window;
    return OK;
}

// ---- DirectDraw -----------------------------------------------------------------

static struct draw *all_draws[8];
static struct surface *primary_with(const struct palette *p) {
    for (int i = 0; i < 8; i++)
        if (all_draws[i] && all_draws[i]->primary && all_draws[i]->primary->palette == p) return all_draws[i]->primary;
    return NULL;
}
static int create(int face, guest *to) {
    if (!mode.set) desktop();
    struct draw *d = draw_new();
    for (int i = 0; i < 8; i++)
        if (!all_draws[i]) {
            all_draws[i] = d;
            break;
        }
    *to = face_of(&d->o, face);
    return OK;
}
static void forget(const struct draw *d) {
    for (int i = 0; i < 8; i++)
        if (all_draws[i] == d) all_draws[i] = NULL;
}
//= i32 DirectDrawCreate(ptr, ptr, ptr)
int x_DirectDrawCreate(const void *which, guest *to, void *outer) { return create(DRAW1, to); }
//= i32 DirectDrawCreateEx(ptr, ptr, ptr, ptr)
int x_DirectDrawCreateEx(const void *which, guest *to, const void *iid, void *outer) { return create(DRAW7, to); }
// For CoCreateInstance: of DirectDraw, or else of a clipper.
int bl_ddraw_instance(const uint32_t *class, const uint32_t *iid, guest *to) {
    guest made;
    if (class[0] == 0x593817a0) new_clipper(&made);
    else create(DRAW1, &made);
    struct face *f = H(made);
    int result = query(behind(f), iid, to);
    release(behind(f));
    return result;
}

// The one display: its GUID is none, its names these.
static void enumerate_driver(guest callback, guest context, bool wide) {
    static const char *const text[2] = {"Primary Display Driver", "display"};
    guest at[2];
    void *taken[2];
    for (int i = 0; i < 2; i++) {
        size_t n = strlen(text[i]) + 1;
        if (wide) {
            uint16_t *w = guest_calloc(n, 2);
            for (size_t k = 0; k < n; k++) w[k] = text[i][k];
            taken[i] = w;
        } else {
            taken[i] = guest_strdup(text[i]);
        }
        at[i] = bl_guest(taken[i]);
    }
    // The Ex callbacks have a fifth argument, the monitor, which is 0 for this one.
    bl_callback(bl_cpu, callback, 0, at[0], at[1], context);
    for (int i = 0; i < 2; i++) guest_free(taken[i]);
}
//= i32 DirectDrawEnumerateA(i64, i64)
int x_DirectDrawEnumerateA(guest callback, guest context) {
    enumerate_driver(callback, context, false);
    return OK;
}
//= i32 DirectDrawEnumerateW(i64, i64)
int x_DirectDrawEnumerateW(guest callback, guest context) {
    enumerate_driver(callback, context, true);
    return OK;
}
//= i32 DirectDrawEnumerateExA(i64, i64, i32)
int x_DirectDrawEnumerateExA(guest callback, guest context, uint32_t flags) {
    enumerate_driver(callback, context, false);
    return OK;
}
//= i32 DirectDrawEnumerateExW(i64, i64, i32)
int x_DirectDrawEnumerateExW(guest callback, guest context, uint32_t flags) {
    enumerate_driver(callback, context, true);
    return OK;
}

//= i32 IDirectDraw_Compact|IDirectDraw2_Compact|IDirectDraw4_Compact|IDirectDraw7_Compact(ptr) = x_draw_Nothing
//= i32 IDirectDraw_FlipToGDISurface|IDirectDraw2_FlipToGDISurface|IDirectDraw4_FlipToGDISurface|IDirectDraw7_FlipToGDISurface(ptr) = x_draw_Nothing
//= i32 IDirectDraw4_RestoreAllSurfaces|IDirectDraw7_RestoreAllSurfaces(ptr) = x_draw_Nothing
//= i32 IDirectDraw4_TestCooperativeLevel|IDirectDraw7_TestCooperativeLevel(ptr) = x_draw_Nothing
int x_draw_Nothing(struct face *f) { return OK; }
//= i32 IDirectDraw_CreateClipper|IDirectDraw2_CreateClipper|IDirectDraw4_CreateClipper|IDirectDraw7_CreateClipper(ptr, i32, ptr, ptr) = x_draw_CreateClipper
int x_draw_CreateClipper(struct face *f, uint32_t flags, guest *to, void *outer) { return new_clipper(to); }
//= i32 IDirectDraw_CreatePalette|IDirectDraw2_CreatePalette|IDirectDraw4_CreatePalette|IDirectDraw7_CreatePalette(ptr, i32, ptr, ptr, ptr) = x_draw_CreatePalette
int x_draw_CreatePalette(struct face *f, uint32_t flags, const uint32_t *entries, guest *to, void *outer) {
    struct palette *p = palette_new(flags, entries);
    *to = face_of(&p->o, PALETTE_FACE);
    return OK;
}
static int surface_for(int draw) { return draw == DRAW7 ? SURFACE7 : draw == DRAW4 ? SURFACE4 : SURFACE1; }
//= i32 IDirectDraw_CreateSurface|IDirectDraw2_CreateSurface|IDirectDraw4_CreateSurface|IDirectDraw7_CreateSurface(ptr, ptr, ptr, ptr) = x_draw_CreateSurface
int x_draw_CreateSurface(struct face *f, const struct description *what, guest *to, void *outer) {
    struct surface *s;
    *to = 0;
    int result = create_surface(behind(f), what, &s);
    if (!result) *to = face_of(&s->o, surface_for(draw_face(f)));
    return result;
}
// The copy has the same memory.
//= i32 IDirectDraw_DuplicateSurface|IDirectDraw2_DuplicateSurface|IDirectDraw4_DuplicateSurface|IDirectDraw7_DuplicateSurface(ptr, ptr, ptr) = x_draw_DuplicateSurface
int x_draw_DuplicateSurface(struct face *f, struct face *from, guest *to) {
    struct surface *s = behind(from);
    struct surface *c = surface_new(behind(f), s->width, s->height, &s->format, s->caps);
    if (!c) return NOMEMORY;
    guest_release(c->bits);
    c->bits = s->bits, c->own_bits = false, c->pitch = s->pitch;
    memcpy(c->keys, s->keys, sizeof c->keys);
    c->keyed = s->keyed;
    *to = face_of(&c->o, surface_face(from));
    return OK;
}

// ---- The display ----------------------------------------------------------------

static const uint16_t sizes[][2] = {{640, 480}, {800, 600}, {1024, 768}, {1152, 864}, {1280, 720}, {1280, 960},
    {1280, 1024}, {1600, 1200}, {1920, 1080}};
static void describe_mode(struct description *to, uint32_t size, uint32_t width, uint32_t height, uint32_t bits, uint32_t refresh) {
    memset(to, 0, size);
    to->size = size;
    to->flags = 2 | 4 | 8 | 0x1000 | 0x40000;
    to->width = width, to->height = height, to->mipmaps = refresh;
    to->format = format_of(bits);
    to->pitch = pitch_of(&to->format, width);
}
//= i32 IDirectDraw_EnumDisplayModes|IDirectDraw2_EnumDisplayModes|IDirectDraw4_EnumDisplayModes|IDirectDraw7_EnumDisplayModes(ptr, i32, ptr, i64, i64) = x_draw_EnumDisplayModes
int x_draw_EnumDisplayModes(struct face *f, uint32_t flags, const struct description *like, guest context, guest callback) {
    uint32_t size = draw_face(f) >= DRAW4 ? DESC2 : DESC1;
    struct description *d = guest_calloc(1, DESC2);
    for (size_t i = 0; i < sizeof sizes / sizeof *sizes; i++)
        for (uint32_t bits = 8; bits <= 32; bits += bits == 8 ? 8 : 16) {
            uint32_t width = sizes[i][0], height = sizes[i][1];
            if (like) {
                if (like->flags & 4 && like->width != width) continue;
                if (like->flags & 2 && like->height != height) continue;
                if (like->flags & 0x1000 && like->format.bits != bits) continue;
            }
            describe_mode(d, size, width, height, bits, 60);
            if (!(uint32_t)bl_callback(bl_cpu, callback, bl_guest(d), context, 0, 0)) goto done;
        }
done:
    guest_free(d);
    return OK;
}
//= i32 IDirectDraw_EnumSurfaces|IDirectDraw2_EnumSurfaces|IDirectDraw4_EnumSurfaces|IDirectDraw7_EnumSurfaces(ptr, i32, ptr, i64, i64) = x_draw_EnumSurfaces
int x_draw_EnumSurfaces(struct face *f, uint32_t flags, const struct description *like, guest context, guest callback) {
    struct draw *d = behind(f);
    // Those that exist; what could be made is not listed.
    if (flags & 8 || !(flags & 2)) {
        struct surface *all[64];
        int n = 0;
        for (struct surface *s = d->surfaces; s && n < 64; s = s->next) all[n++] = s;
        for (int i = 0; i < n; i++) enumerate_one(all[i], surface_for(draw_face(f)), callback, context);
    }
    return OK;
}
// DDCAPS
static void capabilities(uint32_t *to) {
    uint32_t size = to[0];
    if (size < 8 || size > 512) return;
    uint32_t c[128] = {size};
    // 3D; blit, stretch, video formats, color fill, color key, depth fill;
    // overlays, stretched and of video formats.
    c[1] = 0x00000001 | 0x00000040 | 0x00000200 | 0x00000100 | 0x04000000 | 0x00400000 | 0x80000000 | 0x00000800 | 0x00002000 | 0x00004000;
    c[2] = 0x00080000;           // works in a window
    c[3] = 0x00000001 | 0x00000200 | 0x00000010 | 0x00002000;   // color keys for blits and overlays
    c[1] |= 0x00800000, c[5] = 0x3ff;   // alpha, of every kind, at any depth
    for (int i = 8; i < 14; i++) c[i] = 0x7800;
    c[17] = 32, c[19] = 7, c[34] = 1, c[35] = 20000;   // overlays: how many, and how far stretched
    c[4] = 0x0000ff00;           // stretching and mirroring
    c[6] = 4 | 0x40;             // 8-bit palettes
    c[14] = 0x400 | 0x200 | 0x100;   // depth of 16, 24 and 32 bits
    c[15] = VIDEO_MEMORY, c[16] = VIDEO_MEMORY;
    memcpy(to, c, size);
}
//= i32 IDirectDraw_GetCaps|IDirectDraw2_GetCaps|IDirectDraw4_GetCaps|IDirectDraw7_GetCaps(ptr, ptr, ptr) = x_draw_GetCaps
int x_draw_GetCaps(struct face *f, uint32_t *driver, uint32_t *emulated) {
    if (driver) capabilities(driver);
    if (emulated) capabilities(emulated);
    return OK;
}
//= i32 IDirectDraw_GetDisplayMode|IDirectDraw2_GetDisplayMode|IDirectDraw4_GetDisplayMode|IDirectDraw7_GetDisplayMode(ptr, ptr) = x_draw_GetDisplayMode
int x_draw_GetDisplayMode(struct face *f, struct description *to) {
    describe_mode(to, draw_face(f) >= DRAW4 ? DESC2 : DESC1, mode.width, mode.height, mode.bits, mode.refresh);
    return OK;
}
//= i32 IDirectDraw_GetFourCCCodes|IDirectDraw2_GetFourCCCodes|IDirectDraw4_GetFourCCCodes|IDirectDraw7_GetFourCCCodes(ptr, ptr, ptr) = x_draw_GetFourCCCodes
int x_draw_GetFourCCCodes(struct face *f, uint32_t *count, uint32_t *to) {
    static const uint32_t codes[] = {0x31545844, 0x33545844, 0x35545844, YUY2, UYVY, YVYU, YV12};
    if (to)
        for (uint32_t i = 0; i < 7 && i < *count; i++) to[i] = codes[i];
    *count = 7;
    return OK;
}
//= i32 IDirectDraw_GetGDISurface|IDirectDraw2_GetGDISurface|IDirectDraw4_GetGDISurface|IDirectDraw7_GetGDISurface(ptr, ptr) = x_draw_GetGDISurface
int x_draw_GetGDISurface(struct face *f, guest *to) {
    struct draw *d = behind(f);
    *to = 0;
    if (!d->primary) return NOTFOUND;
    d->primary->o.refs++;
    *to = face_of(&d->primary->o, surface_for(draw_face(f)));
    return OK;
}
//= i32 IDirectDraw_GetMonitorFrequency|IDirectDraw2_GetMonitorFrequency|IDirectDraw4_GetMonitorFrequency|IDirectDraw7_GetMonitorFrequency(ptr, ptr) = x_draw_GetMonitorFrequency
int x_draw_GetMonitorFrequency(struct face *f, uint32_t *to) {
    *to = mode.refresh;
    return OK;
}
// Where the beam would be, going by the clock.
static uint32_t line(void) { return (uint32_t)(clock_gettime_nsec_np(CLOCK_MONOTONIC) % 16666667 * (mode.height + 45) / 16666667); }
//= i32 IDirectDraw_GetScanLine|IDirectDraw2_GetScanLine|IDirectDraw4_GetScanLine|IDirectDraw7_GetScanLine(ptr, ptr) = x_draw_GetScanLine
int x_draw_GetScanLine(struct face *f, uint32_t *to) {
    *to = line();
    return *to < mode.height ? OK : 0x88760219;   // in the vertical blank
}
//= i32 IDirectDraw_GetVerticalBlankStatus|IDirectDraw2_GetVerticalBlankStatus|IDirectDraw4_GetVerticalBlankStatus|IDirectDraw7_GetVerticalBlankStatus(ptr, ptr) = x_draw_GetVerticalBlankStatus
int x_draw_GetVerticalBlankStatus(struct face *f, uint32_t *to) {
    *to = line() >= mode.height;
    return OK;
}
//= i32 IDirectDraw_Initialize|IDirectDraw2_Initialize|IDirectDraw4_Initialize|IDirectDraw7_Initialize(ptr, ptr) = x_draw_Initialize
int x_draw_Initialize(struct face *f, const void *which) { return 0x88760005; }
//= i32 IDirectDraw_RestoreDisplayMode|IDirectDraw2_RestoreDisplayMode|IDirectDraw4_RestoreDisplayMode|IDirectDraw7_RestoreDisplayMode(ptr) = x_draw_RestoreDisplayMode
int x_draw_RestoreDisplayMode(struct face *f) {
    desktop();
    return OK;
}
static void fit(const struct draw *d) {
    if (!d->window || !(d->level & 0x10) || !mode.set) return;
    w_fill_screen(d->window, mode.width, mode.height);
}
//= i32 IDirectDraw_SetCooperativeLevel|IDirectDraw2_SetCooperativeLevel|IDirectDraw4_SetCooperativeLevel|IDirectDraw7_SetCooperativeLevel(ptr, i64, i32) = x_draw_SetCooperativeLevel
int x_draw_SetCooperativeLevel(struct face *f, guest window, uint32_t level) {
    struct draw *d = behind(f);
    d->window = window, d->level = level;
    fit(d);
    return OK;
}
static int set_mode(struct face *f, uint32_t width, uint32_t height, uint32_t bits, uint32_t refresh) {
    if (!width || !height || (bits != 8 && bits != 15 && bits != 16 && bits != 24 && bits != 32)) return 0x88760078;   // invalid mode
    mode.width = width, mode.height = height, mode.bits = bits, mode.refresh = refresh ? refresh : 60, mode.set = true;
    fit(behind(f));
    return OK;
}
//= i32 IDirectDraw_SetDisplayMode(ptr, i32, i32, i32)
int x_IDirectDraw_SetDisplayMode(struct face *f, uint32_t width, uint32_t height, uint32_t bits) { return set_mode(f, width, height, bits, 0); }
//= i32 IDirectDraw2_SetDisplayMode|IDirectDraw4_SetDisplayMode|IDirectDraw7_SetDisplayMode(ptr, i32, i32, i32, i32, i32) = x_draw_SetDisplayMode
int x_draw_SetDisplayMode(struct face *f, uint32_t width, uint32_t height, uint32_t bits, uint32_t refresh, uint32_t flags) {
    return set_mode(f, width, height, bits, refresh);
}
//= i32 IDirectDraw_WaitForVerticalBlank|IDirectDraw2_WaitForVerticalBlank|IDirectDraw4_WaitForVerticalBlank|IDirectDraw7_WaitForVerticalBlank(ptr, i32, i64) = x_draw_WaitForVerticalBlank
int x_draw_WaitForVerticalBlank(struct face *f, uint32_t flags, int64_t event) {
    uint64_t into_frame = clock_gettime_nsec_np(CLOCK_MONOTONIC) % 16666667;
    struct timespec t = {0, (long)(16666667 - into_frame)};
    nanosleep(&t, NULL);
    return OK;
}
//= i32 IDirectDraw2_GetAvailableVidMem|IDirectDraw4_GetAvailableVidMem|IDirectDraw7_GetAvailableVidMem(ptr, ptr, ptr, ptr) = x_draw_GetAvailableVidMem
int x_draw_GetAvailableVidMem(struct face *f, const void *caps, uint32_t *total, uint32_t *free_memory) {
    struct draw *d = behind(f);
    uint32_t used = 0;
    for (struct surface *s = d->surfaces; s; s = s->next)
        if (s->caps & VIDEOMEMORY) used += s->size;
    if (total) *total = VIDEO_MEMORY;
    if (free_memory) *free_memory = used < VIDEO_MEMORY ? VIDEO_MEMORY - used : 0;
    return OK;
}
//= i32 IDirectDraw4_GetSurfaceFromDC|IDirectDraw7_GetSurfaceFromDC(ptr, i32, ptr) = x_draw_GetSurfaceFromDC
int x_draw_GetSurfaceFromDC(struct face *f, uint32_t dc, guest *to) {
    struct draw *d = behind(f);
    *to = 0;
    for (struct surface *s = d->surfaces; s; s = s->next)
        if (s->dc && (uint32_t)s->dc == dc) {
            s->o.refs++;
            *to = face_of(&s->o, surface_for(draw_face(f)));
            return OK;
        }
    return NOTFOUND;
}
// DDDEVICEIDENTIFIER2 without its last field, which only the version of 7 has.
//= i32 IDirectDraw4_GetDeviceIdentifier(ptr, ptr, i32)
int x_IDirectDraw4_GetDeviceIdentifier(struct face *f, uint8_t *to, uint32_t flags) {
    memset(to, 0, 1064);
    strcpy((char *)to, "display");
    strcpy((char *)to + 512, "Primary Display Driver");
    return OK;
}
//= i32 IDirectDraw7_GetDeviceIdentifier(ptr, ptr, i32)
int x_IDirectDraw7_GetDeviceIdentifier(struct face *f, uint8_t *to, uint32_t flags) {
    x_IDirectDraw4_GetDeviceIdentifier(f, to, flags);
    memset(to + 1064, 0, 4);
    return OK;
}
//= i32 IDirectDraw7_StartModeTest(ptr, ptr, i32, i32)
int x_IDirectDraw7_StartModeTest(struct face *f, const void *modes, uint32_t count, uint32_t flags) { return UNSUPPORTED; }
//= i32 IDirectDraw7_EvaluateMode(ptr, i32, ptr)
int x_IDirectDraw7_EvaluateMode(struct face *f, uint32_t flags, uint32_t *timeout) { return UNSUPPORTED; }

// ---- For Direct3D on these surfaces ----------------------------------------------

void bl_dd_image(void *surface, struct dd_image *to) {
    struct surface *s = surface;
    const struct format *f = &s->format;
    *to = (struct dd_image){s->width, s->height, s->pitch, s->caps, s->uniqueness, f->flags, f->fourcc, f->bits,
        f->red, f->green, f->blue, f->alpha, s->bits, s->palette ? s->palette->entries : NULL,
        {s->keys[3][0], s->keys[3][1]}, (s->keyed & 8) != 0};
}
void *bl_dd_surface(uint32_t face) { return face ? behind(H(face)) : NULL; }
void *bl_dd_attached(void *surface, uint32_t caps) {
    struct surface *s = surface;
    for (int i = 0; i < 8; i++)
        if (s->attached[i] && s->attached[i]->caps & caps
            && !(caps & MIPMAP && (s->attached[i]->caps2 ^ s->caps2) & CUBE_FACES))
            return s->attached[i];
    return NULL;
}
// The top of a face of the cube map that a surface is the first face of.
void *bl_dd_face(void *surface, int number) {
    struct surface *s = surface;
    uint32_t face = 0x400u << number;
    if (!(s->caps2 & CUBEMAP)) return NULL;
    if (s->caps2 & face) return s;
    for (int i = 0; i < 8; i++)
        if (s->attached[i] && s->attached[i]->caps2 & face && s->attached[i]->width == s->width) return s->attached[i];
    return NULL;
}
void bl_dd_hold(void *surface) { ((struct surface *)surface)->o.refs++; }
void bl_dd_release(void *surface) { release(&((struct surface *)surface)->o); }
void bl_dd_wrote(void *surface) { changed(surface); }
void **bl_dd_slot(void *surface) { return &((struct surface *)surface)->d3d; }
int bl_dd_query(void *object, const uint32_t *iid, guest *to) { return query(object, iid, to); }
void bl_dd_reference(void *object, int by) {
    if (by > 0) ((struct object *)object)->refs++;
    else release(object);
}
