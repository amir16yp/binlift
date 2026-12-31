// What the parts of the Windows functions in C share.
#pragma once
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef uint16_t utf16;
typedef uint64_t handle;
typedef struct { int left, top, right, bottom; } rect;
typedef struct { int x, y; } point;

// A pointer, or a number as large as one, as the program's memory holds it.
#ifdef BL32
typedef uint32_t stored;
extern uint32_t bl_guest_of(const void *) __asm("_bl32.guest");
static inline stored as_stored(const void *p) { return bl_guest_of(p); }
static inline void *unstored(stored v) { return v < 0x10000 ? (void *)(uintptr_t)v : (void *)(0x10000000000ull | v); }
#else
typedef uint64_t stored;
static inline stored as_stored(const void *p) { return (uint64_t)p; }
static inline void *unstored(stored v) { return (void *)v; }
#endif

// ---- The core --------------------------------------------------------------

// Address and size of the program's image.
extern const uint64_t bl_image[3] __asm("_bl.image");
// The CPU state of this thread, and calling the program with it.
extern _Thread_local void *bl_cpu __asm("_bl.cpu");
extern uint64_t bl_callback(void *cpu, uint64_t f, uint64_t a, uint64_t b, uint64_t c, uint64_t d) __asm("_bl.callback");
// Let other threads run while this one waits.
extern void bl_leave(void) __asm("_bl.leave");
extern void bl_enter(void) __asm("_bl.enter");
extern void bl_error(int) __asm("_bl.error");
extern size_t bl_wcslen(const utf16 *) __asm("_bl.wcslen");
// New copies in the other encoding.
extern utf16 *bl_widen(const char *) __asm("_bl.widen");
extern char *bl_narrow(const utf16 *) __asm("_bl.narrow");
extern size_t bl_to_utf8(const utf16 *, size_t, char *, size_t) __asm("_bl.to_utf8");
extern utf16 text_upper(utf16) __asm("_text.upper_unit");
extern utf16 text_lower(utf16) __asm("_text.lower_unit");

// A Windows path as one of macOS, and the other way round; both are new.
extern char *bl_path(const char *) __asm("_bl.path");
extern char *bl_windows_path(const char *) __asm("_bl.windows_path");
// Copy to the program's buffer of `room` characters; the length.
extern int bl_give(const char *, void *to, int room, bool wide) __asm("_bl.give");
// The last error, from errno.
extern void bl_fail(void) __asm("_bl.fail");

static inline char *unix_path(const utf16 *w) {
    char *s = bl_narrow(w), *p = bl_path(s);
    free(s);
    return p;
}

static inline uint64_t call(uint64_t f, uint64_t a, uint64_t b, uint64_t c, uint64_t d) {
    return bl_callback(bl_cpu, f, a, b, c, d);
}

// ---- Resources -------------------------------------------------------------

void *w_FindResourceExW(void *module, const utf16 *type, const utf16 *name, uint16_t language);
void *w_LoadResource(void *module, const void *found);
uint32_t w_SizeofResource(void *module, const void *found);

// ---- Drawing ---------------------------------------------------------------

#ifdef __OBJC__
#import <Cocoa/Cocoa.h>
#import <QuartzCore/QuartzCore.h>

enum { BITMAP = 1, BRUSH, PEN, FONT, REGION, DC, ICON, MENU, WINDOW, CURSOR, PALETTE };

// Handles are small numbers, like those of Windows.
handle new_handle(int kind, void *object);
void *object_of(handle h, int kind);
int kind_of(handle h);
void *drop_handle(handle h);

// Pixels are blue, green, red, alpha, with the colours multiplied by it.
struct bitmap {
    int width, height, stride, depth;
    bool bottom_up, owned;
    uint8_t *bits;
    // The colours of one with less than 16 bits a pixel, as in a DIB; whether
    // one of 16 has 6 bits of green.
    uint32_t *palette;
    bool green6;
};
struct dc {
    struct bitmap *bitmap;
    CGContextRef cg;
    handle self, bitmap_handle, brush, pen, font, window;
    // Where the window is in the bitmap, and its visible part.
    point origin;
    rect limits;
    bool clipped;
    rect clip;
    // What a clip that is not one rectangle is made of; `clip` is around them.
    int clip_count;
    rect *clip_parts;
    point viewport;
    uint32_t text, back;
    int mode, color_space;
    // What a program sets and may ask for again.
    point window_origin, viewport_origin, pen_at;
    uint32_t align, brush_color, pen_color;
    int stretch, rop, fill, gap;
    handle palette;
    // The path that is being or has been recorded, and the one that clips.
    CGMutablePathRef path, clip_path;
    bool recording, clockwise;
    float miter;
    CGAffineTransform world;
};
struct bitmap *new_bitmap(int width, int height, void *bits, int stride, bool bottom_up);
void free_bitmap(struct bitmap *);
// A context for a bitmap, with y pointing down.
CGContextRef bitmap_context(struct bitmap *);
// A context of its own that draws where a device context does.
CGContextRef independent_context(struct dc *);
handle new_dc(struct bitmap *, point origin, rect limits, handle window);
void delete_dc(handle);
CTFontRef make_font(const utf16 *face, int height, int weight, bool italic);
// What a handle of a font is, and the LOGFONTW it was made of.
struct font { CTFontRef font; uint8_t description[92]; };
// The scale of the main screen: the pixels per point.
double screen_scale(void);
extern int bl_mode_width, bl_mode_height;
#endif

// For 32-bit programs, what is allocated here may be given to the program, so
// it has to be where the program can reach.
#ifdef BL32
#include <sys/mman.h>
#include <unistd.h>
#include "guest.h"
#define malloc(n) guest_malloc(n)
#define calloc(n, m) guest_calloc(n, m)
#define realloc(p, n) guest_realloc(p, n)
#define free(p) guest_free(p)
#define strdup(s) guest_strdup(s)
#endif
