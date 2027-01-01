/* Values, tables, garbage, operators and coroutines. */
#ifndef __wasm__
#define _XOPEN_SOURCE 700
#define _DARWIN_C_SOURCE
#include <math.h>
#include <setjmp.h>
#include <stdarg.h>
#include <ucontext.h>
#endif
#include "p8.h"

#define STACK_VALUES 65536
#define THREAD_VALUES 8192
#define THREAD_STACK (512 * 1024)

typedef struct Thread {
  Obj h;
  int status; /* 0 not started, 1 suspended, 2 running, 3 dead */
  Stack values;
#ifndef __wasm__
  ucontext_t context, caller;
#endif
  char *memory, *sp;
  struct Thread *from;
  V function, *given;
  int count;
} Thread;

static Stack main_values;
Stack *S = &main_values;
Table *globals;

static Thread *running;
static char *main_top, *main_sp;
static Obj **objects;
static size_t object_count, object_cap, allocated;
static Str **strings;
static size_t string_count, string_slots;
static V *constants;
static int constant_count;

V p8_roots[P8_ROOTS];
int p8_line;

#ifdef __wasm__
/* A coroutine is a WebAssembly stack that the page puts aside, with a stretch
 * of memory for what C keeps on a stack. */
__attribute__((import_module("env"), import_name("co_resume"))) void co_resume(Thread *, char *stack_top);
__attribute__((import_module("env"), import_name("co_yield"))) void co_yield(Thread *);
void p8_fail(const char *format, ...) {
  __builtin_va_list a;
  __builtin_va_start(a, format);
  char text[256], all[300];
  vsnprintf(text, sizeof text, format, a);
  snprintf(all, sizeof all, "line %d: %s", p8_line, text);
  plat_fail(all);
}
#else
void p8_fail(const char *format, ...) {
  va_list a;
  va_start(a, format);
  fprintf(stderr, "runtime error near line %d: ", p8_line);
  vfprintf(stderr, format, a);
  fprintf(stderr, "\n");
  va_end(a);
  exit(1);
}
#endif

void p8_error(V message) {
  V s = p8_tostring(message);
  p8_fail("%s", STR(s)->s);
}

static void *object(size_t size, int type) {
  Obj *o = calloc(1, size);
  if (!o) p8_fail("out of memory");
  o->type = type;
  if (object_count == object_cap) {
    object_cap = object_cap ? object_cap * 2 : 1024;
    objects = realloc(objects, object_cap * sizeof *objects);
  }
  objects[object_count++] = o;
  allocated += size;
  return o;
}

/* ---- strings, which are kept once each ---- */

static uint32_t hash_bytes(const char *s, uint32_t len) {
  uint32_t h = 2166136261u;
  for (uint32_t i = 0; i < len; i++) h = (h ^ (uint8_t)s[i]) * 16777619u;
  return h;
}

static void keep_string(Str *s) {
  if ((string_count + 1) * 2 > string_slots) {
    size_t old = string_slots;
    Str **from = strings;
    string_slots = old ? old * 2 : 1024;
    strings = calloc(string_slots, sizeof *strings);
    for (size_t i = 0; i < old; i++) {
      if (!from[i]) continue;
      size_t j = from[i]->hash & (string_slots - 1);
      while (strings[j]) j = (j + 1) & (string_slots - 1);
      strings[j] = from[i];
    }
    free(from);
  }
  size_t i = s->hash & (string_slots - 1);
  while (strings[i]) i = (i + 1) & (string_slots - 1);
  strings[i] = s;
  string_count++;
}

V p8_string(const char *s, int32_t len) {
  uint32_t h = hash_bytes(s, len);
  if (string_slots) {
    for (size_t i = h & (string_slots - 1); strings[i]; i = (i + 1) & (string_slots - 1))
      if (strings[i]->hash == h && strings[i]->len == (uint32_t)len && !memcmp(strings[i]->s, s, len))
        return OBJ(strings[i]);
  }
  Str *n = object(sizeof(Str) + len + 1, STRING);
  n->len = len;
  n->hash = h;
  memcpy(n->s, s, len);
  keep_string(n);
  return OBJ(n);
}

V p8_cstring(const char *s) { return p8_string(s, (int32_t)strlen(s)); }

void p8_constants(V *slots, int32_t count) {
  constants = slots;
  constant_count = count;
}

/* ---- tables ---- */

V p8_table(void) { return OBJ(object(sizeof(Table), TABLE)); }

static uint32_t hash_value(V k) {
  k *= 0x9e3779b97f4a7c15ull;
  return (uint32_t)(k >> 32);
}

static Entry *find(Table *t, V k) {
  if (!t->slots) return NULL;
  for (uint32_t i = hash_value(k) & (t->slots - 1); t->entries[i].key; i = (i + 1) & (t->slots - 1))
    if (t->entries[i].key == k) return &t->entries[i];
  return NULL;
}

/* The place in the array of a whole number from 1, or 0. */
static uint32_t position(V k) {
  return is_num(k) && !(fix(k) & 0xffff) && fix(k) > 0 ? (uint32_t)fix(k) >> 16 : 0;
}

V p8_rawget(V t, V k) {
  Table *tab = TAB(t);
  uint32_t i = position(k);
  if (i && i <= tab->n) return tab->array[i - 1];
  Entry *e = k ? find(tab, k) : NULL;
  return e ? e->value : NIL;
}

static void insert(Table *t, V k, V v) {
  uint32_t i = hash_value(k) & (t->slots - 1);
  while (t->entries[i].key) i = (i + 1) & (t->slots - 1);
  t->entries[i] = (Entry){k, v};
  t->used++;
}

static void grow(Table *t) {
  uint32_t old = t->slots, live = 0;
  Entry *from = t->entries;
  for (uint32_t i = 0; i < old; i++) live += from[i].key && from[i].value;
  uint32_t slots = 8;
  while (slots < (live + 1) * 2) slots *= 2;
  t->slots = slots;
  t->used = 0;
  t->entries = calloc(slots, sizeof *t->entries);
  allocated += slots * sizeof *t->entries;
  for (uint32_t i = 0; i < old; i++)
    if (from[i].key && from[i].value) insert(t, from[i].key, from[i].value);
  free(from);
}

static void append(Table *t, V v) {
  if (t->n == t->cap) {
    t->cap = t->cap ? t->cap * 2 : 4;
    t->array = realloc(t->array, t->cap * sizeof(V));
    allocated += t->cap * sizeof(V) / 2;
  }
  t->array[t->n++] = v;
}

void p8_rawset(V t, V k, V v) {
  if (!is_obj(t, TABLE)) p8_fail("attempt to index a value that is not a table");
  if (!k) p8_fail("table index is nil");
  Table *tab = TAB(t);
  uint32_t i = position(k);
  if (i && i <= tab->n) {
    tab->array[i - 1] = v;
    return;
  }
  Entry *e = find(tab, k);
  if (e) {
    e->value = v;
  } else if (v && i == tab->n + 1) {
    append(tab, v);
    for (;;) {
      Entry *m = find(tab, integer(tab->n + 1));
      if (!m || !m->value) break;
      append(tab, m->value);
      m->value = NIL;
    }
  } else if (v) {
    if ((tab->used + 1) * 4 > tab->slots * 3) grow(tab);
    insert(tab, k, v);
  }
}

uint32_t p8_length(Table *t) {
  uint32_t n = t->n;
  while (n && !t->array[n - 1]) n--;
  return n;
}

/* The field after `*key`, in the order of the array and then the entries. */
int p8_next(Table *t, V *key, V *value) {
  uint32_t at = 0, i = position(*key);
  if (i && i <= t->n) at = i;
  else if (*key) {
    Entry *e = find(t, *key);
    if (!e) return 0;
    at = t->n + (uint32_t)(e - t->entries) + 1;
  }
  for (; at < t->n; at++)
    if (t->array[at]) {
      *key = integer(at + 1);
      *value = t->array[at];
      return 1;
    }
  for (uint32_t j = at - t->n; j < t->slots; j++)
    if (t->entries[j].key && t->entries[j].value) {
      *key = t->entries[j].key;
      *value = t->entries[j].value;
      return 1;
    }
  return 0;
}

V p8_meta(V v, const char *name) {
  if (!is_obj(v, TABLE) || !TAB(v)->meta) return NIL;
  return p8_rawget(OBJ(TAB(v)->meta), p8_cstring(name));
}

V p8_index(V t, V k) {
  for (int depth = 0; depth < 100; depth++) {
    if (is_obj(t, TABLE)) {
      V v = p8_rawget(t, k);
      if (v || !TAB(t)->meta) return v;
      V m = p8_meta(t, "__index");
      if (!m) return NIL;
      if (is_obj(m, FUNCTION)) return p8_call1(m, t, k);
      t = m;
    } else if (is_obj(t, STRING)) {
      /* s[i] is a character, and s:sub() the global of that name. */
      if (is_num(k)) {
        int i = fix(k) >> 16, n = STR(t)->len;
        if (i < 0) i += n + 1;
        return i >= 1 && i <= n ? p8_string(STR(t)->s + i - 1, 1) : NIL;
      }
      return p8_rawget(OBJ(globals), k);
    } else {
      if (is_obj(k, STRING)) p8_fail("attempt to index a nil or non-table value, for field '%s'", STR(k)->s);
      p8_fail("attempt to index a nil or non-table value");
    }
  }
  return NIL;
}

void p8_newindex(V t, V k, V v) {
  for (int depth = 0; depth < 100; depth++) {
    if (is_obj(t, TABLE) && TAB(t)->meta && !p8_rawget(t, k)) {
      V m = p8_meta(t, "__newindex");
      if (is_obj(m, FUNCTION)) {
        int64_t base = S->top;
        p8_push(m), p8_push(t), p8_push(k), p8_push(v);
        p8_call(base);
        S->top = base;
        return;
      }
      if (m) {
        t = m;
        continue;
      }
    }
    p8_rawset(t, k, v);
    return;
  }
}

V p8_global(V k) { return p8_rawget(OBJ(globals), k); }
void p8_set_global(V k, V v) { p8_rawset(OBJ(globals), k, v); }

/* ---- the value stack and calls ---- */

void p8_push(V v) {
  if (S->top >= S->cap) p8_fail("stack overflow");
  S->v[S->top++] = v;
}
int64_t p8_top(void) { return S->top; }
void p8_settop(int64_t top) { S->top = top; }
V p8_get(int64_t base, int64_t i) { return base + i < S->top ? S->v[base + i] : NIL; }
V p8_take(int64_t base) {
  V v = p8_get(base, 0);
  S->top = base;
  return v;
}
V p8_arg(int64_t base, int32_t n, int32_t i) { return i < n ? S->v[base + i] : NIL; }

V p8_varargs(int64_t base, int32_t n, int32_t skip) {
  V t = p8_table();
  for (int i = skip; i < n; i++) append(TAB(t), S->v[base + i]);
  return t;
}
V p8_vararg_first(V va) { return TAB(va)->n ? TAB(va)->array[0] : NIL; }
void p8_push_varargs(V va) {
  for (uint32_t i = 0; i < TAB(va)->n; i++) p8_push(TAB(va)->array[i]);
}
/* The last of a constructor's values, from `index` on. */
void p8_spread(V t, int64_t index, int64_t base) {
  for (int64_t i = base; i < S->top; i++) p8_rawset(t, integer((int)(index + i - base)), S->v[i]);
  S->top = base;
}

void p8_call(int64_t base) {
  V f = S->v[base];
  if (!is_obj(f, FUNCTION)) {
    V m = p8_meta(f, "__call");
    if (!m) p8_fail("attempt to call %s", f ? "a value that is not a function" : "nil (a function that is not there)");
    p8_push(NIL);
    memmove(&S->v[base + 1], &S->v[base], (S->top - base - 1) * sizeof(V));
    S->v[base] = f = m;
  }
  int64_t from = FUN(f)->code(FUN(f), base + 1, (int32_t)(S->top - base - 1));
  int64_t n = S->top - from;
  memmove(&S->v[base], &S->v[from], n * sizeof(V));
  S->top = base + n;
}

V p8_call1(V f, V a, V b) {
  int64_t base = S->top;
  p8_push(f), p8_push(a), p8_push(b);
  p8_call(base);
  return p8_take(base);
}

V p8_closure(Code code, int32_t upvalues) {
  Closure *c = object(sizeof(Closure) + upvalues * sizeof(V), FUNCTION);
  c->code = code;
  c->count = upvalues;
  return OBJ(c);
}
V p8_closure_main(Code code) { return p8_closure(code, 0); }
void p8_capture(V f, int32_t i, V cell) { FUN(f)->up[i] = cell; }
V p8_upvalue(Closure *f, int32_t i) { return f->up[i]; }
V p8_cell(V v) {
  Cell *c = object(sizeof(Cell), CELL);
  c->value = v;
  return OBJ(c);
}
V p8_cell_get(V c) { return ((Cell *)(uintptr_t)c)->value; }
void p8_cell_set(V c, V v) { ((Cell *)(uintptr_t)c)->value = v; }

/* ---- numbers and operators ---- */

static int digit(int c) {
  if (c >= '0' && c <= '9') return c - '0';
  c |= 32;
  return c >= 'a' && c <= 'z' ? c - 'a' + 10 : 99;
}

/* Lua allows any of these around a number. */
static int blank(int c) { return c == ' ' || (c >= 9 && c <= 13); }

static int parse_number(const char *s, int32_t *out) {
  while (blank(*s)) s++;
  int negative = *s == '-';
  if (negative) s++;
  int radix = 10;
  if (s[0] == '0' && (s[1] | 32) == 'x') radix = 16, s += 2;
  else if (s[0] == '0' && (s[1] | 32) == 'b') radix = 2, s += 2;
  uint64_t whole = 0, frac = 0, scale = 1;
  int any = 0, point = 0;
  for (; *s; s++) {
    if (digit(*s) < radix) {
      any = 1;
      if (!point) whole = (whole * radix + digit(*s)) & 0xffffffffu;
      else if (scale < 1ull << 32) frac = frac * radix + digit(*s), scale *= radix;
    } else if (*s == '.' && !point) {
      point = 1;
    } else {
      break;
    }
  }
  while (blank(*s)) s++;
  if (!any || *s) return 0;
  uint32_t v = (uint32_t)((whole << 16) + (frac << 16) / scale);
  *out = (int32_t)(negative ? 0u - v : v);
  return 1;
}

int p8_tonumber(V v, int32_t *out) {
  if (is_num(v)) {
    *out = fix(v);
    return 1;
  }
  return is_obj(v, STRING) && parse_number(STR(v)->s, out);
}

/* A number's whole part, for arguments; anything else counts as 0. */
int32_t p8_int(V v) {
  int32_t x;
  return p8_tonumber(v, &x) ? x >> 16 : 0;
}

V p8_tostring(V v) {
  char b[64];
  if (is_obj(v, STRING)) return v;
  if (v == NIL) return p8_cstring("[nil]");
  if (v == TRUE_V) return p8_cstring("true");
  if (v == FALSE_V) return p8_cstring("false");
  if (is_num(v)) {
    if (!(fix(v) & 0xffff)) {
      snprintf(b, sizeof b, "%d", fix(v) >> 16);
    } else {
      snprintf(b, sizeof b, "%.4f", fix(v) / 65536.0);
      char *end = b + strlen(b);
      while (end[-1] == '0') *--end = 0;
      if (end[-1] == '.') *--end = 0;
    }
    return p8_cstring(b);
  }
  V m = p8_meta(v, "__tostring");
  if (m) return p8_call1(m, v, NIL);
  return p8_cstring(is_obj(v, TABLE) ? "[table]" : is_obj(v, FUNCTION) ? "[function]" : "[thread]");
}

static V metamethod(V a, V b, const char *name) {
  V m = p8_meta(a, name);
  return m ? m : p8_meta(b, name);
}

static int operands(V a, V b, int32_t *x, int32_t *y) { return p8_tonumber(a, x) && p8_tonumber(b, y); }

#define ARITHMETIC(name, event, expr)                                   \
  V p8_##name(V a, V b) {                                               \
    int32_t x, y;                                                       \
    if (operands(a, b, &x, &y)) return num(expr);                       \
    V m = metamethod(a, b, event);                                      \
    if (!m) p8_fail("attempt to do arithmetic on a nil or non-number"); \
    return p8_call1(m, a, b);                                           \
  }

static int32_t divide(int32_t a, int32_t b) {
  if (b) {
    int64_t q = (int64_t)a * 65536 / b;
    if (q >= INT32_MIN && q <= INT32_MAX) return (int32_t)q;
  }
  return (a < 0) != (b < 0) ? -INT32_MAX : INT32_MAX;
}
static int32_t modulo(int32_t a, int32_t b) {
  int64_t m = b < 0 ? -(int64_t)b : b;
  if (!m) return 0;
  int64_t r = a % m;
  return (int32_t)(r < 0 ? r + m : r);
}
static int32_t from_double(double d) {
  double r = d * 65536.0;
  if (!(r == r)) return 0;
  return r >= 2147483647.0 ? INT32_MAX : r <= -2147483647.0 ? -INT32_MAX : (int32_t)floor(r);
}
static int32_t shift_left(int32_t a, int n) {
  return n >= 32 || n <= -32 ? 0 : n < 0 ? a >> -n : (int32_t)((uint32_t)a << n);
}
static int32_t shift_right(int32_t a, int n) {
  return n >= 32 ? a >> 31 : n < 0 ? shift_left(a, -n) : a >> n;
}
static int32_t shift_logical(int32_t a, int n) {
  return n >= 32 ? 0 : n < 0 ? shift_left(a, -n) : (int32_t)((uint32_t)a >> n);
}
static int32_t rotate(int32_t a, int n) {
  uint32_t x = (uint32_t)a;
  n &= 31;
  return n ? (int32_t)(x << n | x >> (32 - n)) : a;
}

ARITHMETIC(add, "__add", (int32_t)((uint32_t)x + (uint32_t)y))
ARITHMETIC(sub, "__sub", (int32_t)((uint32_t)x - (uint32_t)y))
ARITHMETIC(mul, "__mul", (int32_t)(((int64_t)x * y) >> 16))
ARITHMETIC(div, "__div", divide(x, y))
ARITHMETIC(idiv, "__idiv", divide(x, y) & ~0xffff)
ARITHMETIC(mod, "__mod", modulo(x, y))
ARITHMETIC(pow, "__pow", from_double(pow(x / 65536.0, y / 65536.0)))
ARITHMETIC(band, "__band", x &y)
ARITHMETIC(bor, "__bor", x | y)
ARITHMETIC(bxor, "__bxor", x ^ y)
ARITHMETIC(shl, "__shl", shift_left(x, y >> 16))
ARITHMETIC(shr, "__shr", shift_right(x, y >> 16))
ARITHMETIC(lshr, "__lshr", shift_logical(x, y >> 16))
ARITHMETIC(rotl, "__rotl", rotate(x, y >> 16))
ARITHMETIC(rotr, "__rotr", rotate(x, -(y >> 16)))

V p8_neg(V a) {
  int32_t x;
  if (p8_tonumber(a, &x)) return num((int32_t)(0u - (uint32_t)x));
  V m = p8_meta(a, "__unm");
  if (!m) p8_fail("attempt to negate a nil or non-number");
  return p8_call1(m, a, a);
}
V p8_bnot(V a) {
  int32_t x;
  if (!p8_tonumber(a, &x)) p8_fail("attempt to do arithmetic on a nil or non-number");
  return num(~x);
}
V p8_not(V a) { return boolean(!truthy(a)); }

V p8_len(V a) {
  if (is_obj(a, STRING)) return integer(STR(a)->len);
  V m = p8_meta(a, "__len");
  if (m) return p8_call1(m, a, a);
  if (!is_obj(a, TABLE)) p8_fail("attempt to get the length of a nil or non-table value");
  return integer(p8_length(TAB(a)));
}

V p8_concat(V a, V b) {
  if ((is_num(a) || is_obj(a, STRING)) && (is_num(b) || is_obj(b, STRING))) {
    Str *x = STR(p8_tostring(a)), *y = STR(p8_tostring(b));
    char *s = malloc(x->len + y->len + 1);
    memcpy(s, x->s, x->len);
    memcpy(s + x->len, y->s, y->len);
    V r = p8_string(s, x->len + y->len);
    free(s);
    return r;
  }
  V m = metamethod(a, b, "__concat");
  if (!m) p8_fail("attempt to concatenate a nil or non-string value");
  return p8_call1(m, a, b);
}

static int equal(V a, V b) {
  if (a == b) return 1;
  if (!is_obj(a, TABLE) || !is_obj(b, TABLE)) return 0;
  V m = metamethod(a, b, "__eq");
  return m && truthy(p8_call1(m, a, b));
}
V p8_eq(V a, V b) { return boolean(equal(a, b)); }
V p8_ne(V a, V b) { return boolean(!equal(a, b)); }

static int less(V a, V b, int or_equal) {
  if (is_num(a) && is_num(b)) return or_equal ? fix(a) <= fix(b) : fix(a) < fix(b);
  if (is_obj(a, STRING) && is_obj(b, STRING)) {
    uint32_t n = STR(a)->len < STR(b)->len ? STR(a)->len : STR(b)->len;
    int c = memcmp(STR(a)->s, STR(b)->s, n);
    if (!c) c = (int)STR(a)->len - (int)STR(b)->len;
    return or_equal ? c <= 0 : c < 0;
  }
  V m = metamethod(a, b, or_equal ? "__le" : "__lt");
  if (!m) p8_fail("attempt to compare a nil or mismatched values");
  return truthy(p8_call1(m, a, b));
}
V p8_lt(V a, V b) { return boolean(less(a, b, 0)); }
V p8_le(V a, V b) { return boolean(less(a, b, 1)); }
V p8_gt(V a, V b) { return boolean(less(b, a, 0)); }
V p8_ge(V a, V b) { return boolean(less(b, a, 1)); }

/* As in arithmetic, a string that holds a number will do. */
static int32_t bound(V v) {
  int32_t x;
  if (!p8_tonumber(v, &x)) p8_fail("'for' needs numbers");
  return x;
}
static int within(int32_t i, V to, V step) { return bound(step) >= 0 ? i <= bound(to) : i >= bound(to); }
V p8_for_start(V from, V to, V step) {
  int32_t i = bound(from);
  return within(i, to, step) ? num(i) : NIL;
}
V p8_for_next(V i, V to, V step) {
  int64_t next = (int64_t)fix(i) + bound(step);
  return next >= INT32_MIN && next <= INT32_MAX && within((int32_t)next, to, step) ? num((int32_t)next) : NIL;
}

/* ---- coroutines ---- */

static void enter(void) {
  Thread *t = running;
  int64_t base = S->top;
  p8_push(t->function);
  for (int i = 0; i < t->count; i++) p8_push(t->given[i]);
  p8_call(base);
  t->given = S->v + base;
  t->count = (int)(S->top - base);
  t->status = 3;
#ifndef __wasm__
  swapcontext(&t->context, &t->caller);
#endif
}
#ifdef __wasm__
__attribute__((export_name("p8_co_entry"))) void p8_co_entry(Thread *t) {
  (void)t;
  enter();
}
#endif

V p8_cocreate(V f) {
  if (!is_obj(f, FUNCTION)) p8_fail("cocreate needs a function");
  Thread *t = object(sizeof(Thread), THREAD);
  t->function = f;
  return OBJ(t);
}

const char *p8_costatus(V co) {
  Thread *t = (Thread *)(uintptr_t)co;
  return t->status == 2 ? "running" : t->status == 3 ? "dead" : "suspended";
}

/* Resume with the arguments after the thread; pushes true and what it yields. */
int64_t p8_resume(V co, int64_t base, int32_t n) {
  Thread *t = (Thread *)(uintptr_t)co;
  if (t->status > 1) {
    int64_t from = S->top;
    p8_push(FALSE_V);
    p8_push(p8_cstring(t->status == 3 ? "cannot resume dead coroutine" : "cannot resume running coroutine"));
    return from;
  }
  t->given = &S->v[base + 1];
  t->count = n > 0 ? n - 1 : 0;
  if (t->status == 0) {
    t->memory = malloc(THREAD_STACK);
    t->values = (Stack){calloc(THREAD_VALUES, sizeof(V)), 0, THREAD_VALUES};
#ifndef __wasm__
    getcontext(&t->context);
    t->context.uc_stack.ss_sp = t->memory;
    t->context.uc_stack.ss_size = THREAD_STACK;
    t->context.uc_link = NULL;
    makecontext(&t->context, enter, 0);
#endif
    allocated += THREAD_STACK / 8;
  }
  Stack *mine = S;
  Thread *previous = running;
  char here;
  if (previous) previous->sp = &here;
  else main_sp = &here;
  t->from = previous;
  t->status = 2;
  running = t;
  S = &t->values;
#ifdef __wasm__
  co_resume(t, (char *)(((uintptr_t)t->memory + THREAD_STACK) & ~(uintptr_t)15));
#else
  swapcontext(&t->caller, &t->context);
#endif
  running = previous;
  S = mine;
  if (t->status != 3) t->status = 1;
  int64_t from = S->top;
  p8_push(TRUE_V);
  for (int i = 0; i < t->count; i++) p8_push(t->given[i]);
  return from;
}

int64_t p8_yield(int64_t base, int32_t n) {
  Thread *t = running;
  if (!t) p8_fail("yield outside a coroutine");
  t->given = &S->v[base];
  t->count = n;
  char here;
  t->sp = &here;
#ifdef __wasm__
  co_yield(t);
#else
  swapcontext(&t->context, &t->caller);
#endif
  /* Resumed: what it was given is what yield returns. */
  int64_t from = S->top;
  for (int i = 0; i < t->count; i++) p8_push(t->given[i]);
  return from;
}

/* ---- garbage, collected between frames ---- */

static Obj **grey;
static size_t grey_count, grey_cap;

static int by_address(const void *a, const void *b) {
  uintptr_t x = (uintptr_t) * (Obj *const *)a, y = (uintptr_t) * (Obj *const *)b;
  return x < y ? -1 : x > y;
}

static void mark(V v) {
  if (!v || v >> 48) return;
  Obj *key = (Obj *)(uintptr_t)v;
  Obj **found = bsearch(&key, objects, object_count, sizeof *objects, by_address);
  if (!found || key->mark) return;
  key->mark = 1;
  if (grey_count == grey_cap) {
    grey_cap = grey_cap ? grey_cap * 2 : 1024;
    grey = realloc(grey, grey_cap * sizeof *grey);
  }
  grey[grey_count++] = key;
}

/* Any word that may be an address keeps its object. */
__attribute__((no_sanitize("address"))) static void scan(const void *from, const void *to) {
  for (const V *p = (const V *)(((uintptr_t)from + 7) & ~(uintptr_t)7); (const char *)(p + 1) <= (const char *)to; p++)
    mark(*p);
}

static void mark_values(const Stack *s) {
  for (int64_t i = 0; i < s->top; i++) mark(s->v[i]);
}

static void trace(Obj *o) {
  if (o->type == TABLE) {
    Table *t = (Table *)o;
    for (uint32_t i = 0; i < t->n; i++) mark(t->array[i]);
    for (uint32_t i = 0; i < t->slots; i++)
      if (t->entries[i].value) mark(t->entries[i].key), mark(t->entries[i].value);
    mark(OBJ(t->meta));
  } else if (o->type == FUNCTION) {
    Closure *c = (Closure *)o;
    for (int i = 0; i < c->count; i++) mark(c->up[i]);
  } else if (o->type == CELL) {
    mark(((Cell *)o)->value);
  } else if (o->type == THREAD) {
    Thread *t = (Thread *)o;
    mark(t->function);
    if (t->status == 1 || t->status == 2) {
      mark_values(&t->values);
#ifndef __wasm__
      scan(&t->context, &t->context + 1);
      scan(&t->caller, &t->caller + 1);
#endif
      if (t != running) scan(t->sp - 512 > t->memory ? t->sp - 512 : t->memory, t->memory + THREAD_STACK);
    }
  }
}

static void release(Obj *o) {
  if (o->type == TABLE) {
    free(((Table *)o)->array);
    free(((Table *)o)->entries);
  } else if (o->type == THREAD) {
    free(((Thread *)o)->memory);
    free(((Thread *)o)->values.v);
  }
  free(o);
}

void p8_collect(void) {
  static size_t threshold = 4 << 20;
  if (allocated < threshold) return;
  qsort(objects, object_count, sizeof *objects, by_address);
  char here;
#ifndef __wasm__
  jmp_buf registers;
  setjmp(registers);
  scan(&registers, &registers + 1);
#endif
  if (running) {
    scan(&here, running->memory + THREAD_STACK);
    for (Thread *t = running; t; t = t->from) mark(OBJ(t));
    scan(main_sp - 512, main_top);
  } else {
    scan(&here, main_top);
  }
  mark_values(&main_values);
  mark(OBJ(globals));
  for (int i = 0; i < P8_ROOTS; i++) mark(p8_roots[i]);
  for (int i = 0; i < constant_count; i++) mark(constants[i]);
  while (grey_count) trace(grey[--grey_count]);

  size_t kept = 0, live = 0;
  memset(strings, 0, string_slots * sizeof *strings);
  string_count = 0;
  for (size_t i = 0; i < object_count; i++) {
    Obj *o = objects[i];
    if (!o->mark) {
      release(o);
      continue;
    }
    o->mark = 0;
    objects[kept++] = o;
    if (o->type == STRING) keep_string((Str *)o), live += ((Str *)o)->len + sizeof(Str);
    else if (o->type == TABLE) live += sizeof(Table) + ((Table *)o)->cap * 8 + ((Table *)o)->slots * 16;
    else live += 32;
  }
  object_count = kept;
  allocated = 0;
  threshold = live > (4 << 20) ? live : 4 << 20;
}

void p8_vm_start(void *stack_base) {
  main_top = stack_base;
  main_values = (Stack){calloc(STACK_VALUES, sizeof(V)), 0, STACK_VALUES};
  globals = TAB(p8_table());
}
