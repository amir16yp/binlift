// What the 32-bit parts share. Guest memory is a window of 4 GB of the
// process, aligned to its size: a guest address is the low half of the host
// address. All that the program can be given must be inside.
#pragma once
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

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
