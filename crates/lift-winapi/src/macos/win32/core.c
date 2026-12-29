// What every 32-bit Windows program needs on macOS: its window of memory, a CPU
// state and a stack per thread, computed calls and errors.
//
// One thread at a time runs lifted code: it holds `lock`. That makes LOCK
// prefixes and the memory model of x86 hold without further effort.
#include <errno.h>
#include <limits.h>
#include <pthread.h>
#include <sched.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/time.h>
#include <unistd.h>
#include "guest.h"

// ---- The program ------------------------------------------------------------

struct program { uint32_t abi, zero; uint64_t entry; const struct { uint64_t key; void (*f)(void *); } *table; uint64_t count; const struct data *data; };
struct data { uint64_t count; const struct { uint64_t to, length; const void *bytes; } *rows; };
extern const struct { void (*f)(void *); const char *name; } apis[] __asm("_bl.apis");
extern const uint64_t api_count __asm("_bl.api_count");
extern const struct { uint64_t slot; const void *value; } imports[] __asm("_bl.imports");
extern const uint64_t import_count __asm("_bl.import_count");
extern const uint64_t code_ranges[][2] __asm("_bl.code");
extern const uint64_t code_count __asm("_bl.code_count");
// Host address and size of the image, and the address of its TLS directory.
extern const uint64_t image[3] __asm("_bl.image");

extern void *x86_state_new(uint8_t mode);
extern void x86_state_free(void *);

static const struct program *the_program;
// The replaced functions are at these addresses, sixteen bytes apart.
#define APIS 0xfe000000u
// Callbacks return here.
#define RETURN 0xffff0000u

#define REGISTER(cpu, at) (*(uint32_t *)((char *)(cpu) + (at)))
#define ESP(cpu) REGISTER(cpu, ${rsp})
#define EAX(cpu) REGISTER(cpu, ${rax})
#define EIP(cpu) REGISTER(cpu, ${rip})

static void die(void) {
    fflush(NULL);
    _exit(70);
}

// ---- Memory -----------------------------------------------------------------

// Pages in units of 64 KiB, which is what VirtualAlloc gives out: for each, the
// number of units of the region that begins there, -1 inside one, 0 if free.
#define UNIT 0x10000u
#define UNITS 0x7f00
static int32_t units[UNITS];
static pthread_mutex_t memory_lock = PTHREAD_MUTEX_INITIALIZER;

static void commit(guest at, size_t size) {
    if (mmap(H(at), size, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON | MAP_FIXED, -1, 0) == MAP_FAILED) {
        fprintf(stderr, "binlift: out of memory at %#x\n", at);
        die();
    }
}
static void *take(guest at, size_t size) {
    size_t n = (size + UNIT - 1) / UNIT;
    if (!n || n > UNITS) return NULL;
    pthread_mutex_lock(&memory_lock);
    size_t from = at / UNIT;
    if (at) {
        for (size_t i = from; i < from + n; i++)
            if (i >= UNITS || units[i]) goto full;
    } else {
        // From the top, away from where programs ask to be.
        size_t run = 0, i = UNITS;
        while (run < n) {
            if (i == 1) goto full;
            run = units[--i] ? 0 : run + 1;
        }
        from = i;
    }
    units[from] = n;
    for (size_t i = from + 1; i < from + n; i++) units[i] = -1;
    commit(from * UNIT, n * UNIT);
    pthread_mutex_unlock(&memory_lock);
    return H(from * UNIT);
full:
    pthread_mutex_unlock(&memory_lock);
    return NULL;
}
void *guest_pages(guest at, size_t size) { return take(at / UNIT * UNIT, size + at % UNIT); }
int guest_release(void *p) {
    size_t i = bl_guest(p) / UNIT;
    if (i >= UNITS || units[i] <= 0) return 0;
    pthread_mutex_lock(&memory_lock);
    size_t n = units[i];
    mmap(H(i * UNIT), n * UNIT, PROT_NONE, MAP_PRIVATE | MAP_ANON | MAP_FIXED | MAP_NORESERVE, -1, 0);
    memset(units + i, 0, n * sizeof *units);
    pthread_mutex_unlock(&memory_lock);
    return 1;
}
int guest_region(guest a, guest *base, size_t *size) {
    size_t i = a / UNIT;
    if (i >= UNITS || !units[i]) return 0;
    while (units[i] < 0) i--;
    *base = i * UNIT, *size = (size_t)units[i] * UNIT;
    return 1;
}
void *guest_mmap(void *at, size_t size, int protection, int flags, int file, long long offset) {
    void *p = take(0, size);
    if (!p) return MAP_FAILED;
    if (file >= 0 && pread(file, p, size, offset) < 0) return MAP_FAILED;
    return p;
}
int guest_munmap(void *p, size_t size) { return guest_release(p) ? 0 : -1; }

// Small blocks come in sizes of powers of two, large ones are pages. Each has
// its size in the sixteen bytes before it.
struct header { uint32_t class, size; uint64_t next; };
static struct header *freed[12];
static uint8_t *chunk, *chunk_end;

void *guest_malloc(size_t size) {
    if (size > 0x7e000000) return NULL;
    int class = 0;
    while (class < 11 && (32u << class) < size + 16) class++;
    struct header *h;
    pthread_mutex_lock(&memory_lock);
    h = freed[class];
    if (class < 11 && h) freed[class] = (struct header *)(uintptr_t)h->next;
    else h = NULL;
    pthread_mutex_unlock(&memory_lock);
    if (!h && class < 11 && (32u << class) >= size + 16) {
        size_t block = 32u << class;
        if (chunk_end - chunk < (ptrdiff_t)block) {
            chunk = take(0, 1 << 20);
            if (!chunk) return NULL;
            chunk_end = chunk + (1 << 20);
        }
        h = (struct header *)chunk, chunk += block;
    } else if (!h) {
        class = 11;
        h = take(0, size + 16);
        if (!h) return NULL;
    }
    h->class = class, h->size = size;
    return h + 1;
}
static bool inside(const void *p) { return (uintptr_t)p >> 32 == GUEST_BASE >> 32; }
void guest_free(void *p) {
    if (!p) return;
    // What the system's libraries allocated is theirs.
    if (!inside(p)) {
        free(p);
        return;
    }
    struct header *h = (struct header *)p - 1;
    if (h->class == 11) {
        guest_release(h);
        return;
    }
    pthread_mutex_lock(&memory_lock);
    h->next = (uintptr_t)freed[h->class], freed[h->class] = h;
    pthread_mutex_unlock(&memory_lock);
}
size_t guest_size(const void *p) { return ((const struct header *)p - 1)->size; }
void *guest_calloc(size_t n, size_t size) {
    void *p = guest_malloc(n * size);
    if (p) memset(p, 0, n * size);
    return p;
}
void *guest_realloc(void *p, size_t size) {
    if (!p) return guest_malloc(size);
    if (!inside(p)) return realloc(p, size);
    struct header *h = (struct header *)p - 1;
    // In place while it fits, large blocks in their pages: programs shrink a
    // block and go on using what points into it, as Windows lets them.
    size_t room = 0, length;
    guest base;
    if (h->class < 11) room = 32u << h->class;
    else if (guest_region(bl_guest(h), &base, &length)) room = length;
    if (size < room && size + 16 <= room) {
        h->size = size;
        return p;
    }
    void *n = guest_malloc(size);
    if (!n) return NULL;
    memcpy(n, p, h->size < size ? h->size : size);
    guest_free(p);
    return n;
}
char *guest_strdup(const char *s) { return strcpy(guest_malloc(strlen(s) + 1), s); }

// The address as the program has it. NULL and numbers stay.
void *bl_host(guest a) __asm("_bl32.host");
void *bl_host(guest a) { return H(a); }
guest bl_guest(const void *p) {
    uintptr_t v = (uintptr_t)p;
    if (inside(p) || v < 0x10000) return v;
    if (p >= (const void *)apis && p < (const void *)(apis + api_count))
        return APIS + 16 * (guest)(((const char *)p - (const char *)apis) / sizeof *apis);
    fprintf(stderr, "binlift: the address %p is outside what the program can reach\n", p);
    die();
    return 0;
}
guest bl_named(const char *name) {
    for (uint64_t i = 0; i < api_count; i++)
        if (apis[i].f && !strcmp(apis[i].name, name)) return APIS + 16 * i;
    return 0;
}

// ---- Traps ------------------------------------------------------------------

static void trapped(void *cpu, const char *what, int n) {
    fprintf(stderr, "binlift: %s %#x at %#x\n", what, n, EIP(cpu));
    die();
}
void x86_int(void *cpu, int n) { trapped(cpu, "unhandled interrupt", n); }
void x86_fault(void *cpu, int n) { trapped(cpu, "unhandled CPU fault", n); }
void x86_undefined(void *cpu, int n) { trapped(cpu, "undefined instruction", n); }
void x86_halt(void *cpu, int n) { trapped(cpu, "HLT", n); }
void x86_syscall(void *cpu, int n) { trapped(cpu, "direct system call", n); }
void x86_vmx(void *cpu, int n) { trapped(cpu, "virtualization instruction", n); }
uint64_t x86_in(void *cpu, int port, int bytes) { trapped(cpu, "port access", port); return 0; }
void x86_out(void *cpu, int port, int bytes, int value) { trapped(cpu, "port access", port); }

// ---- Threads ----------------------------------------------------------------

static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t changed = PTHREAD_COND_INITIALIZER;
static int threads = 1;
static uint32_t next_id = 4;
_Thread_local void *bl_cpu __asm("_bl.cpu");
_Thread_local uint8_t *bl_teb;
int bl_argc;
char **bl_argv;

void bl_enter(void) __asm("_bl.enter");
void bl_leave(void) __asm("_bl.leave");
_Thread_local struct bl_control *bl_control;
void (*bl_die_here)(void);
// With the lock held: wait while this thread is suspended, and end it if
// another has ended it.
static void gate(void) {
    struct bl_control *c = bl_control;
    if (!c) return;
    while (c->suspended > 0 && !c->killed) pthread_cond_wait(&changed, &lock);
    if (c->killed && bl_die_here) bl_die_here();
}
void bl_enter(void) { pthread_mutex_lock(&lock), gate(); }
void bl_leave(void) { pthread_mutex_unlock(&lock); }
void blrt_tick(void *cpu) {
    *(int32_t *)((char *)cpu + ${budget}) = 200000;
    if (threads <= 1) return;
    bl_leave();
    sched_yield();
    bl_enter();
}
uint32_t bl_new_id(void) { return __atomic_fetch_add(&next_id, 4, __ATOMIC_SEQ_CST); }
// Wait, with the lock given up, for something to change.
void bl_changed_wait(int64_t milliseconds) {
    if (milliseconds < 0) {
        pthread_cond_wait(&changed, &lock);
        gate();
        return;
    }
    struct timeval now;
    gettimeofday(&now, NULL);
    int64_t ns = now.tv_usec * 1000ll + (milliseconds % 1000) * 1000000;
    struct timespec until = {now.tv_sec + milliseconds / 1000 + ns / 1000000000, ns % 1000000000};
    pthread_cond_timedwait(&changed, &lock, &until);
    gate();
}
void bl_changed_signal(void) { pthread_cond_broadcast(&changed); }

uint64_t bl_callback(void *cpu, uint64_t f, uint64_t a, uint64_t b, uint64_t c, uint64_t d) __asm("_bl.callback");

static const uint32_t *tls_directory(void) { return image[2] ? (const uint32_t *)image[2] : NULL; }
// 1 process start, 2 thread start, 3 its end.
static void tls_callbacks(void *cpu, uint32_t reason) {
    const uint32_t *d = tls_directory();
    if (!d || !d[3]) return;
    for (const uint32_t *f = H(d[3]); *f; f++) bl_callback(cpu, *f, (uint32_t)image[0], reason, 0, 0);
}

// The state of a new thread, with its stack, thread block and thread-local
// variables. To be called by the thread itself.
void *bl_thread_start(uint32_t id, size_t stack_size) {
    void *cpu = x86_state_new(0);
    if (!stack_size || stack_size < 0x100000) stack_size = 0x100000;
    uint8_t *stack = guest_pages(0, stack_size);
    uint32_t *teb = guest_pages(0, 0x10000);
    if (!stack || !teb) {
        fprintf(stderr, "binlift: no memory for a thread\n");
        die();
    }
    uint32_t *peb = teb + 0x400;
    ESP(cpu) = bl_guest(stack + stack_size - 256);
    *(int32_t *)((char *)cpu + ${budget}) = 200000;
    *(uint64_t *)((char *)cpu + ${fs_base}) = bl_guest(teb);
    // Loading a segment register reads a descriptor table, which programs of
    // Windows have no part in: theirs is empty, so nothing changes. The
    // selectors are those that Windows has: ES, CS, SS, DS, FS and GS.
    static uint8_t *no_descriptors;
    if (!no_descriptors) no_descriptors = guest_pages(0, 0x10000);
    *(uint64_t *)((char *)cpu + ${gdt_base}) = bl_guest(no_descriptors);
    memcpy((char *)cpu + ${selectors}, (uint16_t[6]){0x23, 0x1b, 0x23, 0x23, 0x3b, 0}, 12);
    teb[0] = 0xffffffff;   // no exception handlers
    teb[1] = bl_guest(stack + stack_size), teb[2] = bl_guest(stack);
    teb[6] = bl_guest(teb), teb[8] = 4, teb[9] = id;
    teb[12] = bl_guest(peb);
    peb[2] = (uint32_t)image[0];
    bl_teb = (uint8_t *)teb;
    bl_cpu = cpu;
    const uint32_t *d = tls_directory();
    if (d) {
        *(uint32_t *)H(d[2]) = 0;
        size_t length = d[1] - d[0];
        uint8_t *block = guest_calloc(1, length + d[4] + 16);
        memcpy(block, H(d[0]), length);
        uint32_t *array = guest_calloc(64, 4);
        array[0] = bl_guest(block);
        teb[11] = bl_guest(array);
    }
    return cpu;
}
void bl_thread_end(void *cpu) {
    tls_callbacks(cpu, 3);
    const uint32_t *teb = (const uint32_t *)bl_teb;
    guest_release(H(teb[2]));
    guest_release(bl_teb);
    x86_state_free(cpu);
}
void bl_count_threads(int by) __asm("_bl32.count_threads");
void bl_count_threads(int by) { __atomic_fetch_add(&threads, by, __ATOMIC_SEQ_CST); }

// ---- Running ----------------------------------------------------------------

static void (*find(uint32_t at))(void *) {
    uint64_t low = 0, high = the_program->count;
    while (low < high) {
        uint64_t mid = (low + high) / 2;
        if (the_program->table[mid].key == at) return the_program->table[mid].f;
        if (the_program->table[mid].key < at) low = mid + 1;
        else high = mid;
    }
    return NULL;
}
// Run from the program counter until it is `until`. The dispatcher of the
// lifted code calls this for computed calls.
void blrt_call_indirect(void *cpu, uint64_t until) {
    for (;;) {
        uint32_t at = EIP(cpu);
        if (at == (uint32_t)until) return;
        uint32_t n = (at - APIS) / 16;
        if (at >= APIS && n < api_count) {
            if (!apis[n].f) {
                fprintf(stderr, "binlift: the program called %s, which is not mapped to this system\n", apis[n].name);
                die();
            }
            apis[n].f(cpu);
            continue;
        }
        void (*f)(void *) = find(at);
        if (!f) {
            const char *what = "the program jumped to %#x, where nothing is";
            for (uint64_t i = 0; i < code_count; i++)
                if (at >= code_ranges[i][0] && at < code_ranges[i][1]) what = "the lifter missed the code at %#x";
            fputs("binlift: ", stderr);
            fprintf(stderr, what, at);
            // A call leaves the way back on the stack.
            uint32_t esp = ESP(cpu);
            if (esp) fprintf(stderr, " (the stack has %#x, %#x, %#x, %#x)", ((uint32_t *)H(esp))[0], ((uint32_t *)H(esp))[1],
                             ((uint32_t *)H(esp))[2], ((uint32_t *)H(esp))[3]);
            fputc('\n', stderr);
            die();
        }
        f(cpu);
    }
}
// Call a function of the program with up to four arguments. One that takes
// fewer does not mind the others.
uint64_t bl_callback(void *cpu, uint64_t f, uint64_t a, uint64_t b, uint64_t c, uint64_t d) {
    uint32_t esp = ESP(cpu), eip = EIP(cpu);
    int32_t *depth = (int32_t *)((char *)cpu + ${depth}), was = *depth;
    *depth = 0;
    uint32_t top = ((esp - 64) & ~15u) - 32;
    uint32_t *stack = H(top);
    stack[0] = RETURN, stack[1] = a, stack[2] = b, stack[3] = c, stack[4] = d, stack[5] = 0;
    ESP(cpu) = top;
    EIP(cpu) = f;
    blrt_call_indirect(cpu, RETURN);
    ESP(cpu) = esp, EIP(cpu) = eip;
    *depth = was;
    return (uint64_t)(int64_t)(int32_t)EAX(cpu);
}
// The same with six arguments.
uint64_t bl_callback6(void *cpu, uint64_t f, uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e, uint64_t g) {
    uint32_t esp = ESP(cpu), eip = EIP(cpu);
    int32_t *depth = (int32_t *)((char *)cpu + ${depth}), was = *depth;
    *depth = 0;
    uint32_t top = ((esp - 64) & ~15u) - 32;
    uint32_t *stack = H(top);
    stack[0] = RETURN, stack[1] = a, stack[2] = b, stack[3] = c, stack[4] = d, stack[5] = e, stack[6] = g;
    ESP(cpu) = top;
    EIP(cpu) = f;
    blrt_call_indirect(cpu, RETURN);
    ESP(cpu) = esp, EIP(cpu) = eip;
    *depth = was;
    return (uint64_t)(int64_t)(int32_t)EAX(cpu);
}

// ---- Errors -----------------------------------------------------------------

void bl_error(int code) __asm("_bl.error");
void bl_error(int code) { *(uint32_t *)(bl_teb + 0x34) = code; }
void bl_fail(void) __asm("_bl.fail");
void bl_fail(void) {
    static const struct { int from, to; } errors[] = {{EPERM, 5}, {ENOENT, 2}, {EBADF, 6}, {ENOMEM, 8}, {EACCES, 5}, {EEXIST, 183},
        {ENOTDIR, 3}, {EISDIR, 5}, {EINVAL, 87}, {ENOSPC, 112}, {ENOTEMPTY, 145}};
    int code = 31;
    for (size_t i = 0; i < sizeof errors / sizeof *errors; i++)
        if (errors[i].from == errno) code = errors[i].to;
    bl_error(code);
}
int bl_result(int r) __asm("_bl.result");
int bl_result(int r) {
    if (r) bl_fail();
    return !r;
}

// ---- DLLs -------------------------------------------------------------------

// Those that came with the program are in its image. Loading one starts it, and
// when it is loaded again after being freed, it has its data as at first.
struct module { const char *name; uint32_t base, size, entry, at_start; };
extern const struct module modules[] __asm("_bl.modules");
extern const uint64_t module_count __asm("_bl.module_count");
extern const struct { const char *name; uint32_t module, ordinal, at; } module_exports[] __asm("_bl.module_exports");
extern const uint64_t module_export_count __asm("_bl.module_export_count");
static struct { int users; bool used; } module_state[64];
uint32_t bl_module_open(const char *name) __asm("_bl32.module_open");
int bl_module_close(uint32_t handle) __asm("_bl32.module_close");

static guest import_value(const void *value);
static int module_of(uint32_t address);
// Start or free each module that module i imports from, as Windows does with a
// DLL's own DLLs: they are ready before it is.
static void needed(int i, bool open) {
    bool done[64] = {false};
    for (uint64_t k = 0; k < import_count; k++) {
        if ((uint32_t)imports[k].slot - modules[i].base >= modules[i].size || (uintptr_t)imports[k].value >> 32) continue;
        int j = module_of((uintptr_t)imports[k].value);
        if (j < 0 || j == i || done[j]) continue;
        done[j] = true;
        if (open) bl_module_open(modules[j].name);
        else bl_module_close(modules[j].base);
    }
}
static int module_of(uint32_t address) {
    for (uint64_t i = 0; i < module_count && i < 64; i++)
        if (address - modules[i].base < modules[i].size) return i;
    return -1;
}
// The one that a name or path is of, or -1.
static int module_named(const char *name) {
    const char *file = name + strlen(name);
    while (file > name && file[-1] != '\\' && file[-1] != '/') file--;
    size_t n = strlen(file);
    for (uint64_t i = 0; i < module_count && i < 64; i++)
        if (!strcasecmp(file, modules[i].name) || (!strchr(file, '.') && !strncasecmp(file, modules[i].name, n) &&
                                                   !strcasecmp(modules[i].name + n, ".dll")))
            return i;
    return -1;
}
static void restore(int i) {
    const struct module *m = &modules[i];
    memset(H(m->base), 0, m->size);
    for (uint64_t r = 0; r < the_program->data->count; r++)
        if (the_program->data->rows[r].to - m->base < m->size || (the_program->data->rows[r].to - GUEST_BASE) - m->base < m->size)
            memcpy(H(the_program->data->rows[r].to), the_program->data->rows[r].bytes, the_program->data->rows[r].length);
    for (uint64_t k = 0; k < import_count; k++)
        if ((uint32_t)imports[k].slot - m->base < m->size) *(uint32_t *)H(imports[k].slot) = import_value(imports[k].value);
}
// The handle of a module, which is its address, or 0 if there is no such one.
uint32_t bl_module_find(const char *name) __asm("_bl32.module_find");
uint32_t bl_module_find(const char *name) {
    int i = module_named(name);
    return i < 0 ? 0 : modules[i].base;
}
uint32_t bl_module_open(const char *name) __asm("_bl32.module_open");
uint32_t bl_module_open(const char *name) {
    int i = module_named(name);
    if (i < 0) return 0;
    if (!module_state[i].users++) {
        if (module_state[i].used) restore(i);
        module_state[i].used = true;
        needed(i, true);
        if (modules[i].entry && !(uint32_t)bl_callback(bl_cpu, modules[i].entry, modules[i].base, 1, 0, 0)) {
            module_state[i].users = 0;
            return 0;
        }
    }
    return modules[i].base;
}
int bl_module_close(uint32_t handle) __asm("_bl32.module_close");
int bl_module_close(uint32_t handle) {
    int i = module_of(handle);
    if (i < 0) return 0;
    if (module_state[i].users && !--module_state[i].users) {
        if (modules[i].entry) bl_callback(bl_cpu, modules[i].entry, modules[i].base, 0, 0, 0);
        needed(i, false);
    }
    return 1;
}
// The export of a name, or of the number if the name is below 0x10000.
uint32_t bl_module_export(uint32_t handle, const char *name) __asm("_bl32.module_export");
uint32_t bl_module_export(uint32_t handle, const char *name) {
    for (uint64_t i = 0; i < module_export_count; i++) {
        if (module_exports[i].module != handle) continue;
        if ((uintptr_t)name < 0x10000 ? module_exports[i].ordinal == (uintptr_t)name
                                      : module_exports[i].name && !strcmp(module_exports[i].name, name))
            return module_exports[i].at;
    }
    return 0;
}
const char *bl_module_name(uint32_t handle) __asm("_bl32.module_name");
const char *bl_module_name(uint32_t handle) {
    int i = module_of(handle);
    return i < 0 ? NULL : modules[i].name;
}

// ---- Start ------------------------------------------------------------------

extern char *bl_windows_path(const char *) __asm("_bl.windows_path");

// What goes into a slot of the import table: a function, or else a variable,
// which gets its place where the program can reach it.
static guest import_value(const void *value) {
    const char *p = value;
    // What another module exports is given as its address.
    if ((uintptr_t)p >> 32 == 0) return (uintptr_t)p;
    if (p >= (const char *)apis && p < (const char *)(apis + api_count)) return bl_guest(p);
    struct variable *v = (struct variable *)value;
    if (!v->address) v->address = bl_guest(guest_calloc(1, v->size));
    return v->address;
}

int blrt_main(const struct program *program, int argc, char **argv) {
    the_program = program;
    if (mmap((void *)GUEST_BASE, 1ull << 32, PROT_NONE, MAP_PRIVATE | MAP_ANON | MAP_NORESERVE, -1, 0) != (void *)GUEST_BASE) {
        fprintf(stderr, "binlift: the addresses that the program needs are in use\n");
        die();
    }
    // The first units are never given out.
    units[0] = 1;
    uint32_t base = (uint32_t)image[0];
    if (!take(base, image[1])) {
        fprintf(stderr, "binlift: the program cannot be at %#x\n", base);
        die();
    }
    for (uint64_t i = 0; i < module_count; i++)
        if (!take(modules[i].base, modules[i].size)) {
            fprintf(stderr, "binlift: %s cannot be at %#x\n", modules[i].name, modules[i].base);
            die();
        }
    for (uint64_t i = 0; i < program->data->count; i++)
        memcpy(H(program->data->rows[i].to), program->data->rows[i].bytes, program->data->rows[i].length);
    for (uint64_t i = 0; i < import_count; i++) *(uint32_t *)H(imports[i].slot) = import_value(imports[i].value);
    bl_argc = argc, bl_argv = argv;
    // Programs that read their own file, such as ones that unpack themselves,
    // need the one of Windows: it is used if it lies beside this one.
    if (argc) {
        // As on Windows, the whole path.
        char original[PATH_MAX + 4], whole[PATH_MAX];
        snprintf(original, sizeof original, "%s.exe", argv[0]);
        const char *file = access(original, R_OK) ? argv[0] : original;
        argv[0] = bl_windows_path(realpath(file, whole) ? whole : file);
    }
    bl_enter();
    extern void bl_first_thread(uint32_t);
    uint32_t first = bl_new_id();
    bl_first_thread(first);
    void *cpu = bl_thread_start(first, 0x400000);
    tls_callbacks(cpu, 1);
    for (uint64_t i = 0; i < module_count; i++)
        if (modules[i].at_start) bl_module_open(modules[i].name);
    exit((int)bl_callback(cpu, program->entry, 0, 0, 0, 0));
}
