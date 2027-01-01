/* As much of the C library as the runtime uses, for WebAssembly. */
#ifndef P8_LIBC_H
#define P8_LIBC_H
#include <stddef.h>
#include <stdint.h>
typedef struct FILE FILE;
#define stderr ((FILE *)0)

void *malloc(size_t size);
void *calloc(size_t count, size_t size);
void *realloc(void *p, size_t size);
void free(void *p);
void *memcpy(void *to, const void *from, size_t n);
void *memmove(void *to, const void *from, size_t n);
void *memset(void *to, int c, size_t n);
int memcmp(const void *a, const void *b, size_t n);
size_t strlen(const char *s);
int strcmp(const char *a, const char *b);
char *strchr(const char *s, int c);
int snprintf(char *into, size_t size, const char *format, ...);
int vsnprintf(char *into, size_t size, const char *format, __builtin_va_list a);
int fprintf(FILE *f, const char *format, ...);
void qsort(void *base, size_t n, size_t size, int (*order)(const void *, const void *));
void *bsearch(const void *key, const void *base, size_t n, size_t size, int (*order)(const void *, const void *));
__attribute__((noreturn)) void exit(int code);

static inline int abs(int x) { return x < 0 ? -x : x; }
static inline double floor(double x) { return __builtin_floor(x); }
static inline double ceil(double x) { return __builtin_ceil(x); }
static inline double sqrt(double x) { return __builtin_sqrt(x); }
static inline double fabs(double x) { return __builtin_fabs(x); }
static inline double fmin(double a, double b) { return a < b ? a : b; }
static inline double fmax(double a, double b) { return a > b ? a : b; }
static inline double round(double x) { return x < 0 ? -__builtin_floor(0.5 - x) : __builtin_floor(x + 0.5); }
#define MATH(name) __attribute__((import_module("math"), import_name(#name)))
MATH(sin) double sin(double);
MATH(cos) double cos(double);
MATH(pow) double pow(double, double);
MATH(atan2) double atan2(double, double);
#endif
