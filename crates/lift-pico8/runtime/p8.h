/* What the parts of the runtime share. A value is 64 bits: nil is 0, a number
 * is 16.16 fixed point under a tag, and anything else is the address of an
 * object. */
#ifndef P8_H
#define P8_H
#include <stdint.h>
#ifdef __wasm__
#include "libc.h"
#else
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#endif

typedef uint64_t V;
#define NIL ((V)0)
#define NUMBER ((V)1 << 48)
#define FALSE_V ((V)2 << 48)
#define TRUE_V ((V)3 << 48)

enum { STRING = 1, TABLE, FUNCTION, CELL, THREAD };

typedef struct { uint8_t type, mark; } Obj;
typedef struct { Obj h; uint32_t len, hash; char s[]; } Str;
typedef struct { V key, value; } Entry;
typedef struct Table {
  Obj h;
  uint32_t n, cap, used, slots;
  V *array;
  Entry *entries;
  struct Table *meta;
} Table;
/* Compiled and built-in functions alike: arguments are on the value stack from
 * `base`; results are pushed, and where they begin is returned. */
typedef struct Closure Closure;
typedef int64_t (*Code)(Closure *, int64_t base, int32_t n);
struct Closure { Obj h; Code code; int32_t count; V up[]; };
typedef struct { Obj h; V value; } Cell;

typedef struct { V *v; int64_t top, cap; } Stack;
extern Stack *S;
extern Table *globals;

static inline int is_num(V v) { return v >> 48 == 1; }
static inline int32_t fix(V v) { return (int32_t)(uint32_t)v; }
static inline V num(int32_t raw) { return NUMBER | (uint32_t)raw; }
static inline V integer(int i) { return num((int32_t)((uint32_t)i << 16)); }
static inline V boolean(int b) { return b ? TRUE_V : FALSE_V; }
static inline int truthy(V v) { return v != NIL && v != FALSE_V; }
static inline int is_obj(V v, int type) { return v && !(v >> 48) && ((Obj *)(uintptr_t)v)->type == type; }
#define STR(v) ((Str *)(uintptr_t)(v))
#define TAB(v) ((Table *)(uintptr_t)(v))
#define FUN(v) ((Closure *)(uintptr_t)(v))
#define OBJ(p) ((V)(uintptr_t)(p))

/* vm.c */
void p8_vm_start(void *stack_base);
void p8_collect(void);
void p8_error(V message);
void p8_fail(const char *format, ...);
V p8_string(const char *s, int32_t len);
V p8_cstring(const char *s);
V p8_table(void);
V p8_closure(Code code, int32_t upvalues);
V p8_closure_main(Code code);
V p8_rawget(V t, V k);
void p8_rawset(V t, V k, V v);
V p8_index(V t, V k);
void p8_newindex(V t, V k, V v);
uint32_t p8_length(Table *t);
int p8_next(Table *t, V *key, V *value);
void p8_push(V v);
void p8_call(int64_t base);
V p8_get(int64_t base, int64_t i);
V p8_meta(V v, const char *name);
V p8_call1(V f, V a, V b);
V p8_tostring(V v);
int p8_tonumber(V v, int32_t *out);
int32_t p8_int(V v);
V p8_cocreate(V f);
int64_t p8_resume(V co, int64_t base, int32_t n);
int64_t p8_yield(int64_t base, int32_t n);
const char *p8_costatus(V co);

/* Values that the runtime holds, and that are therefore alive. */
#define P8_ROOTS 16
extern V p8_roots[P8_ROOTS];
extern int p8_line;

/* The carts built into this program; the first is the one that starts. */
typedef struct {
  const char *name;
  const uint8_t *rom;
  V (*load)(void);
} Cart;
extern const Cart p8_carts[];
extern const int p8_cart_count;

/* What one cart hands to the next through load(). */
typedef struct {
  int32_t cart, back;
  char param[256], crumb[64];
  uint8_t user[0x1300];
} Boot;

typedef struct {
  uint32_t held; /* buttons 0 to 13, and 16 for pause */
  int32_t mouse_x, mouse_y, mouse_buttons, wheel;
  uint32_t keys[8]; /* the keys that are down, a bit for each USB scan code */
} Input;
#define PAUSE_BUTTON (1u << 16)
#define RATE 22050

/* lib.c */
extern uint8_t ram[0x10000];
void p8_library(void);
void p8_reset_draw(void);
void p8_draw_text(const char *s, int x, int y, int color);
void p8_fill(int x0, int y0, int x1, int y1, int color);

/* sound.c */
void p8_mix(int16_t *out, int samples);
void p8_sfx(int n, int channel, int offset, int length);
void p8_music(int n, int fade, int mask);
int p8_sound_stat(int what);
void p8_silence(void);
extern int p8_muted;

/* core.c */
void p8_run(void);
void p8_frame(void);
int p8_fps(void);
void p8_set_fps(int fps);
double p8_time(void);
uint32_t p8_buttons(int pressed);
const Input *p8_input(void);
void p8_type(int character);
int p8_key_waiting(void);
int p8_key(void);
const char *p8_param(void);
void p8_cartdata(const char *id);
void p8_save(void);
void p8_menuitem(int index, V label, V callback);
int p8_load_cart(const char *name, const char *crumb, const char *param);
int p8_rom_of(const char *name, uint8_t *rom);
void p8_store(const char *name, const uint8_t *rom);
void p8_reset_cart(void);
void p8_open_menu(void);
void p8_quit(void);

/* host_sdl.c or host_web.c */
void plat_present(const uint32_t *argb);
void plat_wait(int fps);
void plat_input(Input *input);
void plat_audio_lock(int lock);
int plat_read(const char *name, void *into, int size);
void plat_write(const char *name, const void *from, int size);
int plat_boot(Boot *boot);
void plat_restart(const Boot *boot);
void plat_quit(void);
void plat_fail(const char *message);
void plat_print(const char *text, int length);
/* The clipboard, and a file dropped on the window, which serial() reads. */
const char *plat_clipboard(void);
void plat_copy(const char *text, int length);
int plat_dropped(void);
int plat_take(uint8_t *into, int size);
#endif
