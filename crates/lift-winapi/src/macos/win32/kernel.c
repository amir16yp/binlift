// kernel32 for 32-bit programs. The structures here have the layout that such a
// program gives them, with every pointer and handle four bytes.
#include <signal.h>
#include <sys/wait.h>
#include <ctype.h>
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <fnmatch.h>
#include <mach/mach_time.h>
#include <pthread.h>
#include <sys/ioctl.h>
#include <termios.h>
#include <sched.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/stat.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>
#include "guest.h"

typedef uint16_t utf16;
extern void bl_error(int) __asm("_bl.error");
extern void bl_fail(void) __asm("_bl.fail");
extern char *bl_path(const char *) __asm("_bl.path");
extern char *bl_narrow(const utf16 *) __asm("_bl.narrow");
extern utf16 *bl_widen(const char *) __asm("_bl.widen");
extern size_t bl_wcslen(const utf16 *) __asm("_bl.wcslen");
extern size_t bl_to_utf8(const utf16 *, size_t, char *, size_t) __asm("_bl.to_utf8");
extern size_t bl_to_utf16(const char *, size_t, utf16 *, size_t) __asm("_bl.to_utf16");
extern utf16 text_upper(utf16) __asm("_text.upper_unit");
extern utf16 text_lower(utf16) __asm("_text.lower_unit");
extern void bl_count_threads(int) __asm("_bl32.count_threads");
extern uint64_t bl_callback(void *, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t) __asm("_bl.callback");
extern const uint64_t bl_image[3] __asm("_bl.image");
extern _Thread_local void *bl_cpu __asm("_bl.cpu");

#define TEB32(at) (*(uint32_t *)(bl_teb + (at)))
#define ONCE(...) do { static bool said; if (!said) said = true, fprintf(stderr, "binlift: " __VA_ARGS__); } while (0)

// ---- Handles ----------------------------------------------------------------

enum { FILE_ = 1, EVENT, THREAD, FIND, HEAP, MAPPING, MUTEX, SEMAPHORE, PROCESS };
struct object {
    int kind;
    bool signalled, manual, finished;
    struct bl_control control;
    struct posted *posted;
    int descriptor;
    uint32_t id, code, start, parameter;
    DIR *directory;
    char *path, pattern[260];
    // A mapping: its size, its memory once it has been viewed, and who has it.
    size_t size;
    uint8_t *memory;
    int users;
    // Who holds a mutex, and how often; how much of a semaphore is left.
    uint32_t owner;
    int count, most;
};
#define HANDLES 4096
#define FIRST 0x10000000
static struct object objects[HANDLES];
static int new_object(int kind) {
    for (int i = 1; i < HANDLES; i++)
        if (!objects[i].kind) {
            objects[i] = (struct object){.kind = kind, .descriptor = -1};
            return FIRST + i;
        }
    bl_error(4);
    return 0;
}
static struct object *object(int64_t h, int kind) {
    uint64_t i = h - FIRST;
    if (i < HANDLES && objects[i].kind && (!kind || objects[i].kind == kind)) return &objects[i];
    return NULL;
}
// The standard handles are the descriptors themselves, plus one.
static int descriptor(int64_t h) {
    struct object *o = object(h, FILE_);
    if (o) return o->descriptor;
    return h >= 1 && h <= 3 ? (int)h - 1 : -1;
}
static int standard[3] = {1, 2, 3};

//= i64 GetStdHandle(i32)
int64_t x_GetStdHandle(int which) { return which <= -10 && which >= -12 ? standard[-10 - which] : -1; }
//= i32 SetStdHandle(i32, i64)
int x_SetStdHandle(int which, int64_t h) {
    if (which > -10 || which < -12) return 0;
    standard[-10 - which] = h;
    return 1;
}
//= i32 SetHandleCount(i32)
int x_SetHandleCount(int n) { return n; }
//= i32 CloseHandle(i64)
int x_CloseHandle(int64_t h) {
    struct object *o = object(h, 0);
    if (!o) return h >= 1 && h <= 3;
    if (o->kind == FILE_) close(o->descriptor);
    // A mapping that was opened more than once stays for the others, and
    // views of it outlive the handle.
    if (o->kind == MAPPING) {
        if (--o->users > 0) return 1;
        if (o->descriptor >= 0) close(o->descriptor);
        guest_free(o->path);
    }
    // A thread that still runs uses its object; it is not given out again.
    if (o->kind == THREAD && !o->finished) return 1;
    o->kind = 0;
    return 1;
}

// ---- Files ------------------------------------------------------------------

static int64_t open_file(const char *windows, uint32_t access, uint32_t creation) {
    char *path = bl_path(windows);
    int flags = access & 0x40000000 ? (access & 0x80000000 ? O_RDWR : O_WRONLY) : O_RDONLY;
    if (creation == 1) flags |= O_CREAT | O_EXCL;
    else if (creation == 2) flags |= O_CREAT | O_TRUNC;
    else if (creation == 4) flags |= O_CREAT;
    else if (creation == 5) flags |= O_TRUNC;
    bool was = access && !(flags & O_EXCL) && !faccessat(AT_FDCWD, path, F_OK, 0);
    int f = open(path, flags, 0666);
    struct stat s;
    if (f >= 0 && !fstat(f, &s) && S_ISDIR(s.st_mode)) close(f), f = -1, errno = EACCES;
    guest_free(path);
    if (f < 0) {
        bl_fail();
        return -1;
    }
    int h = new_object(FILE_);
    objects[h - FIRST].descriptor = f;
    bl_error(was && (creation == 2 || creation == 4) ? 183 : 0);
    return h;
}
//= i64 CreateFileA(ptr, i32, i32, ptr, i32, i32, i64)
int64_t x_CreateFileA(const char *name, uint32_t access, uint32_t share, void *security, uint32_t creation, uint32_t flags, int64_t like) {
    return open_file(name, access, creation);
}
//= i64 CreateFileW(wstr, i32, i32, ptr, i32, i32, i64)
int64_t x_CreateFileW(const char *name, uint32_t access, uint32_t share, void *security, uint32_t creation, uint32_t flags, int64_t like) {
    return open_file(name, access, creation);
}
// An OVERLAPPED says where to read or write. It is done before the call returns,
// which Windows may do too.
struct overlapped { uint32_t status, count, offset, offset_high, event; };
extern int x_SetEvent(int64_t);
static void completed(struct overlapped *o, uint32_t status, uint32_t count) {
    o->status = status, o->count = count;
    if (o->event) x_SetEvent((int32_t)(o->event & ~1u));
}
static off_t place(const struct overlapped *o) { return (off_t)((uint64_t)o->offset_high << 32 | o->offset); }
//= i32 ReadFile(i64, ptr, i32, ptr, ptr)
int x_ReadFile(int64_t h, void *to, uint32_t n, uint32_t *done, struct overlapped *o) {
    ssize_t got = o ? pread(descriptor(h), to, n, place(o)) : read(descriptor(h), to, n);
    if (done) *done = got < 0 ? 0 : got;
    if (got < 0) {
        bl_fail();
        return 0;
    }
    if (o && !got && n) {
        completed(o, 0xc0000011, 0);
        bl_error(38);   // ERROR_HANDLE_EOF
        return 0;
    }
    if (o) completed(o, 0, got);
    return 1;
}
//= i32 WriteFile(i64, ptr, i32, ptr, ptr)
int x_WriteFile(int64_t h, const void *from, uint32_t n, uint32_t *done, struct overlapped *o) {
    int f = descriptor(h);
    ssize_t total = 0;
    while (total < n) {
        const char *next = (const char *)from + total;
        ssize_t did = o ? pwrite(f, next, n - total, place(o) + total) : write(f, next, n - total);
        if (did <= 0) break;
        total += did;
    }
    if (done) *done = total;
    if (total < n) bl_fail();
    else if (o) completed(o, 0, total);
    return total == n;
}
//= i32 GetOverlappedResult(i64, ptr, ptr, i32)
int x_GetOverlappedResult(int64_t h, const struct overlapped *o, uint32_t *count, int wait) {
    *count = o->count;
    if (!o->status) return 1;
    bl_error(38);
    return 0;
}
//= i32 SetFilePointer(i64, i32, ptr, i32)
int x_SetFilePointer(int64_t h, int32_t low, int32_t *high, int method) {
    int64_t by = high ? (int64_t)((uint64_t)(uint32_t)*high << 32 | (uint32_t)low) : low;
    off_t at = lseek(descriptor(h), by, method);
    if (at < 0) {
        bl_fail();
        return -1;
    }
    if (high) *high = at >> 32;
    bl_error(0);
    return (int)at;
}
//= i32 SetEndOfFile(i64)
int x_SetEndOfFile(int64_t h) {
    int f = descriptor(h);
    return !ftruncate(f, lseek(f, 0, SEEK_CUR));
}
//= i32 FlushFileBuffers(i64)
int x_FlushFileBuffers(int64_t h) { return descriptor(h) >= 0; }
//= i32 GetFileType(i64)
int x_GetFileType(int64_t h) {
    struct stat s;
    if (fstat(descriptor(h), &s)) return 0;
    return S_ISCHR(s.st_mode) ? 2 : S_ISFIFO(s.st_mode) || S_ISSOCK(s.st_mode) ? 3 : 1;
}
//= ok DeleteFileA(path) = x_unlink
int x_unlink(const char *path) { return unlink(path); }
//= i32 CreateDirectoryA(path, ptr)
int x_CreateDirectoryA(const char *path, void *security) {
    if (!mkdir(path, 0777)) return 1;
    bl_fail();
    return 0;
}

struct find_data {
    uint32_t attributes, times[6], size_high, size_low, reserved[2];
    char name[260], alternate[14];
};
static uint64_t filetime(time_t seconds, long nanoseconds) {
    return (seconds + 11644473600ull) * 10000000 + nanoseconds / 100;
}
static bool next_file(struct object *o, struct find_data *to) {
    struct dirent *e;
    while ((e = readdir(o->directory))) {
        if (fnmatch(o->pattern, e->d_name, FNM_CASEFOLD)) continue;
        char path[1100];
        snprintf(path, sizeof path, "%s/%s", o->path, e->d_name);
        struct stat s;
        if (stat(path, &s)) continue;
        memset(to, 0, sizeof *to);
        to->attributes = S_ISDIR(s.st_mode) ? 0x10 : 0x80;
        uint64_t t = filetime(s.st_mtimespec.tv_sec, s.st_mtimespec.tv_nsec);
        for (int i = 0; i < 6; i += 2) to->times[i] = t, to->times[i + 1] = t >> 32;
        to->size_high = (uint64_t)s.st_size >> 32, to->size_low = s.st_size;
        snprintf(to->name, sizeof to->name, "%s", e->d_name);
        return true;
    }
    return false;
}
//= i64 FindFirstFileA(path, ptr)
int64_t x_FindFirstFileA(const char *path, struct find_data *to) {
    char directory[1024];
    const char *slash = strrchr(path, '/'), *pattern = slash ? slash + 1 : path;
    snprintf(directory, sizeof directory, "%.*s", slash ? (int)(slash - path) : 1, slash ? path : ".");
    if (slash == path) strcpy(directory, "/");
    DIR *d = opendir(directory);
    if (!d) {
        bl_fail();
        return -1;
    }
    int h = new_object(FIND);
    struct object *o = &objects[h - FIRST];
    o->directory = d, o->path = guest_strdup(directory);
    // `*.*` is every file.
    snprintf(o->pattern, sizeof o->pattern, "%s", strcmp(pattern, "*.*") ? pattern : "*");
    if (next_file(o, to)) return h;
    closedir(d);
    o->kind = 0;
    bl_error(2);
    return -1;
}
//= i32 FindNextFileA(i64, ptr)
int x_FindNextFileA(int64_t h, struct find_data *to) {
    struct object *o = object(h, FIND);
    if (o && next_file(o, to)) return 1;
    bl_error(18);
    return 0;
}
//= i32 FindClose(i64)
int x_FindClose(int64_t h) {
    struct object *o = object(h, FIND);
    if (!o) return 0;
    closedir(o->directory);
    guest_free(o->path);
    o->kind = 0;
    return 1;
}

// ---- Memory -----------------------------------------------------------------

//= i64 GetProcessHeap()
int64_t x_GetProcessHeap(void) { return FIRST - 1; }
//= i64 HeapCreate(i32, i32, i32)
int64_t x_HeapCreate(uint32_t options, uint32_t initial, uint32_t maximum) { return new_object(HEAP); }
//= i32 HeapDestroy(i64)
int x_HeapDestroy(int64_t heap) { return 1; }
//= ptr HeapAlloc(i64, i32, i32)
void *x_HeapAlloc(int64_t heap, uint32_t flags, uint32_t size) {
    void *p = flags & 8 ? guest_calloc(1, size) : guest_malloc(size);
    return p;
}
//= i32 HeapFree(i64, i32, ptr)
int x_HeapFree(int64_t heap, uint32_t flags, void *p) {
    guest_free(p);
    return 1;
}
//= ptr HeapReAlloc(i64, i32, ptr, i32)
void *x_HeapReAlloc(int64_t heap, uint32_t flags, void *p, uint32_t size) {
    size_t old = guest_size(p);
    if (flags & 0x10) {   // in place only
        if (size > old) return NULL;
        return p;
    }
    uint8_t *n = guest_realloc(p, size);
    if (n && flags & 8 && size > old) memset(n + old, 0, size - old);
    return n;
}
//= i32 HeapSize(i64, i32, ptr)
int x_HeapSize(int64_t heap, uint32_t flags, void *p) { return guest_size(p); }

// Memory is given in regions and is all there from the start.
//= ptr VirtualAlloc(ptr, i32, i32, i32)
void *x_VirtualAlloc(void *at, uint32_t size, uint32_t type, uint32_t protection) {
    guest a = at ? bl_guest(at) : 0, base;
    size_t length;
    if (a && guest_region(a, &base, &length)) {
        // A commit inside what was reserved.
        if (a + (uint64_t)size <= base + length) return H(a & ~0xfffu);
        bl_error(487);
        return NULL;
    }
    void *p = guest_pages(a ? a & ~0xffffu : 0, a ? size + (a & 0xffff) : size);
    if (!p) bl_error(8);
    return p;
}
//= i32 VirtualFree(ptr, i32, i32)
int x_VirtualFree(void *at, uint32_t size, uint32_t type) {
    if (type & 0x4000) {   // decommit: the next commit finds it zeroed
        memset(at, 0, size);
        return 1;
    }
    return guest_release(at);
}
//= i32 VirtualProtect(ptr, i32, i32, ptr)
int x_VirtualProtect(void *at, uint32_t size, uint32_t protection, uint32_t *old) {
    if (old) *old = 4;
    return 1;
}
struct memory_information { uint32_t base, allocation, protection_then, size, state, protection, type; };
//= i32 VirtualQuery(ptr, ptr, i32)
int x_VirtualQuery(void *at, struct memory_information *to, uint32_t room) {
    guest a = bl_guest(at) & ~0xfffu, base;
    size_t length;
    memset(to, 0, sizeof *to);
    to->base = a;
    if (guest_region(a, &base, &length)) {
        to->allocation = base, to->size = base + length - a, to->state = 0x1000, to->protection = to->protection_then = 4;
        to->type = 0x20000;
    } else {
        to->size = 0x10000 - (a & 0xffff), to->state = 0x10000, to->protection = 1;
    }
    return sizeof *to;
}
//= i32 IsBadReadPtr|IsBadWritePtr(ptr, i32)
int x_IsBadReadPtr(void *p, uint32_t size) {
    guest base;
    size_t length;
    return !p || !guest_region(bl_guest(p), &base, &length);
}
int x_IsBadWritePtr(void *p, uint32_t size) { return x_IsBadReadPtr(p, size); }
//= i32 IsBadCodePtr(ptr)
int x_IsBadCodePtr(void *p) { return !p; }
//= void GlobalMemoryStatus(ptr)
void x_GlobalMemoryStatus(uint32_t *to) {
    memcpy(to, (uint32_t[]){32, 25, 0x7fff0000, 0x60000000, 0x7fff0000, 0x60000000, 0x7ffe0000, 0x60000000}, 32);
}

// ---- The process ------------------------------------------------------------

//= void ExitProcess(i32)
void x_ExitProcess(int code) {
    fflush(NULL);
    exit(code);
}
//= i32 TerminateProcess(i64, i32)
int x_TerminateProcess(int64_t process, int code) {
    if (process != -1) {
        struct object *o = object(process, PROCESS);
        return o && !kill(o->id, SIGKILL);
    }
    fflush(NULL);
    _exit(code);
}
//= i64 GetCurrentProcess()
int64_t x_GetCurrentProcess(void) { return -1; }
//= i32 GetCurrentProcessId()
int x_GetCurrentProcessId(void) { return TEB32(0x20); }
//= i32 GetCurrentThreadId()
int x_GetCurrentThreadId(void) { return TEB32(0x24); }
//= i32 GetLastError()
int x_GetLastError(void) { return TEB32(0x34); }
//= void SetLastError(i32)
void x_SetLastError(int code) { bl_error(code); }

static uint32_t unhandled;
//= i32 SetUnhandledExceptionFilter(i32)
int x_SetUnhandledExceptionFilter(uint32_t filter) {
    uint32_t old = unhandled;
    unhandled = filter;
    return old;
}
//= i32 UnhandledExceptionFilter(ptr)
int x_UnhandledExceptionFilter(void *pointers) { return 0; }
//= i32 IsProcessorFeaturePresent(i32)
int x_IsProcessorFeaturePresent(int feature) { return feature == 3 || feature == 6 || feature == 10 || feature == 8; }

static char *module_name(void) { return bl_argv[0]; }
int64_t x_GetModuleHandleA(const char *name);
// The system's own libraries that there is something for.
static const char *const libraries[] = {"kernel32", "user32", "gdi32", "advapi32", "shell32", "d3d8", "dinput8", "dinput", "dsound", "ddraw", "opengl32", "glu32",
    "d3d9",
    "wmvcore", "cabinet",
    "dpnhpast"};   // DirectPlay's, which installers of DirectX are checked for by
#define LIBRARY 0x70000000
static int64_t library(const char *name) {
    const char *file = strrchr(name, '\\');
    file = file ? file + 1 : name;
    size_t n = strcspn(file, ".");
    for (size_t i = 0; i < sizeof libraries / sizeof *libraries; i++)
        if (strlen(libraries[i]) == n && !strncasecmp(file, libraries[i], n)) return LIBRARY + 0x10000 * i;
    return 0;
}
//= i64 GetModuleHandleA(ptr)
int64_t x_GetModuleHandleA(const char *name) {
    if (!name) return bl_guest((void *)bl_image[0]);
    int64_t h = library(name);
    if (!h) h = bl_module_find(name);
    if (!h) bl_error(126);
    return h;
}
//= i64 LoadLibraryA(ptr)
int64_t x_LoadLibraryA(const char *name) {
    if (name && !library(name)) {
        int64_t h = bl_module_open(name);
        if (h) return h;
    }
    return x_GetModuleHandleA(name);
}
//= i32 FreeLibrary(i64)
int x_FreeLibrary(int64_t module) {
    bl_module_close(module);
    return 1;
}
//= i32 GetProcAddress(i64, ptr)
int x_GetProcAddress(int64_t module, const char *name) {
    guest f = bl_module_export(module, name);
    if (!f && (uintptr_t)name >= 0x10000) f = bl_named(name);
    if (!f) bl_error(127);
    return f;
}
//= i32 GetModuleFileNameA(i64, ptr, i32)
int x_GetModuleFileNameA(int64_t module, char *to, int room) {
    if (room < 1) return 0;
    const char *own = module > 0 ? bl_module_name(module) : NULL;
    if (own && (uint32_t)module != (uint32_t)bl_image[0]) {
        const char *program = module_name(), *file = strrchr(program, '\\');
        snprintf(to, room, "%.*s%s", (int)(file ? file + 1 - program : 0), program, own);
    } else {
        snprintf(to, room, "%s", module_name());
    }
    return strlen(to);
}
//= ptr GetCommandLineA()
char *x_GetCommandLineA(void) {
    static char *line;
    if (!line) {
        size_t n = 3;
        for (int i = 0; i < bl_argc; i++) n += strlen(bl_argv[i]) + 3;
        line = guest_malloc(n);
        char *p = line + sprintf(line, "\"%s\"", bl_argv[0]);
        for (int i = 1; i < bl_argc; i++) p += sprintf(p, strchr(bl_argv[i], ' ') ? " \"%s\"" : " %s", bl_argv[i]);
    }
    return line;
}
struct startup { uint32_t size, reserved, desktop, title, x, y, width, height, chars_x, chars_y, fill, flags; uint16_t show, reserved2; uint32_t data, input, output, error; };
//= void GetStartupInfoA(ptr)
void x_GetStartupInfoA(struct startup *to) {
    memset(to, 0, sizeof *to);
    to->size = sizeof *to, to->show = 1;
    to->input = 1, to->output = 2, to->error = 3;
}
// A block of `name=value` strings with another nought at its end. The program
// gets only what it sets, and what names its folders.
static char environment[4096] = "SystemRoot=C:\\Windows\0TEMP=/tmp\0";
//= ptr GetEnvironmentStrings|GetEnvironmentStringsA()
char *x_GetEnvironmentStrings(void) {
    size_t n = 0;
    while (environment[n]) n += strlen(environment + n) + 1;
    return memcpy(guest_malloc(n + 2), environment, n + 1);
}
char *x_GetEnvironmentStringsA(void) { return x_GetEnvironmentStrings(); }
//= ptr GetEnvironmentStringsW()
utf16 *x_GetEnvironmentStringsW(void) {
    size_t n = 0;
    while (environment[n]) n += strlen(environment + n) + 1;
    utf16 *to = guest_malloc((n + 1) * 2);
    for (size_t i = 0; i <= n; i++) to[i] = (uint8_t)environment[i];
    return to;
}
//= i32 FreeEnvironmentStringsA|FreeEnvironmentStringsW(ptr)
int x_FreeEnvironmentStringsA(void *p) {
    guest_free(p);
    return 1;
}
int x_FreeEnvironmentStringsW(void *p) { return x_FreeEnvironmentStringsA(p); }
static const char *variable(const char *name) {
    size_t length = strlen(name);
    for (const char *e = environment; *e; e += strlen(e) + 1)
        if (!strncasecmp(e, name, length) && e[length] == '=') return e + length + 1;
    bl_error(203);
    return NULL;
}
//= i32 GetEnvironmentVariableA(ptr, ptr, i32)
int x_GetEnvironmentVariableA(const char *name, char *to, uint32_t room) {
    const char *value = variable(name);
    if (!value) return 0;
    size_t n = strlen(value);
    if (n >= room) return n + 1;
    memcpy(to, value, n + 1);
    return n;
}
//= i32 GetEnvironmentVariableW(ptr, ptr, i32)
int x_GetEnvironmentVariableW(const utf16 *name, utf16 *to, uint32_t room) {
    char *narrow = bl_narrow(name);
    const char *value = variable(narrow);
    guest_free(narrow);
    if (!value) return 0;
    size_t n = strlen(value);
    if (n >= room) return n + 1;
    for (size_t i = 0; i <= n; i++) to[i] = (uint8_t)value[i];
    return n;
}
//= i32 SetEnvironmentVariableA(ptr, ptr)
int x_SetEnvironmentVariableA(const char *name, const char *value) {
    if (!name || !*name || strchr(name + 1, '=')) {
        bl_error(87);
        return 0;
    }
    char made[sizeof environment];
    size_t n = 0, length = strlen(name);
    for (const char *e = environment; *e; e += strlen(e) + 1)
        if (strncasecmp(e, name, length) || e[length] != '=') memcpy(made + n, e, strlen(e) + 1), n += strlen(e) + 1;
    if (value) {
        if (n + length + strlen(value) + 3 > sizeof made) {
            bl_error(8);
            return 0;
        }
        n += sprintf(made + n, "%s=%s", name, value) + 1;
    }
    made[n++] = 0;
    memcpy(environment, made, n);
    return 1;
}
//= i32 SetEnvironmentVariableW(ptr, ptr)
int x_SetEnvironmentVariableW(const utf16 *name, const utf16 *value) {
    char *a = bl_narrow(name), *b = value ? bl_narrow(value) : NULL;
    int r = x_SetEnvironmentVariableA(a, b);
    guest_free(a), guest_free(b);
    return r;
}

struct version { uint32_t size, major, minor, build, platform; char pack[128]; };
//= i32 GetVersionExA(ptr)
int x_GetVersionExA(struct version *to) {
    // Windows XP, which programs of this age know.
    to->major = 5, to->minor = 1, to->build = 2600, to->platform = 2;
    strcpy(to->pack, "Service Pack 3");
    return 1;
}
//= i32 GetVersion()
int x_GetVersion(void) { return 0x0a280105; }
struct system_information { uint16_t architecture, reserved; uint32_t page, low, high, mask, processors, type, granularity; uint16_t level, revision; };
//= void GetSystemInfo(ptr)
void x_GetSystemInfo(struct system_information *to) {
    int n = sysconf(_SC_NPROCESSORS_ONLN);
    *to = (struct system_information){0, 0, 4096, 0x10000, 0x7ffeffff, (1u << (n < 32 ? n : 31)) - 1, n, 586, 0x10000, 6, 0};
}
static int copy_name(const char *s, char *to, uint32_t room) {
    size_t n = strlen(s);
    if (n < room) strcpy(to, s);
    return n < room ? n : n + 1;
}
//= i32 GetComputerNameA(ptr, ptr)
int x_GetComputerNameA(char *to, uint32_t *room) {
    if (*room < 4) return 0;
    strcpy(to, "MAC");
    *room = 3;
    return 1;
}
//= i32 GetWindowsDirectoryA(ptr, i32)
int x_GetWindowsDirectoryA(char *to, uint32_t room) { return copy_name("C:\\Windows", to, room); }
//= i32 GetSystemDirectoryA(ptr, i32)
int x_GetSystemDirectoryA(char *to, uint32_t room) { return copy_name("C:\\Windows\\System32", to, room); }

// ---- Threads ----------------------------------------------------------------

//= i32 TlsAlloc()
int x_TlsAlloc(void) {
    static int used;
    return used < 64 ? used++ : -1;
}
//= i32 TlsFree(i32)
int x_TlsFree(int n) { return 1; }
//= i32 TlsGetValue(i32)
int x_TlsGetValue(uint32_t n) {
    bl_error(0);
    return n < 64 ? TEB32(0xe10 + 4 * n) : 0;
}
//= i32 TlsSetValue(i32, i32)
int x_TlsSetValue(uint32_t n, uint32_t value) {
    if (n >= 64) return 0;
    TEB32(0xe10 + 4 * n) = value;
    return 1;
}

struct section { uint32_t debug; int32_t lock, count; uint32_t owner, semaphore, spin; };
//= void InitializeCriticalSection|DeleteCriticalSection(ptr)
void x_InitializeCriticalSection(struct section *s) { *s = (struct section){0, -1, 0, 0, 0, 0}; }
void x_DeleteCriticalSection(struct section *s) { x_InitializeCriticalSection(s); }
//= void EnterCriticalSection(ptr)
void x_EnterCriticalSection(struct section *s) {
    uint32_t me = TEB32(0x24);
    while (s->owner && s->owner != me) bl_changed_wait(1);
    s->owner = me, s->count++;
}
//= void LeaveCriticalSection(ptr)
void x_LeaveCriticalSection(struct section *s) {
    if (--s->count <= 0) {
        s->owner = 0, s->count = 0;
        bl_changed_signal();
    }
}
//= i32 InterlockedIncrement(ptr)
int x_InterlockedIncrement(int *p) { return __atomic_add_fetch(p, 1, __ATOMIC_SEQ_CST); }
//= i32 InterlockedDecrement(ptr)
int x_InterlockedDecrement(int *p) { return __atomic_sub_fetch(p, 1, __ATOMIC_SEQ_CST); }
//= i32 InterlockedExchange(ptr, i32)
int x_InterlockedExchange(int *p, int v) { return __atomic_exchange_n(p, v, __ATOMIC_SEQ_CST); }

extern void bl_enter(void) __asm("_bl.enter");
extern void bl_leave(void) __asm("_bl.leave");
static _Thread_local struct object *exiting;
extern int w_PostMessageW(uint64_t, uint32_t, uint64_t, int64_t);
static _Thread_local void *exiting_cpu;
static void end_thread(struct object *o) {
    bl_thread_end(exiting_cpu);
    o->finished = o->signalled = true;
    bl_count_threads(-1);
    bl_changed_signal();
    bl_leave();
}
// The messages that were posted to a thread itself, and the number of the
// first one.
struct posted {
    struct { uint32_t message, wparam, lparam; } all[64];
    unsigned first, last;
};
// The first thread has no object.
static struct bl_control first_control;
static uint32_t first_id;
static struct posted first_posted;
__attribute__((constructor)) static void first_thread(void) { bl_control = &first_control; }
void bl_first_thread(uint32_t id) { first_id = id; }
static void die_here(void) {
    if (!exiting) exit(0);
    end_thread(exiting);
    pthread_exit(NULL);
}
static void *run_thread(void *arg) {
    struct object *o = arg;
    exiting = o, bl_control = &o->control;
    bl_enter();
    void *cpu = bl_thread_start(o->id, 0);
    exiting = o, exiting_cpu = cpu;
    o->code = bl_callback(cpu, o->start, o->parameter, 0, 0, 0);
    end_thread(o);
    return NULL;
}
//= i64 CreateThread(ptr, i32, i32, i32, i32, ptr)
int64_t x_CreateThread(void *security, uint32_t stack, uint32_t start, uint32_t parameter, uint32_t flags, uint32_t *id) {
    int h = new_object(THREAD);
    struct object *o = &objects[h - FIRST];
    o->start = start, o->parameter = parameter, o->id = bl_new_id(), o->manual = true;
    o->control.suspended = (flags & 4) != 0;
    bl_die_here = die_here;
    if (id) *id = o->id;
    bl_count_threads(1);
    pthread_attr_t a;
    pthread_attr_init(&a);
    pthread_attr_setstacksize(&a, 64 << 20);
    pthread_attr_setdetachstate(&a, PTHREAD_CREATE_DETACHED);
    pthread_t t;
    if (pthread_create(&t, &a, run_thread, o)) {
        o->kind = 0;
        bl_count_threads(-1);
        return 0;
    }
    return h;
}
// -2 stands for the thread that asks.
static struct bl_control *control_of(int64_t h) {
    if (h == -2) return bl_control;
    struct object *o = object(h, THREAD);
    return o && !o->finished ? &o->control : NULL;
}
//= i32 GetExitCodeThread(i64, ptr)
int x_GetExitCodeThread(int64_t h, uint32_t *to) {
    if (h == -2) return *to = 259, 1;
    struct object *o = object(h, THREAD);
    if (!o) return 0;
    *to = o->finished ? o->code : 259;   // still running
    return 1;
}
//= i32 SuspendThread(i64)
int x_SuspendThread(int64_t h) {
    struct bl_control *c = control_of(h);
    if (!c) return -1;
    bl_die_here = die_here;
    int before = c->suspended++;
    while (c == bl_control && c->suspended > 0 && !c->killed) bl_changed_wait(-1);
    return before;
}
//= i32 ResumeThread(i64)
int x_ResumeThread(int64_t h) {
    struct bl_control *c = control_of(h);
    if (!c) return -1;
    int before = c->suspended;
    if (before) c->suspended--;
    bl_changed_signal();
    return before;
}
//= i32 TerminateThread(i64, i32)
int x_TerminateThread(int64_t h, uint32_t code) {
    struct bl_control *c = control_of(h);
    if (!c) return 0;
    bl_die_here = die_here;
    struct object *o = h == -2 ? exiting : object(h, THREAD);
    if (o) o->code = code;
    c->killed = true;
    bl_changed_signal();
    if (c == bl_control) die_here();
    return 1;
}
//= i32 PostThreadMessageA|PostThreadMessageW(i32, i32, i32, i32) = x_PostThreadMessage
int x_PostThreadMessage(uint32_t id, uint32_t message, uint32_t wparam, uint32_t lparam) {
    struct posted *p = NULL;
    // The first thread's are those of the windows' queue.
    if (id == first_id) return w_PostMessageW(0, message, wparam, (int32_t)lparam);
    for (int i = 1; i < HANDLES; i++)
        if (objects[i].kind == THREAD && objects[i].id == id && !objects[i].finished) {
            if (!objects[i].posted) objects[i].posted = calloc(1, sizeof *p);
            p = objects[i].posted;
        }
    if (!p || p->last - p->first >= 64) return bl_error(1444), 0;
    p->all[p->last % 64].message = message, p->all[p->last % 64].wparam = wparam, p->all[p->last % 64].lparam = lparam;
    p->last++;
    bl_changed_signal();
    return 1;
}
// For a thread that asks for messages: one that was posted to it. Returns
// whether there is one, waiting for it if told to.
int bl_thread_message(uint32_t *message, uint32_t *wparam, uint32_t *lparam, int wait, int remove) {
    if (!exiting) return -1;
    while (!exiting->posted || exiting->posted->first == exiting->posted->last) {
        if (!wait) return 0;
        bl_changed_wait(10);
    }
    struct posted *p = exiting->posted;
    *message = p->all[p->first % 64].message, *wparam = p->all[p->first % 64].wparam, *lparam = p->all[p->first % 64].lparam;
    if (remove) p->first++;
    return 1;
}
//= i32 SetThreadPriority(i64, i32)
int x_SetThreadPriority(int64_t thread, int priority) { return 1; }

static uint64_t milliseconds(void) {
    static mach_timebase_info_data_t base;
    if (!base.denom) mach_timebase_info(&base);
    return mach_absolute_time() * base.numer / base.denom / 1000000;
}
//= i64 CreateEventA(ptr, i32, i32, ptr)
int64_t x_CreateEventA(void *security, int manual, int set, const char *name) {
    int h = new_object(EVENT);
    objects[h - FIRST].manual = manual, objects[h - FIRST].signalled = set;
    return h;
}
//= i32 SetEvent(i64)
int x_SetEvent(int64_t h) {
    struct object *o = object(h, EVENT);
    if (!o) return 0;
    o->signalled = true;
    bl_changed_signal();
    return 1;
}
//= i32 ResetEvent(i64)
int x_ResetEvent(int64_t h) {
    struct object *o = object(h, EVENT);
    if (o) o->signalled = false;
    return o != NULL;
}
// Take what is waited for, if it is to be had.
static bool take_object(struct object *o) {
    uint32_t me = ((const uint32_t *)bl_teb)[9];
    switch (o->kind) {
    case MUTEX:
        if (o->owner && o->owner != me) return false;
        o->owner = me, o->count++;
        return true;
    case SEMAPHORE:
        if (!o->count) return false;
        o->count--;
        return true;
    default:
        if (!o->signalled) return false;
        if (!o->manual) o->signalled = false;
        return true;
    }
}
// Another program that this one started: its number is in `id`.
static void look_after(struct object *o) {
    int status;
    if (o->finished || waitpid(o->id, &status, WNOHANG) <= 0) return;
    o->code = WIFEXITED(status) ? WEXITSTATUS(status) : 1;
    o->finished = o->signalled = true;
}
int bl_process_handle(uint32_t id) {
    int h = new_object(PROCESS);
    if (h) objects[h - FIRST].id = id;
    return h;
}
// The handle of one that was started, or 0.
int bl_process_of(uint32_t id) {
    for (int i = 1; i < HANDLES; i++)
        if (objects[i].kind == PROCESS && objects[i].id == id) return FIRST + i;
    return 0;
}
//= i32 GetExitCodeProcess(i64, ptr)
int x_GetExitCodeProcess(int64_t h, uint32_t *to) {
    if (h == -1) return *to = 259, 1;
    struct object *o = object(h, PROCESS);
    if (!o) return 0;
    look_after(o);
    *to = o->finished ? o->code : 259;
    return 1;
}
static bool ready(const struct object *o) {
    uint32_t me = ((const uint32_t *)bl_teb)[9];
    return o->kind == MUTEX ? !o->owner || o->owner == me : o->kind == SEMAPHORE ? o->count > 0 : o->signalled;
}
//= i32 WaitForMultipleObjects(i32, ptr, i32, i32)
int x_WaitForMultipleObjects(uint32_t count, const uint32_t *handles, int all, uint32_t timeout) {
    if (!count || count > 64) {
        bl_error(87);
        return -1;
    }
    uint64_t end = milliseconds() + timeout;
    for (;;) {
        uint32_t ready_count = 0, first = count;
        for (uint32_t i = 0; i < count; i++) {
            struct object *o = object(handles[i], 0);
            if (!o) {
                bl_error(6);
                return -1;
            }
            if (o->kind == PROCESS) look_after(o);
            if (ready(o)) {
                ready_count++;
                if (first == count) first = i;
            }
        }
        if (all ? ready_count == count : first < count) {
            for (uint32_t i = all ? 0 : first; i < (all ? count : first + 1); i++) take_object(object(handles[i], 0));
            return all ? 0 : first;
        }
        uint64_t now = milliseconds();
        if (timeout != 0xffffffff && now >= end) return 258;
        bl_changed_wait(timeout == 0xffffffff || end - now > 10 ? 10 : end - now);
    }
}
//= i32 WaitForSingleObject(i64, i32)
int x_WaitForSingleObject(int64_t h, uint32_t timeout) {
    uint32_t one = h;
    return x_WaitForMultipleObjects(1, &one, 0, timeout);
}
//= i64 CreateMutexA(ptr, i32, ptr)
int64_t x_CreateMutexA(void *security, int held, const char *name) {
    int h = new_object(MUTEX);
    if (h && held) take_object(&objects[h - FIRST]);
    bl_error(0);
    return h;
}
//= i32 ReleaseMutex(i64)
int x_ReleaseMutex(int64_t h) {
    struct object *o = object(h, MUTEX);
    if (!o || !o->count) return 0;
    if (!--o->count) o->owner = 0, bl_changed_signal();
    return 1;
}
//= i64 CreateSemaphoreA(ptr, i32, i32, ptr)
int64_t x_CreateSemaphoreA(void *security, int initial, int most, const char *name) {
    int h = new_object(SEMAPHORE);
    if (h) objects[h - FIRST].count = initial, objects[h - FIRST].most = most;
    bl_error(0);
    return h;
}
//= i32 ReleaseSemaphore(i64, i32, ptr)
int x_ReleaseSemaphore(int64_t h, int by, int *before) {
    struct object *o = object(h, SEMAPHORE);
    if (!o || by <= 0 || by > o->most - o->count) return 0;
    if (before) *before = o->count;
    o->count += by;
    bl_changed_signal();
    return 1;
}
// The handle of another use of the same thing is the same number: closing one
// closes both, which programs that only wait on the copy do not notice.
//= i32 DuplicateHandle(i64, i64, i64, ptr, i32, i32, i32)
int x_DuplicateHandle(int64_t from, int64_t h, int64_t to, uint32_t *copy, uint32_t access, int inherit, uint32_t options) {
    if (copy) *copy = h == -2 ? ((const uint32_t *)bl_teb)[9] : h;
    return 1;
}
//= i32 GetFileSize(i64, ptr)
int x_GetFileSize(int64_t h, uint32_t *high) {
    struct stat s;
    if (fstat(descriptor(h), &s)) {
        bl_fail();
        return -1;
    }
    if (high) *high = s.st_size >> 32;
    return (uint32_t)s.st_size;
}
//= void ExitThread(i32)
void x_ExitThread(uint32_t code) {
    if (exiting) {
        exiting->code = code;
        end_thread(exiting);
        pthread_exit(NULL);
    }
    exit(code);
}
//= void Sleep(i32)
void x_Sleep(uint32_t ms) {
    bl_leave();
    if (ms) usleep(ms * 1000ull);
    else sched_yield();
    bl_enter();
}

// ---- Time -------------------------------------------------------------------

//= i32 timeGetTime() = x_GetTickCount
//= i32 timeBeginPeriod|timeEndPeriod(i32) => 0
//= i32 GetTickCount()
int x_GetTickCount(void) { return (uint32_t)milliseconds(); }
//= i32 QueryPerformanceCounter(ptr)
int x_QueryPerformanceCounter(uint64_t *to) {
    static mach_timebase_info_data_t base;
    if (!base.denom) mach_timebase_info(&base);
    uint64_t v = mach_absolute_time() * base.numer / base.denom / 100;
    memcpy(to, &v, 8);
    return 1;
}
//= i32 QueryPerformanceFrequency(ptr)
int x_QueryPerformanceFrequency(uint64_t *to) {
    uint64_t v = 10000000;
    memcpy(to, &v, 8);
    return 1;
}
//= void GetSystemTimeAsFileTime(ptr)
void x_GetSystemTimeAsFileTime(uint64_t *to) {
    struct timeval t;
    gettimeofday(&t, NULL);
    uint64_t v = filetime(t.tv_sec, t.tv_usec * 1000);
    memcpy(to, &v, 8);
}
struct system_time { uint16_t year, month, weekday, day, hour, minute, second, ms; };
static void split_time(struct system_time *to, bool local) {
    struct timeval t;
    gettimeofday(&t, NULL);
    struct tm m;
    if (local) localtime_r(&t.tv_sec, &m);
    else gmtime_r(&t.tv_sec, &m);
    *to = (struct system_time){m.tm_year + 1900, m.tm_mon + 1, m.tm_wday, m.tm_mday, m.tm_hour, m.tm_min, m.tm_sec, t.tv_usec / 1000};
}
//= void GetLocalTime(ptr)
void x_GetLocalTime(struct system_time *to) { split_time(to, true); }
//= void GetSystemTime(ptr)
void x_GetSystemTime(struct system_time *to) { split_time(to, false); }
//= i32 GetTimeZoneInformation(ptr)
int x_GetTimeZoneInformation(uint8_t *to) {
    time_t now = time(NULL);
    struct tm m;
    localtime_r(&now, &m);
    memset(to, 0, 172);
    int32_t bias = -m.tm_gmtoff / 60;
    memcpy(to, &bias, 4);
    return 0;
}
static int give_text(const char *s, char *to, int room) {
    int n = strlen(s) + 1;
    if (!room) return n;
    if (room < n) {
        bl_error(122);
        return 0;
    }
    memcpy(to, s, n);
    return n;
}
//= i32 GetTimeFormatA(i32, i32, ptr, ptr, ptr, i32)
int x_GetTimeFormatA(uint32_t locale, uint32_t flags, const struct system_time *t, const char *format, char *to, int room) {
    struct system_time now;
    if (!t) split_time(&now, true), t = &now;
    char s[32];
    snprintf(s, sizeof s, "%02u:%02u:%02u", t->hour, t->minute, t->second);
    return give_text(s, to, room);
}
//= i32 GetDateFormatA(i32, i32, ptr, ptr, ptr, i32)
int x_GetDateFormatA(uint32_t locale, uint32_t flags, const struct system_time *t, const char *format, char *to, int room) {
    struct system_time now;
    if (!t) split_time(&now, true), t = &now;
    char s[32];
    snprintf(s, sizeof s, "%u/%u/%04u", t->month, t->day, t->year);
    return give_text(s, to, room);
}

// ---- Text -------------------------------------------------------------------
//
// The code page is Latin-1 as far as it goes: one byte, one unit.

//= i32 GetACP()
int x_GetACP(void) { return 1252; }
//= i32 GetOEMCP()
int x_GetOEMCP(void) { return 437; }
//= i32 GetCPInfo(i32, ptr)
int x_GetCPInfo(uint32_t page, uint8_t *to) {
    memset(to, 0, 20);
    to[0] = page == 65001 ? 4 : 1, to[4] = '?';
    return 1;
}
//= i32 IsDBCSLeadByte(i8)
int x_IsDBCSLeadByte(uint8_t c) { return 0; }

//= i32 MultiByteToWideChar(i32, i32, ptr, i32, ptr, i32)
int x_MultiByteToWideChar(uint32_t page, uint32_t flags, const char *from, int count, utf16 *to, int room) {
    size_t n = count < 0 ? strlen(from) + 1 : count;
    size_t need = n;
    if (page == 65001) need = bl_to_utf16(from, n, to, room);
    else if (room)
        for (size_t i = 0; i < n && i < (size_t)room; i++) to[i] = (uint8_t)from[i];
    if (room && need > (size_t)room) {
        bl_error(122);
        return 0;
    }
    return need;
}
//= i32 WideCharToMultiByte(i32, i32, ptr, i32, ptr, i32, ptr, ptr)
int x_WideCharToMultiByte(uint32_t page, uint32_t flags, const utf16 *from, int count, char *to, int room, const char *missing, int *used) {
    size_t n = count < 0 ? bl_wcslen(from) + 1 : count;
    size_t need = n;
    if (used) *used = 0;
    if (page == 65001) need = bl_to_utf8(from, n, to, room);
    else if (room)
        for (size_t i = 0; i < n && i < (size_t)room; i++) {
            to[i] = from[i] < 256 ? from[i] : '?';
            if (from[i] >= 256 && used) *used = 1;
        }
    if (room && need > (size_t)room) {
        bl_error(122);
        return 0;
    }
    return need;
}
static utf16 map(uint32_t flags, utf16 c) { return flags & 0x100 ? text_lower(c) : flags & 0x200 ? text_upper(c) : c; }
// A sort key: bytes that compare as the string does. First the letters without
// their case, then, unless that is to be ignored, the case of each.
static int sort_key(uint32_t flags, const utf16 *from, int count, uint8_t *to, int room) {
    if (count && !from[count - 1]) count--;
    int n = 0;
#define PUT(b) do { if (room) { if (n >= room) return bl_error(122), 0; to[n] = (b); } n++; } while (0)
    for (int i = 0; i < count; i++) {
        uint32_t c = text_lower(from[i]);
        PUT(2 + c / (254 * 254)); PUT(2 + c / 254 % 254); PUT(2 + c % 254);
    }
    PUT(1);
    for (int i = 0; i < count && !(flags & 1); i++) PUT(from[i] == text_lower(from[i]) ? 2 : 3);
    PUT(0);
#undef PUT
    return n;
}
//= i32 LCMapStringW(i32, i32, ptr, i32, ptr, i32)
int x_LCMapStringW(uint32_t locale, uint32_t flags, const utf16 *from, int count, utf16 *to, int room) {
    int n = count < 0 ? (int)bl_wcslen(from) + 1 : count;
    if (flags & 0x400) return sort_key(flags, from, n, (uint8_t *)to, room);
    if (!room) return n;
    if (room < n) return 0;
    for (int i = 0; i < n; i++) to[i] = map(flags, from[i]);
    return n;
}
//= i32 LCMapStringA(i32, i32, ptr, i32, ptr, i32)
int x_LCMapStringA(uint32_t locale, uint32_t flags, const char *from, int count, char *to, int room) {
    int n = count < 0 ? (int)strlen(from) + 1 : count;
    if (flags & 0x400) {
        utf16 *wide = malloc((n + 1) * 2);
        for (int i = 0; i < n; i++) wide[i] = (uint8_t)from[i];
        int r = sort_key(flags, wide, n, (uint8_t *)to, room);
        free(wide);
        return r;
    }
    if (!room) return n;
    if (room < n) return 0;
    for (int i = 0; i < n; i++) to[i] = map(flags, (uint8_t)from[i]);
    return n;
}
static int compare(const void *a, int na, const void *b, int nb, bool wide, bool fold) {
    const utf16 *wa = a, *wb = b;
    const uint8_t *ca = a, *cb = b;
    if (na < 0) na = wide ? (int)bl_wcslen(a) : (int)strlen(a);
    if (nb < 0) nb = wide ? (int)bl_wcslen(b) : (int)strlen(b);
    for (int i = 0; i < na && i < nb; i++) {
        utf16 x = wide ? wa[i] : ca[i], y = wide ? wb[i] : cb[i];
        if (fold) x = text_lower(x), y = text_lower(y);
        if (x != y) return x < y ? 1 : 3;
    }
    return na < nb ? 1 : na > nb ? 3 : 2;
}
//= i32 CompareStringA(i32, i32, ptr, i32, ptr, i32)
int x_CompareStringA(uint32_t locale, uint32_t flags, const char *a, int na, const char *b, int nb) { return compare(a, na, b, nb, false, flags & 1); }
//= i32 CompareStringW(i32, i32, ptr, i32, ptr, i32)
int x_CompareStringW(uint32_t locale, uint32_t flags, const utf16 *a, int na, const utf16 *b, int nb) { return compare(a, na, b, nb, true, flags & 1); }
static uint16_t type_of(uint32_t c) {
    if (c > 255) return 0x300;
    uint16_t t = 0x200;
    if (isupper(c)) t |= 1 | 0x100;
    if (islower(c)) t |= 2 | 0x100;
    if (isdigit(c)) t |= 4 | 0x80;
    if (isspace(c)) t |= 8;
    if (ispunct(c)) t |= 0x10;
    if (c < 32 || c == 127) t |= 0x20;
    if (c == ' ' || c == '\t') t |= 0x40;
    if (isxdigit(c)) t |= 0x80;
    return t;
}
//= i32 GetStringTypeW(i32, ptr, i32, ptr)
int x_GetStringTypeW(uint32_t what, const utf16 *s, int count, uint16_t *to) {
    int n = count < 0 ? (int)bl_wcslen(s) + 1 : count;
    for (int i = 0; i < n; i++) to[i] = what == 1 ? type_of(s[i]) : 0;
    return 1;
}
//= i32 GetStringTypeA(i32, i32, ptr, i32, ptr)
int x_GetStringTypeA(uint32_t locale, uint32_t what, const char *s, int count, uint16_t *to) {
    int n = count < 0 ? (int)strlen(s) + 1 : count;
    for (int i = 0; i < n; i++) to[i] = what == 1 ? type_of((uint8_t)s[i]) : 0;
    return 1;
}
//= i32 GetLocaleInfoA(i32, i32, ptr, i32)
int x_GetLocaleInfoA(uint32_t locale, uint32_t what, char *to, int room) {
    what &= 0xffff;
    const char *s = what == 0x1004 ? "1252" : what == 0xb ? "437" : what == 0xe ? "." : what == 0xf ? "," : what == 0x59 ? "en"
        : what == 0x5a ? "US" : what == 2 || what == 0x1001 ? "English" : what == 1 ? "0409" : "";
    return give_text(s, to, room);
}

// ---- More files -------------------------------------------------------------

extern char *bl_windows_path(const char *) __asm("_bl.windows_path");

// Give text as Windows does: its length, or the room that it needs.
static uint32_t give_path(const char *s, char *to, uint32_t room) {
    size_t n = strlen(s);
    if (n >= room) return n + 1;
    memcpy(to, s, n + 1);
    return n;
}
//= ok DeleteFileW(wpath) = x_unlink
//= i32 CreateDirectoryW(wpath, ptr)
int x_CreateDirectoryW(const char *path, void *security) { return x_CreateDirectoryA(path, security); }

static int attributes(const char *path) {
    struct stat s;
    if (stat(path, &s)) {
        bl_fail();
        return -1;
    }
    int a = S_ISDIR(s.st_mode) ? 0x10 : 0;
    if (!(s.st_mode & S_IWUSR)) a |= 1;
    return a ? a : 0x80;
}
//= i32 GetFileAttributesA(path)
int x_GetFileAttributesA(const char *path) { return attributes(path); }
//= i32 GetFileAttributesW(wpath)
int x_GetFileAttributesW(const char *path) { return attributes(path); }
// Only being read-only means something here.
static int set_attributes(const char *path, uint32_t a) {
    struct stat s;
    if (stat(path, &s) || chmod(path, a & 1 ? s.st_mode & ~0222 : s.st_mode | S_IWUSR)) {
        bl_fail();
        return 0;
    }
    return 1;
}
//= i32 SetFileAttributesA(path, i32)
int x_SetFileAttributesA(const char *path, uint32_t a) { return set_attributes(path, a); }
//= i32 SetFileAttributesW(wpath, i32)
int x_SetFileAttributesW(const char *path, uint32_t a) { return set_attributes(path, a); }

static int move(const char *from, const char *to, uint32_t flags) {
    if (!to) return !unlink(from);
    if (!(flags & 1) && !access(to, F_OK)) {
        bl_error(183);
        return 0;
    }
    if (!rename(from, to)) return 1;
    bl_fail();
    return 0;
}
//= i32 MoveFileA(path, path)
int x_MoveFileA(const char *from, const char *to) { return move(from, to, 0); }
//= i32 MoveFileExA(path, path, i32)
int x_MoveFileExA(const char *from, const char *to, uint32_t flags) { return move(from, to, flags); }

//= i32 GetCurrentDirectoryA(i32, ptr)
int x_GetCurrentDirectoryA(uint32_t room, char *to) {
    char here[1024];
    if (!getcwd(here, sizeof here)) return 0;
    char *w = bl_windows_path(here);
    int n = give_path(w, to, room);
    guest_free(w);
    return n;
}
//= ok SetCurrentDirectoryA(path) = chdir
//= i32 GetTempPathA(i32, ptr)
int x_GetTempPathA(uint32_t room, char *to) { return give_path("C:\\tmp\\", to, room); }

//= i32 GetFullPathNameA(path, i32, ptr, ptr)
int x_GetFullPathNameA(const char *path, uint32_t room, char *to, uint32_t *file) {
    char whole[2048], out[2048];
    if (*path == '/') snprintf(whole, sizeof whole, "%s", path);
    else {
        char here[1024];
        if (!getcwd(here, sizeof here)) return 0;
        snprintf(whole, sizeof whole, "%s/%s", here, path);
    }
    // Without `.` and `..`.
    size_t n = 0;
    for (const char *p = whole; *p;) {
        while (*p == '/') p++;
        size_t part = strcspn(p, "/");
        if (part == 2 && !memcmp(p, "..", 2)) {
            while (n && out[--n] != '/') {}
        } else if (part && !(part == 1 && *p == '.')) {
            out[n++] = '/';
            memcpy(out + n, p, part), n += part;
        }
        p += part;
    }
    // A separator at the end stays.
    if (!n || (*path && whole[strlen(whole) - 1] == '/')) out[n++] = '/';
    out[n] = 0;
    char *w = bl_windows_path(out);
    uint32_t length = give_path(w, to, room);
    guest_free(w);
    if (file && length < room) {
        char *slash = strrchr(to, '\\');
        *file = slash && slash[1] ? bl_guest(slash + 1) : 0;
    }
    return length;
}
//= i32 GetModuleFileNameW(i64, ptr, i32)
int x_GetModuleFileNameW(int64_t module, utf16 *to, int room) {
    if (room < 1) return 0;
    utf16 *w = bl_widen(module_name());
    int n = 0;
    for (; w[n] && n < room - 1; n++) to[n] = w[n];
    to[n] = 0;
    guest_free(w);
    return n;
}

struct find_data_wide {
    uint32_t attributes, times[6], size_high, size_low, reserved[2];
    utf16 name[260], alternate[14];
};
static void widen_found(struct find_data_wide *to, const struct find_data *from) {
    memset(to, 0, sizeof *to);
    memcpy(to, from, offsetof(struct find_data, name));
    utf16 *w = bl_widen(from->name);
    for (int i = 0; w[i] && i < 259; i++) to->name[i] = w[i];
    guest_free(w);
}
//= i64 FindFirstFileW(wpath, ptr)
int64_t x_FindFirstFileW(const char *path, struct find_data_wide *to) {
    struct find_data found;
    int64_t h = x_FindFirstFileA(path, &found);
    if (h != -1) widen_found(to, &found);
    return h;
}
//= i32 FindNextFileW(i64, ptr)
int x_FindNextFileW(int64_t h, struct find_data_wide *to) {
    struct find_data found;
    if (!x_FindNextFileA(h, &found)) return 0;
    widen_found(to, &found);
    return 1;
}

// ---- File times -------------------------------------------------------------
//
// They count 100 ns from 1601. A `FILETIME` need not be aligned to 8 bytes.

#define EPOCH 11644473600ll
static int64_t read_time(const void *p) {
    int64_t v;
    memcpy(&v, p, 8);
    return v;
}
static void write_time(void *p, int64_t v) { memcpy(p, &v, 8); }
// How far local time is ahead, at a time.
static int64_t ahead(int64_t filetime_then) {
    time_t t = filetime_then / 10000000 - EPOCH;
    struct tm m;
    localtime_r(&t, &m);
    return m.tm_gmtoff * 10000000ll;
}
//= i32 FileTimeToLocalFileTime(ptr, ptr)
int x_FileTimeToLocalFileTime(const void *from, void *to) {
    int64_t t = read_time(from);
    write_time(to, t + ahead(t));
    return 1;
}
//= i32 LocalFileTimeToFileTime(ptr, ptr)
int x_LocalFileTimeToFileTime(const void *from, void *to) {
    int64_t t = read_time(from);
    write_time(to, t - ahead(t));
    return 1;
}
//= i32 FileTimeToSystemTime(ptr, ptr)
int x_FileTimeToSystemTime(const void *from, struct system_time *to) {
    int64_t v = read_time(from);
    if (v < 0) {
        bl_error(87);
        return 0;
    }
    time_t t = v / 10000000 - EPOCH;
    struct tm m;
    gmtime_r(&t, &m);
    *to = (struct system_time){m.tm_year + 1900, m.tm_mon + 1, m.tm_wday, m.tm_mday, m.tm_hour, m.tm_min, m.tm_sec, v / 10000 % 1000};
    return 1;
}
//= i32 SystemTimeToFileTime(ptr, ptr)
int x_SystemTimeToFileTime(const struct system_time *s, void *to) {
    if (s->month < 1 || s->month > 12 || s->day < 1 || s->day > 31 || s->hour > 23 || s->minute > 59 || s->second > 59) {
        bl_error(87);
        return 0;
    }
    struct tm m = {.tm_year = s->year - 1900, .tm_mon = s->month - 1, .tm_mday = s->day, .tm_hour = s->hour, .tm_min = s->minute, .tm_sec = s->second};
    write_time(to, (timegm(&m) + EPOCH) * 10000000 + s->ms * 10000);
    return 1;
}
//= i32 DosDateTimeToFileTime(i16, i16, ptr)
int x_DosDateTimeToFileTime(uint16_t date, uint16_t time, void *to) {
    struct system_time s = {(date >> 9) + 1980, date >> 5 & 15, 0, date & 31, time >> 11, time >> 5 & 63, (time & 31) * 2, 0};
    return x_SystemTimeToFileTime(&s, to);
}
//= i32 SetFileTime(i64, ptr, ptr, ptr)
int x_SetFileTime(int64_t h, const void *created, const void *accessed, const void *written) {
    struct timeval times[2];
    struct stat s;
    int f = descriptor(h);
    if (fstat(f, &s)) {
        bl_fail();
        return 0;
    }
    const void *given[2] = {accessed, written};
    struct timespec was[2] = {s.st_atimespec, s.st_mtimespec};
    for (int i = 0; i < 2; i++) {
        int64_t v = given[i] ? read_time(given[i]) : 0;
        times[i].tv_sec = v > 0 ? v / 10000000 - EPOCH : was[i].tv_sec;
        times[i].tv_usec = v > 0 ? v / 10 % 1000000 : was[i].tv_nsec / 1000;
    }
    if (!futimes(f, times)) return 1;
    bl_fail();
    return 0;
}

// ---- Mappings ---------------------------------------------------------------

static struct view { uint8_t *memory; size_t size; off_t offset; int descriptor; } views[64];

static int64_t find_mapping(const char *name) {
    for (int i = 1; i < HANDLES; i++)
        if (objects[i].kind == MAPPING && objects[i].path && !strcmp(objects[i].path, name)) return FIRST + i;
    return 0;
}
//= i64 CreateFileMappingA(i64, ptr, i32, i32, i32, ptr)
int64_t x_CreateFileMappingA(int64_t file, void *security, uint32_t protection, uint32_t high, uint32_t low, const char *name) {
    int64_t h = name ? find_mapping(name) : 0;
    if (h) {
        objects[h - FIRST].users++;
        bl_error(183);
        return h;
    }
    size_t size = (uint64_t)high << 32 | low;
    int f = -1;
    if (file != -1) {
        struct stat s;
        f = dup(descriptor(file));
        if (f < 0 || fstat(f, &s)) {
            bl_fail();
            return 0;
        }
        if (!size) size = s.st_size;
        else if (size > (size_t)s.st_size && (protection & 0x0c) && ftruncate(f, size)) bl_fail();
    }
    if (!size || size > 0x40000000) {
        if (f >= 0) close(f);
        bl_error(87);
        return 0;
    }
    int n = new_object(MAPPING);
    struct object *o = &objects[n - FIRST];
    o->size = size, o->descriptor = f, o->users = 1, o->path = name ? guest_strdup(name) : NULL;
    bl_error(0);
    return n;
}
//= i64 OpenFileMappingA(i32, i32, ptr)
int64_t x_OpenFileMappingA(uint32_t access, int inherit, const char *name) {
    int64_t h = name ? find_mapping(name) : 0;
    if (h) objects[h - FIRST].users++;
    else bl_error(2);
    return h;
}
//= ptr MapViewOfFile(i64, i32, i32, i32, i32)
void *x_MapViewOfFile(int64_t h, uint32_t access, uint32_t high, uint32_t low, uint32_t length) {
    struct object *o = object(h, MAPPING);
    off_t offset = (uint64_t)high << 32 | low;
    if (!o || offset < 0 || (size_t)offset >= o->size || length > o->size - offset) {
        bl_error(87);
        return NULL;
    }
    size_t size = length ? length : o->size - offset;
    // Memory of its own is the same for every view; a file is read, and written
    // back when its view goes.
    if (o->descriptor < 0) {
        if (!o->memory) o->memory = guest_pages(0, o->size);
        if (!o->memory) bl_error(8);
        return o->memory ? o->memory + offset : NULL;
    }
    for (int i = 0; i < 64; i++) {
        if (views[i].memory) continue;
        uint8_t *p = guest_pages(0, size);
        if (!p || pread(o->descriptor, p, size, offset) < 0) break;
        views[i] = (struct view){p, size, offset, access & 2 ? dup(o->descriptor) : -1};
        return p;
    }
    bl_error(8);
    return NULL;
}
//= i32 UnmapViewOfFile(ptr)
int x_UnmapViewOfFile(uint8_t *p) {
    for (int i = 0; i < 64; i++) {
        if (views[i].memory != p || !p) continue;
        int ok = 1;
        if (views[i].descriptor >= 0) {
            ok = pwrite(views[i].descriptor, p, views[i].size, views[i].offset) == (ssize_t)views[i].size;
            close(views[i].descriptor);
        }
        guest_release(p);
        views[i].memory = NULL;
        return ok;
    }
    return 1;
}

// ---- More text --------------------------------------------------------------

//= ptr GlobalAlloc(i32, i32)
void *x_GlobalAlloc(uint32_t flags, uint32_t size) { return flags & 0x40 ? guest_calloc(1, size) : guest_malloc(size); }
//= i32 lstrlenA(ptr)
int x_lstrlenA(const char *s) { return s ? strlen(s) : 0; }
//= i32 lstrcmpiA(ptr, ptr)
int x_lstrcmpiA(const char *a, const char *b) {
    int r = strcasecmp(a ? a : "", b ? b : "");
    return r < 0 ? -1 : r > 0;
}
//= i32 ExpandEnvironmentStringsA(ptr, ptr, i32)
int x_ExpandEnvironmentStringsA(const char *from, char *to, uint32_t room) {
    char out[4096];
    size_t n = 0;
    for (const char *p = from; *p && n < sizeof out - 1;) {
        const char *end = *p == '%' ? strchr(p + 1, '%') : NULL, *value = NULL;
        if (end)
            for (const char *e = environment; *e; e += strlen(e) + 1)
                if (!strncasecmp(e, p + 1, end - p - 1) && e[end - p - 1] == '=') value = e + (end - p);
        if (value) {
            n += snprintf(out + n, sizeof out - n, "%s", value);
            if (n >= sizeof out) n = sizeof out - 1;
            p = end + 1;
        } else {
            out[n++] = *p++;
        }
    }
    out[n] = 0;
    if (n < room) memcpy(to, out, n + 1);
    return n + 1;
}
// How to write a number, with its separators where the program has them.
struct number_format { uint32_t digits, leading_zero, grouping, decimal, thousand, negative; };
//= i32 GetNumberFormatA(i32, i32, ptr, ptr, ptr, i32)
int x_GetNumberFormatA(uint32_t locale, uint32_t flags, const char *value, const struct number_format *f, char *to, int room) {
    int digits = f ? (f->digits < 9 ? f->digits : 9) : 2, zero = f ? f->leading_zero : 1, grouping = f ? f->grouping : 3;
    int negative = f ? f->negative : 1;
    const char *decimal = f ? H(f->decimal) : ".", *thousand = f ? H(f->thousand) : ",";
    char plain[400], out[600];
    long double v = strtold(value, NULL);
    snprintf(plain, sizeof plain, "%.*Lf", digits, v < 0 ? -v : v);
    size_t whole = strcspn(plain, "."), n = 0;
    bool minus = v < 0 && strspn(plain, "0.") != strlen(plain);
    if (minus) n += snprintf(out + n, sizeof out - n, "%s", negative == 0 ? "(" : negative == 2 ? "- " : negative < 3 ? "-" : "");
    for (size_t i = 0; i < whole && n < sizeof out - 40; i++) {
        if (!zero && whole == 1 && plain[0] == '0') break;
        out[n++] = plain[i];
        size_t left = whole - i - 1;
        if (grouping && left && left % grouping == 0) n += snprintf(out + n, sizeof out - n, "%.8s", thousand);
    }
    if (digits) n += snprintf(out + n, sizeof out - n, "%.8s%s", decimal, plain + whole + 1);
    out[n] = 0;
    if (minus) n += snprintf(out + n, sizeof out - n, "%s", negative == 0 ? ")" : negative == 3 ? "-" : negative == 4 ? " -" : "");
    return give_text(out, to, room);
}

// ---- Events, locks and threads ------------------------------------------------
//
// Guest code runs in one thread at a time, so what is done here to the program's
// memory needs no other protection; waiting lets the others run.

//= i64 CreateEventW(ptr, i32, i32, wstr) = x_CreateEventA
//= i64 CreateMutexW(ptr, i32, wstr) = x_CreateMutexA
//= i64 CreateSemaphoreW(ptr, i32, i32, wstr) = x_CreateSemaphoreA
//= i64 CreateEventExA|CreateEventExW(ptr, ptr, i32, i32)
int64_t x_CreateEventExA(void *security, const void *name, uint32_t flags, uint32_t access) {
    return x_CreateEventA(security, flags & 1, flags >> 1 & 1, NULL);
}
int64_t x_CreateEventExW(void *security, const void *name, uint32_t flags, uint32_t access) {
    return x_CreateEventExA(security, name, flags, access);
}
//= i32 WaitForSingleObjectEx(i64, i32, i32)
int x_WaitForSingleObjectEx(int64_t h, uint32_t timeout, int alertable) { return x_WaitForSingleObject(h, timeout); }
//= i32 SetThreadAffinityMask(i64, i32) => 1
//= i32 SetThreadDescription(i64, ptr) => 0
//= i32 SetThreadStackGuarantee(ptr) => 1
//= i32 FlsAlloc(i32)
int x_FlsAlloc(uint32_t destructor) { return x_TlsAlloc(); }
//= i32 FlsFree(i32) = x_TlsFree
//= i32 FlsGetValue(i32) = x_TlsGetValue
//= i32 FlsSetValue(i32, i32) = x_TlsSetValue
//= void RtlInitializeCriticalSection|RtlDeleteCriticalSection(ptr) = x_InitializeCriticalSection
//= void RtlEnterCriticalSection(ptr) = x_EnterCriticalSection
//= void RtlLeaveCriticalSection(ptr) = x_LeaveCriticalSection
//= i32 InitializeCriticalSectionAndSpinCount(ptr, i32)
int x_InitializeCriticalSectionAndSpinCount(struct section *s, uint32_t spin) {
    x_InitializeCriticalSection(s);
    return 1;
}
//= i32 InitializeCriticalSectionEx(ptr, i32, i32)
int x_InitializeCriticalSectionEx(struct section *s, uint32_t spin, uint32_t flags) {
    x_InitializeCriticalSection(s);
    return 1;
}
//= i32 TryEnterCriticalSection(ptr)
int x_TryEnterCriticalSection(struct section *s) {
    if (s->owner && s->owner != TEB32(0x24)) return 0;
    x_EnterCriticalSection(s);
    return 1;
}

// A slim lock is a word: -1 while one thread has it, else how many share it.
//= void InitializeSRWLock|InitializeConditionVariable(ptr) = x_clear_word
void x_clear_word(int32_t *word) { *word = 0; }
//= i8 TryAcquireSRWLockExclusive(ptr)
int8_t x_TryAcquireSRWLockExclusive(int32_t *lock) {
    if (*lock) return 0;
    *lock = -1;
    return 1;
}
//= i8 TryAcquireSRWLockShared(ptr)
int8_t x_TryAcquireSRWLockShared(int32_t *lock) {
    if (*lock < 0) return 0;
    ++*lock;
    return 1;
}
//= void AcquireSRWLockExclusive(ptr)
void x_AcquireSRWLockExclusive(int32_t *lock) {
    while (!x_TryAcquireSRWLockExclusive(lock)) bl_changed_wait(1);
}
//= void AcquireSRWLockShared(ptr)
void x_AcquireSRWLockShared(int32_t *lock) {
    while (!x_TryAcquireSRWLockShared(lock)) bl_changed_wait(1);
}
//= void ReleaseSRWLockExclusive(ptr)
void x_ReleaseSRWLockExclusive(int32_t *lock) {
    *lock = 0;
    bl_changed_signal();
}
//= void ReleaseSRWLockShared(ptr)
void x_ReleaseSRWLockShared(int32_t *lock) {
    if (*lock > 0) --*lock;
    bl_changed_signal();
}

// Waking changes a count that the sleepers watch. Waking one wakes all, which
// programs have to allow for.
//= void WakeConditionVariable|WakeAllConditionVariable(ptr) = x_wake_condition
void x_wake_condition(int32_t *condition) {
    ++*condition;
    bl_changed_signal();
}
static int sleep_until_woken(const int32_t *condition, int32_t before, uint32_t timeout) {
    uint64_t end = milliseconds() + timeout;
    while (*condition == before) {
        if (timeout != 0xffffffff && milliseconds() >= end) {
            bl_error(1460);
            return 0;
        }
        bl_changed_wait(1);
    }
    return 1;
}
//= i32 SleepConditionVariableCS(ptr, ptr, i32)
int x_SleepConditionVariableCS(const int32_t *condition, struct section *s, uint32_t timeout) {
    int32_t before = *condition, count = s->count;
    s->count = 1;
    x_LeaveCriticalSection(s);
    int woken = sleep_until_woken(condition, before, timeout);
    x_EnterCriticalSection(s);
    s->count = count;
    return woken;
}
//= i32 SleepConditionVariableSRW(ptr, ptr, i32, i32)
int x_SleepConditionVariableSRW(const int32_t *condition, int32_t *lock, uint32_t timeout, uint32_t flags) {
    int32_t before = *condition;
    if (flags & 1) x_ReleaseSRWLockShared(lock);
    else x_ReleaseSRWLockExclusive(lock);
    int woken = sleep_until_woken(condition, before, timeout);
    if (flags & 1) x_AcquireSRWLockShared(lock);
    else x_AcquireSRWLockExclusive(lock);
    return woken;
}
//= i32 WaitOnAddress(ptr, ptr, i32, i32)
int x_WaitOnAddress(const volatile void *address, const void *compare, uint32_t size, uint32_t timeout) {
    uint64_t end = milliseconds() + timeout;
    while (!memcmp((const void *)address, compare, size)) {
        if (timeout != 0xffffffff && milliseconds() >= end) {
            bl_error(1460);
            return 0;
        }
        bl_changed_wait(1);
    }
    return 1;
}
//= void WakeByAddressSingle|WakeByAddressAll(ptr) = x_wake_address
void x_wake_address(void *address) { bl_changed_signal(); }

// A list of entries that each start with the address of the next: the first of
// them, then how many there are.
struct list { uint32_t first; uint16_t depth, sequence; };
//= void InitializeSListHead|RtlInitializeSListHead(ptr) = x_list_clear
void x_list_clear(struct list *l) { *l = (struct list){0, 0, 0}; }
//= ptr InterlockedPushEntrySList(ptr, ptr)
void *x_InterlockedPushEntrySList(struct list *l, uint32_t *entry) {
    uint32_t before = l->first;
    *entry = before;
    l->first = bl_guest(entry), l->depth++, l->sequence++;
    return before ? H(before) : NULL;
}
//= ptr InterlockedPopEntrySList(ptr)
void *x_InterlockedPopEntrySList(struct list *l) {
    if (!l->first) return NULL;
    uint32_t *entry = H(l->first);
    l->first = *entry, l->depth--, l->sequence++;
    return entry;
}
//= ptr InterlockedFlushSList(ptr)
void *x_InterlockedFlushSList(struct list *l) {
    uint32_t before = l->first;
    l->first = 0, l->depth = 0, l->sequence++;
    return before ? H(before) : NULL;
}

// 0 not begun, 1 under way, 2 done, with the program's context above.
//= i32 InitOnceBeginInitialize(ptr, i32, ptr, ptr)
int x_InitOnceBeginInitialize(uint32_t *once, uint32_t flags, uint32_t *pending, uint32_t *context) {
    while (*once == 1) bl_changed_wait(1);
    if (!*once) {
        *pending = 1;
        if (flags & 1) return 0;   // only asks
        *once = 1;
        return 1;
    }
    *pending = 0;
    if (context) *context = *once & ~3u;
    return 1;
}
//= i32 InitOnceComplete(ptr, i32, ptr)
int x_InitOnceComplete(uint32_t *once, uint32_t flags, void *context) {
    *once = flags & 4 ? 0 : 2 | (context ? bl_guest(context) & ~3u : 0);
    bl_changed_signal();
    return 1;
}
//= i32 InitOnceExecuteOnce(ptr, i32, i32, ptr)
int x_InitOnceExecuteOnce(uint32_t *once, uint32_t function, uint32_t parameter, uint32_t *context) {
    uint32_t pending = 0;
    if (!x_InitOnceBeginInitialize(once, 0, &pending, context)) return 0;
    if (!pending) return 1;
    uint32_t *made = guest_calloc(1, 4);
    int ok = (int)bl_callback(bl_cpu, function, bl_guest(once), parameter, bl_guest(made), 0);
    x_InitOnceComplete(once, ok ? 0 : 4, *made ? H(*made) : NULL);
    if (ok && context) *context = *made;
    guest_free(made);
    return ok;
}

// ---- Heaps --------------------------------------------------------------------

//= ptr RtlAllocateHeap(i64, i32, i32) = x_HeapAlloc
//= i32 RtlFreeHeap(i64, i32, ptr) = x_HeapFree
//= ptr RtlReAllocateHeap(i64, i32, ptr, i32) = x_HeapReAlloc
//= i32 RtlSizeHeap(i64, i32, ptr) = x_HeapSize
//= i32 HeapValidate(i64, i32, ptr) => 1
//= i32 HeapSetInformation(i64, i32, ptr, i32) => 1
//= i32 HeapCompact(i64, i32) => 1048576
//= i32 GlobalMemoryStatusEx(ptr)
int x_GlobalMemoryStatusEx(uint32_t *to) {
    uint64_t all = (uint64_t)sysconf(_SC_PHYS_PAGES) * sysconf(_SC_PAGESIZE), *q = (uint64_t *)(to + 2);
    to[1] = 50;
    q[0] = all, q[1] = all / 2, q[2] = all, q[3] = all / 2;
    q[4] = q[5] = 0x7ffe0000, q[6] = 0;
    return 1;
}

// ---- Time ---------------------------------------------------------------------

//= q64 GetTickCount64()
uint64_t x_GetTickCount64(void) { return milliseconds(); }
//= void GetSystemTimePreciseAsFileTime(ptr) = x_GetSystemTimeAsFileTime
//= i32 SleepEx(i32, i32)
int x_SleepEx(uint32_t ms, int alertable) {
    x_Sleep(ms);
    return 0;
}

// ---- What the process is ------------------------------------------------------

//= i64 GetModuleHandleW(wstr) = x_GetModuleHandleA
//= i64 LoadLibraryW(wstr) = x_LoadLibraryA
//= i64 LoadLibraryExA(ptr, i64, i32)
int64_t x_LoadLibraryExA(const char *name, int64_t file, uint32_t flags) { return x_LoadLibraryA(name); }
//= i64 LoadLibraryExW(wstr, i64, i32)
int64_t x_LoadLibraryExW(const char *name, int64_t file, uint32_t flags) { return x_LoadLibraryA(name); }
//= i32 GetModuleHandleExA(i32, ptr, ptr)
int x_GetModuleHandleExA(uint32_t flags, const char *name, uint32_t *to) {
    // 4 asks for the module that an address is in.
    *to = flags & 4 ? bl_guest((void *)bl_image[0]) : (uint32_t)x_GetModuleHandleA(name);
    return *to != 0;
}
//= i32 GetModuleHandleExW(i32, ptr, ptr)
int x_GetModuleHandleExW(uint32_t flags, const utf16 *name, uint32_t *to) {
    char *s = flags & 4 || !name ? NULL : bl_narrow(name);
    int r = x_GetModuleHandleExA(flags, s, to);
    guest_free(s);
    return r;
}
//= ptr GetCommandLineW()
utf16 *x_GetCommandLineW(void) {
    static utf16 *line;
    if (!line) line = bl_widen(x_GetCommandLineA());
    return line;
}
//= void GetStartupInfoW(ptr) = x_GetStartupInfoA
//= i32 GetVersionExW|RtlGetVersion(ptr) = x_GetVersionExW
int x_GetVersionExW(struct version *to) {
    // The text is wide, and the rest as for bytes.
    uint32_t size = to->size;
    struct version one = {sizeof one};
    x_GetVersionExA(&one);
    to->major = one.major, to->minor = one.minor, to->build = one.build, to->platform = one.platform;
    if (size > 20) memset(to->pack, 0, size - 20);
    return 1;
}
//= void GetNativeSystemInfo(ptr) = x_GetSystemInfo
//= i32 GetHandleInformation(i64, ptr) => 0
//= i32 GetHostNameW(ptr, i32)
int x_GetHostNameW(utf16 *to, int room) {
    char name[256] = "";
    gethostname(name, sizeof name - 1);
    utf16 *w = bl_widen(name);
    int fits = (int)bl_wcslen(w) < room;
    if (fits) memcpy(to, w, (bl_wcslen(w) + 1) * 2);
    guest_free(w);
    return fits ? 0 : -1;
}
//= ptr EncodePointer|DecodePointer(ptr) = x_same_pointer
void *x_same_pointer(void *p) { return p; }
//= ptr AddVectoredExceptionHandler(i32, ptr) => 0
//= void RtlCaptureContext(ptr) => 0
//= i32 vDbgPrintExWithPrefix(ptr, i32, i32, ptr, ptr) => 0

// ---- The console --------------------------------------------------------------

//= i32 GetConsoleCP|GetConsoleOutputCP() => 65001
//= i32 SetConsoleCP|SetConsoleOutputCP(i32) => 1
//= ptr GetConsoleWindow() => 0
static int put_all(int fd, const char *from, size_t size) {
    for (size_t n = 0; n < size;) {
        ssize_t w = write(fd, from + n, size - n);
        if (w <= 0) {
            bl_fail();
            return 0;
        }
        n += w;
    }
    return 1;
}
//= i32 WriteConsoleA(i64, ptr, i32, ptr, ptr)
int x_WriteConsoleA(int64_t h, const char *from, uint32_t n, uint32_t *count, void *reserved) {
    int r = put_all(descriptor(h), from, n);
    if (count) *count = n;
    return r;
}
//= i32 WriteConsoleW(i64, ptr, i32, ptr, ptr)
int x_WriteConsoleW(int64_t h, const utf16 *from, uint32_t n, uint32_t *count, void *reserved) {
    size_t size = bl_to_utf8(from, n, NULL, 0);
    char *s = malloc(size + 1);
    bl_to_utf8(from, n, s, size);
    int r = put_all(descriptor(h), s, size);
    free(s);
    if (count) *count = n;
    return r;
}
//= i32 ReadConsoleA(i64, ptr, i32, ptr, ptr) = x_ReadConsoleA blocks
int x_ReadConsoleA(int64_t h, char *to, uint32_t room, uint32_t *count, void *control) {
    ssize_t n = read(descriptor(h), to, room);
    if (n < 0) {
        bl_fail();
        return 0;
    }
    if (count) *count = n;
    return 1;
}
//= i32 ReadConsoleW(i64, ptr, i32, ptr, ptr) = x_ReadConsoleW blocks
int x_ReadConsoleW(int64_t h, utf16 *to, uint32_t room, uint32_t *count, void *control) {
    // No byte becomes more than one unit.
    char *s = malloc(room + 1);
    ssize_t n = read(descriptor(h), s, room);
    if (n < 0) {
        bl_fail();
        free(s);
        return 0;
    }
    size_t units = bl_to_utf16(s, n, to, room);
    free(s);
    if (count) *count = units;
    return 1;
}
// A key press for one byte of input.
//= i32 ReadConsoleInputW(i64, ptr, i32, ptr) = x_ReadConsoleInputW blocks
int x_ReadConsoleInputW(int64_t h, uint16_t *to, uint32_t room, uint32_t *count) {
    char c;
    if (read(0, &c, 1) != 1) {
        *count = 0;
        return 0;
    }
    memset(to, 0, 20);
    to[0] = 1, to[2] = 1, to[4] = 1;
    to[5] = to[7] = c == '\n' ? '\r' : (uint8_t)c;
    *count = 1;
    return 1;
}
// Fails for files and pipes, by which programs tell them from the console.
//= i32 GetConsoleMode(i64, ptr)
int x_GetConsoleMode(int64_t h, uint32_t *mode) {
    if (!isatty(descriptor(h))) {
        bl_error(6);
        return 0;
    }
    *mode = 7;
    return 1;
}
//= i32 SetConsoleMode(i64, i32)
int x_SetConsoleMode(int64_t h, uint32_t mode) {
    if (!isatty(descriptor(h))) {
        bl_error(6);
        return 0;
    }
    return 1;
}
//= i32 SetConsoleTitleA(ptr)
int x_SetConsoleTitleA(const char *title) {
    if (isatty(1)) dprintf(1, "\033]0;%s\007", title);
    return 1;
}
//= i32 SetConsoleTitleW(wstr) = x_SetConsoleTitleA
//= i32 GetConsoleScreenBufferInfo(i64, ptr)
int x_GetConsoleScreenBufferInfo(int64_t h, uint16_t *to) {
    struct winsize w;
    if (ioctl(descriptor(h), TIOCGWINSZ, &w)) {
        bl_error(6);
        return 0;
    }
    memset(to, 0, 22);
    to[0] = w.ws_col, to[1] = w.ws_row, to[4] = 7;
    to[7] = w.ws_col - 1, to[8] = w.ws_row - 1, to[9] = w.ws_col, to[10] = w.ws_row;
    return 1;
}
// Terminals have red and blue the other way round.
static int colour(int c) { return (c & 1) << 2 | (c & 2) | (c >> 2 & 1); }
//= i32 SetConsoleTextAttribute(i64, i32)
int x_SetConsoleTextAttribute(int64_t h, uint32_t a) {
    int fd = descriptor(h);
    if (!isatty(fd)) return 1;
    int fore = (a & 255) == 7 ? 39 : (a & 8 ? 90 : 30) + colour(a);
    int back = (a >> 4 & 0x80 ? 100 : 40) + colour(a >> 4);
    if (a >> 4 & 8) back = 100 + colour(a >> 4);
    dprintf(fd, "\033[0;%d;%dm", fore, back == 40 ? 49 : back);
    return 1;
}
//= i32 SetConsoleCursorPosition(i64, i32)
int x_SetConsoleCursorPosition(int64_t h, uint32_t at) {
    int fd = descriptor(h);
    if (isatty(fd)) dprintf(fd, "\033[%u;%uH", (at >> 16) + 1, (at & 0xffff) + 1);
    return 1;
}
//= i32 FlushConsoleInputBuffer(i64)
int x_FlushConsoleInputBuffer(int64_t h) {
    tcflush(descriptor(h), TCIFLUSH);
    return 1;
}
//= void OutputDebugStringW(wstr) = x_OutputDebugStringW
void x_OutputDebugStringW(const char *s) {
    if (getenv("BINLIFT_DEBUG_STRINGS")) dprintf(2, "%s", s);
}
// The terminal keeps its own picture; there is nothing to fill.
//= i32 FillConsoleOutputCharacterW(i64, i16, i32, i32, ptr)
int x_FillConsoleOutputCharacterW(int64_t h, uint16_t c, uint32_t n, uint32_t at, uint32_t *written) {
    *written = n;
    return 1;
}

// ---- Still more of files ------------------------------------------------------

//= i32 RemoveDirectoryW(wpath)
int x_RemoveDirectoryW(const char *path) {
    if (!rmdir(path)) return 1;
    bl_fail();
    return 0;
}
//= i32 SetCurrentDirectoryW(wpath)
int x_SetCurrentDirectoryW(const char *path) {
    if (!chdir(path)) return 1;
    bl_fail();
    return 0;
}
//= i32 MoveFileW(wpath, wpath) = x_MoveFileA
//= i32 MoveFileExW(wpath, wpath, i32) = x_MoveFileExA
extern int x_CopyFileA(const char *, const char *, int);
//= i32 CopyFileW(wpath, wpath, i32) = x_CopyFileA
// Text for a buffer of wide characters: its length, or the room it needs.
static uint32_t give_wide(const char *s, utf16 *to, uint32_t room) {
    utf16 *w = bl_widen(s);
    uint32_t n = bl_wcslen(w);
    if (n < room) memcpy(to, w, (n + 1) * 2);
    else n++;
    guest_free(w);
    return n;
}
//= i32 GetCurrentDirectoryW(i32, ptr)
int x_GetCurrentDirectoryW(uint32_t room, utf16 *to) {
    char here[1024];
    if (!getcwd(here, sizeof here)) return 0;
    char *w = bl_windows_path(here);
    int n = give_wide(w, to, room);
    guest_free(w);
    return n;
}
//= i32 GetTempPathW|GetTempPath2W(i32, ptr) = x_GetTempPathW
int x_GetTempPathW(uint32_t room, utf16 *to) { return give_wide("C:\\tmp\\", to, room); }
//= i32 GetFullPathNameW(wstr, i32, ptr, ptr)
int x_GetFullPathNameW(const char *path, uint32_t room, utf16 *to, uint32_t *file) {
    char *unixed = bl_path(path), whole[2048], here[1024] = "";
    if (unixed[0] != '/') getcwd(here, sizeof here);
    snprintf(whole, sizeof whole, "%s%s%s", here, *here ? "/" : "", unixed);
    guest_free(unixed);
    char *w = bl_windows_path(whole);
    int n = give_wide(w, to, room);
    guest_free(w);
    if (file && (uint32_t)n < room) {
        utf16 *name = to;
        for (utf16 *s = to; *s; s++)
            if (*s == '\\' && s[1]) name = s + 1;
        *file = bl_guest(name);
    }
    return n;
}
//= i32 GetLongPathNameW(wstr, ptr, i32)
int x_GetLongPathNameW(const char *path, utf16 *to, uint32_t room) {
    char *unixed = bl_path(path);
    int there = !access(unixed, F_OK);
    guest_free(unixed);
    if (!there) {
        bl_error(2);
        return 0;
    }
    return give_wide(path, to, room);
}
//= i32 GetFinalPathNameByHandleW(i64, ptr, i32, i32)
int x_GetFinalPathNameByHandleW(int64_t h, utf16 *to, uint32_t room, uint32_t flags) {
    char path[1024];
    if (fcntl(descriptor(h), F_GETPATH, path)) {
        bl_error(6);
        return 0;
    }
    char *w = bl_windows_path(path);
    int n = give_wide(w, to, room);
    guest_free(w);
    return n;
}
//= i32 CompareFileTime(ptr, ptr)
int x_CompareFileTime(const void *a, const void *b) {
    uint64_t x = read_time(a), y = read_time(b);
    return x < y ? -1 : x > y;
}
static void put_time(void *to, struct timespec t) { write_time(to, (t.tv_sec + EPOCH) * 10000000 + t.tv_nsec / 100); }
// Attributes, when it was made, used and written, and its size.
static void describe(const struct stat *s, uint32_t *to) {
    int a = S_ISDIR(s->st_mode) ? 0x10 : 0;
    if (!(s->st_mode & S_IWUSR)) a |= 1;
    to[0] = a ? a : 0x80;
    put_time(to + 1, s->st_birthtimespec);
    put_time(to + 3, s->st_atimespec);
    put_time(to + 5, s->st_mtimespec);
}
//= i32 GetFileAttributesExA(path, i32, ptr)
int x_GetFileAttributesExA(const char *path, int level, uint32_t *to) {
    struct stat s;
    if (stat(path, &s)) {
        bl_fail();
        return 0;
    }
    describe(&s, to);
    to[7] = (uint64_t)s.st_size >> 32, to[8] = (uint32_t)s.st_size;
    return 1;
}
//= i32 GetFileAttributesExW(wpath, i32, ptr) = x_GetFileAttributesExA
//= i32 GetFileInformationByHandle(i64, ptr)
int x_GetFileInformationByHandle(int64_t h, uint32_t *to) {
    struct stat s;
    if (fstat(descriptor(h), &s)) {
        bl_fail();
        return 0;
    }
    describe(&s, to);
    to[7] = s.st_dev;
    to[8] = (uint64_t)s.st_size >> 32, to[9] = (uint32_t)s.st_size;
    to[10] = s.st_nlink;
    to[11] = (uint64_t)s.st_ino >> 32, to[12] = (uint32_t)s.st_ino;
    return 1;
}
//= i32 GetFileTime(i64, ptr, ptr, ptr)
int x_GetFileTime(int64_t h, void *created, void *used, void *written) {
    struct stat s;
    if (fstat(descriptor(h), &s)) {
        bl_fail();
        return 0;
    }
    if (created) put_time(created, s.st_birthtimespec);
    if (used) put_time(used, s.st_atimespec);
    if (written) put_time(written, s.st_mtimespec);
    return 1;
}
//= i32 GetFileSizeEx(i64, ptr)
int x_GetFileSizeEx(int64_t h, void *to) {
    struct stat s;
    if (fstat(descriptor(h), &s)) {
        bl_fail();
        return 0;
    }
    int64_t size = s.st_size;
    memcpy(to, &size, 8);
    return 1;
}
//= i32 SetFilePointerEx(i64, q64, ptr, i32)
int x_SetFilePointerEx(int64_t h, int64_t by, void *result, uint32_t from) {
    int64_t at = lseek(descriptor(h), by, from);
    if (at < 0) {
        bl_fail();
        return 0;
    }
    if (result) memcpy(result, &at, 8);
    return 1;
}
//= i64 FindFirstFileExW(wpath, i32, ptr, i32, ptr, i32)
int64_t x_FindFirstFileExW(const char *path, int level, struct find_data_wide *to, int search, void *filter, int flags) {
    return x_FindFirstFileW(path, to);
}
//= i64 CreateFileMappingW(i64, ptr, i32, i32, i32, wstr) = x_CreateFileMappingA

// ---- What programs for Vista and later ask of the locale, disks and strings ----
extern int x_SetEvent(int64_t), x_ReleaseMutex(int64_t), x_WaitForSingleObject(int64_t, uint32_t);
extern _Thread_local void *bl_cpu __asm("_bl.cpu");

//= i32 GetSystemDefaultUILanguage() => 1033
//= i32 EnumCalendarInfoW(i32, i32, i32, i32) => 1
//= i32 GetDiskFreeSpaceW(path, ptr, ptr, ptr, ptr) = w_GetDiskFreeSpaceA
//= i32 AreFileApisANSI() => 1
//= i32 PeekNamedPipe(i64, ptr, i32, ptr, ptr, ptr) => 0
//= ptr CharNextW(ptr)
utf16 *x_CharNextW(utf16 *s) { return *s ? s + 1 : s; }
//= i32 InterlockedCompareExchange(ptr, i32, i32)
int x_InterlockedCompareExchange(int *at, int to, int expected) {
    __atomic_compare_exchange_n(at, &expected, to, false, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST);
    return expected;
}
//= i32 SignalObjectAndWait(i64, i64, i32, i32) blocks
int x_SignalObjectAndWait(int64_t signal, int64_t wait, uint32_t milliseconds, int alertable) {
    if (!x_SetEvent(signal)) x_ReleaseMutex(signal);
    return x_WaitForSingleObject(wait, milliseconds);
}
//= i32 EnumSystemLocalesW(i32, i32)
int x_EnumSystemLocalesW(uint32_t callback, uint32_t flags) {
    utf16 *name = bl_widen("00000409");
    bl_callback(bl_cpu, callback, bl_guest(name), 0, 0, 0);
    guest_free(name);
    return 1;
}
// A SYSTEMTIME of universal time as the local one.
//= i32 SystemTimeToTzSpecificLocalTime(ptr, ptr, ptr)
int x_SystemTimeToTzSpecificLocalTime(const void *zone, const uint16_t *from, uint16_t *to) {
    struct tm m = {.tm_year = from[0] - 1900, .tm_mon = from[1] - 1, .tm_mday = from[3], .tm_hour = from[4], .tm_min = from[5], .tm_sec = from[6]};
    time_t t = timegm(&m);
    uint16_t milliseconds = from[7];
    localtime_r(&t, &m);
    uint16_t all[8] = {m.tm_year + 1900, m.tm_mon + 1, m.tm_wday, m.tm_mday, m.tm_hour, m.tm_min, m.tm_sec, milliseconds};
    memcpy(to, all, sizeof all);
    return 1;
}
// A string of COM has its length in bytes before it, and room of 8 bytes.
static utf16 *string_of(const utf16 *from, uint32_t length) {
    uint8_t *all = guest_calloc(1, 8 + (size_t)length * 2 + 2);
    uint32_t bytes = length * 2;
    memcpy(all + 4, &bytes, 4);
    if (from) memcpy(all + 8, from, bytes);
    return (utf16 *)(all + 8);
}
//= ptr SysAllocString#2(ptr)
utf16 *x_SysAllocString(const utf16 *from) { return from ? string_of(from, bl_wcslen(from)) : NULL; }
//= ptr SysAllocStringLen#4(ptr, i32)
utf16 *x_SysAllocStringLen(const utf16 *from, uint32_t length) { return string_of(from, length); }
//= i32 SysReAllocStringLen#5(ptr, ptr, i32)
int x_SysReAllocStringLen(uint32_t *string, const utf16 *from, uint32_t length) {
    utf16 *made = string_of(from, length);
    if (*string) guest_free((uint8_t *)H(*string) - 8);
    *string = bl_guest(made);
    return 1;
}
//= i32 SysStringLen#7(ptr)
int x_SysStringLen(const uint32_t *s) { return s ? s[-1] / 2 : 0; }
