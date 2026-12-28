// What DirectX and the sound, which are written for both widths, need in a
// 64-bit program: a 32-bit one has these in its core.
//
#include "windows_api.h"
#include <pthread.h>
#include <sys/mman.h>
#include <time.h>

// ---- Memory -------------------------------------------------------------------

#define BLOCKS 4096
static struct { void *at; size_t size; } blocks[BLOCKS];
static pthread_mutex_t block_lock = PTHREAD_MUTEX_INITIALIZER;

void *bl_pages(uint64_t at, size_t size) __asm("_bl64.pages");
void *bl_pages(uint64_t at, size_t size) {
    void *p = mmap((void *)at, size, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (p == MAP_FAILED) return NULL;
    if (at && (uint64_t)p != at) {
        munmap(p, size);
        return NULL;
    }
    pthread_mutex_lock(&block_lock);
    int i = 0;
    while (i < BLOCKS && blocks[i].at) i++;
    if (i < BLOCKS) blocks[i].at = p, blocks[i].size = size;
    pthread_mutex_unlock(&block_lock);
    return p;
}
int bl_release(void *p) __asm("_bl64.release");
int bl_release(void *p) {
    int found = 0;
    pthread_mutex_lock(&block_lock);
    for (int i = 0; i < BLOCKS && !found; i++)
        if (p && blocks[i].at == p) munmap(p, blocks[i].size), blocks[i].at = NULL, found = 1;
    pthread_mutex_unlock(&block_lock);
    return found;
}

// ---- Calls of the program's functions, and threads -----------------------------

extern void *bl_function(const char *) __asm("_process.gl_function");
uint64_t bl_named_function(const char *name) __asm("_bl64.named");
uint64_t bl_named_function(const char *name) { return (uint64_t)bl_function(name); }

extern int process_threads __asm("_bl.threads");
void bl_count_threads(int by) __asm("_bl32.count_threads");
void bl_count_threads(int by) { __atomic_fetch_add(&process_threads, by, __ATOMIC_SEQ_CST); }

// With six arguments: the last two go where the callee finds them on the stack.
uint64_t bl_callback6(void *cpu, uint64_t f, uint64_t a, uint64_t b, uint64_t c, uint64_t d, uint64_t e, uint64_t g) {
    uint64_t *rsp = (uint64_t *)((uint8_t *)cpu + ${rsp}), before = *rsp;
    uint64_t *top = (uint64_t *)((before & ~15ull) - 32);
    top[0] = e, top[1] = g;
    *rsp = (uint64_t)top;
    uint64_t r = bl_callback(cpu, f, a, b, c, d);
    *rsp = before;
    return r;
}

extern int threads_set(void *) __asm("_threads.set");
int x_SetEvent(int64_t h) { return threads_set((void *)h); }
uint32_t x_GetTickCount(void) { return (uint32_t)(clock_gettime_nsec_np(CLOCK_UPTIME_RAW) / 1000000); }

// ---- Direct3D on DirectDraw's surfaces -----------------------------------------

// There is none for 64-bit programs: Windows has no hardware for it there
// either. DirectDraw asks these.
void bl_d3d_sync(void *surface, int writes) {}
void bl_d3d_gone(void *surface) {}
void bl_d3d_fill_depth(void *surface, uint32_t value) {}
int bl_d3d_query(void *object, int is_surface, const uint32_t *iid, uint64_t *to) { return 1; }   // not one of its own
