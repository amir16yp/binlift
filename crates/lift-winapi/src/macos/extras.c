// Parts of the C library, the kernel and the list of processes that the other
// files for 64-bit programs do not have.
//
//= ptr _getcwd(ptr, i32)
//= ptr _strrev(ptr)
//= ptr _strset(ptr, i32)
//= void _assert(ptr, ptr, i32)
//= i32 system(ptr)
//= i32 CompareStringA(i32, i32, ptr, i32, ptr, i32)
//= i32 LCMapStringA(i32, i32, ptr, i32, ptr, i32)
//= i32 GetStringTypeA(i32, i32, ptr, i32, ptr)
//= i32 DosDateTimeToFileTime(i16, i16, ptr)
//= i32 LocalFileTimeToFileTime(ptr, ptr)
//= i32 SetFileTime(i64, ptr, ptr, ptr)
//= i32 SetHandleCount(i32)
//= i32 IsBadCodePtr(ptr) => 0
//= i32 IsBadReadPtr|IsBadWritePtr(ptr, i64) => 0
//= i32 InterlockedIncrement(ptr)
//= i32 InterlockedDecrement(ptr)
//= i32 InterlockedExchange(ptr, i32)
//= ptr GetEnvironmentStrings|GetEnvironmentStringsA()
//= i32 FreeEnvironmentStringsA(ptr)
//= void GlobalMemoryStatus(ptr)
//= void RtlUnwind(ptr, ptr, ptr, ptr)
//= i32 GetExitCodeProcess(i64, ptr)
//= i32 SuspendThread(ptr)
//= i32 TerminateThread(ptr, i32)
//= i32 GetDriveTypeA(ptr) => 3
//= i32 GlobalFlags|LocalFlags(ptr) => 0
//= ptr GlobalHandle|LocalHandle(ptr)
//= i32 SetProcessPriorityBoost(i64, i32) => 1
//= i32 SetProcessShutdownParameters(i32, i32) => 1
//= i32 CreateProcessA(ptr, ptr, ptr, ptr, i32, i32, ptr, ptr, ptr, ptr)
//= i64 CreateToolhelp32Snapshot(i32, i32)
//= i32 Module32First(i64, ptr)
//= i32 Module32Next(i64, ptr)
//= i32 Process32First(i64, ptr)
//= i32 Process32Next(i64, ptr)
//= i32 EnumSystemLocalesA(cpu, ptr, i32)
//= void FatalAppExitA(i32, ptr)
//= ptr CharUpperA(ptr)
//= ptr CharLowerA(ptr)
//= i32 CharToOemBuffA|OemToCharBuffA(ptr, ptr, i32) = w_CharToOemBuffA

#include "windows_api.h"
#include <ctype.h>
#include <errno.h>
#include <mach-o/dyld.h>
#include <pthread.h>
#include <sys/stat.h>
#include <sys/sysctl.h>
#include <sys/time.h>
#include <unistd.h>

// ---- The C library ------------------------------------------------------------

char *w__getcwd(char *to, int room) {
    char here[1024];
    if (!getcwd(here, sizeof here)) return NULL;
    char *w = bl_windows_path(here), *r = NULL;
    if (!to) return w;
    if (strlen(w) < (size_t)room) r = strcpy(to, w);
    free(w);
    return r;
}
char *w__strrev(char *s) {
    for (size_t i = 0, j = strlen(s); j > i + 1; i++, j--) {
        char c = s[i];
        s[i] = s[j - 1], s[j - 1] = c;
    }
    return s;
}
char *w__strset(char *s, int c) { return memset(s, c, strlen(s)); }
void w__assert(const char *what, const char *file, int line) {
    fprintf(stderr, "binlift: assertion failed: %s, file %s, line %d\n", what, file, line);
    abort();
}
// Commands of Windows cannot be run.
int w_system(const char *command) { return command ? -1 : 0; }

// ---- Text ---------------------------------------------------------------------

extern int text_order(uint32_t, uint32_t, const utf16 *, int, const utf16 *, int) __asm("_text.order");
extern int text_types(uint32_t, const utf16 *, int, uint16_t *) __asm("_text.types");
extern int text_map(uint32_t, uint32_t, const utf16 *, int, utf16 *, int) __asm("_text.map");

// Each byte as a character of its own.
static utf16 *spread(const char *s, int *count) {
    int n = *count < 0 ? (int)strlen(s) + 1 : *count;
    utf16 *w = malloc((n + 1) * sizeof *w);
    for (int i = 0; i < n; i++) w[i] = (uint8_t)s[i];
    w[n] = 0;
    *count = n;
    return w;
}
int w_CompareStringA(uint32_t locale, uint32_t flags, const char *a, int na, const char *b, int nb) {
    int ca = na, cb = nb;
    utf16 *wa = spread(a, &ca), *wb = spread(b, &cb);
    int r = text_order(locale, flags, wa, na < 0 ? -1 : ca, wb, nb < 0 ? -1 : cb);
    free(wa), free(wb);
    return r;
}
int w_LCMapStringA(uint32_t locale, uint32_t flags, const char *from, int count, char *to, int room) {
    int n = count;
    utf16 *wide = spread(from, &n), *mapped = malloc((n + 1) * sizeof *mapped);
    int r;
    if (flags & 0x400) {
        r = text_map(locale, flags, wide, n, (utf16 *)to, room);   // a sort key, which is bytes
    } else if (!room) {
        r = n;
    } else {
        r = text_map(locale, flags, wide, n, mapped, n);
        if (r > room) r = 0, bl_error(122);
        // What is not ASCII stays as it is, so that UTF-8 stays whole.
        for (int i = 0; i < r; i++) to[i] = (uint8_t)from[i] < 128 ? mapped[i] : from[i];
    }
    free(wide), free(mapped);
    return r;
}
int w_GetStringTypeA(uint32_t locale, uint32_t what, const char *s, int count, uint16_t *to) {
    utf16 *wide = spread(s, &count);
    int r = text_types(what, wide, count, to);
    free(wide);
    return r;
}

// ---- Times of files -----------------------------------------------------------

// Times of files count 100 ns from 1601.
#define EPOCH 11644473600ll

int w_DosDateTimeToFileTime(uint16_t date, uint16_t time, uint64_t *to) {
    struct tm t = {.tm_year = (date >> 9) + 80, .tm_mon = (date >> 5 & 15) - 1, .tm_mday = date & 31,
        .tm_hour = time >> 11, .tm_min = time >> 5 & 63, .tm_sec = (time & 31) * 2};
    *to = (uint64_t)(timegm(&t) + EPOCH) * 10000000;
    return 1;
}
int w_LocalFileTimeToFileTime(const uint64_t *from, uint64_t *to) {
    time_t at = (time_t)(*from / 10000000 - EPOCH);
    struct tm t;
    localtime_r(&at, &t);
    *to = *from - (int64_t)t.tm_gmtoff * 10000000;
    return 1;
}
int w_SetFileTime(int64_t h, const uint64_t *created, const uint64_t *accessed, const uint64_t *written) {
    int f = (int)(h / 4 - 1);
    struct stat s;
    if (fstat(f, &s)) {
        bl_fail();
        return 0;
    }
    struct timeval times[2];
    const uint64_t *given[2] = {accessed, written};
    struct timespec was[2] = {s.st_atimespec, s.st_mtimespec};
    for (int i = 0; i < 2; i++) {
        int64_t v = given[i] ? (int64_t)*given[i] : 0;
        times[i].tv_sec = v > 0 ? v / 10000000 - EPOCH : was[i].tv_sec;
        times[i].tv_usec = v > 0 ? v / 10 % 1000000 : was[i].tv_nsec / 1000;
    }
    if (!futimes(f, times)) return 1;
    bl_fail();
    return 0;
}

// ---- Odds and ends of the kernel ----------------------------------------------

int w_SetHandleCount(int count) { return count; }
void *w_GlobalHandle(void *p) { return p; }
void *w_LocalHandle(void *p) { return p; }
int w_InterlockedIncrement(int *p) { return __atomic_add_fetch(p, 1, __ATOMIC_SEQ_CST); }
int w_InterlockedDecrement(int *p) { return __atomic_sub_fetch(p, 1, __ATOMIC_SEQ_CST); }
int w_InterlockedExchange(int *p, int v) { return __atomic_exchange_n(p, v, __ATOMIC_SEQ_CST); }

extern char **environ;
char *w_GetEnvironmentStrings(void) {
    size_t n = 1;
    for (char **e = environ; *e; e++) n += strlen(*e) + 1;
    char *all = calloc(1, n + 1), *to = all;
    for (char **e = environ; *e; e++) to = stpcpy(to, *e) + 1;
    return all;
}
char *w_GetEnvironmentStringsA(void) { return w_GetEnvironmentStrings(); }
int w_FreeEnvironmentStringsA(void *p) {
    free(p);
    return 1;
}
struct memory_status { uint32_t size, load; uint64_t total, available, page_total, page_available, virtual_total, virtual_available; };
void w_GlobalMemoryStatus(struct memory_status *to) {
    uint64_t total = 0;
    size_t n = sizeof total;
    sysctlbyname("hw.memsize", &total, &n, NULL, 0);
    *to = (struct memory_status){sizeof *to, 25, total, total / 2, total * 2, total, 1ull << 47, 1ull << 46};
}
void w_RtlUnwind(void *frame, void *to, void *record, void *value) {
    fprintf(stderr, "binlift: the program unwinds after an exception, which is not supported\n");
    _exit(70);
}

// Only this process is known to have not ended.
int w_GetExitCodeProcess(int64_t h, uint32_t *to) {
    if (h != -1) {
        bl_error(6);
        return 0;
    }
    *to = 259;
    return 1;
}

// ---- Threads ------------------------------------------------------------------

// As threads.ll has them: a thread waits while it is suspended, and all of the
// program's code runs under one lock.
struct thread_object { int kind, references, ended, suspended, number, code; };
extern pthread_cond_t changed __asm("_bl.changed");
extern pthread_mutex_t lock __asm("_bl.lock");
extern int thread_id(void) __asm("_threads.id");
extern void thread_exit(void *cpu, int code) __asm("_threads.exit");

// Only a thread that waits already, or the caller itself, can be stopped.
int w_SuspendThread(struct thread_object *t) {
    bool real = (int64_t)t > 0x100000;
    if (real && t->suspended) return t->suspended++;
    if (!real || t->number != thread_id()) {
        fprintf(stderr, "binlift: a thread cannot be suspended while another one runs it\n");
        bl_error(50);
        return -1;
    }
    t->suspended = 1;
    while (t->suspended) pthread_cond_wait(&changed, &lock);
    return 0;
}
// Only the caller can be ended.
int w_TerminateThread(struct thread_object *t, int code) {
    if ((int64_t)t == -2 || ((int64_t)t > 0x100000 && t->number == thread_id())) thread_exit(bl_cpu, code);
    fprintf(stderr, "binlift: a thread cannot be ended from another one\n");
    bl_error(50);
    return 0;
}

// ---- Processes and modules ----------------------------------------------------

int w_CreateProcessA(const char *application, const char *line, void *process, void *thread, int inherit, int flags,
                     void *environment, const char *directory, void *startup, void *information) {
    fprintf(stderr, "binlift: the program starts %s, which cannot be run from here\n", application ? application : line ? line : "a program");
    bl_error(2);
    return 0;
}

// Only this program can be seen, and of its modules only itself.
#define SNAPSHOT 0x5e000000
static int module_at, process_at;
int64_t w_CreateToolhelp32Snapshot(uint32_t what, uint32_t id) {
    module_at = process_at = 0;
    return SNAPSHOT;
}
static const char *own_path(void) {
    static char path[1024];
    uint32_t n = sizeof path;
    if (_NSGetExecutablePath(path, &n)) path[0] = 0;
    return path;
}
static const char *own_name(void) {
    const char *slash = strrchr(own_path(), '/');
    return slash ? slash + 1 : own_path();
}
struct module_entry {
    uint32_t size, module, process, global_uses, process_uses;
    uint64_t base;
    uint32_t length;
    uint64_t handle;
    char name[256], path[260];
};
static int module_next(struct module_entry *to) {
    if (module_at++) {
        bl_error(18);
        return 0;
    }
    to->module = 1, to->process = getpid(), to->global_uses = to->process_uses = 1;
    to->base = to->handle = bl_image[0], to->length = bl_image[1];
    snprintf(to->name, sizeof to->name, "%s", own_name());
    snprintf(to->path, sizeof to->path, "%s", own_path());
    return 1;
}
int w_Module32First(int64_t h, struct module_entry *to) {
    module_at = 0;
    return module_next(to);
}
int w_Module32Next(int64_t h, struct module_entry *to) { return module_next(to); }
struct process_entry {
    uint32_t size, uses, process;
    uint64_t heap;
    uint32_t module, threads, parent;
    int32_t priority;
    uint32_t flags;
    char name[260];
};
int w_Process32First(int64_t h, struct process_entry *to) {
    process_at = 1;
    to->uses = 0, to->process = getpid(), to->heap = 0, to->module = 0, to->threads = 1, to->parent = getppid();
    to->priority = 8, to->flags = 0;
    snprintf(to->name, sizeof to->name, "%s", own_name());
    return 1;
}
int w_Process32Next(int64_t h, struct process_entry *to) {
    bl_error(18);
    return 0;
}

// The one locale there is, as eight hexadecimal digits.
int w_EnumSystemLocalesA(void *cpu, uint64_t f, uint32_t flags) {
    static char name[] = "00000409";
    bl_callback(cpu, f, (uint64_t)name, 0, 0, 0);
    return 1;
}
void w_FatalAppExitA(uint32_t action, const char *message) {
    fprintf(stderr, "binlift: the program ends: %s\n", message ? message : "");
    exit(1);
}

// One character, or a string changed in place.
static void *change_case(void *p, int (*to)(int)) {
    if ((uintptr_t)p < 0x10000) return (void *)(uintptr_t)to((uintptr_t)p);
    for (uint8_t *c = p; *c; c++) *c = to(*c);
    return p;
}
void *w_CharUpperA(void *p) { return change_case(p, toupper); }
void *w_CharLowerA(void *p) { return change_case(p, tolower); }
int w_CharToOemBuffA(const char *from, char *to, uint32_t n) {
    memmove(to, from, n);
    return 1;
}
