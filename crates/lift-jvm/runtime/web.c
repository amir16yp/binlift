/* The browser's side in WebAssembly: the host is web.js, and this has what a C
 * library would. */
#include "host.h"

HOST(write) void js_write(int, const uint16_t *, int);
HOST(fail) _Noreturn void js_fail(const char *, int);
/* JavaScript's mathematics, as functions of this module that others can link to. */
#define MATH(name) __attribute__((import_module("host"), import_name(#name))) double js_##name(double); \
    double name(double a) { return js_##name(a); }
MATH(sin) MATH(cos) MATH(tan) MATH(atan) MATH(exp) MATH(log)
__attribute__((import_module("host"), import_name("atan2"))) double js_atan2(double, double);
__attribute__((import_module("host"), import_name("pow"))) double js_pow(double, double);
double atan2(double y, double x) { return js_atan2(y, x); }
double pow(double a, double b) { return js_pow(a, b); }

double sqrt(double a) { return __builtin_sqrt(a); }
double floor(double a) { return __builtin_floor(a); }
double ceil(double a) { return __builtin_ceil(a); }
double fmod(double a, double b) {
    if (__builtin_isinf(b) && !__builtin_isinf(a)) return a;
    double r = a - __builtin_trunc(a / b) * b;
    return __builtin_copysign(r, a);
}
float fmodf(float a, float b) { return (float)fmod(a, b); }

void host_write(int fd, const uint16_t *text, int n) { js_write(fd, text, n); }
size_t strlen(const char *s) {
    size_t n = 0;
    while (s[n]) n++;
    return n;
}
void host_fail(const char *why) { js_fail(why, (int)strlen(why)); }
int strcmp(const char *a, const char *b) {
    while (*a && *a == *b) a++, b++;
    return (unsigned char)*a - (unsigned char)*b;
}
char *strchr(const char *s, int c) {
    for (;; s++) {
        if (*s == (char)c) return (char *)s;
        if (!*s) return 0;
    }
}
int memcmp(const void *a, const void *b, size_t n) {
    const unsigned char *x = a, *y = b;
    for (size_t i = 0; i < n; i++)
        if (x[i] != y[i]) return x[i] - y[i];
    return 0;
}
void *memset(void *d, int c, size_t n) { return __builtin_memset(d, c, n); }
void *memcpy(void *d, const void *s, size_t n) { return __builtin_memcpy(d, s, n); }
void *memmove(void *d, const void *s, size_t n) { return __builtin_memmove(d, s, n); }

/* Blocks of powers of two, each size with its list of free ones. */
typedef union Block { struct { int size_class; union Block *next; } b; double align[2]; } Block;
static Block *free_lists[28];
static uintptr_t top, limit;
extern char __heap_base;

void *malloc(size_t n) {
    int k = 0;
    while (((size_t)32 << k) < n + sizeof(Block)) k++;
    if (k >= 28) return 0;
    Block *b = free_lists[k];
    if (b) free_lists[k] = b->b.next;
    else {
        size_t size = (size_t)32 << k;
        if (!top) top = ((uintptr_t)&__heap_base + 15) & ~(uintptr_t)15, limit = __builtin_wasm_memory_size(0) * 65536;
        if (top + size > limit) {
            size_t pages = (top + size - limit + 65535) / 65536;
            if (__builtin_wasm_memory_grow(0, pages) == (size_t)-1) return 0;
            limit += pages * 65536;
        }
        b = (Block *)top;
        top += size;
        b->b.size_class = k;
    }
    return b + 1;
}
void free(void *p) {
    if (!p) return;
    Block *b = (Block *)p - 1;
    b->b.next = free_lists[b->b.size_class];
    free_lists[b->b.size_class] = b;
}
void *calloc(size_t n, size_t each) {
    void *p = malloc(n * each);
    if (p) memset(p, 0, n * each);
    return p;
}
void *realloc(void *p, size_t n) {
    void *q = malloc(n);
    if (p && q) {
        size_t had = ((size_t)32 << ((Block *)p - 1)->b.size_class) - sizeof(Block);
        memcpy(q, p, had < n ? had : n);
        free(p);
    }
    return q;
}

int strncmp(const char *a, const char *b, size_t n) {
    for (; n; n--, a++, b++)
        if (*a != *b || !*a) return (unsigned char)*a - (unsigned char)*b;
    return 0;
}
char *strstr(const char *in, const char *what) {
    size_t n = 0;
    while (what[n]) n++;
    for (; *in; in++)
        if (!strncmp(in, what, n)) return (char *)in;
    return 0;
}
