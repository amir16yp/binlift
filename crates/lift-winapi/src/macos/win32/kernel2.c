// More of kernel32 for 32-bit programs: global and local memory, the file
// functions of old, settings files, and the rest of what stands by itself.
#include <ctype.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <unistd.h>
#include <copyfile.h>
#include "guest.h"

typedef uint16_t utf16;
extern void bl_error(int) __asm("_bl.error");
extern void bl_fail(void) __asm("_bl.fail");
extern char *bl_path(const char *) __asm("_bl.path");
extern char *bl_narrow(const utf16 *) __asm("_bl.narrow");
extern utf16 *bl_widen(const char *) __asm("_bl.widen");
extern size_t bl_wcslen(const utf16 *) __asm("_bl.wcslen");

// ---- Global and local memory --------------------------------------------------
//
// A handle is the address of the memory itself, so locking does nothing.

//= ptr LocalAlloc(i32, i32)
void *x_LocalAlloc(uint32_t flags, uint32_t size) { return flags & 0x40 ? guest_calloc(1, size) : guest_malloc(size); }
//= ptr GlobalFree|LocalFree(ptr)
void *x_GlobalFree(void *p) {
    guest_free(p);
    return NULL;
}
void *x_LocalFree(void *p) { return x_GlobalFree(p); }
//= ptr GlobalLock|LocalLock|GlobalHandle|LocalHandle(ptr)
void *x_GlobalLock(void *p) { return p; }
void *x_LocalLock(void *p) { return p; }
void *x_GlobalHandle(void *p) { return p; }
void *x_LocalHandle(void *p) { return p; }
//= i32 GlobalUnlock|LocalUnlock(ptr)
int x_GlobalUnlock(void *p) { return 0; }
int x_LocalUnlock(void *p) { return 0; }
//= i32 GlobalSize|LocalSize(ptr)
int x_GlobalSize(void *p) { return p ? guest_size(p) : 0; }
int x_LocalSize(void *p) { return x_GlobalSize(p); }
//= i32 GlobalFlags|LocalFlags(ptr) => 0
//= ptr GlobalReAlloc|LocalReAlloc(ptr, i32, i32)
void *x_GlobalReAlloc(void *p, uint32_t size, uint32_t flags) {
    // Only the attributes of the block are to change.
    if (flags & 0x80) return p;
    size_t old = p ? guest_size(p) : 0;
    uint8_t *n = guest_realloc(p, size);
    if (n && flags & 0x40 && size > old) memset(n + old, 0, size - old);
    return n;
}
void *x_LocalReAlloc(void *p, uint32_t size, uint32_t flags) { return x_GlobalReAlloc(p, size, flags); }

// ---- Strings ------------------------------------------------------------------

//= ptr lstrcpyA|lstrcpy(ptr, ptr)
char *x_lstrcpyA(char *to, const char *from) { return to && from ? memmove(to, from, strlen(from) + 1) : NULL; }
char *x_lstrcpy(char *to, const char *from) { return x_lstrcpyA(to, from); }
//= ptr lstrcatA(ptr, ptr)
char *x_lstrcatA(char *to, const char *from) { return to && from ? strcat(to, from) : NULL; }
//= i32 lstrcmpA(ptr, ptr)
int x_lstrcmpA(const char *a, const char *b) {
    int r = strcmp(a ? a : "", b ? b : "");
    return r < 0 ? -1 : r > 0;
}
//= i32 lstrlenW(ptr)
int x_lstrlenW(const utf16 *s) { return s ? bl_wcslen(s) : 0; }
//= ptr lstrcpyW(ptr, ptr)
utf16 *x_lstrcpyW(utf16 *to, const utf16 *from) { return memmove(to, from, 2 * bl_wcslen(from) + 2); }
//= ptr lstrcatW(ptr, ptr)
utf16 *x_lstrcatW(utf16 *to, const utf16 *from) {
    x_lstrcpyW(to + bl_wcslen(to), from);
    return to;
}
//= i32 MulDiv(i32, i32, i32)
int x_MulDiv(int a, int b, int c) {
    if (!c) return -1;
    int64_t n = (int64_t)a * b, half = (c < 0 ? -(int64_t)c : c) / 2;
    return (n + ((n < 0) == (c < 0) ? (c < 0 ? -half : half) : (c < 0 ? half : -half))) / c;
}

// ---- Files and drives ---------------------------------------------------------

//= i32 RemoveDirectoryA(path)
int x_RemoveDirectoryA(const char *path) {
    if (!rmdir(path)) return 1;
    bl_fail();
    return 0;
}
//= i32 CopyFileA(path, path, i32)
int x_CopyFileA(const char *from, const char *to, int keep) {
    if (keep && !access(to, F_OK)) {
        bl_error(80);
        return 0;
    }
    if (!copyfile(from, to, NULL, COPYFILE_ALL)) return 1;
    bl_fail();
    return 0;
}
//= i32 GetDriveTypeA(ptr) => 3
//= i32 GetLogicalDrives() => 4

// ---- Odds and ends ------------------------------------------------------------

//= void OutputDebugStringA(ptr)
void x_OutputDebugStringA(const char *s) {
    if (getenv("BINLIFT_DEBUG_STRINGS")) fputs(s, stderr);
}
//= i32 IsDebuggerPresent() => 0
//= i64 GetCurrentThread() => -2
//= i32 SetProcessShutdownParameters(i32, i32) => 1
//= i32 SetErrorMode(i32) => 0
//= i32 SetProcessPriorityBoost(i64, i32) => 1
//= i32 SetPriorityClass(i64, i32) => 1
//= i32 GetPriorityClass(i64) => 32
//= i32 GetThreadPriority(i64) => 0
//= i32 DisableThreadLibraryCalls(i64) => 1
//= i32 SwitchToThread() => 0
