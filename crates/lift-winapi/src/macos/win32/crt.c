// The C library of Windows (msvcrt) for 32-bit programs. Its functions leave
// their arguments for the caller to remove, and return decimals on the FPU
// stack.
#include <ctype.h>
#include <errno.h>
#include <fcntl.h>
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
// In a wide format, `%s` and `%c` are wide and `%S` is not.
// The universal C library writes exponents with two digits, `msvcrt.dll` with
// three.
static _Thread_local bool universal;
static void end_universal(const int *unused) { universal = false; }
#define UNIVERSAL __attribute__((cleanup(end_universal))) int held = 0; universal = true;
static int format_as(char *to, size_t room, const char *f, const uint32_t *slot, bool wide_format) {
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
            char *e = !universal && n > 0 && n < (int)sizeof small - 1 && !strchr("fFaA", type) ? strpbrk(small, "eE") : NULL;
            if (e && (e[1] == '+' || e[1] == '-') && strlen(e + 2) >= 2 && !isdigit((uint8_t)e[4])) {
                memmove(e + 3, e + 2, strlen(e + 2) + 1);
                e[2] = '0', n++;
            }
        } else if (type == 'p') {
            n = snprintf(small, sizeof small, "%08X", *slot++);
        } else if (type == 'n') {
            *(int *)H(*slot++) = t.length;
            continue;
        } else if ((type == 'c' || type == 'C') && !narrow && (wide || (type == 'C') != wide_format)) {
            utf16 one[2] = {(utf16)*slot++, 0};
            char *converted = bl_narrow(one);
            snprintf(spec + used, sizeof spec - used, "s");
            n = snprintf(small, sizeof small, spec, converted);
            guest_free(converted);
        } else if (type == 'c' || type == 'C') {
            snprintf(spec + used, sizeof spec - used, "c");
            n = snprintf(small, sizeof small, spec, (int)(uint8_t)*slot++);
        } else if (type == 's' || type == 'S') {
            snprintf(spec + used, sizeof spec - used, "s");
            guest a = *slot++;
            char *converted = !narrow && (wide || (type == 'S') != wide_format) && a ? bl_narrow(H(a)) : NULL;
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
int bl_format(char *to, size_t room, const char *f, const uint32_t *slot) __asm("_bl32.format");
int bl_format(char *to, size_t room, const char *f, const uint32_t *slot) { return format_as(to, room, f, slot, false); }
// For wsprintfW and wvsprintfW, which write at most 1024 units.
int bl_format_wide(utf16 *to, const utf16 *wide_format, const uint32_t *slots) __asm("_bl32.format_wide");
int bl_format_wide(utf16 *to, const utf16 *wide_format, const uint32_t *slots) {
    char *f = bl_narrow(wide_format);
    int n = format_as(NULL, 0, f, slots, true);
    char *s = malloc(n + 1);
    format_as(s, n + 1, f, slots, true);
    utf16 *w = bl_widen(s);
    size_t length = bl_wcslen(w);
    if (length > 1023) length = 1023;
    memcpy(to, w, length * 2);
    to[length] = 0;
    guest_free(w);
    free(s);
    guest_free(f);
    return length;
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
// `safe` is the form with a size after each address of text; in `wide` text,
// what is stored as text is wide.
static int scan_as(const char *s, FILE *file, const char *f, const uint32_t *slot, bool safe, bool wide) {
    char format[1024];
    size_t n = 0;
    int wanted = 0;
    char texts[20] = {0};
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
        char kind = *p;
        if (*p == '[') {
            // The set may hold a `]` of its own at the start.
            format[n++] = *p++;
            if (*p == '^' && n < sizeof format - 2) format[n++] = *p++;
            if (*p == ']' && n < sizeof format - 2) format[n++] = *p++;
            while (*p && *p != ']' && n < sizeof format - 2) format[n++] = *p++;
        }
        if (*p) format[n++] = *p++;
        if (!skipped && wanted < 20) texts[wanted++] = kind == 's' || kind == 'c' || kind == '[' ? kind : 0;
    }
    format[n] = 0;
    void *a[20] = {0};
    char narrow[8][1024];
    utf16 *to[8];
    int strings = 0;
    for (int i = 0, k = 0; i < wanted; i++, k++) {
        a[i] = H(slot[k]);
        if (texts[i] && wide && strings < 8) {
            memset(narrow[strings], 0, sizeof narrow[0]);
            to[strings] = a[i], a[i] = narrow[strings++];
        }
        if (texts[i] && safe) k++;
    }
#define ALL a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8], a[9], a[10], a[11], a[12], a[13], a[14], a[15], a[16], a[17], a[18], a[19]
    int r = file ? fscanf(file, format, ALL) : sscanf(s, format, ALL);
    for (int i = 0, k = 0, stored = 0; i < wanted && stored < r; i++, k++) {
        if (texts[i] && wide && k < strings) {
            utf16 *w = bl_widen(narrow[k]);
            memcpy(to[k], w, (bl_wcslen(w) + (texts[i] != 'c')) * 2);
            guest_free(w);
        }
        if (!texts[i]) k--;
        stored++;
    }
    return r;
}
static int scan(const char *s, FILE *file, const char *f, const uint32_t *slot) {
    return scan_as(s, file, f, slot, false, false);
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
// Write `n` bytes, of which each line end is two in a text file.
static size_t emit(FILE *f, const void *from, size_t n) {
    bool text = false;
    for (int i = 3; i < STREAMS; i++)
        if (streams[i].file == f) text = streams[i].text;
    if (!text) return fwrite(from, 1, n, f);
    const char *s = from;
    for (size_t i = 0; i < n; i++)
        if ((s[i] == '\n' && putc('\r', f) == EOF) || putc(s[i], f) == EOF) return i;
    return n;
}
//= i32 fwrite(ptr, i32, i32, ptr) = crt_fwrite
int crt_fwrite(const void *from, uint32_t size, uint32_t count, struct guest_file *g) {
    return stream(g) && size ? emit(stream(g), from, (size_t)size * count) / size : 0;
}
//= i32 fputc|putc(i32, ptr) = crt_fputc
int crt_fputc(int c, struct guest_file *g) {
    char one = c;
    return stream(g) && emit(stream(g), &one, 1) ? (uint8_t)c : -1;
}
//= i32 putchar(i32) = crt_putchar
int crt_putchar(int c) { return putchar(c); }
//= i32 fputs(ptr, ptr) = crt_fputs
int crt_fputs(const char *s, struct guest_file *g) {
    size_t n = strlen(s);
    return stream(g) && emit(stream(g), s, n) == n ? 0 : -1;
}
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
    emit(f, s, n);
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
extern int x_GetEnvironmentVariableA(const char *, char *, uint32_t);
extern int x_SetEnvironmentVariableA(const char *, const char *);
//= ptr getenv(ptr) = crt_getenv
char *crt_getenv(const char *name) {
    static _Thread_local char *value;
    if (!value) value = guest_malloc(32768);
    if (!name) return NULL;
    int n = x_GetEnvironmentVariableA(name, value, 32768);
    return n > 0 && n < 32768 ? value : NULL;
}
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
static void numbers(void);
// The arguments and the environment, as the program has them.
static void arguments(void) {
    static bool done;
    if (done) return;
    done = true;
    numbers();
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

// ---- What 64-bit programs have ------------------------------------------------

#include <wctype.h>
#include <locale.h>

// ---- Memory and allocation ----

//= ptr _malloc_base(i32) = crt_malloc
//= ptr _calloc_base(i32, i32) = crt_calloc
//= ptr _realloc_base(ptr, i32) = crt_realloc
//= void _free_base(ptr) = crt_free
//= ptr _recalloc(ptr, i32, i32)
void *x__recalloc(void *p, uint32_t n, uint32_t size) {
    size_t all = (size_t)n * size, before = p ? guest_size(p) : 0;
    uint8_t *r = crt_realloc(p, all);
    if (r && all > before) memset(r + before, 0, all - before);
    return r;
}
// The address that was allocated is kept before the aligned one.
//= ptr _aligned_malloc(i32, i32)
void *x__aligned_malloc(uint32_t size, uint32_t alignment) {
    if (alignment < 4) alignment = 4;
    uint8_t *p = guest_malloc((size_t)size + alignment + 4);
    if (!p) return NULL;
    uint8_t *r = (uint8_t *)(((uintptr_t)p + 4 + alignment - 1) & ~(uintptr_t)(alignment - 1));
    ((uint32_t *)r)[-1] = bl_guest(p);
    return r;
}
//= void _aligned_free(ptr)
void x__aligned_free(void *p) {
    if (p) guest_free(H(((uint32_t *)p)[-1]));
}
static int copy_safe(void *to, size_t room, const void *from, size_t n) {
    if (!n) return 0;
    if (!to) return EINVAL;
    if (!from || n > room) {
        memset(to, 0, room);
        return from ? ERANGE : EINVAL;
    }
    memmove(to, from, n);
    return 0;
}
//= i32 memcpy_s|memmove_s(ptr, i32, ptr, i32) = crt_copy_safe
int crt_copy_safe(void *to, uint32_t room, const void *from, uint32_t n) { return copy_safe(to, room, from, n); }

// ---- Strings with their room ----

// Copy at most `n` of `from` to `to[at]`, of `room` units of `unit` bytes.
static int append(void *to, size_t at, size_t room, const void *from, size_t n, int unit) {
    bool cut = (uint32_t)n == 0xffffffff;
    size_t length = 0;
    while (length < n && (unit == 1 ? ((const char *)from)[length] : ((const utf16 *)from)[length])) length++;
    if (at >= room) return EINVAL;
    size_t fits = room - at - 1;
    if (length > fits && !cut) {
        memset(to, 0, unit);
        return ERANGE;
    }
    if (length > fits) length = fits;
    memmove((char *)to + at * unit, from, length * unit);
    memset((char *)to + (at + length) * unit, 0, unit);
    return 0;
}
//= i32 strcpy_s(ptr, i32, ptr) = crt_string_copy
int crt_string_copy(char *to, uint32_t room, const char *from) { return append(to, 0, room, from, strlen(from), 1); }
//= i32 strcat_s(ptr, i32, ptr) = crt_string_append
int crt_string_append(char *to, uint32_t room, const char *from) { return append(to, strnlen(to, room), room, from, strlen(from), 1); }
//= i32 strncpy_s(ptr, i32, ptr, i32) = crt_string_copy_some
int crt_string_copy_some(char *to, uint32_t room, const char *from, uint32_t n) { return append(to, 0, room, from, n, 1); }
//= i32 strncat_s(ptr, i32, ptr, i32) = crt_string_append_some
int crt_string_append_some(char *to, uint32_t room, const char *from, uint32_t n) { return append(to, strnlen(to, room), room, from, n, 1); }
static size_t wide_most(const utf16 *s, size_t most) {
    size_t n = 0;
    while (n < most && s[n]) n++;
    return n;
}
//= i32 wcscpy_s(ptr, i32, ptr) = crt_wide_copy
int crt_wide_copy(utf16 *to, uint32_t room, const utf16 *from) { return append(to, 0, room, from, bl_wcslen(from), 2); }
//= i32 wcscat_s(ptr, i32, ptr) = crt_wide_append
int crt_wide_append(utf16 *to, uint32_t room, const utf16 *from) { return append(to, wide_most(to, room), room, from, bl_wcslen(from), 2); }
//= i32 wcsncpy_s(ptr, i32, ptr, i32) = crt_wide_copy_some
int crt_wide_copy_some(utf16 *to, uint32_t room, const utf16 *from, uint32_t n) { return append(to, 0, room, from, n, 2); }
//= i32 wcsncat_s(ptr, i32, ptr, i32) = crt_wide_append_some
int crt_wide_append_some(utf16 *to, uint32_t room, const utf16 *from, uint32_t n) {
    return append(to, wide_most(to, room), room, from, n, 2);
}
//= i32 strnlen(ptr, i32) = crt_strnlen
int crt_strnlen(const char *s, uint32_t most) { return strnlen(s, most); }
//= i32 wcsnlen(ptr, i32) = crt_wcsnlen
int crt_wcsnlen(const utf16 *s, uint32_t most) { return wide_most(s, most); }
//= ptr strtok_s(ptr, ptr, ptr) = crt_strtok_s
char *crt_strtok_s(char *s, const char *between, uint32_t *rest) {
    char *r = *rest ? H(*rest) : NULL, *found = s || r ? strtok_r(s, between, &r) : NULL;
    *rest = r ? bl_guest(r) : 0;
    return found;
}

// ---- Wide strings ----

static bool among(utf16 c, const utf16 *set) {
    for (; *set; set++)
        if (*set == c) return true;
    return false;
}
//= i32 wcsspn(ptr, ptr) = crt_wcsspn
int crt_wcsspn(const utf16 *s, const utf16 *set) {
    int n = 0;
    while (s[n] && among(s[n], set)) n++;
    return n;
}
//= i32 wcscspn(ptr, ptr) = crt_wcscspn
int crt_wcscspn(const utf16 *s, const utf16 *set) {
    int n = 0;
    while (s[n] && !among(s[n], set)) n++;
    return n;
}
//= ptr wcspbrk(ptr, ptr) = crt_wcspbrk
utf16 *crt_wcspbrk(const utf16 *s, const utf16 *set) {
    s += crt_wcscspn(s, set);
    return *s ? (utf16 *)s : NULL;
}
//= ptr wcsncat(ptr, ptr, i32) = crt_wcsncat
utf16 *crt_wcsncat(utf16 *to, const utf16 *from, uint32_t n) {
    utf16 *p = to + bl_wcslen(to);
    while (n-- && *from) *p++ = *from++;
    *p = 0;
    return to;
}
static utf16 *token(utf16 *s, const utf16 *between, utf16 **rest) {
    if (!s) s = *rest;
    if (!s) return NULL;
    s += crt_wcsspn(s, between);
    if (!*s) {
        *rest = NULL;
        return NULL;
    }
    utf16 *end = s + crt_wcscspn(s, between);
    if (*end) *end++ = 0, *rest = end;
    else *rest = NULL;
    return s;
}
//= ptr wcstok(ptr, ptr) = crt_wcstok
utf16 *crt_wcstok(utf16 *s, const utf16 *between) {
    static _Thread_local utf16 *rest;
    return token(s, between, &rest);
}
//= ptr wcstok_s(ptr, ptr, ptr) = crt_wcstok_s
utf16 *crt_wcstok_s(utf16 *s, const utf16 *between, uint32_t *rest) {
    utf16 *r = *rest ? H(*rest) : NULL, *found = token(s, between, &r);
    *rest = r ? bl_guest(r) : 0;
    return found;
}
//= ptr _wcsdup(ptr)
utf16 *x__wcsdup(const utf16 *s) {
    if (!s) return NULL;
    size_t n = (bl_wcslen(s) + 1) * 2;
    utf16 *r = guest_malloc(n);
    return memcpy(r, s, n);
}
//= i32 _wcsicoll(ptr, ptr) = x__wcsicmp
//= i32 _stricoll(ptr, ptr) = crt_stricmp
//= ptr _wcslwr(ptr)
utf16 *x__wcslwr(utf16 *s) {
    for (utf16 *p = s; *p; p++) *p = text_lower(*p);
    return s;
}
//= ptr _wcsupr(ptr)
utf16 *x__wcsupr(utf16 *s) {
    for (utf16 *p = s; *p; p++) *p = text_upper(*p);
    return s;
}
//= ptr _wcsrev(ptr)
utf16 *x__wcsrev(utf16 *s) {
    for (size_t i = 0, j = bl_wcslen(s); j > i + 1; i++, j--) {
        utf16 c = s[i];
        s[i] = s[j - 1], s[j - 1] = c;
    }
    return s;
}

#define WIDE_CLASS(name) int crt_##name(uint16_t c) { return name(c) != 0; }
//= i32 iswalpha(i16) = crt_iswalpha
WIDE_CLASS(iswalpha)
//= i32 iswdigit(i16) = crt_iswdigit
WIDE_CLASS(iswdigit)
//= i32 iswalnum(i16) = crt_iswalnum
WIDE_CLASS(iswalnum)
//= i32 iswspace(i16) = crt_iswspace
WIDE_CLASS(iswspace)
//= i32 iswupper(i16) = crt_iswupper
WIDE_CLASS(iswupper)
//= i32 iswlower(i16) = crt_iswlower
WIDE_CLASS(iswlower)
//= i32 iswpunct(i16) = crt_iswpunct
WIDE_CLASS(iswpunct)
//= i32 iswprint(i16) = crt_iswprint
WIDE_CLASS(iswprint)
//= i32 iswcntrl(i16) = crt_iswcntrl
WIDE_CLASS(iswcntrl)
//= i32 iswxdigit(i16) = crt_iswxdigit
WIDE_CLASS(iswxdigit)
// The bits of the classes of Windows.
//= i32 iswctype(i16, i16) = crt_iswctype
int crt_iswctype(uint16_t c, uint16_t what) {
    int t = 0;
    if (iswupper(c)) t |= 1;
    if (iswlower(c)) t |= 2;
    if (iswdigit(c)) t |= 4;
    if (iswspace(c)) t |= 8;
    if (iswpunct(c)) t |= 0x10;
    if (iswcntrl(c)) t |= 0x20;
    if (c == ' ' || c == '\t') t |= 0x40;
    if (iswxdigit(c)) t |= 0x80;
    if (iswalpha(c)) t |= 0x100;
    return (t & what) != 0;
}

// ---- Numbers ----

//= q64 llabs|_abs64(q64) = crt_llabs
int64_t crt_llabs(int64_t v) { return v < 0 ? -(uint64_t)v : (uint64_t)v; }
//= q64 atoll|_atoi64(ptr) = crt_atoll
int64_t crt_atoll(const char *s) { return strtoll(s, NULL, 10); }
//= q64 strtoll|_strtoi64(ptr, ptr, i32) = crt_strtoll
int64_t crt_strtoll(const char *s, uint32_t *end, int base) {
    char *e;
    int64_t v = strtoll(s, &e, base);
    if (end) *end = bl_guest(e);
    return v;
}
//= q64 strtoull|_strtoui64(ptr, ptr, i32) = crt_strtoull
uint64_t crt_strtoull(const char *s, uint32_t *end, int base) {
    char *e;
    uint64_t v = strtoull(s, &e, base);
    if (end) *end = bl_guest(e);
    return v;
}
//= float strtof(ptr, ptr) = crt_strtof
float crt_strtof(const char *s, uint32_t *end) {
    char *e;
    float v = strtof(s, &e);
    if (end) *end = bl_guest(e);
    return v;
}
// Numbers are written in ASCII, one byte for one unit, so how far a conversion
// of the narrow copy went is how far into the wide text.
#define FROM_WIDE(type, expression)                                                  \
    char *n = bl_narrow(s), *e = n;                                                  \
    type v = expression;                                                             \
    if (end) *end = bl_guest(s + (e - n));                                           \
    guest_free(n);                                                                   \
    return v;
//= double wcstod(ptr, ptr) = crt_wcstod
double crt_wcstod(const utf16 *s, uint32_t *end) { FROM_WIDE(double, strtod(n, &e)) }
//= i32 wcstol(ptr, ptr, i32) = crt_wcstol
int crt_wcstol(const utf16 *s, uint32_t *end, int base) {
    FROM_WIDE(int, ({ long long l = strtoll(n, &e, base); l > INT32_MAX ? INT32_MAX : l < INT32_MIN ? INT32_MIN : (int)l; }))
}
//= i32 wcstoul(ptr, ptr, i32) = crt_wcstoul
int crt_wcstoul(const utf16 *s, uint32_t *end, int base) { FROM_WIDE(int, (int)strtoull(n, &e, base)) }
//= q64 wcstoll|_wcstoi64(ptr, ptr, i32) = crt_wcstoll
int64_t crt_wcstoll(const utf16 *s, uint32_t *end, int base) { FROM_WIDE(int64_t, strtoll(n, &e, base)) }
//= q64 wcstoull|_wcstoui64(ptr, ptr, i32) = crt_wcstoull
uint64_t crt_wcstoull(const utf16 *s, uint32_t *end, int base) { FROM_WIDE(uint64_t, strtoull(n, &e, base)) }
//= double _wtof(wstr) = crt_atof
//= i32 _wtoi|_wtol(wstr) = crt_atoi
//= q64 _wtoi64|_wtoll(wstr) = crt_atoll

static void digits64(uint64_t v, bool minus, char *to, int base) {
    char s[66];
    int n = 0;
    if (base < 2 || base > 36) base = 10;
    do s[n++] = "0123456789abcdefghijklmnopqrstuvwxyz"[v % base];
    while (v /= base);
    if (minus) *to++ = '-';
    while (n) *to++ = s[--n];
    *to = 0;
}
static utf16 *widen_to(const char *s, utf16 *to) {
    size_t i = 0;
    do to[i] = (uint8_t)s[i];
    while (s[i++]);
    return to;
}
static void signed64(int64_t v, char *to, int base) {
    digits64(base == 10 && v < 0 ? -(uint64_t)v : (uint64_t)v, base == 10 && v < 0, to, base);
}
//= ptr _i64toa(q64, ptr, i32) = crt_i64toa
char *crt_i64toa(int64_t v, char *to, int base) { return signed64(v, to, base), to; }
//= ptr _ui64toa(q64, ptr, i32) = crt_ui64toa
char *crt_ui64toa(uint64_t v, char *to, int base) { return digits64(v, false, to, base), to; }
//= ptr _i64tow(q64, ptr, i32) = crt_i64tow
utf16 *crt_i64tow(int64_t v, utf16 *to, int base) {
    char s[68];
    signed64(v, s, base);
    return widen_to(s, to);
}
//= ptr _ui64tow(q64, ptr, i32) = crt_ui64tow
utf16 *crt_ui64tow(uint64_t v, utf16 *to, int base) {
    char s[68];
    digits64(v, false, s, base);
    return widen_to(s, to);
}
//= ptr _itow|_ltow(i32, ptr, i32) = crt_itow
utf16 *crt_itow(int v, utf16 *to, int base) {
    char s[36];
    crt_itoa(v, s, base);
    return widen_to(s, to);
}
//= ptr _ultow(i32, ptr, i32) = crt_ultow
utf16 *crt_ultow(uint32_t v, utf16 *to, int base) {
    char s[36];
    x__ultoa(v, s, base);
    return widen_to(s, to);
}
//= i32 mbstowcs(ptr, ptr, i32) = crt_mbstowcs
int crt_mbstowcs(utf16 *to, const char *from, uint32_t room) {
    utf16 *w = bl_widen(from);
    size_t n = bl_wcslen(w);
    if (to) {
        if (n > room) n = room;
        memcpy(to, w, (n < room ? n + 1 : n) * 2);
    }
    guest_free(w);
    return n;
}
//= i32 wcstombs(ptr, ptr, i32) = crt_wcstombs
int crt_wcstombs(char *to, const utf16 *from, uint32_t room) {
    char *s = bl_narrow(from);
    size_t n = strlen(s);
    if (to) {
        if (n > room) n = room;
        memcpy(to, s, n < room ? n + 1 : n);
    }
    guest_free(s);
    return n;
}

// ---- Mathematics ----

#define FLOAT_ONE(name) float crt_##name(float x) { return name(x); }
#define DOUBLE_ONE(name) double crt_##name(double x) { return name(x); }
//= float acosf(float) = crt_acosf
FLOAT_ONE(acosf)
//= float asinf(float) = crt_asinf
FLOAT_ONE(asinf)
//= float atanf(float) = crt_atanf
FLOAT_ONE(atanf)
//= float cosf(float) = crt_cosf
FLOAT_ONE(cosf)
//= float sinf(float) = crt_sinf
FLOAT_ONE(sinf)
//= float tanf(float) = crt_tanf
FLOAT_ONE(tanf)
//= float coshf(float) = crt_coshf
FLOAT_ONE(coshf)
//= float sinhf(float) = crt_sinhf
FLOAT_ONE(sinhf)
//= float tanhf(float) = crt_tanhf
FLOAT_ONE(tanhf)
//= float acoshf(float) = crt_acoshf
FLOAT_ONE(acoshf)
//= float asinhf(float) = crt_asinhf
FLOAT_ONE(asinhf)
//= float atanhf(float) = crt_atanhf
FLOAT_ONE(atanhf)
//= float sqrtf(float) = crt_sqrtf
FLOAT_ONE(sqrtf)
//= float cbrtf(float) = crt_cbrtf
FLOAT_ONE(cbrtf)
//= float expf(float) = crt_expf
FLOAT_ONE(expf)
//= float exp2f(float) = crt_exp2f
FLOAT_ONE(exp2f)
//= float expm1f(float) = crt_expm1f
FLOAT_ONE(expm1f)
//= float logf(float) = crt_logf
FLOAT_ONE(logf)
//= float log2f(float) = crt_log2f
FLOAT_ONE(log2f)
//= float log10f(float) = crt_log10f
FLOAT_ONE(log10f)
//= float log1pf(float) = crt_log1pf
FLOAT_ONE(log1pf)
//= float floorf(float) = crt_floorf
FLOAT_ONE(floorf)
//= float ceilf(float) = crt_ceilf
FLOAT_ONE(ceilf)
//= float fabsf(float) = crt_fabsf
FLOAT_ONE(fabsf)
//= float roundf(float) = crt_roundf
FLOAT_ONE(roundf)
//= float truncf(float) = crt_truncf
FLOAT_ONE(truncf)
//= float rintf(float) = crt_rintf
FLOAT_ONE(rintf)
//= float nearbyintf(float) = crt_nearbyintf
FLOAT_ONE(nearbyintf)
//= float erff(float) = crt_erff
FLOAT_ONE(erff)
//= float erfcf(float) = crt_erfcf
FLOAT_ONE(erfcf)
//= float lgammaf(float) = crt_lgammaf
FLOAT_ONE(lgammaf)
//= float tgammaf(float) = crt_tgammaf
FLOAT_ONE(tgammaf)
#define FLOAT_TWO(name) float crt_##name(float x, float y) { return name(x, y); }
#define DOUBLE_TWO(name) double crt_##name(double x, double y) { return name(x, y); }
//= float atan2f(float, float) = crt_atan2f
FLOAT_TWO(atan2f)
//= float powf(float, float) = crt_powf
FLOAT_TWO(powf)
//= float fmodf(float, float) = crt_fmodf
FLOAT_TWO(fmodf)
//= float hypotf(float, float) = crt_hypotf
FLOAT_TWO(hypotf)
//= float copysignf(float, float) = crt_copysignf
FLOAT_TWO(copysignf)
//= float fmaxf(float, float) = crt_fmaxf
FLOAT_TWO(fmaxf)
//= float fminf(float, float) = crt_fminf
FLOAT_TWO(fminf)
//= float fdimf(float, float) = crt_fdimf
FLOAT_TWO(fdimf)
//= float remainderf(float, float) = crt_remainderf
FLOAT_TWO(remainderf)
//= double acosh(double) = crt_acosh
DOUBLE_ONE(acosh)
//= double asinh(double) = crt_asinh
DOUBLE_ONE(asinh)
//= double atanh(double) = crt_atanh
DOUBLE_ONE(atanh)
//= double cbrt(double) = crt_cbrt
DOUBLE_ONE(cbrt)
//= double erf(double) = crt_erf
DOUBLE_ONE(erf)
//= double erfc(double) = crt_erfc
DOUBLE_ONE(erfc)
//= double exp2(double) = crt_exp2
DOUBLE_ONE(exp2)
//= double expm1(double) = crt_expm1
DOUBLE_ONE(expm1)
//= double log2(double) = crt_log2
DOUBLE_ONE(log2)
//= double log1p(double) = crt_log1p
DOUBLE_ONE(log1p)
//= double round(double) = crt_round
DOUBLE_ONE(round)
//= double trunc(double) = crt_trunc
DOUBLE_ONE(trunc)
//= double rint(double) = crt_rint
DOUBLE_ONE(rint)
//= double nearbyint(double) = crt_nearbyint
DOUBLE_ONE(nearbyint)
//= double lgamma(double) = crt_lgamma
DOUBLE_ONE(lgamma)
//= double tgamma(double) = crt_tgamma
DOUBLE_ONE(tgamma)
//= double copysign|_copysign(double, double) = crt_copysign
DOUBLE_TWO(copysign)
//= double hypot|_hypot(double, double) = crt_hypot
DOUBLE_TWO(hypot)
//= double fmax(double, double) = crt_fmax
DOUBLE_TWO(fmax)
//= double fmin(double, double) = crt_fmin
DOUBLE_TWO(fmin)
//= double fdim(double, double) = crt_fdim
DOUBLE_TWO(fdim)
//= double remainder(double, double) = crt_remainder
DOUBLE_TWO(remainder)
//= double scalbn(double, i32) = crt_scalbn
double crt_scalbn(double x, int n) { return scalbn(x, n); }
//= i32 lrint(double) = crt_lrint
int crt_lrint(double x) { return (int)llrint(x); }
//= i32 lround(double) = crt_lround
int crt_lround(double x) { return (int)llround(x); }
//= q64 llrint(double) = crt_llrint
int64_t crt_llrint(double x) { return llrint(x); }
//= q64 llround(double) = crt_llround
int64_t crt_llround(double x) { return llround(x); }
//= i32 _finite(double) = crt_finite
int crt_finite(double x) { return isfinite(x); }
//= i32 _isnan(double) = crt_isnan
int crt_isnan(double x) { return isnan(x); }
// The classes of Windows: infinite, a number that is none, normal, smaller, zero.
//= i16 _dclass(double) = crt_dclass
int16_t crt_dclass(double x) {
    int c = fpclassify(x);
    return c == FP_INFINITE ? 1 : c == FP_NAN ? 2 : c == FP_NORMAL ? -1 : c == FP_SUBNORMAL ? -2 : 0;
}
//= i32 _control87|_clearfp|_statusfp(i32, i32) = x__controlfp
//= i32 _controlfp_s(ptr, i32, i32)
int x__controlfp_s(uint32_t *now, uint32_t value, uint32_t mask) {
    if (now) *now = 0x9001f;
    return 0;
}
//= void _fpreset() => 0

// ---- The locale: there is only one ----

//= i32 ___lc_codepage_func() => 65001
//= i32 ___mb_cur_max_func() => 4
//= i32 __lconv_init() => 0
//= i32 _configthreadlocale(i32) => 2
//= ptr setlocale(i32, ptr) = crt_setlocale
char *crt_setlocale(int category, const char *name) {
    static char *c;
    if (!c) c = guest_strdup("C");
    return c;
}
//= ptr _wsetlocale(i32, ptr) = crt_wsetlocale
utf16 *crt_wsetlocale(int category, const utf16 *name) {
    static utf16 *c;
    if (!c) c = bl_widen("C");
    return c;
}
// `struct lconv`: ten pointers to text, then eight bytes that say "unknown".
//= ptr localeconv() = crt_localeconv
void *crt_localeconv(void) {
    static uint32_t *l;
    if (!l) {
        l = guest_calloc(1, 10 * 4 + 8 + 8 * 4);
        uint32_t empty = bl_guest(guest_strdup(""));
        for (int i = 0; i < 10; i++) l[i] = empty;
        l[0] = bl_guest(guest_strdup("."));
        memset(l + 10, 0x7f, 8);
        uint32_t wide = bl_guest(bl_widen(""));
        for (int i = 0; i < 8; i++) l[12 + i] = wide;
        l[12] = bl_guest(bl_widen("."));
    }
    return l;
}
//= data __mb_cur_max = crt_max_bytes
struct variable crt_max_bytes __asm("_crt_max_bytes") = {4, 0};

// ---- The arguments, wide ----

struct variable crt_wargv __asm("_crt_wargv") = {4, 0}, crt_wenviron = {4, 0}, crt_wcmdln = {4, 0}, crt_initenv = {4, 0},
    crt_winitenv = {4, 0};
//= data __wargv = crt_wargv
//= data _wenviron = crt_wenviron
//= data _wcmdln = crt_wcmdln
//= data __initenv = crt_initenv
//= data __winitenv = crt_winitenv
static void wide_arguments(void) {
    static bool done;
    if (done) return;
    done = true;
    arguments();
    uint32_t *argv = guest_calloc(bl_argc + 1, 4);
    for (int i = 0; i < bl_argc; i++) argv[i] = bl_guest(bl_widen(bl_argv[i]));
    *word(&crt_wargv) = bl_guest(argv);
    *word(&crt_wcmdln) = bl_guest(bl_widen(H(*word(&crt_acmdln))));
    *word(&crt_wenviron) = bl_guest(guest_calloc(1, 4));
    *word(&crt_initenv) = *word(&crt_environ);
    *word(&crt_winitenv) = *word(&crt_wenviron);
}
//= ptr __p___argc()
uint32_t *x___p___argc(void) { return arguments(), word(&crt_argc); }
//= ptr __p___argv()
uint32_t *x___p___argv(void) { return arguments(), word(&crt_argv); }
//= ptr __p__environ|__p___initenv() = x___p__environ
uint32_t *x___p__environ(void) { return arguments(), word(&crt_environ); }
//= ptr __p___wargv()
uint32_t *x___p___wargv(void) { return wide_arguments(), word(&crt_wargv); }
//= ptr __p__wenviron|__p___winitenv() = x___p__wenviron
uint32_t *x___p__wenviron(void) { return wide_arguments(), word(&crt_wenviron); }
//= ptr __p__wcmdln()
uint32_t *x___p__wcmdln(void) { return wide_arguments(), word(&crt_wcmdln); }
//= i32 __wgetmainargs(ptr, ptr, ptr, i32, ptr)
int x___wgetmainargs(uint32_t *argc, uint32_t *argv, uint32_t *environment, int wildcards, void *how) {
    wide_arguments();
    *argc = *word(&crt_argc), *argv = *word(&crt_wargv), *environment = *word(&crt_wenviron);
    return 0;
}
//= ptr _get_initial_narrow_environment()
void *x__get_initial_narrow_environment(void) { return arguments(), H(*word(&crt_environ)); }
//= ptr _get_initial_wide_environment()
void *x__get_initial_wide_environment(void) { return wide_arguments(), H(*word(&crt_wenviron)); }
// What follows the program's own name.
static size_t after_name(const char *line) {
    const char *p = line;
    if (*p == '"') {
        for (p++; *p && *p != '"'; p++) {}
        if (*p) p++;
    } else {
        while (*p && *p != ' ') p++;
    }
    while (*p == ' ') p++;
    return p - line;
}
//= ptr _get_narrow_winmain_command_line()
char *x__get_narrow_winmain_command_line(void) {
    arguments();
    char *line = H(*word(&crt_acmdln));
    return line + after_name(line);
}
//= ptr _get_wide_winmain_command_line()
utf16 *x__get_wide_winmain_command_line(void) { return bl_widen(x__get_narrow_winmain_command_line()); }
//= i32 _configure_narrow_argv|_configure_wide_argv(i32) => 0
//= i32 _initialize_narrow_environment|_initialize_wide_environment() => 0
//= void _set_app_type(i32) = x___set_app_type
//= i32 _set_fmode(i32) => 0
//= i32 _set_new_mode(i32) => 0
//= i32 _callnewh(i32) => 0
//= i32 _set_abort_behavior(i32, i32) => 0
//= i32 _set_invalid_parameter_handler|_set_purecall_handler(ptr) => 0
//= void _invalid_parameter_noinfo() => 0
//= void _invalid_parameter_noinfo_noreturn|_invoke_watson|terminate() = crt_abort
//= i32 _seh_filter_exe|_seh_filter_dll(i32, ptr) => 0

// ---- The environment ----

//= ptr _wgetenv(ptr) = crt_wgetenv
utf16 *crt_wgetenv(const utf16 *name) {
    static _Thread_local utf16 *value;
    if (!name) return NULL;
    char *narrow = bl_narrow(name);
    const char *found = crt_getenv(narrow);
    guest_free(narrow);
    if (!found) return NULL;
    if (value) guest_free(value);
    return value = bl_widen(found);
}
//= i32 _putenv(ptr) = crt_putenv
int crt_putenv(const char *line) {
    char *s = strdup(line), *equals = strchr(s, '=');
    int r = -1;
    if (equals && equals != s) {
        *equals = 0;
        r = x_SetEnvironmentVariableA(s, equals[1] ? equals + 1 : NULL) ? 0 : -1;
    }
    free(s);
    return r;
}
//= i32 _wputenv(wstr) = crt_putenv

// ---- Ending, and functions that are called later ----

//= void _Exit|quick_exit(i32) = crt_exit_now
//= i32 _crt_atexit(i32) = crt_atexit
//= i32 _crt_at_quick_exit(i32) => 0
//= void _register_thread_local_exe_atexit_callback(i32) => 0
//= void _lock|_unlock(i32) => 0
//= void __std_type_info_destroy_list(ptr) => 0
// A table of functions is its first, its end and the end of its room.
//= i32 _initialize_onexit_table(ptr)
int x__initialize_onexit_table(uint32_t *table) {
    if (!table) return -1;
    if (table[0] == table[2]) table[0] = table[1] = table[2] = 0;
    return 0;
}
//= i32 _register_onexit_function(ptr, i32)
int x__register_onexit_function(uint32_t *table, uint32_t f) {
    if (!table) return -1;
    if (table[1] == table[2]) {
        uint32_t used = (table[1] - table[0]) / 4, room = used ? used * 2 : 32;
        uint32_t *bigger = guest_realloc(table[0] ? H(table[0]) : NULL, room * 4);
        table[0] = bl_guest(bigger), table[1] = table[0] + used * 4, table[2] = table[0] + room * 4;
    }
    *(uint32_t *)H(table[1]) = f;
    table[1] += 4;
    return 0;
}
//= i32 _execute_onexit_table(ptr)
int x__execute_onexit_table(uint32_t *table) {
    if (!table) return -1;
    while (table[1] > table[0]) {
        table[1] -= 4;
        uint32_t f = *(uint32_t *)H(table[1]);
        if (f) bl_callback(bl_cpu, f, 0, 0, 0, 0);
    }
    return 0;
}
//= i32 _initterm_e(ptr, ptr)
int x__initterm_e(const uint32_t *from, const uint32_t *end) {
    for (; from < end; from++) {
        int r = *from ? (int)bl_callback(bl_cpu, *from, 0, 0, 0, 0) : 0;
        if (r) return r;
    }
    return 0;
}

// ---- Exceptions: what would be caught ends the program ----

//= void __std_exception_copy(ptr, ptr)
void x___std_exception_copy(const uint32_t *from, uint32_t *to) {
    to[0] = from[0] && (uint8_t)from[1] ? bl_guest(guest_strdup(H(from[0]))) : from[0];
    to[1] = from[1];
}
//= void __std_exception_destroy(ptr)
void x___std_exception_destroy(uint32_t *e) {
    if ((uint8_t)e[1] && e[0]) guest_free(H(e[0]));
    e[0] = 0, e[1] = 0;
}
//= void _wassert(wstr, wstr, i32) = x__assert
//= i32 rand_s(ptr)
int x_rand_s(uint32_t *to) {
    arc4random_buf(to, 4);
    return 0;
}
// Nobody listens.
//= i32 DbgPrint(ptr, va) => 0
//= void _wperror(wstr)
void x__wperror(const char *what) { fprintf(stderr, "%s%s%s\n", what ? what : "", what && *what ? ": " : "", strerror(errno)); }

// ---- Threads of the C library ----

extern int64_t x_CreateThread(void *, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t *);
extern void x_ExitThread(uint32_t);
//= i32 _beginthreadex(ptr, i32, i32, i32, i32, ptr)
int x__beginthreadex(void *security, uint32_t stack, uint32_t start, uint32_t argument, uint32_t flags, uint32_t *id) {
    return x_CreateThread(security, stack, start, argument, flags, id);
}
//= void _endthreadex(i32) = x_ExitThread

// ---- Time ----

//= q64 _time64(ptr) = crt_time64
int64_t crt_time64(void *to) {
    int64_t t = time(NULL);
    if (to) memcpy(to, &t, 8);
    return t;
}
//= i32 _time32(ptr) = crt_time
//= void _tzset() = crt_tzset
void crt_tzset(void) { tzset(); }
// `struct tm` of Windows is nine numbers.
static int *give_tm(const struct tm *m, int *to) {
    static _Thread_local int *own;
    if (!to) {
        if (!own) own = guest_calloc(9, 4);
        to = own;
    }
    memcpy(to, m, 9 * 4);
    return to;
}
static int broken_down(const void *time, int *to, bool local) {
    int64_t t;
    memcpy(&t, time, 8);
    time_t seconds = t;
    struct tm m;
    if (!(local ? localtime_r(&seconds, &m) : gmtime_r(&seconds, &m))) return EINVAL;
    give_tm(&m, to);
    return 0;
}
//= ptr _gmtime64(ptr) = crt_gmtime64
int *crt_gmtime64(const void *t) {
    int *to = give_tm(&(struct tm){0}, NULL);
    return broken_down(t, to, false) ? NULL : to;
}
//= ptr _localtime64(ptr) = crt_localtime64
int *crt_localtime64(const void *t) {
    int *to = give_tm(&(struct tm){0}, NULL);
    return broken_down(t, to, true) ? NULL : to;
}
//= i32 _gmtime64_s(ptr, ptr) = crt_gmtime64_s
int crt_gmtime64_s(int *to, const void *t) { return broken_down(t, to, false); }
//= i32 _localtime64_s(ptr, ptr) = crt_localtime64_s
int crt_localtime64_s(int *to, const void *t) { return broken_down(t, to, true); }
static struct tm take_tm(const int *from) {
    struct tm m = {0};
    memcpy(&m, from, 9 * 4);
    return m;
}
//= q64 _mktime64(ptr) = crt_mktime64
int64_t crt_mktime64(int *from) {
    struct tm m = take_tm(from);
    int64_t t = mktime(&m);
    give_tm(&m, from);
    return t;
}
//= q64 _mkgmtime64(ptr) = crt_mkgmtime64
int64_t crt_mkgmtime64(int *from) {
    struct tm m = take_tm(from);
    int64_t t = timegm(&m);
    give_tm(&m, from);
    return t;
}
//= double _difftime64(q64, q64) = crt_difftime64
double crt_difftime64(int64_t a, int64_t b) { return difftime(a, b); }
static char *time_text(const struct tm *m) {
    static _Thread_local char *to;
    if (!to) to = guest_calloc(1, 26);
    return asctime_r(m, to);
}
//= ptr asctime(ptr) = crt_asctime
char *crt_asctime(const int *from) {
    struct tm m = take_tm(from);
    return time_text(&m);
}
//= ptr _ctime64(ptr) = crt_ctime64
char *crt_ctime64(const void *from) {
    int64_t t;
    memcpy(&t, from, 8);
    time_t seconds = t;
    struct tm m;
    return localtime_r(&seconds, &m) ? time_text(&m) : NULL;
}
//= i32 strftime(ptr, i32, ptr, ptr) = crt_strftime
int crt_strftime(char *to, uint32_t room, const char *how, const int *from) {
    struct tm m = take_tm(from);
    return strftime(to, room, how, &m);
}

// ---- Paths ----

// Copy the units from `from` to `end` of a path of `unit` bytes a character.
static void part(void *to, const void *from, size_t at, size_t end, int unit) {
    if (!to) return;
    memcpy(to, (const char *)from + at * unit, (end - at) * unit);
    memset((char *)to + (end - at) * unit, 0, unit);
}
static void split(const void *path, void *drive, void *directory, void *name, void *extension, int unit) {
#define AT(i) (unit == 1 ? ((const uint8_t *)path)[i] : ((const utf16 *)path)[i])
    size_t n = 0, start = 0, file, dot;
    while (AT(n)) n++;
    if (n >= 2 && AT(1) == ':') start = 2;
    for (file = n; file > start && AT(file - 1) != '\\' && AT(file - 1) != '/';) file--;
    for (dot = n; dot > file && AT(dot - 1) != '.';) dot--;
    dot = dot > file ? dot - 1 : n;
#undef AT
    part(drive, path, 0, start, unit);
    part(directory, path, start, file, unit);
    part(name, path, file, dot, unit);
    part(extension, path, dot, n, unit);
}
//= void _splitpath(ptr, ptr, ptr, ptr, ptr) = crt_splitpath
void crt_splitpath(const char *path, char *drive, char *directory, char *name, char *extension) {
    split(path, drive, directory, name, extension, 1);
}
//= void _wsplitpath(ptr, ptr, ptr, ptr, ptr) = crt_wsplitpath
void crt_wsplitpath(const utf16 *path, utf16 *drive, utf16 *directory, utf16 *name, utf16 *extension) {
    split(path, drive, directory, name, extension, 2);
}

// ---- Files by number ----

//= i32 _close(i32) = crt_close
int crt_close(int fd) { return close(fd); }
//= i32 _read(i32, ptr, i32) = crt_read blocks
int crt_read(int fd, void *to, uint32_t n) { return read(fd, to, n); }
//= i32 _write(i32, ptr, i32) = crt_write
int crt_write(int fd, const void *from, uint32_t n) { return write(fd, from, n); }
//= i32 _isatty(i32) = crt_isatty
int crt_isatty(int fd) { return isatty(fd); }
//= i32 _setmode(i32, i32) => 16384
//= i32 _get_osfhandle(i32) = crt_osfhandle
int crt_osfhandle(int fd) { return fd >= 0 && fd < 3 ? fd + 1 : -1; }
//= i32 _waccess(wpath, i32) = x__access
//= i32 _wchdir(wpath) = x__chdir
//= i32 _wmkdir(wpath) = x__mkdir
//= i32 _wrmdir(wpath) = x__rmdir
//= i32 _wunlink|_wremove(wpath) = crt_remove
//= i32 _wrename(wpath, wpath) = crt_rename

// ---- More of streams ----

static struct guest_file *adopt(FILE *f, bool text) {
    if (!f) return NULL;
    int i = 3;
    while (i < STREAMS && streams[i].file) i++;
    if (i == STREAMS) {
        fclose(f);
        return NULL;
    }
    struct guest_file *g = guest_calloc(1, sizeof *g);
    g->number = i;
    streams[i].file = f, streams[i].text = text, streams[i].at = bl_guest(g);
    return g;
}
//= ptr _wfopen(wpath, wstr) = crt_fopen
//= i32 fopen_s(ptr, path, ptr) = crt_fopen_s
int crt_fopen_s(uint32_t *to, const char *path, const char *mode) {
    struct guest_file *g = crt_fopen(path, mode);
    *to = g ? bl_guest(g) : 0;
    return g ? 0 : errno ?: EINVAL;
}
//= i32 _wfopen_s(ptr, wpath, wstr) = crt_fopen_s
//= ptr freopen(path, ptr, ptr) = crt_freopen
struct guest_file *crt_freopen(const char *path, const char *mode, struct guest_file *g) {
    int n = number_of(g);
    if (n < 0) return NULL;
    char m[8] = {0};
    bool text = !strchr(mode, 'b');
    size_t used = 0;
    for (const char *p = mode; *p && *p != ','; p++)
        if (strchr("rwa+", *p) && used < 4) m[used++] = *p;
    if (n < 3) return freopen(path, m, stream(g)) ? g : NULL;
    if (!streams[n].file || !(streams[n].file = freopen(path, m, streams[n].file))) return NULL;
    streams[n].text = text;
    return g;
}
//= ptr _wfreopen(wpath, wstr, ptr) = crt_freopen
//= ptr _fdopen(i32, ptr) = crt_fdopen
struct guest_file *crt_fdopen(int fd, const char *mode) {
    char m[8] = {0};
    size_t used = 0;
    for (const char *p = mode; *p && *p != ','; p++)
        if (strchr("rwa+", *p) && used < 4) m[used++] = *p;
    return adopt(fdopen(fd, m), !strchr(mode, 'b'));
}
//= ptr tmpfile() = crt_tmpfile
struct guest_file *crt_tmpfile(void) { return adopt(tmpfile(), false); }
//= ptr _popen(ptr, ptr) = crt_popen
struct guest_file *crt_popen(const char *command, const char *mode) { return adopt(popen(command, *mode == 'w' ? "w" : "r"), false); }
//= ptr _wpopen(wstr, wstr) = crt_popen
//= i32 _pclose(ptr) = crt_pclose blocks
int crt_pclose(struct guest_file *g) {
    int n = number_of(g);
    if (n < 3 || !streams[n].file) return -1;
    int r = pclose(streams[n].file);
    streams[n].file = NULL;
    guest_free(g);
    return r;
}
//= ptr __iob_func() = crt_iob_func
void *crt_iob_func(void) { return word(&crt_iob); }
//= ptr __acrt_iob_func(i32) = crt_acrt_iob_func
void *crt_acrt_iob_func(uint32_t n) { return (struct guest_file *)word(&crt_iob) + n; }
//= i32 _fileno(ptr) = crt_fileno
int crt_fileno(struct guest_file *g) { return stream(g) ? fileno(stream(g)) : -1; }
//= i32 _getc_nolock|_fgetc_nolock(ptr) = crt_fgetc
//= i32 _putc_nolock|_fputc_nolock(i32, ptr) = crt_fputc
//= i32 _fread_nolock(ptr, i32, i32, ptr) = crt_fread
//= i32 _fwrite_nolock(ptr, i32, i32, ptr) = crt_fwrite
//= void _lock_file|_unlock_file(ptr) => 0
//= i32 _fseeki64(ptr, q64, i32) = crt_fseeki64
int crt_fseeki64(struct guest_file *g, int64_t to, int how) { return stream(g) ? fseeko(stream(g), to, how) : -1; }
//= q64 _ftelli64(ptr) = crt_ftelli64
int64_t crt_ftelli64(struct guest_file *g) { return stream(g) ? ftello(stream(g)) : -1; }
//= i32 fgetpos(ptr, ptr) = crt_fgetpos
int crt_fgetpos(struct guest_file *g, void *to) {
    int64_t at = crt_ftelli64(g);
    if (at < 0) return -1;
    memcpy(to, &at, 8);
    return 0;
}
//= i32 fsetpos(ptr, ptr) = crt_fsetpos
int crt_fsetpos(struct guest_file *g, const void *from) {
    int64_t at;
    memcpy(&at, from, 8);
    return crt_fseeki64(g, at, SEEK_SET);
}
//= i32 setvbuf(ptr, ptr, i32, i32) = crt_setvbuf
int crt_setvbuf(struct guest_file *g, void *buffer, int mode, uint32_t size) {
    if (!stream(g)) return -1;
    return mode == 4 ? setvbuf(stream(g), NULL, _IONBF, 0) : 0;
}
//= void setbuf(ptr, ptr) = crt_setbuf
void crt_setbuf(struct guest_file *g, void *buffer) {
    if (stream(g) && !buffer) setvbuf(stream(g), NULL, _IONBF, 0);
}
//= void perror(ptr) = crt_perror
void crt_perror(const char *what) { x__wperror(what); }
//= i32 _putws(wstr) = crt_puts
//= i32 fputws(wstr, ptr) = crt_fputs
// A wide character of a stream is a UTF-8 sequence of the file.
static int get_wide(struct guest_file *g) {
    FILE *f = stream(g);
    if (!f) return 0xffff;
    int c = get(f, is_text(g));
    if (c == EOF) return 0xffff;
    int more = c >= 0xe0 ? 2 : c >= 0xc0 ? 1 : 0;
    if (more) c &= 0x3f >> more;
    while (more--) c = c << 6 | (getc(f) & 0x3f);
    return c;
}
//= i16 fgetwc|getwc(ptr) = crt_fgetwc blocks
uint16_t crt_fgetwc(struct guest_file *g) { return get_wide(g); }
//= ptr fgetws(ptr, i32, ptr) = crt_fgetws blocks
utf16 *crt_fgetws(utf16 *to, int room, struct guest_file *g) {
    int n = 0, c = 0;
    if (room < 1) return NULL;
    while (n < room - 1 && c != '\n' && (c = get_wide(g)) != 0xffff) to[n++] = c;
    to[n] = 0;
    return n ? to : NULL;
}
static int put_wide(uint16_t c, FILE *f) {
    utf16 one[2] = {c, 0};
    char *s = bl_narrow(one);
    int r = f && fputs(s, f) >= 0 ? c : 0xffff;
    guest_free(s);
    return r;
}
//= i16 fputwc|putwc(i16, ptr) = crt_fputwc
uint16_t crt_fputwc(uint16_t c, struct guest_file *g) { return put_wide(c, stream(g)); }
//= i16 putwchar(i16) = crt_putwchar
uint16_t crt_putwchar(uint16_t c) { return put_wide(c, stdout); }

// ---- More formatted text ----

// The whole text, in memory of the program's.
static char *formatted(const char *f, const uint32_t *slots, bool wide, int *length) {
    int n = format_as(NULL, 0, f, slots, wide);
    char *s = malloc(n + 1);
    format_as(s, n + 1, f, slots, wide);
    *length = n;
    return s;
}
// To a buffer of `room` characters. `cut` characters at most are asked for;
// what does not fit is an error for the safe functions.
enum { OLD, NEW, SAFE, MOST };
static int into(char *to, uint32_t room, const char *f, const uint32_t *slots, int how, uint32_t cut) {
    int n;
    char *s = formatted(f, slots, false, &n);
    int r = n;
    if (how == OLD) {
        memcpy(to, s, (uint32_t)n < room ? (size_t)n + 1 : room);
        if ((uint32_t)n > room) r = -1;
    } else if (to && room) {
        uint32_t keep = (uint32_t)n < room ? (uint32_t)n : room - 1;
        if (how == MOST && cut != 0xffffffff && keep > cut) keep = cut, r = -1;
        else if ((how == SAFE && (uint32_t)n >= room) || (how == MOST && (uint32_t)n >= room)) r = -1;
        if (how == SAFE && r < 0) keep = 0;
        memcpy(to, s, keep);
        to[keep] = 0;
    }
    free(s);
    return r;
}
static int into_wide(utf16 *to, uint32_t room, const utf16 *wide_format, const uint32_t *slots, int how, uint32_t cut) {
    char *f = bl_narrow(wide_format);
    int n;
    char *s = formatted(f, slots, true, &n);
    utf16 *w = bl_widen(s);
    uint32_t length = bl_wcslen(w);
    int r = length;
    if (how == OLD) {
        if (to) memcpy(to, w, (length < room ? (size_t)length + 1 : room) * 2);
        if (to && length > room) r = -1;
    } else if (to && room) {
        uint32_t keep = length < room ? length : room - 1;
        if (how == MOST && cut != 0xffffffff && keep > cut) keep = cut, r = -1;
        else if (how != NEW && length >= room) r = -1;
        else if (how == NEW && length >= room) r = -1;
        if (how == SAFE && r < 0) keep = 0;
        memcpy(to, w, keep * 2);
        to[keep] = 0;
    }
    guest_free(w);
    free(s);
    guest_free(f);
    return r;
}
//= i32 snprintf(ptr, i32, ptr, va) = crt_snprintf_new
int crt_snprintf_new(char *to, uint32_t room, const char *f, const uint32_t *slots) { return into(to, room, f, slots, NEW, 0); }
//= i32 vsnprintf(ptr, i32, ptr, ptr) = crt_snprintf_new
//= i32 sprintf_s(ptr, i32, ptr, va) = crt_sprintf_s
int crt_sprintf_s(char *to, uint32_t room, const char *f, const uint32_t *slots) { return into(to, room, f, slots, SAFE, 0); }
//= i32 vsprintf_s(ptr, i32, ptr, ptr) = crt_sprintf_s
//= i32 _snprintf_s(ptr, i32, i32, ptr, va) = crt_snprintf_s
int crt_snprintf_s(char *to, uint32_t room, uint32_t most, const char *f, const uint32_t *slots) {
    return into(to, room, f, slots, MOST, most);
}
//= i32 _vsnprintf_s(ptr, i32, i32, ptr, ptr) = crt_snprintf_s
//= i32 _scprintf(ptr, va) = crt_scprintf
int crt_scprintf(const char *f, const uint32_t *slots) { return format_as(NULL, 0, f, slots, false); }
//= i32 _vscprintf(ptr, ptr) = crt_scprintf
//= i32 _scwprintf(ptr, va) = crt_scwprintf
int crt_scwprintf(const utf16 *f, const uint32_t *slots) { return into_wide(NULL, 0, f, slots, NEW, 0); }
//= i32 _vscwprintf(ptr, ptr) = crt_scwprintf
//= i32 swprintf|_swprintf(ptr, ptr, va) = crt_swprintf
int crt_swprintf(utf16 *to, const utf16 *f, const uint32_t *slots) { return into_wide(to, 0x7fffffff, f, slots, NEW, 0); }
//= i32 vswprintf|_vswprintf(ptr, ptr, ptr) = crt_swprintf
//= i32 _snwprintf(ptr, i32, ptr, va) = crt_snwprintf
int crt_snwprintf(utf16 *to, uint32_t room, const utf16 *f, const uint32_t *slots) { return into_wide(to, room, f, slots, OLD, 0); }
//= i32 _vsnwprintf(ptr, i32, ptr, ptr) = crt_snwprintf
//= i32 swprintf_s(ptr, i32, ptr, va) = crt_swprintf_s
int crt_swprintf_s(utf16 *to, uint32_t room, const utf16 *f, const uint32_t *slots) { return into_wide(to, room, f, slots, SAFE, 0); }
//= i32 vswprintf_s(ptr, i32, ptr, ptr) = crt_swprintf_s
//= i32 _snwprintf_s(ptr, i32, i32, ptr, va) = crt_snwprintf_s
int crt_snwprintf_s(utf16 *to, uint32_t room, uint32_t most, const utf16 *f, const uint32_t *slots) {
    return into_wide(to, room, f, slots, MOST, most);
}
//= i32 _vsnwprintf_s(ptr, i32, i32, ptr, ptr) = crt_snwprintf_s
//= i32 printf_s(ptr, va) = crt_printf
//= i32 vprintf_s(ptr, ptr) = crt_printf
//= i32 fprintf_s(ptr, ptr, va) = crt_fprintf
//= i32 vfprintf_s(ptr, ptr, ptr) = crt_fprintf
static int print_wide(FILE *file, const utf16 *wide_format, const uint32_t *slots) {
    if (!file) return -1;
    char *f = bl_narrow(wide_format);
    int n;
    char *s = formatted(f, slots, true, &n);
    emit(file, s, n);
    free(s);
    guest_free(f);
    return n;
}
//= i32 wprintf|wprintf_s(ptr, va) = crt_wprintf
int crt_wprintf(const utf16 *f, const uint32_t *slots) { return print_wide(stdout, f, slots); }
//= i32 vwprintf|vwprintf_s(ptr, ptr) = crt_wprintf
//= i32 fwprintf|fwprintf_s(ptr, ptr, va) = crt_fwprintf
int crt_fwprintf(struct guest_file *g, const utf16 *f, const uint32_t *slots) { return print_wide(stream(g), f, slots); }
//= i32 vfwprintf|vfwprintf_s(ptr, ptr, ptr) = crt_fwprintf
//= i32 scanf(ptr, va) = crt_scanf blocks
int crt_scanf(const char *f, const uint32_t *slots) { return scan(NULL, stdin, f, slots); }

// What the functions of the universal C library are: options, then the others.
// The arguments are behind a pointer.
//= i32 __stdio_common_vfprintf|__stdio_common_vfprintf_s(q64, ptr, ptr, ptr, ptr) = crt_common_file
int crt_common_file(uint64_t options, struct guest_file *g, const char *f, void *locale, const uint32_t *slots) {
    UNIVERSAL
    return print(stream(g), f, slots);
}
//= i32 __stdio_common_vfwprintf|__stdio_common_vfwprintf_s(q64, ptr, ptr, ptr, ptr) = crt_common_file_w
int crt_common_file_w(uint64_t options, struct guest_file *g, const utf16 *f, void *locale, const uint32_t *slots) {
    UNIVERSAL
    return print_wide(stream(g), f, slots);
}
//= i32 __stdio_common_vsprintf(q64, ptr, i32, ptr, ptr, ptr) = crt_common
int crt_common(uint64_t options, char *to, uint32_t room, const char *f, void *locale, const uint32_t *slots) {
    UNIVERSAL
    // 2 asks for what `snprintf` does, 1 for what `_snprintf` does.
    if (!to) return format_as(NULL, 0, f, slots, false);
    return into(to, room, f, slots, options & 2 ? NEW : OLD, 0);
}
//= i32 __stdio_common_vsprintf_s(q64, ptr, i32, ptr, ptr, ptr) = crt_common_safe
int crt_common_safe(uint64_t options, char *to, uint32_t room, const char *f, void *locale, const uint32_t *slots) {
    UNIVERSAL
    return into(to, room, f, slots, SAFE, 0);
}
//= i32 __stdio_common_vsnprintf_s(q64, ptr, i32, i32, ptr, ptr, ptr) = crt_common_most
int crt_common_most(uint64_t options, char *to, uint32_t room, uint32_t most, const char *f, void *locale, const uint32_t *slots) {
    UNIVERSAL
    return into(to, room, f, slots, MOST, most);
}
//= i32 __stdio_common_vswprintf(q64, ptr, i32, ptr, ptr, ptr) = crt_common_w
int crt_common_w(uint64_t options, utf16 *to, uint32_t room, const utf16 *f, void *locale, const uint32_t *slots) {
    UNIVERSAL
    return into_wide(to, room, f, slots, !to || options & 2 ? NEW : OLD, 0);
}
//= i32 __stdio_common_vswprintf_s(q64, ptr, i32, ptr, ptr, ptr) = crt_common_safe_w
int crt_common_safe_w(uint64_t options, utf16 *to, uint32_t room, const utf16 *f, void *locale, const uint32_t *slots) {
    UNIVERSAL
    return into_wide(to, room, f, slots, SAFE, 0);
}
//= i32 __stdio_common_vsnwprintf_s(q64, ptr, i32, i32, ptr, ptr, ptr) = crt_common_most_w
int crt_common_most_w(uint64_t options, utf16 *to, uint32_t room, uint32_t most, const utf16 *f, void *locale, const uint32_t *slots) {
    UNIVERSAL
    return into_wide(to, room, f, slots, MOST, most);
}
//= i32 __stdio_common_vsscanf(q64, ptr, i32, ptr, ptr, ptr) = crt_common_scan
int crt_common_scan(uint64_t options, const char *s, uint32_t length, const char *f, void *locale, const uint32_t *slots) {
    return scan(s, NULL, f, slots);
}
//= i32 __stdio_common_vfscanf(q64, ptr, ptr, ptr, ptr) = crt_common_scan_file blocks
int crt_common_scan_file(uint64_t options, struct guest_file *g, const char *f, void *locale, const uint32_t *slots) {
    return stream(g) ? scan(NULL, stream(g), f, slots) : -1;
}

// ---- Jumps ----

// A jump buffer begins with EBP, EBX, EDI, ESI, ESP, where to go on and the
// chain of exception handlers.
static void save(void *cpu, uint32_t *to) {
#define R32(at) (*(uint32_t *)((char *)cpu + (at)))
    uint32_t esp = R32(${rsp}), back = *(uint32_t *)H(esp);
    uint32_t all[] = {R32(${rbp}), R32(${rbx}), R32(${rdi}), R32(${rsi}), esp + 4, back, *(uint32_t *)bl_teb};
    memcpy(to, all, sizeof all);
    R32(${rax}) = 0, R32(${rsp}) = esp + 4, R32(${rip}) = back;
}
//= jump _setjmp(cpu, ptr) = crt_setjmp
//= jump _setjmpex(cpu, ptr) = crt_setjmp
void crt_setjmp(void *cpu, uint32_t *to) { save(cpu, to); }
//= jump _setjmp3(cpu, ptr, i32) = crt_setjmp3
void crt_setjmp3(void *cpu, uint32_t *to, int count) { save(cpu, to); }
//= jump longjmp(cpu, ptr, i32) = crt_longjmp
void crt_longjmp(void *cpu, const uint32_t *from, int value) {
    R32(${rbp}) = from[0], R32(${rbx}) = from[1], R32(${rdi}) = from[2], R32(${rsi}) = from[3];
    R32(${rsp}) = from[4], R32(${rip}) = from[5], R32(${rax}) = value ? value : 1;
    *(uint32_t *)bl_teb = from[6];
}

// ---- What compilers call besides ----

//= i32 ?_set_new_mode@@YAHH@Z(i32) => 0
//= i32 ?_set_new_handler@@YAP6AHI@ZP6AHI@Z@Z(i32) => 0
//= void ?terminate@@YAXXZ() = crt_abort
//= i32 _ismbblead(i32) => 0
//= ptr _beginthread(i32, i32, i32) = crt_beginthread
void *crt_beginthread(uint32_t start, uint32_t stack, uint32_t argument) {
    return (void *)(uintptr_t)(uint32_t)x_CreateThread(NULL, stack, start, argument, 0, NULL);
}
//= void _endthread() = crt_endthread
void crt_endthread(void) { x_ExitThread(0); }

//= void _ftol2_sse(cpu) = crt_ftol
//= void _CIcosh(cpu) = crt_CIcosh
ON_STACK(CIcosh, cosh)
//= void _CIsinh(cpu) = crt_CIsinh
ON_STACK(CIsinh, sinh)
//= void _CItanh(cpu) = crt_CItanh
ON_STACK(CItanh, tanh)
//= double _chgsign(double) = crt_chgsign
double crt_chgsign(double v) { return -v; }
//= float _copysignf(float, float) = crt_copysignf
//= q64 div|ldiv(i32, i32) = crt_div
int64_t crt_div(int a, int b) {
    int q = b == -1 ? (int)(0u - (uint32_t)a) : a / b, r = b == -1 ? 0 : a % b;
    return (int64_t)((uint64_t)(uint32_t)r << 32 | (uint32_t)q);
}

// ---- Variables of numbers and characters ----

static uint32_t type_table;
static uint16_t type_of(int c) {
    if (c < 0 || c > 127) return 0;
    uint16_t t = 0;
    if (isupper(c)) t |= 0x101;
    if (islower(c)) t |= 0x102;
    if (isdigit(c)) t |= 4;
    if (isspace(c)) t |= 8;
    if (ispunct(c)) t |= 0x10;
    if (iscntrl(c)) t |= 0x20;
    if (c == ' ') t |= 0x40;
    if (isxdigit(c)) t |= 0x80;
    return t;
}
// Entry -1 is that of `EOF`.
static uint32_t types(void) {
    if (!type_table) {
        uint16_t *all = guest_calloc(257, 2);
        for (int c = 0; c < 256; c++) all[c + 1] = type_of(c);
        type_table = bl_guest(all + 1);
    }
    return type_table;
}
struct variable crt_pctype __asm("_crt_pctype") = {4, 0}, crt_huge = {8, 0};
//= data _pctype = crt_pctype
//= data _HUGE = crt_huge
static void numbers(void) {
    *word(&crt_pctype) = types();
    double huge = HUGE_VAL;
    memcpy(word(&crt_huge), &huge, 8);
}
//= ptr __pctype_func() = crt_pctype_func
void *crt_pctype_func(void) { return H(types()); }
//= i32 _isctype(i32, i32) = crt_isctype
int crt_isctype(int c, int mask) { return type_of(c) & mask; }
//= i32 __isascii(i32) = crt_isascii
int crt_isascii(int c) { return (unsigned)c < 128; }
//= i32 iswgraph(i16) = crt_iswgraph
int crt_iswgraph(uint16_t c) { return iswgraph(c) != 0; }
//= ptr _wcsset(ptr, i16) = crt_wcsset
utf16 *crt_wcsset(utf16 *s, uint16_t c) {
    for (utf16 *p = s; *p; p++) *p = c;
    return s;
}
//= float wcstof(ptr, ptr) = crt_wcstof
float crt_wcstof(const utf16 *s, uint32_t *end) {
    char narrow[128];
    size_t n = 0;
    while (s[n] && s[n] < 128 && n < sizeof narrow - 1) narrow[n] = s[n], n++;
    narrow[n] = 0;
    char *after;
    float v = strtof(narrow, &after);
    if (end) *end = bl_guest(s + (after - narrow));
    return v;
}
// The C locale: a byte is a character.
//= i32 mblen(ptr, i32) = crt_mblen
int crt_mblen(const char *s, uint32_t room) { return s && room ? *s != 0 : 0; }
//= i32 mbtowc(ptr, ptr, i32) = crt_mbtowc
int crt_mbtowc(utf16 *to, const char *s, uint32_t room) {
    if (!s || !room) return 0;
    if (to) *to = (uint8_t)*s;
    return *s != 0;
}
//= i32 wctomb(ptr, i16) = crt_wctomb
int crt_wctomb(char *to, uint16_t c) {
    if (!to) return 0;
    if (c > 255) return errno = EILSEQ, -1;
    *to = c;
    return 1;
}
//= ptr _lfind(ptr, ptr, ptr, i32, i32) = crt_lfind
void *crt_lfind(const void *key, uint8_t *a, const uint32_t *count, uint32_t size, uint32_t f) {
    for (uint32_t i = 0; i < *count; i++)
        if (!compare_with(f, key, a + (size_t)i * size)) return a + (size_t)i * size;
    return NULL;
}

// ---- Files by number, continued ----

//= i32 _open|_sopen(path, i32, va) = crt_open
int crt_open(const char *path, int flags, const uint32_t *more) {
    int how = flags & 3;
    if (flags & 8) how |= O_APPEND;
    if (flags & 0x100) how |= O_CREAT;
    if (flags & 0x200) how |= O_TRUNC;
    if (flags & 0x400) how |= O_EXCL;
    return open(path, how, 0666);
}
//= i32 _creat(path, i32) = crt_creat
int crt_creat(const char *path, int mode) { return open(path, O_RDWR | O_CREAT | O_TRUNC, 0666); }
//= i32 _lseek(i32, i32, i32) = crt_lseek
int crt_lseek(int fd, int to, int how) { return lseek(fd, to, how); }
//= q64 _lseeki64(i32, q64, i32) = crt_lseeki64
int64_t crt_lseeki64(int fd, int64_t to, int how) { return lseek(fd, to, how); }
//= i32 _tell(i32) = crt_tell
int crt_tell(int fd) { return lseek(fd, 0, SEEK_CUR); }
//= q64 _telli64(i32) = crt_telli64
int64_t crt_telli64(int fd) { return lseek(fd, 0, SEEK_CUR); }
//= i32 _filelength(i32) = crt_filelength
int crt_filelength(int fd) {
    struct stat s;
    return fstat(fd, &s) ? -1 : (int)s.st_size;
}
//= q64 _filelengthi64(i32) = crt_filelengthi64
int64_t crt_filelengthi64(int fd) {
    struct stat s;
    return fstat(fd, &s) ? -1 : s.st_size;
}
//= i32 _eof(i32) = crt_eof
int crt_eof(int fd) {
    struct stat s;
    if (fstat(fd, &s)) return -1;
    return lseek(fd, 0, SEEK_CUR) >= s.st_size;
}
//= i32 _commit(i32) => 0
//= i32 _open_osfhandle(i64, i32) = crt_open_osfhandle
int crt_open_osfhandle(int64_t handle, int flags) { return handle >= 1 && handle <= 3 ? (int)handle - 1 : -1; }

// `struct _stat`, of the sizes that `msvcrt.dll` has.
static int describe(const struct stat *s, uint8_t *to) {
    memset(to, 0, 36);
    uint16_t mode = S_ISDIR(s->st_mode) ? 0x41ff : S_ISCHR(s->st_mode) ? 0x2190 : 0x81b6, one = 1;
    uint32_t size = S_ISDIR(s->st_mode) ? 0 : s->st_size, times[] = {s->st_atime, s->st_mtime, s->st_ctime};
    memcpy(to + 6, &mode, 2);
    memcpy(to + 8, &one, 2);
    memcpy(to + 20, &size, 4);
    memcpy(to + 24, times, 12);
    return 0;
}
//= i32 _stat(path, ptr) = crt_stat
int crt_stat(const char *path, uint8_t *to) {
    struct stat s;
    return stat(path, &s) ? -1 : describe(&s, to);
}
//= i32 _fstat(i32, ptr) = crt_fstat
int crt_fstat(int fd, uint8_t *to) {
    struct stat s;
    return fstat(fd, &s) ? -1 : describe(&s, to);
}
//= void _makepath(ptr, ptr, ptr, ptr, ptr) = crt_makepath
void crt_makepath(char *to, const char *drive, const char *directory, const char *name, const char *extension) {
    char all[1024];
    size_t n = 0;
    if (drive && *drive) all[n++] = *drive, all[n++] = ':';
    n += snprintf(all + n, sizeof all - n, "%s", directory ?: "");
    if (directory && *directory && n && n < sizeof all - 1 && all[n - 1] != '\\' && all[n - 1] != '/') all[n++] = '\\';
    n += snprintf(all + n, sizeof all - n, "%s%s%s", name ?: "", extension && *extension && *extension != '.' ? "." : "", extension ?: "");
    snprintf(to, 260, "%s", all);
}
//= ptr _fullpath(ptr, path, i32) = crt_fullpath
char *crt_fullpath(char *to, const char *path, uint32_t room) {
    char all[2048], here[1024];
    if (*path == '/') snprintf(all, sizeof all, "%s", path);
    else if (getcwd(here, sizeof here)) snprintf(all, sizeof all, "%s/%s", here, path);
    else return NULL;
    char *w = bl_windows_path(all);
    if (!to) return w;
    bool fits = strlen(w) < room;
    if (fits) strcpy(to, w);
    guest_free(w);
    return fits ? to : NULL;
}

// ---- Streams, continued ----

//= ptr __p__iob() = crt_iob_func
//= ptr _fsopen(path, ptr, i32) = crt_fsopen
struct guest_file *crt_fsopen(const char *path, const char *mode, int share) { return crt_fopen(path, mode); }
//= ptr gets(ptr) => 0
//= i32 _filbuf(ptr) = crt_fgetc
//= i32 _flsbuf(i32, ptr) = crt_fputc
//= i32 _flushall() = crt_flushall
int crt_flushall(void) {
    fflush(NULL);
    return 0;
}
//= i32 _fcloseall() = crt_fcloseall
int crt_fcloseall(void) {
    int closed = 0;
    for (int i = 3; i < STREAMS; i++)
        if (streams[i].file) fclose(streams[i].file), streams[i].file = NULL, guest_free(H(streams[i].at)), closed++;
    return closed;
}
//= i16 getwchar() = crt_getwchar
uint16_t crt_getwchar(void) { return getchar(); }
//= i16 ungetwc(i16, ptr) = crt_ungetwc
uint16_t crt_ungetwc(uint16_t c, struct guest_file *g) { return c != 0xffff && stream(g) && ungetc(c, stream(g)) >= 0 ? c : 0xffff; }

// ---- Scanning, continued ----

//= i32 sscanf_s(ptr, ptr, va) = crt_sscanf_s
int crt_sscanf_s(const char *s, const char *f, const uint32_t *slots) { return scan_as(s, NULL, f, slots, true, false); }
//= i32 vsscanf(ptr, ptr, ptr) = crt_sscanf
//= i32 _snscanf(ptr, i32, ptr, va) = crt_snscanf
int crt_snscanf(const char *s, uint32_t most, const char *f, const uint32_t *slots) {
    char *cut = strndup(s, most);
    int r = scan(cut, NULL, f, slots);
    free(cut);
    return r;
}
//= i32 scanf_s(ptr, va) = crt_scanf_s
int crt_scanf_s(const char *f, const uint32_t *slots) { return scan_as(NULL, stdin, f, slots, true, false); }
//= i32 fscanf_s(ptr, ptr, va) = crt_fscanf_s
int crt_fscanf_s(struct guest_file *g, const char *f, const uint32_t *slots) { return stream(g) ? scan_as(NULL, stream(g), f, slots, true, false) : -1; }
//= i32 vfscanf(ptr, ptr, ptr) = crt_fscanf
//= i32 swscanf(wstr, wstr, va) = crt_swscanf
int crt_swscanf(const char *s, const char *f, const uint32_t *slots) { return scan_as(s, NULL, f, slots, false, true); }
//= i32 fwscanf(ptr, wstr, va) = crt_fwscanf
int crt_fwscanf(struct guest_file *g, const char *f, const uint32_t *slots) { return stream(g) ? scan_as(NULL, stream(g), f, slots, false, true) : -1; }

// ---- Time, continued ----

static int *time32(const int32_t *from, bool local) {
    int64_t t = *from;
    int *to = give_tm(&(struct tm){0}, NULL);
    return broken_down(&t, to, local) ? NULL : to;
}
//= ptr gmtime|_gmtime32(ptr) = crt_gmtime32
int *crt_gmtime32(const int32_t *t) { return time32(t, false); }
//= ptr localtime|_localtime32(ptr) = crt_localtime32
int *crt_localtime32(const int32_t *t) { return time32(t, true); }
//= i32 _gmtime32_s(ptr, ptr) = crt_gmtime32_s
int crt_gmtime32_s(int *to, const int32_t *from) {
    int64_t t = *from;
    return broken_down(&t, to, false);
}
//= i32 _localtime32_s(ptr, ptr) = crt_localtime32_s
int crt_localtime32_s(int *to, const int32_t *from) {
    int64_t t = *from;
    return broken_down(&t, to, true);
}
static int fits32(int64_t t) { return t > INT32_MAX || t < INT32_MIN ? -1 : (int)t; }
//= i32 mktime|_mktime32(ptr) = crt_mktime32
int crt_mktime32(int *from) { return fits32(crt_mktime64(from)); }
//= i32 _mkgmtime|_mkgmtime32(ptr) = crt_mkgmtime32
int crt_mkgmtime32(int *from) { return fits32(crt_mkgmtime64(from)); }
//= double difftime|_difftime32(i32, i32) = crt_difftime32
double crt_difftime32(int a, int b) { return (double)a - b; }
//= ptr ctime|_ctime32(ptr) = crt_ctime32
char *crt_ctime32(const int32_t *from) {
    int *m = time32(from, true);
    return m ? crt_asctime(m) : NULL;
}
// `struct _timeb`: the seconds, the milliseconds, the minutes west and whether
// it is summer.
static void now(uint8_t *to, int wide) {
    struct timespec t;
    struct tm m;
    clock_gettime(CLOCK_REALTIME, &t);
    localtime_r(&t.tv_sec, &m);
    int64_t seconds = t.tv_sec;
    uint16_t ms = t.tv_nsec / 1000000, west = -(m.tm_gmtoff / 60), summer = m.tm_isdst > 0;
    memcpy(to, &seconds, wide);
    memcpy(to + wide, &ms, 2);
    memcpy(to + wide + 2, &west, 2);
    memcpy(to + wide + 4, &summer, 2);
}
//= void _ftime|_ftime32(ptr) = crt_ftime32
void crt_ftime32(uint8_t *to) { now(to, 4); }
//= void _ftime64(ptr) = crt_ftime64
void crt_ftime64(uint8_t *to) { now(to, 8); }
static char *clock_text(char *to, const char *how) {
    time_t t = time(NULL);
    struct tm m;
    localtime_r(&t, &m);
    strftime(to, 9, how, &m);
    return to;
}
//= ptr _strdate(ptr) = crt_strdate
char *crt_strdate(char *to) { return clock_text(to, "%m/%d/%y"); }
//= ptr _strtime(ptr) = crt_strtime
char *crt_strtime(char *to) { return clock_text(to, "%H:%M:%S"); }
//= i32 wcsftime(ptr, i32, wstr, ptr) = crt_wcsftime
int crt_wcsftime(utf16 *to, uint32_t room, const char *how, const int *from) {
    char text[1024];
    struct tm m = take_tm(from);
    size_t n = strftime(text, sizeof text, how, &m);
    if (n >= room) {
        if (room) *to = 0;
        return 0;
    }
    utf16 *w = bl_widen(text);
    n = bl_wcslen(w);
    memcpy(to, w, (n + 1) * 2);
    guest_free(w);
    return n;
}
