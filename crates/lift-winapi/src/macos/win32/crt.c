// The C library of Windows (msvcrt) for 32-bit programs. Its functions leave
// their arguments for the caller to remove, and return decimals on the FPU
// stack.
#include <ctype.h>
#include <errno.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>
#include <wchar.h>
#include "guest.h"

typedef uint16_t utf16;
extern char *bl_narrow(const utf16 *) __asm("_bl.narrow");
extern utf16 *bl_widen(const char *) __asm("_bl.widen");
extern size_t bl_wcslen(const utf16 *) __asm("_bl.wcslen");
extern char *bl_path(const char *) __asm("_bl.path");
extern char *bl_windows_path(const char *) __asm("_bl.windows_path");
extern utf16 text_upper(utf16) __asm("_text.upper_unit");
extern utf16 text_lower(utf16) __asm("_text.lower_unit");
extern uint64_t bl_callback(void *, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t) __asm("_bl.callback");
extern _Thread_local void *bl_cpu __asm("_bl.cpu");

// ---- The FPU stack ------------------------------------------------------------

// The layout of `state::Fpu`.
struct fpu_register { uint64_t significand; uint16_t exponent, unused[3]; };
struct fpu { struct fpu_register r[8]; uint16_t control, status; uint8_t empty; };
#define FPU(cpu) ((struct fpu *)((char *)(cpu) + ${x87}))

void bl_fpu_push(void *cpu, double v) __asm("_bl32.push");
void bl_fpu_push(void *cpu, double v) {
    struct fpu *f = FPU(cpu);
    unsigned top = (f->status >> 11) - 1 & 7;
    f->status = (f->status & ~0x3800) | top << 11;
    f->empty &= ~(1 << top);
    uint64_t bits;
    memcpy(&bits, &v, 8);
    int e = bits >> 52 & 0x7ff;
    uint64_t m = bits & 0xfffffffffffffull;
    uint16_t sign = bits >> 63 << 15;
    struct fpu_register *r = &f->r[top];
    if (e == 0x7ff) r->exponent = sign | 0x7fff, r->significand = 1ull << 63 | m << 11;
    else if (e) r->exponent = sign | (e - 1023 + 16383), r->significand = 1ull << 63 | m << 11;
    else if (m) {
        int shift = __builtin_clzll(m);
        r->exponent = sign | (16383 - 1022 - (shift - 11)), r->significand = m << shift;
    } else r->exponent = sign, r->significand = 0;
}
static double fpu_pop(void *cpu) {
    struct fpu *f = FPU(cpu);
    unsigned top = f->status >> 11 & 7;
    struct fpu_register r = f->r[top];
    f->empty |= 1 << top;
    f->status = (f->status & ~0x3800) | (top + 1 & 7) << 11;
    int e = r.exponent & 0x7fff;
    double v = e == 0x7fff ? (r.significand << 1 ? NAN : INFINITY) : ldexp((double)r.significand, (e ? e : 1) - 16383 - 63);
    return r.exponent & 0x8000 ? -v : v;
}

// ---- Memory -------------------------------------------------------------------

//= ptr malloc(i32) = crt_malloc
void *crt_malloc(uint32_t n) { return guest_malloc(n); }
//= ptr calloc(i32, i32) = crt_calloc
void *crt_calloc(uint32_t n, uint32_t size) { return (uint64_t)n * size > 0x7fffffff ? NULL : guest_calloc(n, size); }
//= ptr realloc(ptr, i32) = crt_realloc
void *crt_realloc(void *p, uint32_t n) {
    if (p && !n) {
        guest_free(p);
        return NULL;
    }
    return guest_realloc(p, n);
}
//= void free(ptr) = crt_free
void crt_free(void *p) { guest_free(p); }
//= i32 _msize(ptr)
int x__msize(void *p) { return guest_size(p); }
//= ptr ??2@YAPAXI@Z(i32) = crt_malloc
//= ptr ??_U@YAPAXI@Z(i32) = crt_malloc
//= void ??3@YAXPAX@Z(ptr) = crt_free
//= void ??_V@YAXPAX@Z(ptr) = crt_free

//= ptr memcpy|memmove(ptr, ptr, i32) = crt_memmove
void *crt_memmove(void *a, const void *b, uint32_t n) { return memmove(a, b, n); }
//= ptr memset(ptr, i32, i32) = crt_memset
void *crt_memset(void *a, int c, uint32_t n) { return memset(a, c, n); }
//= i32 memcmp(ptr, ptr, i32) = crt_memcmp
int crt_memcmp(const void *a, const void *b, uint32_t n) { return memcmp(a, b, n); }
//= ptr memchr(ptr, i32, i32) = crt_memchr
void *crt_memchr(const void *a, int c, uint32_t n) { return memchr(a, c, n); }

// ---- Strings ------------------------------------------------------------------

//= i32 strlen(ptr) = crt_strlen
int crt_strlen(const char *s) { return strlen(s); }
//= ptr strcpy(ptr, ptr) = crt_strcpy
char *crt_strcpy(char *a, const char *b) { return memmove(a, b, strlen(b) + 1); }
//= ptr strncpy(ptr, ptr, i32) = crt_strncpy
char *crt_strncpy(char *a, const char *b, uint32_t n) { return strncpy(a, b, n); }
//= ptr strcat(ptr, ptr) = crt_strcat
char *crt_strcat(char *a, const char *b) { return strcat(a, b); }
//= ptr strncat(ptr, ptr, i32) = crt_strncat
char *crt_strncat(char *a, const char *b, uint32_t n) { return strncat(a, b, n); }
static int sign(int r) { return r < 0 ? -1 : r > 0; }
//= i32 strcmp|strcoll(ptr, ptr) = crt_strcmp
int crt_strcmp(const char *a, const char *b) { return sign(strcmp(a, b)); }
//= i32 strncmp(ptr, ptr, i32) = crt_strncmp
int crt_strncmp(const char *a, const char *b, uint32_t n) { return sign(strncmp(a, b, n)); }
//= i32 _stricmp|_strcmpi|stricmp|strcmpi(ptr, ptr) = crt_stricmp
int crt_stricmp(const char *a, const char *b) { return sign(strcasecmp(a, b)); }
//= i32 _strnicmp|strnicmp(ptr, ptr, i32) = crt_strnicmp
int crt_strnicmp(const char *a, const char *b, uint32_t n) { return sign(strncasecmp(a, b, n)); }
//= ptr strchr(ptr, i32) = crt_strchr
char *crt_strchr(const char *s, int c) { return strchr(s, c); }
//= ptr strrchr(ptr, i32) = crt_strrchr
char *crt_strrchr(const char *s, int c) { return strrchr(s, c); }
//= ptr strstr(ptr, ptr) = crt_strstr
char *crt_strstr(const char *a, const char *b) { return strstr(a, b); }
//= ptr strpbrk(ptr, ptr) = crt_strpbrk
char *crt_strpbrk(const char *a, const char *b) { return strpbrk(a, b); }
//= i32 strspn(ptr, ptr) = crt_strspn
int crt_strspn(const char *a, const char *b) { return strspn(a, b); }
//= i32 strcspn(ptr, ptr) = crt_strcspn
int crt_strcspn(const char *a, const char *b) { return strcspn(a, b); }
//= ptr strtok(ptr, ptr) = crt_strtok
char *crt_strtok(char *s, const char *between) {
    static _Thread_local char *rest;
    return s || rest ? strtok_r(s, between, &rest) : NULL;
}
//= ptr _strdup|strdup(ptr) = crt_strdup
char *crt_strdup(const char *s) { return s ? guest_strdup(s) : NULL; }
//= ptr _strlwr(ptr)
char *x__strlwr(char *s) {
    for (char *p = s; *p; p++) *p = tolower((uint8_t)*p);
    return s;
}
//= ptr _strupr(ptr)
char *x__strupr(char *s) {
    for (char *p = s; *p; p++) *p = toupper((uint8_t)*p);
    return s;
}
//= ptr _strrev(ptr)
char *x__strrev(char *s) {
    for (size_t i = 0, j = strlen(s); j > i + 1; i++, j--) {
        char c = s[i];
        s[i] = s[j - 1], s[j - 1] = c;
    }
    return s;
}
//= ptr _strset(ptr, i32)
char *x__strset(char *s, int c) { return memset(s, c, strlen(s)); }
//= ptr strerror(i32) = crt_strerror
char *crt_strerror(int e) {
    static char *text;
    if (!text) text = guest_malloc(128);
    snprintf(text, 128, "%s", strerror(e));
    return text;
}

//= i32 wcslen(ptr) = crt_wcslen
int crt_wcslen(const utf16 *s) { return bl_wcslen(s); }
//= ptr wcscpy(ptr, ptr) = crt_wcscpy
utf16 *crt_wcscpy(utf16 *a, const utf16 *b) { return memmove(a, b, 2 * bl_wcslen(b) + 2); }
//= ptr wcsncpy(ptr, ptr, i32) = crt_wcsncpy
utf16 *crt_wcsncpy(utf16 *a, const utf16 *b, uint32_t n) {
    uint32_t i = 0;
    for (; i < n && b[i]; i++) a[i] = b[i];
    for (; i < n; i++) a[i] = 0;
    return a;
}
//= ptr wcscat(ptr, ptr) = crt_wcscat
utf16 *crt_wcscat(utf16 *a, const utf16 *b) {
    crt_wcscpy(a + bl_wcslen(a), b);
    return a;
}
static int compare_wide(const utf16 *a, const utf16 *b, uint32_t n, bool fold) {
    for (; n; n--, a++, b++) {
        utf16 x = fold ? text_lower(*a) : *a, y = fold ? text_lower(*b) : *b;
        if (x != y) return x < y ? -1 : 1;
        if (!x) break;
    }
    return 0;
}
//= i32 wcscmp|wcscoll(ptr, ptr) = crt_wcscmp
int crt_wcscmp(const utf16 *a, const utf16 *b) { return compare_wide(a, b, ~0u, false); }
//= i32 wcsncmp(ptr, ptr, i32) = crt_wcsncmp
int crt_wcsncmp(const utf16 *a, const utf16 *b, uint32_t n) { return compare_wide(a, b, n, false); }
//= i32 _wcsicmp(ptr, ptr)
int x__wcsicmp(const utf16 *a, const utf16 *b) { return compare_wide(a, b, ~0u, true); }
//= i32 _wcsnicmp(ptr, ptr, i32)
int x__wcsnicmp(const utf16 *a, const utf16 *b, uint32_t n) { return compare_wide(a, b, n, true); }
//= ptr wcschr(ptr, i16) = crt_wcschr
utf16 *crt_wcschr(const utf16 *s, uint16_t c) {
    for (;; s++) {
        if (*s == c) return (utf16 *)s;
        if (!*s) return NULL;
    }
}
//= ptr wcsrchr(ptr, i16) = crt_wcsrchr
utf16 *crt_wcsrchr(const utf16 *s, uint16_t c) {
    const utf16 *found = NULL;
    for (;; s++) {
        if (*s == c) found = s;
        if (!*s) return (utf16 *)found;
    }
}
//= ptr wcsstr(ptr, ptr) = crt_wcsstr
utf16 *crt_wcsstr(const utf16 *s, const utf16 *part) {
    size_t n = bl_wcslen(part);
    for (; n && *s; s++)
        if (!compare_wide(s, part, n, false)) return (utf16 *)s;
    return n ? NULL : (utf16 *)s;
}

// ---- Characters and numbers ---------------------------------------------------

#define CLASS(name) int crt_##name(int c) { return c >= 0 && c < 256 && name(c); }
//= i32 isalpha(i32) = crt_isalpha
CLASS(isalpha)
//= i32 isdigit(i32) = crt_isdigit
CLASS(isdigit)
//= i32 isalnum(i32) = crt_isalnum
CLASS(isalnum)
//= i32 isspace(i32) = crt_isspace
CLASS(isspace)
//= i32 isupper(i32) = crt_isupper
CLASS(isupper)
//= i32 islower(i32) = crt_islower
CLASS(islower)
//= i32 ispunct(i32) = crt_ispunct
CLASS(ispunct)
//= i32 isprint(i32) = crt_isprint
CLASS(isprint)
//= i32 isgraph(i32) = crt_isgraph
CLASS(isgraph)
//= i32 iscntrl(i32) = crt_iscntrl
CLASS(iscntrl)
//= i32 isxdigit(i32) = crt_isxdigit
CLASS(isxdigit)
//= i32 toupper|_toupper(i32) = crt_toupper
int crt_toupper(int c) { return c >= 0 && c < 128 ? toupper(c) : c; }
//= i32 tolower|_tolower(i32) = crt_tolower
int crt_tolower(int c) { return c >= 0 && c < 128 ? tolower(c) : c; }
//= i16 towupper(i16) = text_upper_unit
//= i16 towlower(i16) = text_lower_unit
uint16_t text_upper_unit(uint16_t c) { return text_upper(c); }
uint16_t text_lower_unit(uint16_t c) { return text_lower(c); }

//= i32 atoi|atol(ptr) = crt_atoi
int crt_atoi(const char *s) { return (int)strtoll(s, NULL, 10); }
//= double atof(ptr) = crt_atof
double crt_atof(const char *s) { return strtod(s, NULL); }
//= i32 strtol(ptr, ptr, i32) = crt_strtol
int crt_strtol(const char *s, uint32_t *end, int base) {
    char *e;
    long long v = strtoll(s, &e, base);
    if (end) *end = bl_guest(e);
    if (v > INT32_MAX || v < INT32_MIN) errno = ERANGE, v = v < 0 ? INT32_MIN : INT32_MAX;
    return v;
}
//= i32 strtoul(ptr, ptr, i32) = crt_strtoul
int crt_strtoul(const char *s, uint32_t *end, int base) {
    char *e;
    unsigned long long v = strtoull(s, &e, base);
    if (end) *end = bl_guest(e);
    return v;
}
//= double strtod(ptr, ptr) = crt_strtod
double crt_strtod(const char *s, uint32_t *end) {
    char *e;
    double v = strtod(s, &e);
    if (end) *end = bl_guest(e);
    return v;
}
static char *digits(uint32_t v, bool minus, char *to, int base) {
    char s[34];
    int n = 0;
    if (base < 2 || base > 36) base = 10;
    do s[n++] = "0123456789abcdefghijklmnopqrstuvwxyz"[v % base];
    while (v /= base);
    char *p = to;
    if (minus) *p++ = '-';
    while (n) *p++ = s[--n];
    *p = 0;
    return to;
}
//= ptr _itoa|_ltoa|itoa|ltoa(i32, ptr, i32) = crt_itoa
char *crt_itoa(int v, char *to, int base) { return digits(base == 10 && v < 0 ? -(uint32_t)v : (uint32_t)v, base == 10 && v < 0, to, base); }
//= ptr _ultoa(i32, ptr, i32)
char *x__ultoa(uint32_t v, char *to, int base) { return digits(v, false, to, base); }
//= i32 abs|labs(i32) = crt_abs
int crt_abs(int v) { return v < 0 ? -(uint32_t)v : (uint32_t)v; }
static uint32_t seed = 1;
//= void srand(i32) = crt_srand
void crt_srand(uint32_t s) { seed = s; }
//= i32 rand() = crt_rand
int crt_rand(void) {
    seed = seed * 214013 + 2531011;
    return seed >> 16 & 0x7fff;
}

// ---- Mathematics --------------------------------------------------------------

#define ONE(name) double crt_##name(double x) { return name(x); }
//= double floor(double) = crt_floor
ONE(floor)
//= double ceil(double) = crt_ceil
ONE(ceil)
//= double fabs(double) = crt_fabs
ONE(fabs)
//= double sqrt(double) = crt_sqrt
ONE(sqrt)
//= double sin(double) = crt_sin
ONE(sin)
//= double cos(double) = crt_cos
ONE(cos)
//= double tan(double) = crt_tan
ONE(tan)
//= double asin(double) = crt_asin
ONE(asin)
//= double acos(double) = crt_acos
ONE(acos)
//= double atan(double) = crt_atan
ONE(atan)
//= double sinh(double) = crt_sinh
ONE(sinh)
//= double cosh(double) = crt_cosh
ONE(cosh)
//= double tanh(double) = crt_tanh
ONE(tanh)
//= double exp(double) = crt_exp
ONE(exp)
//= double log(double) = crt_log
ONE(log)
//= double log10(double) = crt_log10
ONE(log10)
//= double atan2(double, double) = crt_atan2
double crt_atan2(double y, double x) { return atan2(y, x); }
//= double pow(double, double) = crt_pow
double crt_pow(double x, double y) { return pow(x, y); }
//= double fmod(double, double) = crt_fmod
double crt_fmod(double x, double y) { return fmod(x, y); }
//= double ldexp(double, i32) = crt_ldexp
double crt_ldexp(double x, int n) { return ldexp(x, n); }
//= double frexp(double, ptr) = crt_frexp
double crt_frexp(double x, int *n) { return frexp(x, n); }
//= double modf(double, ptr) = crt_modf
double crt_modf(double x, void *whole) {
    double i, f = modf(x, &i);
    memcpy(whole, &i, 8);
    return f;
}

// What compilers call with the arguments already on the FPU stack.
#define ON_STACK(name, f) void crt_##name(void *cpu) { bl_fpu_push(cpu, f(fpu_pop(cpu))); }
//= void _CIacos(cpu) = crt_CIacos
ON_STACK(CIacos, acos)
//= void _CIasin(cpu) = crt_CIasin
ON_STACK(CIasin, asin)
//= void _CIatan(cpu) = crt_CIatan
ON_STACK(CIatan, atan)
//= void _CIcos(cpu) = crt_CIcos
ON_STACK(CIcos, cos)
//= void _CIsin(cpu) = crt_CIsin
ON_STACK(CIsin, sin)
//= void _CItan(cpu) = crt_CItan
ON_STACK(CItan, tan)
//= void _CIsqrt(cpu) = crt_CIsqrt
ON_STACK(CIsqrt, sqrt)
//= void _CIexp(cpu) = crt_CIexp
ON_STACK(CIexp, exp)
//= void _CIlog(cpu) = crt_CIlog
ON_STACK(CIlog, log)
//= void _CIlog10(cpu) = crt_CIlog10
ON_STACK(CIlog10, log10)
#define TWO(name, f) void crt_##name(void *cpu) { double y = fpu_pop(cpu), x = fpu_pop(cpu); bl_fpu_push(cpu, f(x, y)); }
//= void _CIpow(cpu) = crt_CIpow
TWO(CIpow, pow)
//= void _CIatan2(cpu) = crt_CIatan2
TWO(CIatan2, atan2)
//= void _CIfmod(cpu) = crt_CIfmod
TWO(CIfmod, fmod)
// Cut towards zero into EDX:EAX.
//= void _ftol|_ftol2(cpu) = crt_ftol
void crt_ftol(void *cpu) {
    double v = fpu_pop(cpu);
    int64_t n = v >= -9.2233720368547758e18 && v < 9.2233720368547758e18 ? (int64_t)v : INT64_MIN;
    *(uint64_t *)((char *)cpu + ${rax}) = (uint32_t)n;
    *(uint64_t *)((char *)cpu + ${rdx}) = (uint32_t)(n >> 32);
}

// ---- Formatted text -----------------------------------------------------------

struct text { char *to; size_t room, length; };
static void put(struct text *t, const char *s, size_t n) {
    if (t->length < t->room) memcpy(t->to + t->length, s, n < t->room - t->length ? n : t->room - t->length);
    t->length += n;
}
// The arguments are in slots of 4 bytes. Returns the length that the whole text
// has; only `room` bytes are written, without a nought unless it fits.
int bl_format(char *to, size_t room, const char *f, const uint32_t *slot) __asm("_bl32.format");
int bl_format(char *to, size_t room, const char *f, const uint32_t *slot) {
    struct text t = {to, room, 0};
    while (*f) {
        if (*f != '%') {
            put(&t, f++, 1);
            continue;
        }
        char spec[40] = "%";
        size_t used = 1;
        for (f++; *f && strchr("-+ #0123456789.*", *f); f++) {
            if (*f == '*') used += snprintf(spec + used, sizeof spec - used, "%d", (int)*slot++);
            else if (used < sizeof spec - 1) spec[used++] = *f;
            if (used > sizeof spec - 8) used = sizeof spec - 8;
        }
        bool wide = false, narrow = false, long_long = false;
        if (!strncmp(f, "I64", 3)) long_long = true, f += 3;
        else if (!strncmp(f, "ll", 2)) long_long = true, f += 2;
        else if (*f == 'l' || *f == 'w') wide = true, f++;
        else if (*f == 'h') narrow = true, f++;
        else if (*f == 'L') f++;
        char type = *f ? *f++ : 0;
        char small[512], *piece = small;
        int n = 0;
        if (type && strchr("diuxXo", type)) {
            snprintf(spec + used, sizeof spec - used, "%s%c", long_long ? "ll" : narrow ? "h" : "", type);
            if (long_long) {
                uint64_t v = slot[0] | (uint64_t)slot[1] << 32;
                slot += 2;
                n = snprintf(small, sizeof small, spec, v);
            } else n = snprintf(small, sizeof small, spec, *slot++);
        } else if (type && strchr("eEfFgGaA", type)) {
            double v;
            memcpy(&v, slot, 8);
            slot += 2;
            snprintf(spec + used, sizeof spec - used, "%c", type);
            n = snprintf(small, sizeof small, spec, v);
        } else if (type == 'p') {
            n = snprintf(small, sizeof small, "%08X", *slot++);
        } else if (type == 'n') {
            *(int *)H(*slot++) = t.length;
            continue;
        } else if (type == 'c' || type == 'C') {
            snprintf(spec + used, sizeof spec - used, "c");
            n = snprintf(small, sizeof small, spec, (int)(uint8_t)*slot++);
        } else if (type == 's' || type == 'S') {
            snprintf(spec + used, sizeof spec - used, "s");
            guest a = *slot++;
            char *converted = (wide || type == 'S') && !narrow && a ? bl_narrow(H(a)) : NULL;
            const char *s = converted ? converted : a ? (const char *)H(a) : "(null)";
            n = snprintf(NULL, 0, spec, s);
            if (n >= (int)sizeof small) piece = malloc(n + 1);
            snprintf(piece, n + 1, spec, s);
            guest_free(converted);
        } else if (type) {
            small[0] = type, n = 1;
        }
        if (piece == small && n >= (int)sizeof small) n = sizeof small - 1;
        put(&t, piece, n);
        if (piece != small) free(piece);
    }
    if (t.length < t.room) t.to[t.length] = 0;
    return t.length;
}
//= i32 sprintf(ptr, ptr, va) = crt_sprintf
int crt_sprintf(char *to, const char *f, const uint32_t *slots) { return bl_format(to, 0x7fffffff, f, slots); }
//= i32 vsprintf(ptr, ptr, ptr) = crt_sprintf
//= i32 _snprintf(ptr, i32, ptr, va) = crt_snprintf
int crt_snprintf(char *to, uint32_t room, const char *f, const uint32_t *slots) {
    int n = bl_format(to, room, f, slots);
    return (uint32_t)n <= room ? n : -1;
}
//= i32 _vsnprintf(ptr, i32, ptr, ptr) = crt_snprintf

// Addresses of the program's for the values, and `long` is 4 bytes there.
static int scan(const char *s, FILE *file, const char *f, const uint32_t *slot) {
    char format[1024];
    size_t n = 0;
    int wanted = 0;
    for (const char *p = f; *p && n < sizeof format - 4;) {
        if (*p != '%') {
            format[n++] = *p++;
            continue;
        }
        format[n++] = *p++;
        bool skipped = *p == '*';
        if (*p == '%') {
            format[n++] = *p++;
            continue;
        }
        while ((*p == '*' || isdigit((uint8_t)*p)) && n < sizeof format - 4) format[n++] = *p++;
        if (!strncmp(p, "I64", 3)) format[n++] = 'l', format[n++] = 'l', p += 3;
        else if (*p == 'l' && p[1] == 'l') format[n++] = *p++, format[n++] = *p++;
        else if (*p == 'l' && strchr("eEfFgG", p[1])) format[n++] = *p++;
        else if (*p == 'l') p++;
        if (*p == '[') {
            // The set may hold a `]` of its own at the start.
            format[n++] = *p++;
            if (*p == '^' && n < sizeof format - 2) format[n++] = *p++;
            if (*p == ']' && n < sizeof format - 2) format[n++] = *p++;
            while (*p && *p != ']' && n < sizeof format - 2) format[n++] = *p++;
        }
        if (*p) format[n++] = *p++;
        if (!skipped) wanted++;
    }
    format[n] = 0;
    void *a[20] = {0};
    for (int i = 0; i < wanted && i < 20; i++) a[i] = H(slot[i]);
#define ALL a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8], a[9], a[10], a[11], a[12], a[13], a[14], a[15], a[16], a[17], a[18], a[19]
    return file ? fscanf(file, format, ALL) : sscanf(s, format, ALL);
}
//= i32 sscanf(ptr, ptr, va) = crt_sscanf
int crt_sscanf(const char *s, const char *f, const uint32_t *slots) { return scan(s, NULL, f, slots); }

// ---- Streams ------------------------------------------------------------------

// The program's `FILE` is 32 bytes of its memory; the number of the stream is
// at 16. The first three are in `_iob`.
#define STREAMS 256
struct guest_file { uint32_t pointer, count, base, flags, number, more[3]; };
static struct { FILE *file; bool text; guest at; } streams[STREAMS];
struct variable crt_iob __asm("_crt_iob") = {20 * sizeof(struct guest_file), 0};
//= data _iob = crt_iob

static int number_of(const struct guest_file *g) {
    guest a = bl_guest(g);
    if (crt_iob.address && a >= crt_iob.address && a < crt_iob.address + crt_iob.size) return (a - crt_iob.address) / 32;
    return g && g->number < STREAMS ? (int)g->number : -1;
}
static FILE *stream(const struct guest_file *g) {
    int n = number_of(g);
    if (n == 0) return stdin;
    if (n == 1) return stdout;
    if (n == 2) return stderr;
    return n > 2 ? streams[n].file : NULL;
}
//= ptr fopen(path, ptr) = crt_fopen
struct guest_file *crt_fopen(const char *path, const char *mode) {
    char m[8] = {0};
    bool text = true;
    size_t n = 0;
    for (const char *p = mode; *p && *p != ','; p++) {
        if (*p == 'b') text = false;
        else if (strchr("rwa+", *p) && n < 4) m[n++] = *p;
    }
    int i = 3;
    while (i < STREAMS && streams[i].file) i++;
    if (i == STREAMS) return NULL;
    FILE *f = fopen(path, m);
    if (!f) return NULL;
    struct guest_file *g = guest_calloc(1, sizeof *g);
    g->number = i;
    streams[i].file = f, streams[i].text = text, streams[i].at = bl_guest(g);
    return g;
}
//= i32 fclose(ptr) = crt_fclose
int crt_fclose(struct guest_file *g) {
    int n = number_of(g);
    if (n < 3 || !streams[n].file) return -1;
    int r = fclose(streams[n].file);
    streams[n].file = NULL;
    guest_free(g);
    return r;
}
static bool is_text(const struct guest_file *g) {
    int n = number_of(g);
    return n > 2 && streams[n].text;
}
// In a text file, lines end in two bytes, of which the program sees one.
static int get(FILE *f, bool text) {
    int c = getc(f);
    if (text && c == '\r') {
        int next = getc(f);
        if (next == '\n') return next;
        if (next != EOF) ungetc(next, f);
    }
    return c;
}
//= i32 fgetc|getc(ptr) = crt_fgetc
int crt_fgetc(struct guest_file *g) { return stream(g) ? get(stream(g), is_text(g)) : -1; }
//= i32 getchar() = crt_getchar
int crt_getchar(void) { return getchar(); }
//= i32 ungetc(i32, ptr) = crt_ungetc
int crt_ungetc(int c, struct guest_file *g) { return stream(g) ? ungetc(c, stream(g)) : -1; }
//= ptr fgets(ptr, i32, ptr) = crt_fgets
char *crt_fgets(char *to, int room, struct guest_file *g) {
    FILE *f = stream(g);
    int n = 0, c = 0;
    if (!f || room < 1) return NULL;
    while (n < room - 1 && c != '\n' && (c = get(f, is_text(g))) != EOF) to[n++] = c;
    to[n] = 0;
    return n ? to : NULL;
}
//= i32 fread(ptr, i32, i32, ptr) = crt_fread
int crt_fread(uint8_t *to, uint32_t size, uint32_t count, struct guest_file *g) {
    FILE *f = stream(g);
    if (!f || !size) return 0;
    if (!is_text(g)) return fread(to, size, count, f);
    size_t n = 0, all = (size_t)size * count;
    for (int c; n < all && (c = get(f, true)) != EOF;) to[n++] = c;
    return n / size;
}
//= i32 fwrite(ptr, i32, i32, ptr) = crt_fwrite
int crt_fwrite(const void *from, uint32_t size, uint32_t count, struct guest_file *g) { return stream(g) ? fwrite(from, size, count, stream(g)) : 0; }
//= i32 fputc|putc(i32, ptr) = crt_fputc
int crt_fputc(int c, struct guest_file *g) { return stream(g) ? fputc(c, stream(g)) : -1; }
//= i32 putchar(i32) = crt_putchar
int crt_putchar(int c) { return putchar(c); }
//= i32 fputs(ptr, ptr) = crt_fputs
int crt_fputs(const char *s, struct guest_file *g) { return stream(g) ? fputs(s, stream(g)) : -1; }
//= i32 puts(ptr) = crt_puts
int crt_puts(const char *s) { return puts(s); }
//= i32 fseek(ptr, i32, i32) = crt_fseek
int crt_fseek(struct guest_file *g, int to, int how) { return stream(g) ? fseek(stream(g), to, how) : -1; }
//= i32 ftell(ptr) = crt_ftell
int crt_ftell(struct guest_file *g) { return stream(g) ? ftell(stream(g)) : -1; }
//= void rewind(ptr) = crt_rewind
void crt_rewind(struct guest_file *g) {
    if (stream(g)) rewind(stream(g));
}
//= i32 fflush(ptr) = crt_fflush
int crt_fflush(struct guest_file *g) { return !g ? fflush(NULL) : stream(g) ? fflush(stream(g)) : -1; }
//= i32 feof(ptr) = crt_feof
int crt_feof(struct guest_file *g) { return stream(g) ? feof(stream(g)) : 0; }
//= i32 ferror(ptr) = crt_ferror
int crt_ferror(struct guest_file *g) { return stream(g) ? ferror(stream(g)) : 0; }
//= void clearerr(ptr) = crt_clearerr
void crt_clearerr(struct guest_file *g) {
    if (stream(g)) clearerr(stream(g));
}
static int print(FILE *f, const char *format, const uint32_t *slots) {
    if (!f) return -1;
    int n = bl_format(NULL, 0, format, slots);
    char *s = malloc(n + 1);
    bl_format(s, n + 1, format, slots);
    fwrite(s, 1, n, f);
    free(s);
    return n;
}
//= i32 printf(ptr, va) = crt_printf
int crt_printf(const char *f, const uint32_t *slots) { return print(stdout, f, slots); }
//= i32 vprintf(ptr, ptr) = crt_printf
//= i32 fprintf(ptr, ptr, va) = crt_fprintf
int crt_fprintf(struct guest_file *g, const char *f, const uint32_t *slots) { return print(stream(g), f, slots); }
//= i32 vfprintf(ptr, ptr, ptr) = crt_fprintf
//= i32 fscanf(ptr, ptr, va) = crt_fscanf
int crt_fscanf(struct guest_file *g, const char *f, const uint32_t *slots) { return stream(g) ? scan(NULL, stream(g), f, slots) : -1; }

// ---- Files --------------------------------------------------------------------

//= i32 remove|_unlink(path) = crt_remove
int crt_remove(const char *path) { return remove(path) ? -1 : 0; }
//= i32 rename(path, path) = crt_rename
int crt_rename(const char *a, const char *b) { return access(b, F_OK) && !rename(a, b) ? 0 : -1; }
//= i32 _access(path, i32)
int x__access(const char *path, int mode) { return access(path, mode & 6) ? -1 : 0; }
//= i32 _mkdir(path)
int x__mkdir(const char *path) { return mkdir(path, 0777) ? -1 : 0; }
//= i32 _rmdir(path)
int x__rmdir(const char *path) { return rmdir(path) ? -1 : 0; }
//= i32 _chdir(path)
int x__chdir(const char *path) { return chdir(path) ? -1 : 0; }
//= ptr _getcwd(ptr, i32)
char *x__getcwd(char *to, int room) {
    char here[1024];
    if (!getcwd(here, sizeof here)) return NULL;
    char *w = bl_windows_path(here), *r = NULL;
    if (!to) r = w;
    else if (strlen(w) < (size_t)room) r = strcpy(to, w), guest_free(w);
    else guest_free(w);
    return r;
}
//= ptr getenv(ptr) = crt_getenv
char *crt_getenv(const char *name) { return NULL; }
//= i32 system(ptr) = crt_system
int crt_system(const char *command) { return command ? -1 : 0; }

// ---- Time ---------------------------------------------------------------------

//= i32 time(ptr) = crt_time
int crt_time(int32_t *to) {
    int32_t t = time(NULL);
    if (to) *to = t;
    return t;
}
//= i32 clock() = crt_clock
int crt_clock(void) {
    struct timespec t;
    static int64_t start;
    clock_gettime(CLOCK_MONOTONIC, &t);
    int64_t ms = t.tv_sec * 1000ll + t.tv_nsec / 1000000;
    if (!start) start = ms;
    return ms - start;
}

// ---- Sorting ------------------------------------------------------------------

static int compare_with(uint32_t f, const void *a, const void *b) { return (int)bl_callback(bl_cpu, f, bl_guest(a), bl_guest(b), 0, 0); }
// A merge sort, which asks the program's function about its own memory.
static void sort(uint8_t *a, uint8_t *spare, uint32_t n, uint32_t size, uint32_t f) {
    if (n < 2) return;
    uint32_t half = n / 2;
    sort(a, spare, half, size, f);
    sort(a + (size_t)half * size, spare, n - half, size, f);
    memcpy(spare, a, (size_t)half * size);
    uint8_t *left = spare, *right = a + (size_t)half * size, *to = a, *left_end = spare + (size_t)half * size, *end = a + (size_t)n * size;
    while (left < left_end && right < end) {
        uint8_t **from = compare_with(f, right, left) < 0 ? &right : &left;
        memmove(to, *from, size);
        *from += size, to += size;
    }
    memmove(to, left, left_end - left);
}
//= void qsort(ptr, i32, i32, i32) = crt_qsort
void crt_qsort(void *a, uint32_t n, uint32_t size, uint32_t f) {
    if (n < 2 || !size) return;
    void *spare = guest_malloc((size_t)(n / 2) * size);
    sort(a, spare, n, size, f);
    guest_free(spare);
}
//= ptr bsearch(ptr, ptr, i32, i32, i32) = crt_bsearch
void *crt_bsearch(const void *key, uint8_t *a, uint32_t n, uint32_t size, uint32_t f) {
    uint32_t low = 0, high = n;
    while (low < high) {
        uint32_t mid = low + (high - low) / 2;
        uint8_t *at = a + (size_t)mid * size;
        int r = compare_with(f, key, at);
        if (!r) return at;
        if (r < 0) high = mid;
        else low = mid + 1;
    }
    return NULL;
}

// ---- Starting and ending ------------------------------------------------------

// Variables that the program may import.
struct variable crt_acmdln __asm("_crt_acmdln") = {4, 0}, crt_fmode = {4, 0}, crt_commode = {4, 0}, crt_adjust_fdiv = {4, 0},
    crt_argc = {4, 0}, crt_argv = {4, 0}, crt_environ = {4, 0};
//= data _acmdln = crt_acmdln
//= data _fmode = crt_fmode
//= data _commode = crt_commode
//= data _adjust_fdiv = crt_adjust_fdiv
//= data __argc = crt_argc
//= data __argv = crt_argv
//= data _environ = crt_environ

static uint32_t *word(struct variable *v) {
    if (!v->address) v->address = bl_guest(guest_calloc(1, v->size));
    return H(v->address);
}
// The arguments and the environment, as the program has them.
static void arguments(void) {
    static bool done;
    if (done) return;
    done = true;
    uint32_t *argv = guest_calloc(bl_argc + 1, 4);
    size_t n = 3;
    for (int i = 0; i < bl_argc; i++) {
        argv[i] = bl_guest(guest_strdup(bl_argv[i]));
        n += strlen(bl_argv[i]) + 3;
    }
    char *line = guest_malloc(n), *p = line + sprintf(line, "\"%s\"", bl_argc ? bl_argv[0] : "");
    for (int i = 1; i < bl_argc; i++) p += sprintf(p, strchr(bl_argv[i], ' ') ? " \"%s\"" : " %s", bl_argv[i]);
    *word(&crt_acmdln) = bl_guest(line);
    *word(&crt_argc) = bl_argc;
    *word(&crt_argv) = bl_guest(argv);
    *word(&crt_environ) = bl_guest(guest_calloc(1, 4));
}
//= void __set_app_type(i32)
void x___set_app_type(int type) { arguments(); }
//= i32 __getmainargs(ptr, ptr, ptr, i32, ptr)
int x___getmainargs(uint32_t *argc, uint32_t *argv, uint32_t *environment, int wildcards, void *how) {
    arguments();
    *argc = *word(&crt_argc), *argv = *word(&crt_argv), *environment = *word(&crt_environ);
    return 0;
}
//= ptr __p__fmode()
uint32_t *x___p__fmode(void) { return word(&crt_fmode); }
//= ptr __p__commode()
uint32_t *x___p__commode(void) { return word(&crt_commode); }
//= ptr __p__acmdln()
uint32_t *x___p__acmdln(void) {
    arguments();
    return word(&crt_acmdln);
}
//= void __setusermatherr(i32) => 0
// Rounding and precision stay as the FPU has them.
//= i32 _controlfp(i32, i32)
int x__controlfp(uint32_t value, uint32_t mask) { return 0x9001f; }
//= void _initterm(ptr, ptr)
void x__initterm(const uint32_t *from, const uint32_t *end) {
    for (; from < end; from++)
        if (*from) bl_callback(bl_cpu, *from, 0, 0, 0, 0);
}

static uint32_t at_exit[256];
static int at_exit_count;
static void run_at_exit(void) {
    while (at_exit_count) bl_callback(bl_cpu, at_exit[--at_exit_count], 0, 0, 0, 0);
    fflush(NULL);
}
//= i32 atexit(i32) = crt_atexit
int crt_atexit(uint32_t f) {
    if (at_exit_count == 256) return -1;
    at_exit[at_exit_count++] = f;
    return 0;
}
//= i32 _onexit|__dllonexit(i32) = crt_onexit
int crt_onexit(uint32_t f) { return crt_atexit(f) ? 0 : f; }
//= void exit(i32) = crt_exit
void crt_exit(int code) {
    run_at_exit();
    exit(code);
}
//= void _exit(i32) = crt_exit_now
void crt_exit_now(int code) {
    fflush(NULL);
    _exit(code);
}
//= void _cexit() = crt_cexit
void crt_cexit(void) { run_at_exit(); }
//= void _c_exit() => 0
//= void abort() = crt_abort
void crt_abort(void) {
    fprintf(stderr, "binlift: the program aborted\n");
    crt_exit_now(3);
}
//= void _amsg_exit(i32)
void x__amsg_exit(int code) {
    fprintf(stderr, "binlift: the C library of the program gave up (%d)\n", code);
    crt_exit_now(255);
}
//= void _purecall()
void x__purecall(void) {
    fprintf(stderr, "binlift: the program called a pure virtual function\n");
    crt_abort();
}
//= void _assert(ptr, ptr, i32)
void x__assert(const char *what, const char *file, int line) {
    fprintf(stderr, "binlift: assertion failed: %s, file %s, line %d\n", what, file, line);
    crt_abort();
}
//= ptr _errno()
int *x__errno(void) {
    static _Thread_local int *at;
    if (!at) at = guest_calloc(1, 4);
    *at = errno;
    return at;
}
//= i32 signal(i32, i32) = crt_signal
int crt_signal(int which, uint32_t f) { return 0; }
// Exceptions are not handled: what would be caught ends the program.
//= i32 _XcptFilter(i32, ptr)
int x__XcptFilter(uint32_t code, void *pointers) { return 0; }
//= i32 _except_handler3(ptr, ptr, ptr, ptr)
int x__except_handler3(void *record, void *frame, void *context, void *dispatcher) {
    fprintf(stderr, "binlift: the program had an exception, which is not supported\n");
    crt_exit_now(70);
    return 1;
}
