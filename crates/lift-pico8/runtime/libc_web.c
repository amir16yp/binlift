/* The C library of libc.h. Memory comes in blocks of a power of two, which are
 * reused by size. */
#include "p8.h"

extern char __heap_base;
static char *heap;
typedef struct Block { uint32_t order; struct Block *next; } Block;
static Block *spare[32];

void *malloc(size_t size) {
  int order = 5;
  while (((size_t)1 << order) < size + 8) order++;
  Block *b = spare[order];
  if (b) {
    spare[order] = b->next;
  } else {
    if (!heap) heap = (char *)(((uintptr_t)&__heap_base + 7) & ~(uintptr_t)7);
    size_t need = (size_t)1 << order, have = __builtin_wasm_memory_size(0) * (size_t)65536;
    if ((uintptr_t)heap + need > have) {
      size_t pages = ((uintptr_t)heap + need - have + 65535) / 65536;
      if (__builtin_wasm_memory_grow(0, pages) == (size_t)-1) p8_fail("out of memory");
    }
    b = (Block *)heap;
    heap += need;
    b->order = order;
  }
  return (char *)b + 8;
}
void free(void *p) {
  if (!p) return;
  Block *b = (Block *)((char *)p - 8);
  b->next = spare[b->order];
  spare[b->order] = b;
}
void *calloc(size_t count, size_t size) {
  void *p = malloc(count * size);
  return memset(p, 0, count * size);
}
void *realloc(void *p, size_t size) {
  if (!p) return malloc(size);
  size_t had = ((size_t)1 << ((Block *)((char *)p - 8))->order) - 8;
  if (size <= had) return p;
  void *n = malloc(size);
  memcpy(n, p, had);
  free(p);
  return n;
}

void *memcpy(void *to, const void *from, size_t n) { return __builtin_memcpy(to, from, n); }
void *memmove(void *to, const void *from, size_t n) { return __builtin_memmove(to, from, n); }
void *memset(void *to, int c, size_t n) { return __builtin_memset(to, c, n); }
int memcmp(const void *a, const void *b, size_t n) {
  const uint8_t *x = a, *y = b;
  for (; n; n--, x++, y++)
    if (*x != *y) return *x - *y;
  return 0;
}
size_t strlen(const char *s) {
  size_t n = 0;
  while (s[n]) n++;
  return n;
}
int strcmp(const char *a, const char *b) {
  while (*a && *a == *b) a++, b++;
  return (uint8_t)*a - (uint8_t)*b;
}
char *strchr(const char *s, int c) {
  for (;; s++) {
    if (*s == (char)c) return (char *)s;
    if (!*s) return NULL;
  }
}

/* The conversions that the runtime asks for: %d, %x, %s, %c and %.4f. */
int vsnprintf(char *into, size_t size, const char *f, __builtin_va_list a) {
  size_t n = 0;
#define PUT(c)                       \
  do {                               \
    char c_ = (c);                   \
    if (n + 1 < size) into[n] = c_;  \
    n++;                             \
  } while (0)
  for (; *f; f++) {
    if (*f != '%') {
      PUT(*f);
      continue;
    }
    f++;
    int zero = *f == '0', width = 0, precision = -1;
    for (; *f >= '0' && *f <= '9'; f++) width = width * 10 + *f - '0';
    if (*f == '.')
      for (precision = 0, f++; *f >= '0' && *f <= '9'; f++) precision = precision * 10 + *f - '0';
    char digits[48];
    int len = 0;
    if (*f == 's') {
      for (const char *s = __builtin_va_arg(a, const char *); *s; s++) PUT(*s);
    } else if (*f == 'c') {
      PUT((char)__builtin_va_arg(a, int));
    } else if (*f == 'f') {
      double v = __builtin_va_arg(a, double);
      int negative = v < 0;
      if (negative) v = -v;
      int places = precision < 0 ? 6 : precision;
      double scale = 1;
      for (int i = 0; i < places; i++) scale *= 10;
      uint64_t all = (uint64_t)__builtin_floor(v * scale + 0.5);
      for (int i = 0; i < places; i++, all /= 10) digits[len++] = '0' + all % 10;
      if (places) digits[len++] = '.';
      do digits[len++] = '0' + all % 10;
      while (all /= 10);
      if (negative) digits[len++] = '-';
      while (len) PUT(digits[--len]);
    } else if (*f == 'd' || *f == 'x') {
      int v = __builtin_va_arg(a, int), negative = *f == 'd' && v < 0;
      uint32_t u = negative ? 0u - (uint32_t)v : (uint32_t)v, radix = *f == 'd' ? 10 : 16;
      do digits[len++] = "0123456789abcdef"[u % radix];
      while (u /= radix);
      if (negative) digits[len++] = '-';
      while (len < width) digits[len++] = zero ? '0' : ' ';
      while (len) PUT(digits[--len]);
    } else {
      PUT(*f);
    }
  }
  if (size) into[n < size ? n : size - 1] = 0;
  return (int)n;
}
int snprintf(char *into, size_t size, const char *f, ...) {
  __builtin_va_list a;
  __builtin_va_start(a, f);
  int n = vsnprintf(into, size, f, a);
  __builtin_va_end(a);
  return n;
}
int fprintf(FILE *file, const char *f, ...) {
  (void)file;
  char text[256];
  __builtin_va_list a;
  __builtin_va_start(a, f);
  int n = vsnprintf(text, sizeof text, f, a);
  __builtin_va_end(a);
  plat_print(text, (int)strlen(text));
  return n;
}

/* Heap sort: no stack of its own to grow. */
static void sift(char *base, size_t size, size_t at, size_t n, int (*order)(const void *, const void *)) {
  for (size_t child; (child = at * 2 + 1) < n; at = child) {
    if (child + 1 < n && order(base + child * size, base + (child + 1) * size) < 0) child++;
    if (order(base + at * size, base + child * size) >= 0) return;
    for (size_t i = 0; i < size; i++) {
      char t = base[at * size + i];
      base[at * size + i] = base[child * size + i];
      base[child * size + i] = t;
    }
  }
}
void qsort(void *base, size_t n, size_t size, int (*order)(const void *, const void *)) {
  for (size_t i = n / 2; i-- > 0;) sift(base, size, i, n, order);
  for (size_t end = n; end-- > 1;) {
    char *b = base;
    for (size_t i = 0; i < size; i++) {
      char t = b[i];
      b[i] = b[end * size + i];
      b[end * size + i] = t;
    }
    sift(b, size, 0, end, order);
  }
}
void *bsearch(const void *key, const void *base, size_t n, size_t size, int (*order)(const void *, const void *)) {
  size_t low = 0;
  while (low < n) {
    size_t mid = low + (n - low) / 2;
    int c = order(key, (const char *)base + mid * size);
    if (!c) return (void *)((const char *)base + mid * size);
    if (c < 0) n = mid;
    else low = mid + 1;
  }
  return NULL;
}
