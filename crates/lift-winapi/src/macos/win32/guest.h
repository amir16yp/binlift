// What the 32-bit parts share. Guest memory is a window of 4 GB of the
// process, aligned to its size: a guest address is the low half of the host
// address. All that the program can be given must be inside.
#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifndef BL64
#define GUEST_BASE 0x10000000000ull
typedef uint32_t guest;

// Addresses below 0x10000 are numbers, such as identifiers of resources.
static inline void *H(guest a) { return a < 0x10000 ? (void *)(uintptr_t)a : (void *)(GUEST_BASE | a); }
extern guest bl_guest(const void *) __asm("_bl32.guest");

// Memory inside the window, in place of the C library's.
extern void *guest_malloc(size_t) __asm("_bl32.malloc");
extern void *guest_calloc(size_t, size_t) __asm("_bl32.calloc");
extern void *guest_realloc(void *, size_t) __asm("_bl32.realloc");
extern void guest_free(void *) __asm("_bl32.free");
extern char *guest_strdup(const char *) __asm("_bl32.strdup");
extern size_t guest_size(const void *) __asm("_bl32.size");
extern void *guest_mmap(void *, size_t, int, int, int, long long) __asm("_bl32.mmap");
extern int guest_munmap(void *, size_t) __asm("_bl32.munmap");
// Whole pages, at `at` if not 0, or NULL.
extern void *guest_pages(guest at, size_t) __asm("_bl32.pages");
extern int guest_release(void *) __asm("_bl32.release");
extern int guest_region(guest, guest *base, size_t *size) __asm("_bl32.region");

// The thread block of this thread.
extern _Thread_local uint8_t *bl_teb __asm("_bl32.teb");
// A function of the replaced ones by name, as the program may call it, or 0.
extern guest bl_named(const char *) __asm("_bl32.named");
// Start a thread of the program; the handle is made by the caller.
extern void *bl_thread_start(uint32_t id, size_t stack) __asm("_bl32.thread_start");
extern void bl_thread_end(void *cpu) __asm("_bl32.thread_end");
extern uint32_t bl_new_id(void) __asm("_bl.new_id");
extern void bl_changed_wait(int64_t milliseconds) __asm("_bl32.wait");
extern void bl_changed_signal(void) __asm("_bl32.signal");
extern int bl_argc __asm("_bl.argc");
extern char **bl_argv __asm("_bl.argv");
// A variable of a system library that the program imports.
struct variable { uint32_t size, address; };
// The DLLs that came with the program, by handle; see core.c.
extern uint32_t bl_module_find(const char *) __asm("_bl32.module_find");
extern uint32_t bl_module_open(const char *) __asm("_bl32.module_open");
extern int bl_module_close(uint32_t) __asm("_bl32.module_close");
extern uint32_t bl_module_export(uint32_t, const char *) __asm("_bl32.module_export");
extern const char *bl_module_name(uint32_t) __asm("_bl32.module_name");

#else
// DirectX and the sound also serve 64-bit programs, which are built with BL64:
// their addresses are the process's own, and these stand for the above.
#include <malloc/malloc.h>
#include <stdlib.h>
#include <string.h>
typedef uint64_t guest;
static inline void *H(guest a) { return (void *)a; }
static inline guest bl_guest(const void *p) { return (guest)p; }
#define guest_malloc(n) malloc(n)
#define guest_calloc(n, m) calloc(n, m)
#define guest_realloc(p, n) realloc(p, n)
#define guest_free(p) free((void *)(p))
#define guest_strdup(s) strdup(s)
#define guest_size(p) malloc_size(p)
// Whole pages, at `at` if not 0, or NULL.
extern void *guest_pages(guest at, size_t) __asm("_bl64.pages");
extern int guest_release(void *) __asm("_bl64.release");
extern guest bl_named(const char *) __asm("_bl64.named");
extern void *bl_thread_start(uint32_t id, size_t stack) __asm("_bl.thread_start");
extern uint32_t bl_new_id(void) __asm("_bl.new_id");
#endif

// What DirectDraw (ddraw.m) and Direct3D on its surfaces (d3dim.m) share.
struct dd_image {
    uint32_t width, height, pitch, caps, serial;
    // DDPIXELFORMAT
    uint32_t flags, fourcc, bits, red, green, blue, alpha;
    uint8_t *bytes;
    const uint32_t *palette;        // 256 entries of red, green and blue, or none
    uint32_t key[2];
    int keyed;                      // whether it has a source color key
};
void bl_dd_image(void *surface, struct dd_image *to);
void *bl_dd_face(void *surface, int number);     // of a cube map, or none
// What may be done to a thread from outside it. Guest code runs in one thread at
// a time, so a thread is stopped by not letting it take its turn.
struct bl_control { int suspended; bool killed; };
extern _Thread_local struct bl_control *bl_control;
extern void (*bl_die_here)(void);
void *bl_dd_surface(uint32_t face);             // the surface behind an interface
void *bl_dd_attached(void *surface, uint32_t caps);
void bl_dd_hold(void *surface);
void bl_dd_release(void *surface);
void bl_dd_wrote(void *surface);                // its memory was written
void **bl_dd_slot(void *surface);               // for Direct3D to keep its own
int bl_dd_query(void *object, const uint32_t *iid, guest *to);
void bl_dd_reference(void *object, int by);
// Before the memory of a surface is read or written.
void bl_d3d_sync(void *surface, int writes);
void bl_d3d_gone(void *surface);
void bl_d3d_fill_depth(void *surface, uint32_t value);
// An interface of Direct3D asked of DirectDraw or of a surface of its own.
int bl_d3d_query(void *object, int is_surface, const uint32_t *iid, guest *to);
uint64_t bl_callback6(void *cpu, uint64_t f, uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e, uint64_t g);
