/* The game loop, the buttons, the pause menu, saved data and other carts. */
#include "p8.h"

static int fps = 30, cart, want_menu;
static double elapsed;
static uint32_t pressed, age[14], last_held;
static Input input;
static Boot boot;
static char keys[64];
static int key_head, key_count;
static char save_name[80];

static const uint32_t COLORS[32] = {
    0x000000, 0x1d2b53, 0x7e2553, 0x008751, 0xab5236, 0x5f574f, 0xc2c3c7, 0xfff1e8, 0xff004d, 0xffa300, 0xffec27,
    0x00e436, 0x29adff, 0x83769c, 0xff77a8, 0xffccaa, 0x291814, 0x111d35, 0x422136, 0x125359, 0x742f29, 0x49333b,
    0xa28879, 0xf3ef7d, 0xbe1250, 0xff6c24, 0xa8e72e, 0x00b543, 0x065ab5, 0x754665, 0xff6e59, 0xff9d81,
};

int p8_fps(void) { return fps; }
void p8_set_fps(int f) { fps = f == 60 ? 60 : 30; }
double p8_time(void) { return elapsed; }
const Input *p8_input(void) { return &input; }
const char *p8_param(void) { return boot.param; }

void p8_type(int c) {
  if (key_count < 64) keys[(key_head + key_count++) % 64] = (char)c;
}
int p8_key_waiting(void) { return key_count > 0; }
int p8_key(void) {
  if (!key_count) return 0;
  int c = keys[key_head];
  key_head = (key_head + 1) % 64;
  key_count--;
  return (uint8_t)c;
}

/* A held button presses again after 15 frames, and then every 4. */
uint32_t p8_buttons(int again) { return again ? pressed : input.held & 0x3fff; }

static void update_buttons(void) {
  int speed = fps / 30;
  /* A cart may set how long a button is held before it repeats. */
  int delay = (ram[0x5f5c] ? ram[0x5f5c] : 15) * speed, every = (ram[0x5f5d] ? ram[0x5f5d] : 4) * speed;
  pressed = 0;
  for (int i = 0; i < 14; i++) {
    age[i] = input.held >> i & 1 ? age[i] + 1 : 0;
    int a = age[i];
    if (a == 1 || (ram[0x5f5c] != 255 && a > delay && (a - delay - 1) % every == 0)) pressed |= 1u << i;
  }
}

/* The rows of the pause menu, which keep their colours whatever the cart has
 * done to the screen's. */
static int menu_top, menu_bottom = -1;

static void show(void) {
  static uint32_t pixels[128 * 128];
  for (int i = 0; i < 128 * 128; i++) {
    int c = ram[0x6000 + i / 2] >> (i % 2 * 4) & 15, x = i % 128, y = i / 128;
    if (!(x >= 16 && x <= 111 && y >= menu_top && y <= menu_bottom)) c = ram[0x5f10 + c];
    pixels[i] = 0xff000000u | COLORS[c & 0x80 ? 16 + (c & 15) : c & 15];
  }
  plat_present(pixels);
}

static void next_frame(void) {
  show();
  plat_wait(fps);
  plat_input(&input);
  /* With poke(0x5f2d,3), the mouse's buttons are also buttons 4 and 5. */
  if (ram[0x5f2d] & 2) input.held |= (input.mouse_buttons & 3) << 4 | (input.mouse_buttons & 4 ? PAUSE_BUTTON : 0);
  /* The pause button is also button 6, for carts that take it over. */
  if (input.held & PAUSE_BUTTON) input.held |= 1u << 6;
}

/* Show the screen, wait for the next frame, and read the keys. */
void p8_frame(void) {
  static int in_menu;
  next_frame();
  elapsed += 1.0 / fps;
  update_buttons();
  /* A cart takes the pause button for itself with poke(0x5f30,1). */
  int pause = (input.held & ~last_held & PAUSE_BUTTON) != 0;
  last_held = input.held;
  if (ram[0x5f30]) pause = 0, ram[0x5f30] = 0;
  if ((pause || want_menu) && !in_menu) {
    in_menu = 1, want_menu = 0;
    p8_open_menu();
    in_menu = 0;
  }
  p8_collect();
}

/* ---- the pause menu ---- */

static struct { char label[32]; int used; } items[5];

void p8_menuitem(int index, V label, V callback) {
  int i = (index & 0xff) - 1;
  if (i < 0 || i >= 5) return;
  items[i].used = label != NIL;
  p8_roots[i] = callback;
  if (label) snprintf(items[i].label, sizeof items[i].label, "%s", STR(label)->s);
}

void p8_open_menu(void) {
  static uint8_t screen[0x2000], state[0x80];
  static int open;
  if (open) return;
  open = 1;
  memcpy(screen, &ram[0x6000], 0x2000);
  memcpy(state, &ram[0x5f00], sizeof state);
  int at = 0;
  uint32_t before = input.held;
  for (;;) {
    const char *labels[10];
    int actions[10], count = 0;
    labels[count] = "continue", actions[count++] = -1;
    for (int i = 0; i < 5; i++)
      if (items[i].used) labels[count] = items[i].label, actions[count++] = i;
    if (boot.back) labels[count] = boot.crumb, actions[count++] = -2;
    labels[count] = p8_muted ? "sound: off" : "sound: on", actions[count++] = -3;
    labels[count] = "reset cart", actions[count++] = -4;
    labels[count] = "quit", actions[count++] = -5;
    if (at >= count) at = count - 1;

    memcpy(&ram[0x6000], screen, 0x2000);
    p8_reset_draw();
    memcpy(&ram[0x5f10], &state[0x10], 16);
    int top = 64 - count * 4;
    menu_top = top - 5, menu_bottom = top + count * 8 + 2;
    p8_fill(16, menu_top, 111, menu_bottom, 0);
    for (int i = 0; i < count; i++) {
      if (i == at) p8_draw_text(">", 21, top + i * 8, 7);
      p8_draw_text(labels[i], 28, top + i * 8, i == at ? 7 : 6);
    }
    next_frame();
    menu_bottom = -1;
    uint32_t down = input.held & ~before;
    before = input.held;
    if (down & PAUSE_BUTTON) break;
    if (down & 4) at = (at + count - 1) % count;
    if (down & 8) at = (at + 1) % count;
    int action = actions[at];
    uint32_t chose = down & 0x33; /* left, right, O or X */
    if (!chose || (action != 0 && action < 0 && !(down & 0x30))) continue;
    if (action == -1) break;
    if (action == -2) {
      Boot next = {.cart = boot.back - 1};
      memcpy(next.user, &ram[0x4300], sizeof next.user);
      plat_restart(&next);
    }
    if (action == -3) {
      p8_muted = !p8_muted;
      continue;
    }
    if (action == -4) p8_reset_cart();
    if (action == -5) p8_quit();
    if (action >= 0 && p8_roots[action]) {
      memcpy(&ram[0x6000], screen, 0x2000);
      memcpy(&ram[0x5f00], state, sizeof state);
      int64_t base = S->top;
      p8_push(p8_roots[action]);
      p8_push(integer(down & 0x3f));
      p8_call(base);
      int stay = truthy(p8_get(base, 0));
      S->top = base;
      memcpy(screen, &ram[0x6000], 0x2000);
      memcpy(state, &ram[0x5f00], sizeof state);
      if (!stay) break;
    }
  }
  memcpy(&ram[0x6000], screen, 0x2000);
  memcpy(&ram[0x5f00], state, sizeof state);
  /* What closed the menu is not a press for the cart. */
  for (int i = 0; i < 14; i++)
    if (input.held >> i & 1) age[i] = 1;
  pressed = 0;
  last_held = input.held;
  open = 0;
}

/* ---- saved data and other carts ---- */

void p8_cartdata(const char *id) {
  int n = snprintf(save_name, sizeof save_name, "data-");
  for (; *id && n < 70; id++) {
    char c = *id;
    save_name[n++] = (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '-' ? c : '_';
  }
  save_name[n] = 0;
  if (plat_read(save_name, &ram[0x5e00], 256) != 256) memset(&ram[0x5e00], 0, 256);
}

void p8_save(void) {
  if (save_name[0]) plat_write(save_name, &ram[0x5e00], 256);
}

/* The cart of a name, with or without its extension; NULL is this one. */
static int find(const char *name) {
  if (!name || !*name) return cart;
  for (int i = 0; i < p8_cart_count; i++) {
    const char *a = p8_carts[i].name, *b = name;
    while (*a && *a == *b) a++, b++;
    if (!*a && (!*b || *b == '.')) return i;
  }
  return -1;
}

static void stored_name(int i, char *into, int size) { snprintf(into, size, "cart-%s", p8_carts[i].name); }

/* A cart's data, as cstore() last left it. */
int p8_rom_of(const char *name, uint8_t *rom) {
  int i = find(name);
  if (i < 0) {
    fprintf(stderr, "cart '%s' was not built in\n", name);
    return 0;
  }
  char key[300];
  stored_name(i, key, sizeof key);
  if (plat_read(key, rom, 0x4300) != 0x4300) memcpy(rom, p8_carts[i].rom, 0x4300);
  return 1;
}

void p8_store(const char *name, const uint8_t *rom) {
  int i = find(name);
  if (i < 0) return;
  char key[300];
  stored_name(i, key, sizeof key);
  plat_write(key, rom, 0x4300);
}

int p8_load_cart(const char *name, const char *crumb, const char *param) {
  int i = find(name);
  if (i < 0) {
    fprintf(stderr, "load: cart '%s' was not built in; add it with --include\n", name);
    return 0;
  }
  Boot next = {.cart = i, .back = *crumb ? cart + 1 : 0};
  snprintf(next.param, sizeof next.param, "%s", param);
  snprintf(next.crumb, sizeof next.crumb, "%s", crumb);
  memcpy(next.user, &ram[0x4300], sizeof next.user);
  plat_restart(&next);
  return 1;
}

void p8_reset_cart(void) { plat_restart(&boot); }
void p8_quit(void) { plat_quit(); }

/* ---- the loop ---- */

static V global(const char *name) { return p8_rawget(OBJ(globals), p8_cstring(name)); }
static void call(V f) {
  int64_t base = S->top;
  p8_push(f);
  p8_call(base);
  S->top = base;
}

void p8_run(void) {
  if (plat_boot(&boot)) memcpy(&ram[0x4300], boot.user, sizeof boot.user);
  else boot = (Boot){0};
  cart = boot.cart >= 0 && boot.cart < p8_cart_count ? boot.cart : 0;
  p8_rom_of(NULL, ram);
  p8_reset_draw();
  p8_library();
  call(p8_carts[cart].load());
  V init = global("_init");
  if (init) call(init);
  if (!global("_draw") && !global("_update") && !global("_update60")) {
    p8_frame();
    return;
  }
  for (;;) {
    /* Looked up each time, as carts replace them to change screens. */
    V fast = global("_update60"), update = fast ? fast : global("_update");
    fps = fast ? 60 : 30;
    if (update) call(update);
    V draw = global("_draw");
    if (draw) call(draw);
    p8_frame();
  }
}
