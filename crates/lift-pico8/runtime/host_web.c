/* The page's side of the program; web.js is the other half. */
#include "p8.h"

#define JS(name) __attribute__((import_module("env"), import_name(#name)))
JS(present) void js_present(const uint32_t *pixels);
JS(audio) void js_audio(const int16_t *samples, int count);
JS(wait) void js_wait(int fps);
JS(input) void js_input(Input *input);
JS(read) int js_read(const char *name, int name_length, void *into, int size);
JS(write) void js_write(const char *name, int name_length, const void *from, int size);
JS(boot) int js_boot(Boot *boot, int size);
JS(restart) __attribute__((noreturn)) void js_restart(const Boot *boot, int size);
JS(quit) __attribute__((noreturn)) void js_quit(void);
JS(fail) __attribute__((noreturn)) void js_fail(const char *text, int length);
JS(print) void js_print(const char *text, int length);
JS(clipboard) int js_clipboard(char *into, int size);
JS(copy) void js_copy(const char *text, int length);
JS(dropped) int js_dropped(void);
JS(take) int js_take(uint8_t *into, int size);

const char *plat_clipboard(void) {
  static char text[0x11000];
  text[js_clipboard(text, sizeof text - 1)] = 0;
  return text;
}
void plat_copy(const char *text, int length) { js_copy(text, length); }
int plat_dropped(void) { return js_dropped(); }
int plat_take(uint8_t *into, int size) { return js_take(into, size); }

void plat_present(const uint32_t *argb) { js_present(argb); }
void plat_wait(int fps) {
  static int16_t samples[RATE / 30 + 1];
  p8_mix(samples, RATE / fps);
  js_audio(samples, RATE / fps);
  js_wait(fps);
}
void plat_input(Input *in) { js_input(in); }
void plat_audio_lock(int lock) { (void)lock; }
int plat_read(const char *name, void *into, int size) { return js_read(name, strlen(name), into, size); }
void plat_write(const char *name, const void *from, int size) { js_write(name, strlen(name), from, size); }
int plat_boot(Boot *boot) { return js_boot(boot, sizeof *boot); }
void plat_restart(const Boot *boot) { js_restart(boot, sizeof *boot); }
void plat_quit(void) { js_quit(); }
void plat_fail(const char *message) { js_fail(message, strlen(message)); }
void plat_print(const char *text, int length) { js_print(text, length); }
__attribute__((noreturn)) void exit(int code) {
  (void)code;
  js_quit();
}

__attribute__((export_name("p8_type_key"))) void p8_type_key(int c) { p8_type(c); }
__attribute__((export_name("p8_start"))) void p8_start(void) {
  char base;
  p8_vm_start(&base + 64);
  p8_run();
}
