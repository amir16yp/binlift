/* The functions that PICO-8 gives a cart, drawing among them. */
#ifndef __wasm__
#include <math.h>
#endif
#include "p8.h"

uint8_t ram[0x10000];

#define DRAW_PAL 0x5f00
#define SCREEN_PAL 0x5f10
#define CLIP 0x5f20
#define COLOR 0x5f25
#define CURSOR 0x5f26
#define CAMERA 0x5f28
#define PATTERN 0x5f31
#define SCREEN 0x6000

#define FN(name) static int64_t lib_##name(Closure *self, int64_t base, int32_t n)
#define A(i) ((i) < n ? S->v[base + (i)] : NIL)
#define HAS(i) ((i) < n && S->v[base + (i)] != NIL)
#define I(i) p8_int(A(i))
#define OPT(i, d) (HAS(i) ? I(i) : (d))
#define NONE return S->top
#define RET(v)          \
  do {                  \
    V r_ = (v);         \
    int64_t f_ = S->top; \
    p8_push(r_);        \
    return f_;          \
  } while (0)

static int32_t F(Closure *self, int64_t base, int32_t n, int i) {
  (void)self;
  int32_t x = 0;
  p8_tonumber(A(i), &x);
  return x;
}
#define X(i) F(self, base, n, i)

/* Addresses are 16 bits, so that 0x8000 and above are not negative. */
static int address(int a, int size) { return (a & 0xffff) + size <= 0x10000 ? a & 0xffff : -1; }

/* ---- drawing ---- */

static int16_t camera(int axis) { return (int16_t)(ram[CAMERA + axis * 2] | ram[CAMERA + axis * 2 + 1] << 8); }

static void screen_set(int x, int y, int c) {
  if (x < ram[CLIP] || y < ram[CLIP + 1] || x >= ram[CLIP + 2] || y >= ram[CLIP + 3]) return;
  uint8_t *b = &ram[SCREEN + y * 64 + x / 2];
  *b = x & 1 ? (*b & 0x0f) | c << 4 : (*b & 0xf0) | c;
}

/* A dot of a shape, at screen coordinates, with the fill pattern. */
static void dot(int x, int y) {
  if (x < 0 || y < 0 || x > 127 || y > 127) return;
  int pattern = ram[PATTERN] | ram[PATTERN + 1] << 8, c = ram[COLOR];
  int other = pattern >> (15 - ((y & 3) * 4 + (x & 3))) & 1;
  if (other && ram[PATTERN + 2]) return;
  screen_set(x, y, ram[DRAW_PAL + (other ? c >> 4 : c & 15)] & 15);
}

/* A dot of a sprite, in the sheet's colour `c`. */
static void sprite_dot(int x, int y, int c) {
  int p = ram[DRAW_PAL + c];
  if (!(p & 16) && x >= 0 && y >= 0 && x < 128 && y < 128) screen_set(x, y, p & 15);
}

static int sheet(int x, int y) {
  if (x < 0 || y < 0 || x > 127 || y > 127) return 0;
  int b = ram[y * 64 + x / 2];
  return x & 1 ? b >> 4 : b & 15;
}

static void span(int x0, int x1, int y) {
  if (x0 < 0) x0 = 0;
  if (x1 > 127) x1 = 127;
  for (int x = x0; x <= x1; x++) dot(x, y);
}

static void color_arg(int64_t base, int32_t n, int i) {
  if (HAS(i)) ram[COLOR] = (uint8_t)I(i);
}

void p8_reset_draw(void) {
  for (int i = 0; i < 16; i++) ram[DRAW_PAL + i] = i | (i ? 0 : 16), ram[SCREEN_PAL + i] = i;
  ram[CLIP] = ram[CLIP + 1] = 0;
  ram[CLIP + 2] = ram[CLIP + 3] = 128;
  memset(&ram[CAMERA], 0, 4);
  memset(&ram[PATTERN], 0, 3);
  ram[CURSOR] = ram[CURSOR + 1] = 0;
  ram[COLOR] = 6;
  ram[0x5f56] = 0x20, ram[0x5f57] = 128;
  ram[0x5f36] = 0, ram[0x5f5c] = ram[0x5f5d] = 0;
}

FN(cls) {
  int c = OPT(0, 0) & 15;
  memset(&ram[SCREEN], c | c << 4, 0x2000);
  ram[CURSOR] = ram[CURSOR + 1] = 0;
  ram[CLIP] = ram[CLIP + 1] = 0;
  ram[CLIP + 2] = ram[CLIP + 3] = 128;
  NONE;
}

FN(pset) {
  color_arg(base, n, 2);
  dot(I(0) - camera(0), I(1) - camera(1));
  NONE;
}
FN(pget) {
  int x = I(0) - camera(0), y = I(1) - camera(1);
  if (x < 0 || y < 0 || x > 127 || y > 127) RET(integer(0));
  int b = ram[SCREEN + y * 64 + x / 2];
  RET(integer(x & 1 ? b >> 4 : b & 15));
}

static void draw_line(int x0, int y0, int x1, int y1) {
  int dx = abs(x1 - x0), dy = -abs(y1 - y0), sx = x0 < x1 ? 1 : -1, sy = y0 < y1 ? 1 : -1, e = dx + dy;
  for (int i = 0; i < 8192; i++) {
    dot(x0, y0);
    if (x0 == x1 && y0 == y1) break;
    int e2 = 2 * e;
    if (e2 >= dy) e += dy, x0 += sx;
    if (e2 <= dx) e += dx, y0 += sy;
  }
}

FN(line) {
  static int lx, ly, have;
  if (n < 2) {
    color_arg(base, n, 0);
    have = 0;
    NONE;
  }
  int x0, y0, x1, y1;
  if (n >= 4) {
    x0 = I(0), y0 = I(1), x1 = I(2), y1 = I(3);
    color_arg(base, n, 4);
  } else {
    x1 = I(0), y1 = I(1);
    color_arg(base, n, 2);
    x0 = have ? lx : x1, y0 = have ? ly : y1;
    if (!have) {
      lx = x1, ly = y1, have = 1;
      NONE;
    }
  }
  lx = x1, ly = y1, have = 1;
  draw_line(x0 - camera(0), y0 - camera(1), x1 - camera(0), y1 - camera(1));
  NONE;
}

static void rectangle(int64_t base, int32_t n, int filled) {
  int x0 = I(0) - camera(0), y0 = I(1) - camera(1), x1 = I(2) - camera(0), y1 = I(3) - camera(1), t;
  color_arg(base, n, 4);
  if (x0 > x1) t = x0, x0 = x1, x1 = t;
  if (y0 > y1) t = y0, y0 = y1, y1 = t;
  for (int y = y0 < 0 ? 0 : y0; y <= (y1 > 127 ? 127 : y1); y++) {
    if (filled || y == y0 || y == y1) span(x0, x1, y);
    else dot(x0, y), dot(x1, y);
  }
}
FN(rect) { rectangle(base, n, 0); NONE; }
FN(rectfill) { rectangle(base, n, 1); NONE; }

static void circle(int cx, int cy, int r, int filled) {
  if (r < 0 || r > 1024) return;
  int x = r, y = 0, e = 1 - r;
  while (y <= x) {
    if (filled) {
      span(cx - x, cx + x, cy + y), span(cx - x, cx + x, cy - y);
      span(cx - y, cx + y, cy + x), span(cx - y, cx + y, cy - x);
    } else {
      dot(cx + x, cy + y), dot(cx - x, cy + y), dot(cx + x, cy - y), dot(cx - x, cy - y);
      dot(cx + y, cy + x), dot(cx - y, cy + x), dot(cx + y, cy - x), dot(cx - y, cy - x);
    }
    y++;
    if (e < 0) e += 2 * y + 1;
    else x--, e += 2 * (y - x) + 1;
  }
}
FN(circ) {
  color_arg(base, n, 3);
  circle(I(0) - camera(0), I(1) - camera(1), OPT(2, 4), 0);
  NONE;
}
FN(circfill) {
  color_arg(base, n, 3);
  circle(I(0) - camera(0), I(1) - camera(1), OPT(2, 4), 1);
  NONE;
}

static void ellipse(int64_t base, int32_t n, int filled) {
  int x0 = I(0) - camera(0), y0 = I(1) - camera(1), x1 = I(2) - camera(0), y1 = I(3) - camera(1), t;
  color_arg(base, n, 4);
  if (x0 > x1) t = x0, x0 = x1, x1 = t;
  if (y0 > y1) t = y0, y0 = y1, y1 = t;
  double cx = (x0 + x1) / 2.0, cy = (y0 + y1) / 2.0, a = (x1 - x0) / 2.0 + 0.25, b = (y1 - y0) / 2.0 + 0.25;
  /* Where each row's left edge is; the right one mirrors it. */
#define EDGE(y) ((int)ceil(cx - a * sqrt(fmax(0, 1 - ((y) - cy) * ((y) - cy) / (b * b)))))
  for (int y = y0; y <= y1 && y - y0 < 1024; y++) {
    int l = EDGE(y), r = (int)floor(2 * cx - l);
    if (filled || y == y0 || y == y1) {
      span(l, r, y);
    } else {
      /* Reach to the narrower neighbour, so that the outline has no gaps. */
      int above = EDGE(y - 1), below = EDGE(y + 1), w = (above > below ? above : below) - l - 1;
      if (w < 0) w = 0;
      span(l, l + w, y), span(r - w, r, y);
    }
  }
#undef EDGE
}
FN(oval) { ellipse(base, n, 0); NONE; }
FN(ovalfill) { ellipse(base, n, 1); NONE; }

static void stretch(int sx, int sy, int sw, int sh, int dx, int dy, int dw, int dh, int flipx, int flipy) {
  if (dw < 0) dx += dw, dw = -dw, flipx = !flipx;
  if (dh < 0) dy += dh, dh = -dh, flipy = !flipy;
  dx -= camera(0), dy -= camera(1);
  for (int y = 0; y < dh && dy + y < 128; y++) {
    if (dy + y < 0) continue;
    int v = (flipy ? dh - 1 - y : y) * sh / dh;
    for (int x = 0; x < dw && dx + x < 128; x++) {
      int u = (flipx ? dw - 1 - x : x) * sw / dw;
      sprite_dot(dx + x, dy + y, sheet(sx + u, sy + v));
    }
  }
}

FN(spr) {
  int s = I(0), w = HAS(3) ? X(3) >> 13 : 8, h = HAS(4) ? X(4) >> 13 : 8;
  if (s >= 0 && s < 256) stretch(s % 16 * 8, s / 16 * 8, w, h, I(1), I(2), w, h, truthy(A(5)), truthy(A(6)));
  NONE;
}
FN(sspr) {
  stretch(I(0), I(1), I(2), I(3), I(4), I(5), OPT(6, I(2)), OPT(7, I(3)), truthy(A(8)), truthy(A(9)));
  NONE;
}
FN(sget) { RET(integer(sheet(I(0), I(1)))); }
FN(sset) {
  int x = I(0), y = I(1), c = OPT(2, ram[COLOR]) & 15;
  if (x >= 0 && y >= 0 && x < 128 && y < 128) {
    uint8_t *b = &ram[y * 64 + x / 2];
    *b = x & 1 ? (*b & 0x0f) | c << 4 : (*b & 0xf0) | c;
  }
  NONE;
}

/* Where the map is and how wide, which a cart may change. In its usual place
 * the lower half shares its bytes with the sheet's; above 0x8000 it is plain. */
static int map_width(void) { return ram[0x5f57] ? ram[0x5f57] : 256; }
static int map_height(void) {
  int base = ram[0x5f56] << 8;
  return (base >= 0x8000 ? 0x10000 - base : 0x2000) / map_width();
}
static uint8_t *cell_at(int x, int y) {
  if (x < 0 || y < 0 || x >= map_width() || y >= map_height()) return NULL;
  int base = ram[0x5f56] << 8, at = y * map_width() + x;
  if (base >= 0x8000) return &ram[base + at];
  at += 0x2000;
  return &ram[at < 0x3000 ? at : at - 0x2000];
}
static int map_shows(int sprite, int layers) {
  return (sprite || (ram[0x5f36] & 8)) && (ram[0x3000 + sprite] & layers) == layers;
}
FN(mget) {
  uint8_t *c = cell_at(I(0), I(1));
  RET(integer(c ? *c : 0));
}
FN(mset) {
  uint8_t *c = cell_at(I(0), I(1));
  if (c) *c = (uint8_t)I(2);
  NONE;
}
FN(map) {
  int cx = I(0), cy = I(1), sx = I(2), sy = I(3), w = OPT(4, map_width()), h = OPT(5, map_height()), layers = I(6);
  /* Only the cells that can reach the screen. */
  int left = (camera(0) - sx) / 8 - 1, top = (camera(1) - sy) / 8 - 1;
  for (int y = top < 0 ? 0 : top; y < h && y < top + 19; y++)
    for (int x = left < 0 ? 0 : left; x < w && x < left + 19; x++) {
      uint8_t *c = cell_at(cx + x, cy + y);
      if (c && map_shows(*c, layers))
        stretch(*c % 16 * 8, *c / 16 * 8, 8, 8, sx + x * 8, sy + y * 8, 8, 8, 0, 0);
    }
  NONE;
}
FN(fget) {
  int f = ram[0x3000 + (I(0) & 255)];
  if (HAS(1)) RET(boolean(f >> (I(1) & 7) & 1));
  RET(integer(f));
}
FN(fset) {
  uint8_t *f = &ram[0x3000 + (I(0) & 255)];
  if (n >= 3) *f = truthy(A(2)) ? *f | 1 << (I(1) & 7) : *f & ~(1 << (I(1) & 7));
  else *f = (uint8_t)I(1);
  NONE;
}

FN(camera) {
  int x = I(0), y = I(1);
  ram[CAMERA] = x, ram[CAMERA + 1] = x >> 8, ram[CAMERA + 2] = y, ram[CAMERA + 3] = y >> 8;
  NONE;
}
FN(clip) {
  int x0 = 0, y0 = 0, x1 = 128, y1 = 128;
  if (n >= 4) {
    x0 = I(0), y0 = I(1), x1 = x0 + I(2), y1 = y0 + I(3);
    if (x0 < 0) x0 = 0;
    if (y0 < 0) y0 = 0;
    if (x1 > 128) x1 = 128;
    if (y1 > 128) y1 = 128;
  }
  ram[CLIP] = x0, ram[CLIP + 1] = y0, ram[CLIP + 2] = x1 < 0 ? 0 : x1, ram[CLIP + 3] = y1 < 0 ? 0 : y1;
  NONE;
}

static void pal_set(int from, int to, int screen) {
  from &= 15;
  if (screen) ram[SCREEN_PAL + from] = to & 0x8f;
  else ram[DRAW_PAL + from] = (ram[DRAW_PAL + from] & 16) | (to & 15);
}
FN(pal) {
  if (n == 0 || (n == 1 && is_num(A(0)))) {
    for (int i = 0; i < 16; i++) {
      if (n == 0 || I(0) == 0) ram[DRAW_PAL + i] = i | (i ? 0 : 16);
      if (n == 0 || I(0) == 1) ram[SCREEN_PAL + i] = i;
    }
  } else if (is_obj(A(0), TABLE)) {
    V k = NIL, v;
    while (p8_next(TAB(A(0)), &k, &v)) pal_set(p8_int(k), p8_int(v), I(1));
  } else {
    pal_set(I(0), I(1), I(2));
  }
  NONE;
}
static void transparent(int c, int t) { ram[DRAW_PAL + (c & 15)] = (ram[DRAW_PAL + (c & 15)] & 15) | (t ? 16 : 0); }
FN(palt) {
  if (n >= 2) transparent(I(0), truthy(A(1)));
  else
    for (int c = 0; c < 16; c++) transparent(c, n == 1 ? I(0) >> (15 - c) & 1 : c == 0);
  NONE;
}
FN(fillp) {
  int32_t p = X(0);
  ram[PATTERN] = p >> 16, ram[PATTERN + 1] = p >> 24, ram[PATTERN + 2] = (p & 0x8000) != 0;
  NONE;
}
FN(color) {
  ram[COLOR] = (uint8_t)OPT(0, 6);
  NONE;
}
FN(cursor) {
  ram[CURSOR] = I(0), ram[CURSOR + 1] = I(1);
  color_arg(base, n, 2);
  NONE;
}

/* ---- text ---- */

/* A font of 3 by 5, a row to each octal digit, for ' ' to '`'. */
static const uint16_t FONT[65] = {
    000000, 022202, 055000, 057575, 037276, 051245, 025253, 024000, 012221, 042224, 005250, 002720, 000024,
    000700, 000002, 011244, 075557, 026227, 071747, 071317, 055711, 074717, 074757, 071111, 075757, 075717,
    002020, 002024, 012421, 007070, 042124, 071202, 025543, 075755, 065656, 034443, 065556, 074647, 074644,
    034553, 055755, 072227, 011152, 055655, 044447, 077555, 065555, 025552, 075744, 025563, 075765, 034216,
    072222, 055557, 055572, 055577, 055255, 055222, 071247, 064446, 044211, 031113, 025000, 000007, 042000,
};
static const uint16_t BRACES[4] = {032423, 022222, 062126, 003600};

static int parameter(int c) { return c >= '0' && c <= '9' ? c - '0' : c >= 'a' && c <= 'z' ? c - 'a' + 10 : 0; }

static int hex_value(const uint8_t *s, int n) {
  int v = 0;
  for (int i = 0; i < n; i++) v = v * 16 + (parameter(s[i]) & 15);
  return v;
}

/* How text is drawn, as the control codes leave it. */
typedef struct {
  int color, background, width, height, tab, margin, delay, outline, around;
  int wide, tall, dotty, pinball, invert, border, solid, custom, underline;
} Style;

/* One character, as a grid of bits at most 8 wide. */
static int glyph_bits(int c, const Style *st, uint8_t rows[8], int *advance) {
  memset(rows, 0, 8);
  if (st->custom) {
    const uint8_t *font = &ram[0x5600];
    *advance = font[c >= 128 ? 1 : 0];
    memcpy(rows, &font[c * 8], 8);
    return font[2] > 8 ? 8 : font[2];
  }
  *advance = c >= 128 ? 8 : 4;
  if (c >= 128) {
    static const uint8_t ICONS[6][5] = {
        {4, 6, 31, 6, 4}, {4, 12, 31, 12, 4}, {4, 14, 31, 4, 4}, {4, 4, 31, 14, 4}, {14, 17, 21, 17, 14}, {17, 10, 4, 10, 17}};
    static const int BUTTONS[6] = {139, 145, 148, 131, 142, 151};
    int icon = -1;
    for (int i = 0; i < 6; i++)
      if (BUTTONS[i] == c) icon = i;
    for (int r = 0; r < 5; r++) rows[r] = icon < 0 ? (r & 1 ? 0x2a : 0x14) : ICONS[icon][r] << 1;
    return 5;
  }
  if (c >= 'a' && c <= 'z') c -= 32;
  int bits = c >= 32 && c <= 96 ? FONT[c - 32] : c >= 123 && c <= 126 ? BRACES[c - 123] : 0;
  for (int r = 0; r < 5; r++)
    for (int k = 0; k < 3; k++)
      if (bits >> (3 * (4 - r) + 2 - k) & 1) rows[r] |= 1 << k;
  return 5;
}

static void pixel(int x, int y, int color) {
  ram[COLOR] = color;
  dot(x, y);
}

/* Draw a character and return how far the next one is. */
static int draw_glyph(int x, int y, const uint8_t rows[8], int height, int advance, const Style *st) {
  int sx = st->wide ? 2 : 1, sy = st->tall ? 2 : 1;
  int w = (st->width >= 0 ? st->width : advance) * sx, h = (st->height >= 0 ? st->height : height + 1) * sy;
  int plain_x = st->pinball || st->dotty, invert = st->invert;
  if (st->background >= 0 || st->solid || invert) {
    int back = invert ? st->color : st->background >= 0 ? st->background : 0;
    int pad = st->border || st->background >= 0 || invert;
    for (int r = pad ? -1 : 0; r < h; r++)
      for (int k = pad ? -1 : 0; k < w; k++) pixel(x + k, y + r, back);
  }
  int ink = invert ? (st->background >= 0 ? st->background : 0) : st->color;
  /* The outline goes under the character, on the sides that are asked for. */
  static const int NEIGHBOUR[8][2] = {{-1, -1}, {0, -1}, {1, -1}, {-1, 0}, {1, 0}, {-1, 1}, {0, 1}, {1, 1}};
  for (int pass = st->outline >= 0 ? 0 : 1; pass < 2; pass++)
    for (int r = 0; r < 8; r++)
      for (int k = 0; k < 8; k++) {
        if (!(rows[r] >> k & 1)) continue;
        for (int b = 0; b < sy; b++)
          for (int a = 0; a < sx; a++) {
            if ((plain_x && a) || (st->dotty && b)) continue;
            int px = x + k * sx + a, py = y + r * sy + b;
            if (pass) pixel(px, py, ink);
            else
              for (int d = 0; d < 8; d++)
                if (st->around >> d & 1) pixel(px + NEIGHBOUR[d][0], py + NEIGHBOUR[d][1], st->outline);
          }
      }
  if (st->underline)
    for (int k = 0; k < w; k++) pixel(x + k, y + h - 1, ink);
  return w;
}

static void audio_code(const uint8_t *s, int *at, int len);

/* Draw a string at screen coordinates, and return where it ends. */
static int draw_text(const Str *str, int x, int *y) {
  const uint8_t *s = (const uint8_t *)str->s;
  int len = str->len, home_x = x, home_y = *y, right = x;
  uint8_t saved = ram[COLOR];
  Style st = {.color = saved, .background = -1, .width = -1, .height = -1, .tab = 16, .margin = 128, .outline = -1};
  int line = 6;
  for (int i = 0; i < len; i++) {
    int c = s[i], next = i + 1 < len ? s[i + 1] : 0, repeat = 1;
    if (c == 0) break;
    if (c == 1) {
      repeat = parameter(next);
      i += 2;
      c = i < len ? s[i] : ' ';
    }
    if (c == 2) { st.background = parameter(next) & 15; i++; continue; }
    if (c == 3) { x += parameter(next) - 16; i++; continue; }
    if (c == 4) { *y += parameter(next) - 16; i++; continue; }
    if (c == 5) { x += parameter(next) - 16; i++; if (i + 1 < len) *y += parameter(s[++i]) - 16; continue; }
    if (c == 7) { i++; audio_code(s, &i, len); i--; continue; }
    if (c == 8) { x -= 4; continue; }
    if (c == 9) { x = (x / st.tab + 1) * st.tab; continue; }
    if (c == 10) { x = home_x, *y += line * (st.tall ? 2 : 1); line = st.height >= 0 ? st.height : st.custom ? ram[0x5602] : 6; continue; }
    if (c == 11) { i += 2; continue; } /* decoration: skipped */
    if (c == 12) { st.color = parameter(next) & 15; saved = st.color; i++; continue; }
    if (c == 13) { x = home_x; continue; }
    if (c == 14) { st.custom = 1; line = ram[0x5602]; continue; }
    if (c == 15) { st.custom = 0; line = 6; continue; }
    if (c == 6) {
      i++;
      if (i >= len) break;
      int command = s[i], on = 1;
      if (command == '-' && i + 1 < len) on = 0, command = s[++i];
      int p = i + 1 < len ? parameter(s[i + 1]) : 0;
      if (command >= '1' && command <= '9') {
        for (int f = 0; f < 1 << (command - '1'); f++) p8_frame();
        continue;
      }
      switch (command) {
        case 'w': st.wide = on; break;
        case 't': st.tall = on; if (on && line < 12) line = 6; break;
        case '=': st.dotty = on; break;
        case 'p': st.pinball = st.wide = st.tall = st.dotty = on; break;
        case 'i': st.invert = on; break;
        case 'b': st.border = on; break;
        case '#': st.solid = on; break;
        case 'u': st.underline = on; break;
        case 'g': x = home_x, *y = home_y; break;
        case 'h': home_x = x, home_y = *y; break;
        case 'c':
          i++;
          memset(&ram[SCREEN], (p & 15) * 17, 0x2000);
          x = home_x = 0, *y = home_y = 0;
          break;
        case 'd': i++; st.delay = p; break;
        case 's': i++; st.tab = p ? p * 4 : 16; break;
        case 'r': i++; st.margin = p * 4; break;
        case 'x': i++; st.width = p; break;
        case 'y': i++; st.height = p; line = p; break;
        case 'j':
          x = p * 4 - camera(0), *y = (i + 2 < len ? parameter(s[i + 2]) : 0) * 4 - camera(1);
          i += 2;
          break;
        case 'o':
          if (!on || p > 15) st.outline = -1;
          else {
            st.outline = p;
            st.around = i + 3 < len ? hex_value(&s[i + 2], 2) : 0xff;
          }
          i += on ? 3 : 0;
          break;
        case '.':
        case ':': {
          /* A character given in the string: 8 bytes, or 16 hex digits. */
          uint8_t rows[8] = {0};
          int n = command == '.' ? 8 : 16;
          if (i + n >= len) { i = len; break; }
          for (int r = 0; r < 8; r++) rows[r] = command == '.' ? s[i + 1 + r] : hex_value(&s[i + 1 + r * 2], 2);
          x += draw_glyph(x, *y, rows, 8, 8, &st);
          if (x > right) right = x;
          i += n;
          break;
        }
        case '@':
        case '!': {
          if (i + 4 >= len) { i = len; break; }
          int to = hex_value(&s[i + 1], 4), from = i + 5, count = len - from;
          if (command == '@') {
            if (i + 8 >= len) { i = len; break; }
            count = hex_value(&s[i + 5], 4), from = i + 9;
            if (count > len - from) count = len - from;
          }
          if (count > 0 && to + count <= 0x10000) memcpy(&ram[to], &s[from], count);
          i = from + count - 1;
          break;
        }
      }
      continue;
    }
    if (c < 32) continue;
    while (repeat-- > 0) {
      uint8_t rows[8];
      int advance, height = glyph_bits(c, &st, rows, &advance);
      if (x + advance > st.margin && st.margin < 128) x = home_x, *y += line;
      int ox = st.custom ? (int8_t)ram[0x5603] : 0, oy = st.custom ? (int8_t)ram[0x5604] : 0;
      x += draw_glyph(x + ox, *y + oy, rows, height, advance, &st);
      if (x > right) right = x;
      for (int f = 0; f < st.delay; f++) p8_frame();
    }
  }
  ram[COLOR] = saved;
  return right;
}

/* The sounds that \a makes: a number plays that effect, and notes written out
 * are put in the last effect and played from there. */
static void audio_code(const uint8_t *s, int *at, int len) {
  int i = *at;
  if (i < len && s[i] >= '0' && s[i] <= '9') {
    int n = 0;
    while (i < len && s[i] >= '0' && s[i] <= '9') n = n * 10 + s[i++] - '0';
    p8_sfx(n, -1, 0, 32);
    *at = i;
    return;
  }
  uint8_t *sfx = &ram[0x3200 + 63 * 68];
  memset(sfx, 0, 68);
  sfx[65] = 1;
  int note = 0, length = 1, wave = 5, volume = 5, effect = 0, octave = 2;
  static const int SEMITONE[7] = {9, 11, 0, 2, 4, 5, 7};
  while (i < len && s[i] && s[i] != ' ') {
    int c = s[i++], p = i < len ? parameter(s[i]) : 0, pitch = -1;
    if (c == 's') sfx[65] = p ? p : 1, i++;
    else if (c == 'l') length = p ? p : 1, i++;
    else if (c == 'i') wave = p & 7, i++;
    else if (c == 'v') volume = p & 7, i++;
    else if (c == 'x') effect = p & 7, i++;
    else if (c == '.') pitch = 0;
    else if (c >= 'a' && c <= 'g') {
      int semi = SEMITONE[c - 'a'];
      if (i < len && s[i] == '#') semi++, i++;
      if (i < len && s[i] == '-') semi--, i++;
      if (i < len && s[i] >= '0' && s[i] <= '5') octave = s[i++] - '0';
      pitch = semi + octave * 12;
    }
    if (pitch >= 0)
      for (int k = 0; k < length && note < 32; k++, note++) {
        int v = (pitch & 63) | wave << 6 | (c == '.' ? 0 : volume) << 9 | effect << 12;
        sfx[note * 2] = v, sfx[note * 2 + 1] = v >> 8;
      }
  }
  *at = i;
  if (note) p8_sfx(63, -1, 0, note);
}

void p8_draw_text(const char *s, int x, int y, int color) {
  ram[COLOR] = color;
  V v = p8_cstring(s);
  draw_text(STR(v), x, &y);
}

void p8_fill(int x0, int y0, int x1, int y1, int color) {
  ram[COLOR] = color;
  for (int y = y0; y <= y1; y++) span(x0, x1, y);
}

FN(print) {
  V s = n ? p8_tostring(A(0)) : p8_cstring("");
  if (n >= 3) {
    color_arg(base, n, 3);
    int y = I(2) - camera(1);
    int end = draw_text(STR(s), I(1) - camera(0), &y);
    RET(integer(end + camera(0)));
  }
  color_arg(base, n, 1);
  int y = ram[CURSOR + 1];
  int end = draw_text(STR(s), ram[CURSOR], &y);
  y += 6;
  if (y > 122) {
    int up = y - 122 > 128 ? 128 : y - 122;
    memmove(&ram[SCREEN], &ram[SCREEN + up * 64], (128 - up) * 64);
    memset(&ram[SCREEN + (128 - up) * 64], 0, up * 64);
    y = 122;
  }
  ram[CURSOR + 1] = y;
  RET(integer(end));
}

/* A line that takes its colours from the map. */
FN(tline) {
  static int shift = 13;
  if (n == 1) {
    shift = I(0) & 31;
    NONE;
  }
  int x0 = I(0) - camera(0), y0 = I(1) - camera(1), x1 = I(2) - camera(0), y1 = I(3) - camera(1);
  uint32_t mx = X(4), my = X(5), mdx = HAS(6) ? X(6) : 1 << 13, mdy = X(7);
  int layers = I(8);
  int steps = abs(x1 - x0) > abs(y1 - y0) ? abs(x1 - x0) : abs(y1 - y0);
  if (steps > 1024) steps = 1024;
  int wide = ram[0x5f38] * 8, high = ram[0x5f39] * 8;
  for (int i = 0; i <= steps; i++, mx += mdx, my += mdy) {
    int x = steps ? x0 + (x1 - x0) * i / steps : x0, y = steps ? y0 + (y1 - y0) * i / steps : y0;
    int u = (int32_t)mx >> shift, v = (int32_t)my >> shift;
    if (wide) u = (u & (wide - 1)) + ram[0x5f3a] * 8;
    if (high) v = (v & (high - 1)) + ram[0x5f3b] * 8;
    if (u < 0 || v < 0) continue;
    uint8_t *c = cell_at(u / 8, v / 8);
    if (c && map_shows(*c, layers))
      sprite_dot(x, y, sheet(*c % 16 * 8 + u % 8, *c / 16 * 8 + v % 8));
  }
  NONE;
}

/* ---- input, sound and the machine ---- */

static const char *text_of(V v) { return STR(p8_tostring(v))->s; }

/* Channel 0x800 is a file dropped on the window; no other is connected. */
FN(serial) {
  int len = I(2) & 0xffff, to = address(I(1), len);
  if (I(0) != 0x800 || to < 0) RET(integer(0));
  RET(integer(plat_take(&ram[to], len)));
}

FN(btn) {
  uint32_t b = p8_buttons(0);
  if (!n) RET(integer(b));
  RET(boolean(b >> ((I(0) & 7) + 8 * (I(1) & 1)) & 1));
}
FN(btnp) {
  uint32_t b = p8_buttons(1);
  if (!n) RET(integer(b));
  RET(boolean(b >> ((I(0) & 7) + 8 * (I(1) & 1)) & 1));
}
FN(sfx) {
  p8_sfx(I(0), OPT(1, -1), I(2), OPT(3, 32));
  NONE;
}
FN(music) {
  p8_music(I(0), I(1), I(2));
  NONE;
}
FN(flip) {
  p8_frame();
  NONE;
}
FN(set_fps) {
  p8_set_fps(I(0));
  NONE;
}

static uint32_t read_ram(int a, int size) {
  uint32_t v = 0;
  a = address(a, size);
  if (a >= 0)
    for (int i = size - 1; i >= 0; i--) v = v << 8 | ram[a + i];
  return v;
}
static void write_ram(int a, int size, uint32_t v) {
  a = address(a, size);
  if (a >= 0)
    for (int i = 0; i < size; i++) ram[a + i] = v >> (8 * i);
}
V p8_peek1(V a) { return integer(read_ram(p8_int(a), 1)); }
V p8_peek2(V a) { return integer((int16_t)read_ram(p8_int(a), 2)); }
V p8_peek4(V a) { return num((int32_t)read_ram(p8_int(a), 4)); }

#define PEEK(name, get)                                       \
  FN(name) {                                                  \
    int a = I(0), count = OPT(1, 1);                          \
    int64_t from = S->top;                                    \
    for (int i = 0; i < count && i < 8192; i++) p8_push(get); \
    return from;                                              \
  }
PEEK(peek, p8_peek1(integer(a + i)))
PEEK(peek2, p8_peek2(integer(a + i * 2)))
PEEK(peek4, p8_peek4(integer(a + i * 4)))
FN(poke) {
  for (int i = 1; i < n || i == 1; i++) write_ram(I(0) + i - 1, 1, I(i));
  NONE;
}
FN(poke2) {
  for (int i = 1; i < n || i == 1; i++) write_ram(I(0) + (i - 1) * 2, 2, X(i) >> 16);
  NONE;
}
FN(poke4) {
  for (int i = 1; i < n || i == 1; i++) write_ram(I(0) + (i - 1) * 4, 4, X(i));
  NONE;
}
FN(memcpy) {
  int len = I(2) & 0xffff, to = address(I(0), len), from = address(I(1), len);
  if (len > 0 && to >= 0 && from >= 0) memmove(&ram[to], &ram[from], len);
  NONE;
}
FN(memset) {
  int len = I(2) & 0xffff, to = address(I(0), len);
  if (len > 0 && to >= 0) memset(&ram[to], I(1), len);
  NONE;
}


/* Copy from a cart's data, this one's or the one of that name. */
FN(reload) {
  static uint8_t rom[0x4300];
  int to = I(0), from = I(1), len = OPT(2, 0x4300);
  if (!p8_rom_of(HAS(3) ? text_of(A(3)) : NULL, rom)) NONE;
  if (len > 0 && address(to, len) >= 0 && from >= 0 && from + len <= 0x4300) memcpy(&ram[address(to, len)], &rom[from], len);
  NONE;
}
/* Write memory into a cart's data, which is kept from then on. */
FN(cstore) {
  static uint8_t rom[0x4300];
  int to = I(0), from = I(1), len = OPT(2, 0x4300);
  const char *name = HAS(3) ? text_of(A(3)) : NULL;
  if (!p8_rom_of(name, rom)) NONE;
  if (len > 0 && address(from, len) >= 0 && to >= 0 && to + len <= 0x4300) {
    memcpy(&rom[to], &ram[address(from, len)], len);
    p8_store(name, rom);
  }
  NONE;
}
FN(load) {
  const char *name = text_of(A(0));
  RET(boolean(p8_load_cart(name, HAS(1) ? text_of(A(1)) : "", HAS(2) ? text_of(A(2)) : "")));
}
FN(run) {
  p8_reset_cart();
  NONE;
}
FN(menuitem) {
  p8_menuitem(I(0), HAS(1) ? p8_tostring(A(1)) : NIL, A(2));
  NONE;
}
FN(extcmd) {
  const char *c = text_of(A(0));
  if (!strcmp(c, "reset")) p8_reset_cart();
  if (!strcmp(c, "pause")) p8_open_menu();
  if (!strcmp(c, "shutdown")) p8_quit();
  NONE;
}

FN(cartdata) {
  V s = p8_tostring(A(0));
  p8_cartdata(STR(s)->s);
  RET(TRUE_V);
}
FN(dget) { RET(p8_peek4(integer(0x5e00 + (I(0) & 63) * 4))); }
FN(dset) {
  write_ram(0x5e00 + (I(0) & 63) * 4, 4, X(1));
  p8_save();
  NONE;
}

FN(stat) {
  int w = I(0);
  const Input *in = p8_input();
  if (w == 6) RET(p8_cstring(p8_param()));
  if (w == 7 || w == 8) RET(integer(p8_fps()));
  if ((w >= 16 && w <= 26) || (w >= 46 && w <= 56)) RET(integer(p8_sound_stat(w)));
  if (w == 30) RET(boolean(p8_key_waiting()));
  if (w == 31) {
    char c = (char)p8_key();
    RET(p8_string(&c, c != 0));
  }
  if (w == 32) RET(integer(in->mouse_x));
  if (w == 33) RET(integer(in->mouse_y));
  if (w == 34) RET(integer(in->mouse_buttons));
  if (w == 36) RET(integer(in->wheel));
  if (w == 4) RET(p8_cstring(plat_clipboard()));
  if (w == 28) {
    int k = I(1) & 255;
    RET(boolean(in->keys[k / 32] >> (k % 32) & 1));
  }
  if (w == 120) RET(boolean(plat_dropped()));
  RET(integer(0));
}
FN(time) { RET(num((int32_t)(uint32_t)(int64_t)(p8_time() * 65536.0))); }

/* ---- numbers ---- */

static V number(double d) { return num((int32_t)(uint32_t)(int64_t)floor(d * 65536.0)); }
FN(flr) { RET(num(X(0) & ~0xffff)); }
FN(ceil) { RET(num((int32_t)(((uint32_t)X(0) + 0xffff) & ~0xffffu))); }
FN(abs) {
  int32_t x = X(0);
  RET(num(x == INT32_MIN ? INT32_MAX : x < 0 ? -x : x));
}
FN(min) { RET(num(X(0) < X(1) ? X(0) : X(1))); }
FN(max) { RET(num(X(0) > X(1) ? X(0) : X(1))); }
FN(mid) {
  int32_t a = X(0), b = X(1), c = X(2), t;
  if (a > b) t = a, a = b, b = t;
  RET(num(c < a ? a : c > b ? b : c));
}
FN(sgn) { RET(integer(X(0) < 0 ? -1 : 1)); }
FN(sqrt) { RET(X(0) > 0 ? number(sqrt(X(0) / 65536.0)) : integer(0)); }
#define TURN 6.283185307179586
/* Angles are in turns, and sin is upside down, as the screen is. */
FN(sin) { RET(number(round(-sin(X(0) / 65536.0 * TURN) * 65536.0) / 65536.0)); }
FN(cos) { RET(number(round(cos(X(0) / 65536.0 * TURN) * 65536.0) / 65536.0)); }
FN(atan2) {
  double dx = X(0), dy = X(1);
  if (dx == 0 && dy == 0) RET(number(0.25));
  double a = atan2(-dy, dx) / TURN;
  RET(number(a < 0 ? a + 1 : a));
}

static uint64_t seed = 0x2545f4914f6cdd1dull;
static uint32_t random32(void) {
  seed ^= seed << 13, seed ^= seed >> 7, seed ^= seed << 17;
  return (uint32_t)(seed >> 16);
}
FN(rnd) {
  if (is_obj(A(0), TABLE)) {
    uint32_t len = p8_length(TAB(A(0)));
    RET(len ? p8_rawget(A(0), integer(1 + random32() % len)) : NIL);
  }
  uint32_t limit = HAS(0) ? (uint32_t)X(0) : 0x10000;
  RET(num(limit ? (int32_t)(random32() % limit) : 0));
}
FN(srand) {
  seed = 0x2545f4914f6cdd1dull ^ (uint64_t)(uint32_t)X(0) * 0x9e3779b97f4a7c15ull;
  if (!seed) seed = 1;
  NONE;
}

#define OPERATOR(name) \
  FN(name) { RET(p8_##name(A(0), A(1))); }
V p8_band(V, V), p8_bor(V, V), p8_bxor(V, V), p8_shl(V, V), p8_shr(V, V), p8_lshr(V, V), p8_rotl(V, V),
    p8_rotr(V, V), p8_bnot(V);
OPERATOR(band)
OPERATOR(bor)
OPERATOR(bxor)
OPERATOR(shl)
OPERATOR(shr)
OPERATOR(lshr)
OPERATOR(rotl)
OPERATOR(rotr)
FN(bnot) { RET(p8_bnot(A(0))); }

/* ---- tables ---- */

FN(add) {
  if (!is_obj(A(0), TABLE)) NONE;
  uint32_t len = p8_length(TAB(A(0)));
  if (n >= 3) {
    int at = I(2);
    for (int i = len; i >= at && i >= 1; i--) p8_rawset(A(0), integer(i + 1), p8_rawget(A(0), integer(i)));
    p8_rawset(A(0), integer(at), A(1));
  } else {
    p8_rawset(A(0), integer(len + 1), A(1));
  }
  RET(A(1));
}
static V remove_at(V t, int at) {
  int len = p8_length(TAB(t));
  V v = p8_rawget(t, integer(at));
  for (int i = at; i < len; i++) p8_rawset(t, integer(i), p8_rawget(t, integer(i + 1)));
  p8_rawset(t, integer(len), NIL);
  return v;
}
FN(del) {
  if (!is_obj(A(0), TABLE)) NONE;
  int len = p8_length(TAB(A(0)));
  for (int i = 1; i <= len; i++)
    if (p8_rawget(A(0), integer(i)) == A(1)) RET(remove_at(A(0), i));
  NONE;
}
FN(deli) {
  if (!is_obj(A(0), TABLE)) NONE;
  int len = p8_length(TAB(A(0))), at = OPT(1, len);
  if (at < 1 || at > len) NONE;
  RET(remove_at(A(0), at));
}
FN(count) {
  if (!is_obj(A(0), TABLE)) RET(integer(0));
  int len = p8_length(TAB(A(0))), found = 0;
  if (n < 2) RET(integer(len));
  for (int i = 1; i <= len; i++) found += p8_rawget(A(0), integer(i)) == A(1);
  RET(integer(found));
}

/* A function that keeps state in its upvalues. */
static V builtin(Code code, int count) { return p8_closure(code, count); }

/* The values of all(): it stays in place when the one it gave is deleted. */
static int64_t all_next(Closure *self, int64_t base, int32_t n) {
  V t = self->up[0];
  int i = p8_int(self->up[1]);
  if (i == 0 || p8_rawget(t, integer(i)) == self->up[2]) i++;
  int len = p8_length(TAB(t));
  while (i <= len && !p8_rawget(t, integer(i))) i++;
  self->up[1] = integer(i);
  self->up[2] = i <= len ? p8_rawget(t, integer(i)) : NIL;
  RET(self->up[2]);
}
static int64_t nothing(Closure *self, int64_t base, int32_t n) { NONE; }
FN(all) {
  if (!is_obj(A(0), TABLE)) RET(builtin(nothing, 0));
  V f = builtin(all_next, 3);
  FUN(f)->up[0] = A(0);
  FUN(f)->up[1] = integer(0);
  RET(f);
}
FN(foreach) {
  if (!is_obj(A(0), TABLE)) NONE;
  V t = A(0), f = A(1), last = NIL;
  for (int i = 1; i <= (int)p8_length(TAB(t)); i++) {
    V v = p8_rawget(t, integer(i));
    if (!v) continue;
    last = v;
    p8_call1(f, last, NIL);
    if (p8_rawget(t, integer(i)) != last) i--;
  }
  NONE;
}
FN(next) {
  if (!is_obj(A(0), TABLE)) NONE;
  V k = A(1), v;
  if (!p8_next(TAB(A(0)), &k, &v)) RET(NIL);
  int64_t from = S->top;
  p8_push(k), p8_push(v);
  return from;
}
FN(pairs) {
  int64_t from = S->top;
  V t = A(0);
  p8_push(builtin(is_obj(t, TABLE) ? lib_next : nothing, 0));
  p8_push(t);
  p8_push(NIL);
  return from;
}
static int64_t ipairs_next(Closure *self, int64_t base, int32_t n) {
  int i = p8_int(A(1)) + 1;
  V v = p8_index(A(0), integer(i));
  if (!v) RET(NIL);
  int64_t from = S->top;
  p8_push(integer(i)), p8_push(v);
  return from;
}
FN(ipairs) {
  int64_t from = S->top;
  V t = A(0);
  p8_push(builtin(ipairs_next, 0));
  p8_push(t);
  p8_push(integer(0));
  return from;
}
FN(setmetatable) {
  if (is_obj(A(0), TABLE)) TAB(A(0))->meta = is_obj(A(1), TABLE) ? TAB(A(1)) : NULL;
  RET(A(0));
}
FN(getmetatable) {
  if (!is_obj(A(0), TABLE) || !TAB(A(0))->meta) RET(NIL);
  V hidden = p8_meta(A(0), "__metatable");
  RET(hidden ? hidden : OBJ(TAB(A(0))->meta));
}
FN(rawget) { RET(is_obj(A(0), TABLE) ? p8_rawget(A(0), A(1)) : NIL); }
FN(rawset) {
  p8_rawset(A(0), A(1), A(2));
  RET(A(0));
}
FN(rawlen) { RET(integer(is_obj(A(0), TABLE) ? p8_length(TAB(A(0))) : is_obj(A(0), STRING) ? STR(A(0))->len : 0)); }
FN(rawequal) { RET(boolean(A(0) == A(1))); }
FN(unpack) {
  V t = A(0);
  if (!is_obj(t, TABLE)) NONE;
  int i = OPT(1, 1), j = OPT(2, (int)p8_length(TAB(t)));
  int64_t from = S->top;
  for (; i <= j; i++) p8_push(p8_rawget(t, integer(i)));
  return from;
}
FN(pack) {
  V t = p8_table();
  for (int i = 0; i < n; i++) p8_rawset(t, integer(i + 1), A(i));
  p8_rawset(t, p8_cstring("n"), integer(n));
  RET(t);
}
FN(select) {
  int64_t from = S->top;
  if (is_obj(A(0), STRING)) RET(integer(n - 1));
  int i = I(0);
  if (i < 0) i += n;
  for (i = i < 1 ? 1 : i; i < n; i++) p8_push(S->v[base + i]);
  return from;
}

/* ---- strings ---- */

FN(type) {
  if (!n) NONE;
  V v = A(0);
  RET(p8_cstring(!v ? "nil" : is_num(v) ? "number" : v == TRUE_V || v == FALSE_V ? "boolean"
                 : is_obj(v, STRING) ? "string" : is_obj(v, TABLE) ? "table" : is_obj(v, FUNCTION) ? "function" : "thread"));
}
FN(tostr) {
  if (!n) RET(p8_cstring(""));
  int flags = A(1) == TRUE_V ? 1 : I(1);
  char b[32];
  if (is_num(A(0)) && (flags & 1)) {
    uint32_t x = fix(A(0));
    if (flags & 2) snprintf(b, sizeof b, "0x%08x", x);
    else snprintf(b, sizeof b, "0x%04x.%04x", x >> 16, x & 0xffff);
    RET(p8_cstring(b));
  }
  if (is_num(A(0)) && (flags & 2)) {
    snprintf(b, sizeof b, "%d", fix(A(0)));
    RET(p8_cstring(b));
  }
  RET(p8_tostring(A(0)));
}
FN(tonum) {
  int32_t x;
  if (p8_tonumber(A(0), &x)) RET(num(x));
  if (A(0) == TRUE_V || A(0) == FALSE_V) RET(integer(A(0) == TRUE_V));
  NONE;
}
FN(sub) {
  if (!HAS(0)) NONE;
  V s = p8_tostring(A(0));
  int len = STR(s)->len, i = OPT(1, 1), j = n >= 3 && !is_num(A(2)) && HAS(2) ? i : OPT(2, len);
  if (i < 0) i += len + 1;
  if (j < 0) j += len + 1;
  if (i < 1) i = 1;
  if (j > len) j = len;
  RET(i <= j ? p8_string(STR(s)->s + i - 1, j - i + 1) : p8_cstring(""));
}
FN(chr) {
  char b[256];
  int count = n > 256 ? 256 : n;
  for (int i = 0; i < count; i++) b[i] = (char)I(i);
  RET(p8_string(b, count));
}
FN(ord) {
  if (!is_obj(A(0), STRING)) NONE;
  V s = A(0);
  int i = OPT(1, 1), count = OPT(2, 1);
  int64_t from = S->top;
  for (; count > 0 && i >= 1 && i <= (int)STR(s)->len; i++, count--) p8_push(integer((uint8_t)STR(s)->s[i - 1]));
  return from;
}
FN(split) {
  if (!HAS(0)) NONE;
  V s = p8_tostring(A(0)), t = p8_table();
  int len = STR(s)->len, every = is_num(A(1)) ? I(1) : 0, convert = !HAS(2) || truthy(A(2));
  const char *sep = is_obj(A(1), STRING) ? STR(A(1))->s : ",";
  int width = is_obj(A(1), STRING) ? STR(A(1))->len : 1, count = 0;
  if (every < 1 && is_num(A(1))) every = 1;
  if (!width) every = 1;
  for (int start = 0; start <= len;) {
    int end = start;
    if (every) end = start + every < len ? start + every : len;
    else
      while (end < len && !(end + width <= len && !memcmp(STR(s)->s + end, sep, width))) end++;
    V piece = p8_string(STR(s)->s + start, end - start);
    int32_t x;
    if (convert && p8_tonumber(piece, &x)) piece = num(x);
    p8_rawset(t, integer(++count), piece);
    if (end >= len) break;
    start = every ? end : end + width;
  }
  RET(t);
}

/* ---- coroutines ---- */

static V thread_arg(int64_t base, int32_t n) {
  if (!is_obj(A(0), THREAD)) p8_fail("not a coroutine");
  return A(0);
}
FN(cocreate) { RET(p8_cocreate(A(0))); }
FN(coresume) { return p8_resume(thread_arg(base, n), base, n); }
FN(costatus) { RET(p8_cstring(p8_costatus(thread_arg(base, n)))); }
FN(yield) { return p8_yield(base, n); }

FN(printh) {
  V s = p8_tostring(A(0));
  /* "@clip" is the clipboard; other files are not written. */
  if (!HAS(1)) plat_print(STR(s)->s, STR(s)->len);
  else if (!strcmp(text_of(A(1)), "@clip")) plat_copy(STR(s)->s, STR(s)->len);
  NONE;
}
FN(assert) {
  if (!truthy(A(0))) {
    V s = p8_tostring(HAS(1) ? A(1) : p8_cstring("assertion failed"));
    p8_fail("%s", STR(s)->s);
  }
  RET(A(0));
}
FN(stop) {
  if (HAS(0)) lib_printh(self, base, n);
  p8_quit();
  NONE;
}
FN(ignore) { NONE; }

#define E(name) {#name, lib_##name}
static const struct { const char *name; Code code; } LIBRARY[] = {
    E(cls), E(pset), E(pget), E(line), E(rect), E(rectfill), E(circ), E(circfill), E(oval), E(ovalfill), E(spr),
    E(sspr), E(sget), E(sset), E(mget), E(mset), E(map), {"mapdraw", lib_map}, E(fget), E(fset), E(camera),
    E(clip), E(pal), E(palt), E(fillp), E(color), E(cursor), E(print), E(btn), E(btnp), E(sfx), E(music),
    E(flip), {"_set_fps", lib_set_fps}, E(peek), E(peek2), E(peek4), E(poke), E(poke2), E(poke4), E(memcpy),
    E(memset), E(reload), E(cartdata), E(dget), E(dset), E(stat), E(time), {"t", lib_time}, E(flr), E(ceil),
    E(abs), E(min), E(max), E(mid), E(sgn), E(sqrt), E(sin), E(cos), E(atan2), E(rnd), E(srand), E(band), E(bor),
    E(bxor), E(bnot), E(shl), E(shr), E(lshr), E(rotl), E(rotr), E(add), E(del), E(deli), E(count), E(all),
    E(foreach), E(next), E(pairs), E(ipairs), E(setmetatable), E(getmetatable), E(rawget), E(rawset), E(rawlen),
    E(rawequal), E(unpack), E(pack), E(select), E(type), E(tostr), {"tostring", lib_tostr}, E(tonum), E(sub),
    E(chr), E(ord), E(split), E(cocreate), E(coresume), E(costatus), E(yield), E(printh), E(assert), E(stop),
    E(serial), E(menuitem), E(extcmd), E(cstore), E(load), E(run), E(tline), {"holdframe", lib_ignore},
};

void p8_library(void) {
  /* Where no local has the name, _ENV is the table of globals. */
  p8_rawset(OBJ(globals), p8_cstring("_ENV"), OBJ(globals));
  for (size_t i = 0; i < sizeof LIBRARY / sizeof *LIBRARY; i++)
    p8_rawset(OBJ(globals), p8_cstring(LIBRARY[i].name), builtin(LIBRARY[i].code, 0));
  /* The button glyphs are the numbers of their buttons. */
  static const uint8_t BUTTONS[6] = {139, 145, 148, 131, 142, 151};
  for (int i = 0; i < 6; i++) p8_rawset(OBJ(globals), p8_string((const char *)&BUTTONS[i], 1), integer(i));
}
