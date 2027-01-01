/* The window, keys, mouse, gamepads, sound and files, over SDL 2.
 *
 * For tests: P8_FRAMES=n runs n frames without a window, and P8_SHOT=file then
 * writes the screen as a PPM and P8_AUDIO=file the sound as raw samples.
 * P8_KEYS=mask holds buttons down (or frame:mask,... changes them), P8_MOUSE=x,y,b places the mouse, P8_TYPE
 * types, P8_DROP=file,... drops files, P8_CLIP=file takes what is copied, and P8_SAVES=folder keeps saved data there. */
#include <SDL.h>
#include <unistd.h>
#include "p8.h"

static SDL_Window *window;
static SDL_Renderer *renderer;
static SDL_Texture *texture;
static SDL_AudioDeviceID audio;
static SDL_GameController *pads[2];
static int headless, frames_left, wheel;
static uint32_t screen[128 * 128];
static char **arguments;
static char *dropped;
static size_t dropped_size, dropped_at;

const char *plat_clipboard(void) {
  static char *text;
  if (headless) return "";
  SDL_free(text);
  text = SDL_GetClipboardText();
  return text ? text : "";
}
void plat_copy(const char *text, int length) {
  if (!headless) {
    SDL_SetClipboardText(text);
    return;
  }
  /* Each copy replaces the file named, plus a number. */
  const char *to = getenv("P8_CLIP");
  static int count;
  char path[1024];
  if (to && snprintf(path, sizeof path, "%s.%d", to, count++) < (int)sizeof path) {
    FILE *f = fopen(path, "wb");
    if (f) fwrite(text, 1, length, f), fclose(f);
  }
}
int plat_dropped(void) { return dropped_at < dropped_size; }
int plat_take(uint8_t *into, int size) {
  size_t n = dropped_size - dropped_at < (size_t)size ? dropped_size - dropped_at : (size_t)size;
  if (n) memcpy(into, dropped + dropped_at, n);
  dropped_at += n;
  return (int)n;
}
static void drop(const char *path) {
  SDL_free(dropped);
  dropped = SDL_LoadFile(path, &dropped_size);
  if (!dropped) dropped_size = 0;
  dropped_at = 0;
}

void plat_print(const char *text, int length) {
  fwrite(text, 1, length, stdout);
  putchar('\n');
  fflush(stdout);
}
void plat_fail(const char *message) { p8_fail("%s", message); }
void plat_quit(void) { exit(0); }
void plat_audio_lock(int lock) {
  if (!audio) return;
  if (lock) SDL_LockAudioDevice(audio);
  else SDL_UnlockAudioDevice(audio);
}

static int path_of(const char *name, char *into, int size) {
  const char *dir = getenv("P8_SAVES");
  if (dir) return snprintf(into, size, "%s/%s.p8d", dir, name) < size;
  static char *pref;
  if (!pref) pref = SDL_GetPrefPath("binlift", "pico8");
  return pref && snprintf(into, size, "%s%s.p8d", pref, name) < size;
}

int plat_read(const char *name, void *into, int size) {
  char path[1024];
  if (!path_of(name, path, sizeof path)) return 0;
  FILE *f = fopen(path, "rb");
  if (!f) return 0;
  int n = (int)fread(into, 1, size, f);
  fclose(f);
  return n;
}

void plat_write(const char *name, const void *from, int size) {
  char path[1024];
  if (!path_of(name, path, sizeof path)) return;
  FILE *f = fopen(path, "wb");
  if (f) {
    fwrite(from, 1, size, f);
    fclose(f);
  }
}

/* Another cart is this program run again, handed what is to be kept. */
void plat_restart(const Boot *boot) {
  char path[] = "/tmp/p8-boot-XXXXXX";
  int fd = mkstemp(path);
  if (fd < 0 || write(fd, boot, sizeof *boot) != sizeof *boot) p8_fail("cannot start the next cart");
  close(fd);
  setenv("P8_BOOT", path, 1);
  fflush(stdout);
  if (audio) SDL_CloseAudioDevice(audio);
  SDL_Quit();
  execv(arguments[0], arguments);
  p8_fail("cannot start the next cart");
}

int plat_boot(Boot *boot) {
  const char *path = getenv("P8_BOOT");
  if (!path) return 0;
  FILE *f = fopen(path, "rb");
  int got = f && fread(boot, sizeof *boot, 1, f) == 1;
  if (f) fclose(f);
  remove(path);
  unsetenv("P8_BOOT");
  return got;
}

void plat_present(const uint32_t *argb) {
  memcpy(screen, argb, sizeof screen);
  if (headless) return;
  SDL_UpdateTexture(texture, NULL, argb, 128 * 4);
  SDL_RenderClear(renderer);
  SDL_RenderCopy(renderer, texture, NULL, NULL);
  SDL_RenderPresent(renderer);
}

static void screenshot(const char *path) {
  FILE *f = fopen(path, "wb");
  if (!f) return;
  fprintf(f, "P6\n128 128\n255\n");
  for (int i = 0; i < 128 * 128; i++)
    fputc(screen[i] >> 16 & 255, f), fputc(screen[i] >> 8 & 255, f), fputc(screen[i] & 255, f);
  fclose(f);
}

void plat_wait(int fps) {
  if (headless) {
    int16_t unheard[RATE / 30 + 1];
    p8_mix(unheard, RATE / fps);
    const char *to = getenv("P8_AUDIO");
    if (to) {
      static FILE *f;
      if (!f) f = fopen(to, "wb");
      if (f) fwrite(unheard, 2, RATE / fps, f), fflush(f);
    }
    if (--frames_left <= 0) {
      const char *shot = getenv("P8_SHOT");
      if (shot) screenshot(shot);
      exit(0);
    }
    return;
  }
  static double due;
  double now = SDL_GetPerformanceCounter() * 1000.0 / SDL_GetPerformanceFrequency();
  due += 1000.0 / fps;
  if (due < now - 100) due = now;
  if (due > now) SDL_Delay((Uint32)(due - now));
}

static uint32_t keyboard(void) {
  static const struct { SDL_Scancode key; int button; } KEYS[] = {
      {SDL_SCANCODE_LEFT, 0}, {SDL_SCANCODE_RIGHT, 1}, {SDL_SCANCODE_UP, 2}, {SDL_SCANCODE_DOWN, 3},
      {SDL_SCANCODE_Z, 4}, {SDL_SCANCODE_C, 4}, {SDL_SCANCODE_N, 4}, {SDL_SCANCODE_X, 5}, {SDL_SCANCODE_V, 5},
      {SDL_SCANCODE_M, 5}, {SDL_SCANCODE_S, 8}, {SDL_SCANCODE_F, 9}, {SDL_SCANCODE_E, 10}, {SDL_SCANCODE_D, 11},
      {SDL_SCANCODE_TAB, 12}, {SDL_SCANCODE_Q, 13}, {SDL_SCANCODE_P, 16}, {SDL_SCANCODE_RETURN, 16},
      {SDL_SCANCODE_ESCAPE, 16}};
  const Uint8 *state = SDL_GetKeyboardState(NULL);
  uint32_t held = 0;
  for (size_t i = 0; i < sizeof KEYS / sizeof *KEYS; i++)
    if (state[KEYS[i].key]) held |= 1u << KEYS[i].button;
  return held;
}

static uint32_t gamepad(SDL_GameController *pad) {
  static const int BUTTONS[][2] = {
      {SDL_CONTROLLER_BUTTON_DPAD_LEFT, 0}, {SDL_CONTROLLER_BUTTON_DPAD_RIGHT, 1},
      {SDL_CONTROLLER_BUTTON_DPAD_UP, 2}, {SDL_CONTROLLER_BUTTON_DPAD_DOWN, 3}, {SDL_CONTROLLER_BUTTON_A, 4},
      {SDL_CONTROLLER_BUTTON_Y, 4}, {SDL_CONTROLLER_BUTTON_B, 5}, {SDL_CONTROLLER_BUTTON_X, 5},
      {SDL_CONTROLLER_BUTTON_START, 16}};
  uint32_t held = 0;
  for (size_t i = 0; i < sizeof BUTTONS / sizeof *BUTTONS; i++)
    if (SDL_GameControllerGetButton(pad, BUTTONS[i][0])) held |= 1u << BUTTONS[i][1];
  int x = SDL_GameControllerGetAxis(pad, SDL_CONTROLLER_AXIS_LEFTX);
  int y = SDL_GameControllerGetAxis(pad, SDL_CONTROLLER_AXIS_LEFTY);
  return held | (x < -16000) | (x > 16000) << 1 | (y < -16000) << 2 | (y > 16000) << 3;
}

void plat_input(Input *in) {
  if (headless) {
    const char *keys = getenv("P8_KEYS"), *mouse = getenv("P8_MOUSE"), *typed = getenv("P8_TYPE");
    static int done;
    /* One mask for the whole run, or `frame:mask` steps parted by commas. */
    static int frame;
    frame++;
    in->held = keys && !strchr(keys, ':') ? (uint32_t)strtoul(keys, NULL, 0) : 0;
    for (const char *k = keys; k && strchr(k, ':'); k = strchr(k, ',') ? strchr(k, ',') + 1 : NULL)
      if (atoi(k) <= frame) in->held = (uint32_t)strtoul(strchr(k, ':') + 1, NULL, 0);
    if (mouse) sscanf(mouse, "%d,%d,%d", &in->mouse_x, &in->mouse_y, &in->mouse_buttons);
    if (typed && !done++)
      for (; *typed; typed++) p8_type(*typed);
    /* Files parted by commas, each dropped when the one before is read. */
    static const char *files;
    static int looked;
    if (!looked++) files = getenv("P8_DROP");
    if (files && frame % 10 == 0 && !plat_dropped()) {
      char path[1024];
      const char *end = strchr(files, ',');
      snprintf(path, sizeof path, "%.*s", end ? (int)(end - files) : (int)strlen(files), files);
      drop(path);
      files = end ? end + 1 : NULL;
    }
    return;
  }
  SDL_Event e;
  wheel = 0;
  while (SDL_PollEvent(&e)) {
    if (e.type == SDL_QUIT) exit(0);
    if (e.type == SDL_MOUSEWHEEL) wheel += e.wheel.y;
    if (e.type == SDL_TEXTINPUT && !(e.text.text[0] & 0x80)) p8_type(e.text.text[0]);
    if (e.type == SDL_KEYDOWN && e.key.keysym.sym == SDLK_BACKSPACE) p8_type(8);
    if (e.type == SDL_KEYDOWN && e.key.keysym.sym == SDLK_RETURN) p8_type(13);
    if (e.type == SDL_DROPFILE) {
      drop(e.drop.file);
      SDL_free(e.drop.file);
    }
    if (e.type == SDL_CONTROLLERDEVICEADDED)
      for (int i = 0; i < 2; i++)
        if (!pads[i]) {
          pads[i] = SDL_GameControllerOpen(e.cdevice.which);
          break;
        }
    if (e.type == SDL_CONTROLLERDEVICEREMOVED)
      for (int i = 0; i < 2; i++)
        if (pads[i] && SDL_JoystickInstanceID(SDL_GameControllerGetJoystick(pads[i])) == e.cdevice.which)
          SDL_GameControllerClose(pads[i]), pads[i] = NULL;
  }
  in->held = keyboard();
  int count;
  const Uint8 *state = SDL_GetKeyboardState(&count);
  memset(in->keys, 0, sizeof in->keys);
  for (int k = 0; k < 256 && k < count; k++)
    if (state[k]) in->keys[k / 32] |= 1u << (k % 32);
  /* The second gamepad is the second player. */
  if (pads[0]) in->held |= gamepad(pads[0]);
  if (pads[1]) {
    uint32_t second = gamepad(pads[1]);
    in->held |= (second & 0x3f) << 8 | (second & PAUSE_BUTTON);
  }
  int x, y;
  Uint32 buttons = SDL_GetMouseState(&x, &y);
  float lx, ly;
  SDL_RenderWindowToLogical(renderer, x, y, &lx, &ly);
  in->mouse_x = (int)lx, in->mouse_y = (int)ly;
  in->mouse_buttons = !!(buttons & SDL_BUTTON_LMASK) | !!(buttons & SDL_BUTTON_RMASK) << 1 |
                      !!(buttons & SDL_BUTTON_MMASK) << 2;
  in->wheel = wheel;
}

static void feed(void *unused, Uint8 *stream, int bytes) { p8_mix((int16_t *)stream, bytes / 2); }

int main(int argc, char **argv) {
  char base;
  arguments = argv;
  const char *n = getenv("P8_FRAMES");
  headless = n != NULL;
  frames_left = n ? atoi(n) : 0;
  p8_vm_start(&base + 256);
  if (!headless) {
    if (SDL_Init(SDL_INIT_VIDEO | SDL_INIT_AUDIO | SDL_INIT_GAMECONTROLLER)) p8_fail("%s", SDL_GetError());
    window = SDL_CreateWindow("PICO-8 cart", SDL_WINDOWPOS_CENTERED, SDL_WINDOWPOS_CENTERED, 640, 640,
                              SDL_WINDOW_RESIZABLE | SDL_WINDOW_ALLOW_HIGHDPI);
    renderer = window ? SDL_CreateRenderer(window, -1, 0) : NULL;
    if (!renderer) p8_fail("%s", SDL_GetError());
    SDL_RenderSetLogicalSize(renderer, 128, 128);
    SDL_RenderSetIntegerScale(renderer, SDL_TRUE);
    texture = SDL_CreateTexture(renderer, SDL_PIXELFORMAT_ARGB8888, SDL_TEXTUREACCESS_STREAMING, 128, 128);
    SDL_AudioSpec want = {.freq = RATE, .format = AUDIO_S16SYS, .channels = 1, .samples = 512, .callback = feed};
    audio = SDL_OpenAudioDevice(NULL, 0, &want, NULL, 0);
    if (audio) SDL_PauseAudioDevice(audio, 0);
    SDL_StartTextInput();
    atexit(SDL_Quit);
  }
  p8_run();
  return 0;
}
