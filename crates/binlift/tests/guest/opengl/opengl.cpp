// Draws a grid of small pictures with OpenGL 1.3, each with something else of it,
// and writes the grid to picture.bin and what it was told to report.txt. The same
// program runs on Windows and recompiled, and the files should agree.
typedef unsigned U;
typedef unsigned char B;
typedef unsigned short W;
#define SC __stdcall
#define IMPORT extern "C" __declspec(dllimport)

extern "C" {
int _fltused;
void *__cdecl memset(void *p, int v, U n) { for (volatile B *b = (B *)p; n--;) *b++ = (B)v; return p; }
void *__cdecl memcpy(void *p, const void *q, U n) { volatile B *b = (B *)p; const B *c = (const B *)q; while (n--) *b++ = *c++; return p; }
}
IMPORT void SC ExitProcess(U);
IMPORT void SC Sleep(U);
IMPORT void *SC GetModuleHandleA(const char *);
IMPORT void *SC LoadLibraryA(const char *);
IMPORT void *SC GetProcAddress(void *, const char *);
IMPORT void *SC CreateFileA(const char *, U, U, void *, U, U, void *);
IMPORT int SC WriteFile(void *, const void *, U, U *, void *);
IMPORT int SC CloseHandle(void *);
IMPORT W SC RegisterClassA(const void *);
IMPORT void *SC CreateWindowExA(U, const char *, const char *, U, int, int, int, int, void *, void *, void *, void *);
IMPORT long SC DefWindowProcA(void *, U, U, long);
IMPORT int SC PeekMessageA(void *, void *, U, U, U);
IMPORT long SC DispatchMessageA(const void *);
IMPORT void *SC GetDC(void *);
IMPORT int SC ChoosePixelFormat(void *, const void *);
IMPORT int SC SetPixelFormat(void *, int, const void *);
IMPORT int SC DescribePixelFormat(void *, int, U, void *);
IMPORT int SC SwapBuffers(void *);

// The functions come by name, as games get them.
#define FUNCTIONS(F) \
  F(void *, wglCreateContext, (void *)) F(int, wglMakeCurrent, (void *, void *)) F(void *, wglGetProcAddress, (const char *)) \
  F(void, glEnable, (U)) F(void, glDisable, (U)) F(void, glViewport, (int, int, int, int)) F(void, glScissor, (int, int, int, int)) \
  F(void, glClear, (U)) F(void, glClearColor, (float, float, float, float)) F(void, glClearDepth, (double)) F(void, glClearStencil, (int)) \
  F(void, glMatrixMode, (U)) F(void, glLoadIdentity, ()) F(void, glOrtho, (double, double, double, double, double, double)) \
  F(void, glFrustum, (double, double, double, double, double, double)) F(void, glTranslatef, (float, float, float)) \
  F(void, glRotatef, (float, float, float, float)) F(void, glScalef, (float, float, float)) F(void, glPushMatrix, ()) F(void, glPopMatrix, ()) \
  F(void, glBegin, (U)) F(void, glEnd, ()) F(void, glVertex2f, (float, float)) F(void, glVertex3f, (float, float, float)) \
  F(void, glColor4f, (float, float, float, float)) F(void, glColor4ub, (B, B, B, B)) F(void, glNormal3f, (float, float, float)) \
  F(void, glTexCoord2f, (float, float)) F(void, glTexCoord4f, (float, float, float, float)) \
  F(void, glVertexPointer, (int, U, int, const void *)) F(void, glColorPointer, (int, U, int, const void *)) \
  F(void, glTexCoordPointer, (int, U, int, const void *)) F(void, glEnableClientState, (U)) F(void, glDisableClientState, (U)) \
  F(void, glDrawElements, (U, int, U, const void *)) F(void, glDrawArrays, (U, int, int)) F(void, glArrayElement, (int)) \
  F(void, glGenTextures, (int, U *)) F(void, glDeleteTextures, (int, const U *)) F(void, glBindTexture, (U, U)) F(void, glTexParameteri, (U, U, int)) \
  F(void, glTexImage2D, (U, int, int, int, int, int, U, U, const void *)) F(void, glTexSubImage2D, (U, int, int, int, int, int, U, U, const void *)) \
  F(void, glCopyTexSubImage2D, (U, int, int, int, int, int, int, int)) F(void, glTexEnvi, (U, U, int)) F(void, glTexEnvf, (U, U, float)) \
  F(void, glTexEnvfv, (U, U, const float *)) F(void, glTexGeni, (U, U, int)) F(void, glTexGenfv, (U, U, const float *)) \
  F(void, glBlendFunc, (U, U)) F(void, glAlphaFunc, (U, float)) F(void, glDepthFunc, (U)) F(void, glDepthMask, (B)) F(void, glDepthRange, (double, double)) \
  F(void, glCullFace, (U)) F(void, glFrontFace, (U)) F(void, glColorMask, (B, B, B, B)) F(void, glShadeModel, (U)) \
  F(void, glPolygonOffset, (float, float)) F(void, glPolygonMode, (U, U)) F(void, glStencilFunc, (U, int, U)) F(void, glStencilOp, (U, U, U)) \
  F(void, glFogi, (U, int)) F(void, glFogf, (U, float)) F(void, glFogfv, (U, const float *)) F(void, glLightfv, (U, U, const float *)) \
  F(void, glLightf, (U, U, float)) F(void, glLightModelfv, (U, const float *)) F(void, glMaterialfv, (U, U, const float *)) F(void, glColorMaterial, (U, U)) \
  F(void, glClipPlane, (U, const double *)) F(void, glPushAttrib, (U)) F(void, glPopAttrib, ()) F(void, glPixelStorei, (U, int)) \
  F(void, glReadPixels, (int, int, int, int, U, U, void *)) F(void, glGetIntegerv, (U, int *)) F(void, glGetFloatv, (U, float *)) \
  F(U, glGetError, ()) F(B, glIsEnabled, (U)) F(void, glGetTexLevelParameteriv, (U, int, U, int *))
#define EXTENSIONS(F) \
  F(void, glActiveTextureARB, (U)) F(void, glClientActiveTextureARB, (U)) F(void, glMultiTexCoord2fARB, (U, float, float)) \
  F(void, glCompressedTexImage2DARB, (U, int, U, int, int, int, int, const void *))
#define DECLARE(result, name, arguments) static result(SC *name) arguments;
FUNCTIONS(DECLARE)
EXTENSIONS(DECLARE)

enum { WIDTH = 512, HEIGHT = 384, CELL = 64 };
enum { TEXTURE_2D = 0xde1, BLEND = 0xbe2, DEPTH_TEST = 0xb71, ENV = 0x2300, MODE = 0x2200, COMBINE = 0x8570, RGBA = 0x1908, BYTES = 0x1401 };
enum { REPLACE = 0x1e01, MODULATE = 0x2100, PREVIOUS = 0x8578, TEXTURE = 0x1702, CONSTANT = 0x8576, PRIMARY = 0x8577, INTERPOLATE = 0x8575 };
enum { TRIANGLES = 4, STRIP, FAN, QUADS, QUAD_STRIP, POLYGON };

static char report[8192];
static U written;
static void text(const char *s) { while (*s) report[written++] = *s++; }
static void number(int v) {
  char d[12]; int n = 0; U u = v < 0 ? -v : v;
  if (v < 0) text("-");
  do d[n++] = '0' + u % 10; while (u /= 10);
  while (n) report[written++] = d[--n];
}
static void say(const char *what, int value) { text(what); text(" "); number(value); text("\n"); }
static void file(const char *name, const void *data, U size) {
  U done;
  void *f = CreateFileA(name, 0x40000000, 0, 0, 2, 0x80, 0);
  WriteFile(f, data, size, &done, 0);
  CloseHandle(f);
}

static U checks, mips, soft, block;
static B picture[WIDTH * HEIGHT * 4];

static void quad(float x0, float y0, float x1, float y1, float z = 0, float most = 1) {
  glBegin(QUADS);
  glTexCoord2f(0, 0); glVertex3f(x0, y0, z);
  glTexCoord2f(most, 0); glVertex3f(x1, y0, z);
  glTexCoord2f(most, most); glVertex3f(x1, y1, z);
  glTexCoord2f(0, most); glVertex3f(x0, y1, z);
  glEnd();
}
static void color(float r, float g, float b, float a = 1) { glColor4f(r, g, b, a); }
static void perspective() {
  glMatrixMode(0x1701); glLoadIdentity(); glFrustum(-1, 1, -1, 1, 1, 20);
  glMatrixMode(0x1700); glLoadIdentity();
}
static void second(int s, int t, U name) {
  glActiveTextureARB(0x84c1);
  glEnable(TEXTURE_2D);
  glBindTexture(TEXTURE_2D, name);
  glMultiTexCoord2fARB(0x84c1, (float)s, (float)t);
}
static void combined(U function, U a, U b, U c) {
  glTexEnvi(ENV, MODE, COMBINE);
  glTexEnvi(ENV, 0x8571, function);
  glTexEnvi(ENV, 0x8580, a); glTexEnvi(ENV, 0x8581, b); glTexEnvi(ENV, 0x8582, c);
}
static void textured(U name) { glEnable(TEXTURE_2D); glBindTexture(TEXTURE_2D, name); }

static void primitives() {
  static const B kinds[] = {TRIANGLES, STRIP, FAN, QUADS, QUAD_STRIP, POLYGON};
  static const float at[6][8][2] = {
    {{0, 0}, {18, 0}, {9, 18}}, {{0, 0}, {18, 0}, {0, 18}, {18, 18}}, {{9, 9}, {18, 9}, {9, 18}, {0, 9}, {9, 0}},
    {{0, 0}, {18, 0}, {18, 18}, {0, 18}}, {{0, 0}, {18, 0}, {4, 10}, {14, 10}, {0, 18}, {18, 18}}, {{4, 0}, {14, 0}, {18, 9}, {14, 18}, {4, 18}, {0, 9}}};
  static const B count[] = {3, 4, 5, 4, 6, 6};
  for (int k = 0; k < 6; k++) {
    float x = 2 + 20.f * (k % 3), y = 6 + 26.f * (k / 3);
    glBegin(kinds[k]);
    for (int i = 0; i < count[k]; i++) {
      glColor4ub(255, (B)(i * 40), (B)(k * 40), 255);
      glVertex2f(x + at[k][i][0], y + at[k][i][1]);
    }
    glEnd();
  }
}
static void arrays() {
  static struct { float x, y, z; B c[4]; float s, t; } v[20];
  static W indices[] = {4, 5, 6, 4, 6, 7, 12, 13, 14, 12, 14, 15};
  for (int i = 0; i < 20; i++) {
    int q = i / 4, c = i % 4;
    float s = (c == 1 || c == 2) ? 1.f : 0.f, t = c >= 2 ? 1.f : 0.f;
    v[i] = {4 + q * 12 + s * 8, 4 + t * 24, 0, {(B)(q * 60), 255, (B)(c * 60), 255}, s, t};
  }
  textured(checks);
  glVertexPointer(3, 0x1406, sizeof v[0], &v[0].x);
  glColorPointer(4, BYTES, sizeof v[0], v[0].c);
  glTexCoordPointer(2, 0x1406, sizeof v[0], &v[0].s);
  glEnableClientState(0x8074); glEnableClientState(0x8076); glEnableClientState(0x8078);
  glDrawElements(TRIANGLES, 12, 0x1403, indices);
  glTranslatef(0, 30, 0);
  glDrawArrays(QUADS, 0, 8);
  glDisableClientState(0x8076);
  color(1, 1, 0);
  glBegin(QUADS);
  for (int i = 12; i < 16; i++) glArrayElement(i);
  glEnd();
  glDisableClientState(0x8074); glDisableClientState(0x8078);
}
static void light(bool point) {
  static const float at[] = {0.5f, 0.5f, 1, 0}, near[] = {0, 0, -2, 1}, white[] = {1, 0.9f, 0.8f, 1}, dark[] = {0.1f, 0.1f, 0.3f, 1};
  perspective();
  glEnable(0xb50); glEnable(0x4000);
  glLightModelfv(0xb53, dark);
  glLightfv(0x4000, 0x1201, white);
  glLightfv(0x4000, 0x1203, point ? near : at);
  if (point) glLightf(0x4000, 0x1208, 0.4f);
  glEnable(0xb57);
  glColorMaterial(0x408, 0x1602);
  color(0.9f, 0.4f, 0.2f);
  glTranslatef(0, 0, -3.5f);
  for (int i = 0; i < 8; i++) {
    for (int k = 0; k < 8; k++) {
      glBegin(QUADS);
      static const int corners[4][2] = {{0, 0}, {1, 0}, {1, 1}, {0, 1}};
      for (auto &c : corners) {
        float x = (i + c[0]) / 4.f - 1, y = (k + c[1]) / 4.f - 1;
        glNormal3f(x * 0.7f, y * 0.7f, 0.7f);
        glVertex3f(x * 3, y * 3, 0);
      }
      glEnd();
    }
  }
}

static void draw(int n) {
  switch (n) {
    case 0: primitives(); break;
    case 1: textured(checks); quad(4, 4, 60, 60); break;
    case 2: textured(mips); quad(4, 4, 60, 60, 0, 8); break;
    case 3: textured(mips); glTexParameteri(TEXTURE_2D, 0x2801, 0x2601); quad(4, 4, 60, 60, 0, 4); glTexParameteri(TEXTURE_2D, 0x2801, 0x2701); break;
    case 4: textured(soft); glEnable(BLEND); glBlendFunc(0x302, 0x303); quad(4, 4, 60, 60); break;
    case 5: textured(soft); glEnable(0xbc0); glAlphaFunc(0x206, 0.5f); quad(4, 4, 60, 60); break;
    case 6: textured(checks); glEnable(BLEND); glBlendFunc(0x306, 0); color(0.5f, 1, 0.5f); quad(4, 4, 60, 60); break;
    case 7: textured(checks); glTexEnvi(ENV, MODE, REPLACE); color(1, 0, 0); quad(4, 4, 60, 60); break;
    case 8: textured(soft); glTexEnvi(ENV, MODE, 0x2101); color(1, 0.5f, 0); quad(4, 4, 60, 60); break;
    case 9: { static const float c[] = {0, 1, 1, 1}; textured(checks); glTexEnvi(ENV, MODE, 0xbe2); glTexEnvfv(ENV, 0x2201, c); color(1, 0.5f, 0); quad(4, 4, 60, 60); break; }
    case 10: textured(checks); glTexEnvi(ENV, MODE, 0x104); color(0.2f, 0.3f, 0.6f); quad(4, 4, 60, 60); break;
    case 11: textured(checks); second(1, 1, soft); glTexEnvi(ENV, MODE, MODULATE); quad(4, 4, 60, 60); break;
    case 12: textured(checks); combined(MODULATE, TEXTURE, PRIMARY, CONSTANT); glTexEnvf(ENV, 0x8573, 2); color(0.6f, 0.4f, 0.2f); quad(4, 4, 60, 60); break;
    case 13: { static const float c[] = {0.9f, 0.1f, 0.4f, 0.3f}; textured(checks); combined(INTERPOLATE, TEXTURE, CONSTANT, PRIMARY);
      glTexEnvi(ENV, 0x8592, 0x302); glTexEnvfv(ENV, 0x2201, c); color(1, 1, 1, 0.4f); quad(4, 4, 60, 60); break; }
    case 14: textured(checks); combined(0x8574, TEXTURE, PRIMARY, CONSTANT); glTexEnvi(ENV, 0x8591, 0x301); color(0.2f, 0.4f, 0.9f); quad(4, 4, 60, 60); break;
    case 15: textured(soft); combined(0x86ae, TEXTURE, PRIMARY, CONSTANT); color(0.9f, 0.7f, 0.5f); quad(4, 4, 60, 60); break;
    case 16: textured(block); quad(4, 4, 60, 60); break;
    case 17: perspective(); textured(checks); glEnable(DEPTH_TEST); glTranslatef(0, 0, -3); glRotatef(60, 0, 1, 0.2f); quad(-2, -2, 2, 2);
      glDisable(TEXTURE_2D); glRotatef(-120, 0, 1, 0); color(0, 0.6f, 1); quad(-2, -1, 2, 1); break;
    case 18: glEnable(DEPTH_TEST); glDepthFunc(0x201); color(1, 0, 0); quad(8, 8, 40, 40, 0.5f); color(0, 1, 0); quad(24, 24, 56, 56, -0.5f);
      glDepthMask(0); color(0, 0, 1); quad(16, 16, 32, 48, 0.9f); color(1, 1, 0); quad(20, 4, 28, 60, 0.7f); break;
    case 19: glEnable(0xb44); color(1, 0, 0); quad(4, 4, 28, 28); color(0, 1, 0); quad(36, 28, 60, 4);
      glCullFace(0x404); color(0, 0, 1); quad(4, 36, 28, 60); color(1, 1, 0); quad(36, 60, 60, 36);
      glFrontFace(0x900); color(1, 0, 1); quad(20, 20, 44, 44); break;
    case 20: glEnable(0xb90); glClear(0x400); glStencilFunc(0x207, 1, 255); glStencilOp(0x1e00, 0x1e00, REPLACE); glColorMask(0, 0, 0, 0); quad(16, 16, 48, 48);
      glColorMask(1, 1, 1, 1); glStencilFunc(0x205, 1, 255); color(0, 1, 1); quad(4, 4, 60, 60); break;
    case 21: { static const float c[] = {0.5f, 0.6f, 0.7f, 1}; perspective(); glEnable(0xb60); glFogi(0xb65, 0x2601); glFogf(0xb63, 1); glFogf(0xb64, 8); glFogfv(0xb66, c);
      color(0.8f, 0.2f, 0); glBegin(QUADS); glVertex3f(-1, -1, -1.5f); glVertex3f(1, -1, -1.5f); glVertex3f(6, 6, -8); glVertex3f(-6, 6, -8); glEnd(); break; }
    case 22: { static const float c[] = {0, 0, 0, 1}; perspective(); glEnable(0xb60); glFogi(0xb65, 0x800); glFogf(0xb62, 0.3f); glFogfv(0xb66, c);
      color(0.8f, 1, 0); glBegin(QUADS); glVertex3f(-1, -1, -1.5f); glVertex3f(1, -1, -1.5f); glVertex3f(6, 6, -8); glVertex3f(-6, 6, -8); glEnd(); break; }
    case 23: light(false); break;
    case 24: light(true); break;
    case 25: textured(checks); glMatrixMode(TEXTURE); glLoadIdentity(); glTranslatef(0.5f, 0.5f, 0); glRotatef(30, 0, 0, 1); glScalef(2, 2, 1); quad(4, 4, 60, 60); break;
    case 26: { static const float s[] = {0.0471f, 0, 0, 0.01f}, t[] = {0, 0.0313f, 0, 0.2f}; textured(checks); glEnable(0xc60); glEnable(0xc61);
      glTexGeni(0x2000, 0x2500, 0x2401); glTexGeni(0x2001, 0x2500, 0x2400); glTexGenfv(0x2000, 0x2501, s); glTexGenfv(0x2001, 0x2502, t); quad(4, 4, 60, 60); break; }
    case 27: perspective(); textured(mips); glEnable(0xc60); glEnable(0xc61); glTexGeni(0x2000, 0x2500, 0x2402); glTexGeni(0x2001, 0x2500, 0x2402);
      glTranslatef(0, 0, -2); glBegin(QUADS); glNormal3f(-0.6f, -0.6f, 0.5f); glVertex3f(-1.8f, -1.8f, 0); glNormal3f(0.6f, -0.6f, 0.5f); glVertex3f(1.8f, -1.8f, 0);
      glNormal3f(0.6f, 0.6f, 0.5f); glVertex3f(1.8f, 1.8f, 0); glNormal3f(-0.6f, 0.6f, 0.5f); glVertex3f(-1.8f, 1.8f, 0); glEnd(); break;
    case 28: textured(checks); glBegin(QUADS); glTexCoord4f(0, 0, 0, 1); glVertex2f(4, 4); glTexCoord4f(1, 0, 0, 1); glVertex2f(60, 4);
      glTexCoord4f(2.9f, 3.1f, 0, 3); glVertex2f(60, 60); glTexCoord4f(0.1f, 3.1f, 0, 3); glVertex2f(4, 60); glEnd(); break;
    case 29: { static const double p[] = {1, 1, 0, -60}; glEnable(0x3000); glTranslatef(2, 2, 0); glClipPlane(0x3000, p); color(1, 0.5f, 0.5f); quad(0, 0, 60, 60); break; }
    case 30: glEnable(0xc11); glScissor((n % 8) * CELL + 10, (n / 8) * CELL + 20, 20, 30); glClearColor(0, 0.5f, 0, 1); glClear(0x4000); color(1, 1, 1); quad(20, 0, 64, 40); break;
    case 31: arrays(); break;
    case 32: { // What was drawn, as a texture.
      quad(4, 4, 28, 28); color(1, 0, 0); quad(4, 4, 16, 10);
      U name; static B none[32 * 32 * 4];
      glGenTextures(1, &name); textured(name);
      glTexImage2D(TEXTURE_2D, 0, RGBA, 32, 32, 0, RGBA, BYTES, none);
      glTexParameteri(TEXTURE_2D, 0x2801, 0x2600); glTexParameteri(TEXTURE_2D, 0x2800, 0x2600);
      glCopyTexSubImage2D(TEXTURE_2D, 0, 0, 0, (n % 8) * CELL, (n / 8) * CELL, 32, 32);
      glColor4f(1, 1, 1, 1); quad(32, 32, 64, 64); glDeleteTextures(1, &name); break; }
    case 33: { // Parts of a texture, in other formats and with gaps between the rows.
      U name; static B grey[16 * 16], part[8 * 3 * 4]; static W small[8 * 8];
      for (int i = 0; i < 256; i++) grey[i] = (B)i;
      for (int i = 0; i < 96; i++) part[i] = (B)(i % 3 == 0 ? 255 : 0);
      for (int i = 0; i < 64; i++) small[i] = (W)(i << 11 | 31);
      glGenTextures(1, &name); textured(name);
      glTexParameteri(TEXTURE_2D, 0x2801, 0x2600); glTexParameteri(TEXTURE_2D, 0x2800, 0x2600);
      glTexImage2D(TEXTURE_2D, 0, 3, 16, 16, 0, 0x1909, BYTES, grey);
      glPixelStorei(0xcf2, 8); glTexSubImage2D(TEXTURE_2D, 0, 2, 2, 5, 4, 0x1907, BYTES, part); glPixelStorei(0xcf2, 0);
      glTexSubImage2D(TEXTURE_2D, 0, 8, 8, 8, 8, 0x1907, 0x8363, small);
      quad(0, 0, 64, 64); glDeleteTextures(1, &name); break; }
    case 34: glShadeModel(0x1d00); glBegin(STRIP); color(1, 0, 0); glVertex2f(4, 4); color(0, 1, 0); glVertex2f(60, 4); color(0, 0, 1); glVertex2f(4, 60); color(1, 1, 0); glVertex2f(60, 60); glEnd(); break;
    case 35: glEnable(DEPTH_TEST); glDepthFunc(0x203); color(1, 0, 0); quad(4, 4, 60, 60); glEnable(0x8037); glPolygonOffset(0, 8); color(0, 1, 0); quad(4, 4, 32, 60);
      glPolygonOffset(0, -8); color(0, 0, 1); quad(32, 4, 60, 60); break;
    case 36: glEnable(DEPTH_TEST); glDepthRange(0.5, 1); color(1, 0, 0); quad(4, 4, 60, 60, 0.9f); glDepthRange(0, 0.5); color(0, 1, 0); quad(20, 20, 60, 60, -0.9f); break;
    case 37: glPushAttrib(0xfffff); color(0, 1, 0); glEnable(BLEND); glBlendFunc(1, 1); glPopAttrib(); quad(4, 4, 32, 60); color(0.5f, 0, 0); quad(20, 20, 60, 40); break;
    case 38: glPolygonMode(0x408, 0x1b01); color(1, 1, 0); glBegin(TRIANGLES); glVertex2f(8.5f, 8.5f); glVertex2f(56.5f, 8.5f); glVertex2f(8.5f, 56.5f); glEnd(); break;
    case 39: textured(checks); glTexParameteri(TEXTURE_2D, 0x2802, 0x812f); glTexParameteri(TEXTURE_2D, 0x2803, 0x812f); quad(4, 4, 60, 60, 0, 3);
      glTexParameteri(TEXTURE_2D, 0x2802, 0x2901); glTexParameteri(TEXTURE_2D, 0x2803, 0x2901); break;
  }
}

static void prepare() {
  static B pixels[64 * 64 * 4];
  auto make = [](U &name, int most, int least) {
    glGenTextures(1, &name);
    glBindTexture(TEXTURE_2D, name);
    glTexParameteri(TEXTURE_2D, 0x2800, most);
    glTexParameteri(TEXTURE_2D, 0x2801, least);
  };
  for (int i = 0; i < 64; i++) {
    int x = i % 8, y = i / 8;
    bool on = (x + y) % 2;
    pixels[4 * i] = on ? 255 : (B)(x * 32); pixels[4 * i + 1] = on ? 255 : (B)(y * 32); pixels[4 * i + 2] = on ? 200 : 60; pixels[4 * i + 3] = 255;
  }
  make(checks, 0x2600, 0x2600);
  glTexImage2D(TEXTURE_2D, 0, 4, 8, 8, 0, RGBA, BYTES, pixels);
  for (int i = 0; i < 256; i++) {
    int x = i % 16, y = i / 16;
    pixels[4 * i] = (B)(x * 17); pixels[4 * i + 1] = (B)(y * 17); pixels[4 * i + 2] = 128; pixels[4 * i + 3] = (B)(255 - x * 17);
  }
  make(soft, 0x2601, 0x2601);
  glTexImage2D(TEXTURE_2D, 0, 4, 16, 16, 0, RGBA, BYTES, pixels);
  make(mips, 0x2601, 0x2701);
  for (int level = 0, size = 32; size; level++, size /= 2) {
    static const B colors[6][3] = {{255, 0, 0}, {0, 255, 0}, {0, 0, 255}, {255, 255, 0}, {0, 255, 255}, {255, 0, 255}};
    for (int i = 0; i < size * size; i++) {
      bool dark = (i % size / (size > 3 ? size / 4 : 1) + i / size / (size > 3 ? size / 4 : 1)) % 2;
      for (int c = 0; c < 3; c++) pixels[3 * i + c] = dark ? colors[level][c] / 2 : colors[level][c];
    }
    glPixelStorei(0xcf5, 1);
    glTexImage2D(TEXTURE_2D, level, 3, size, size, 0, 0x1907, BYTES, pixels);
  }
  static const B blocks[4][8] = {{0, 0xf8, 0x1f, 0, 0x1b, 0x1b, 0x1b, 0x1b}, {0xe0, 7, 0, 0xf8, 0, 0x55, 0xaa, 0xff}, {0xff, 0xff, 0, 0, 0xe4, 0xe4, 0xe4, 0xe4}, {0x1f, 0, 0xe0, 7, 0x50, 0x50, 5, 5}};
  make(block, 0x2600, 0x2600);
  glCompressedTexImage2DARB(TEXTURE_2D, 0, 0x83f0, 8, 8, 0, 32, blocks);
}

static void begin(int n) {
  glPushAttrib(0xfffff);
  glViewport((n % 8) * CELL, (n / 8) * CELL, CELL, CELL);
  glMatrixMode(0x1701); glPushMatrix(); glLoadIdentity(); glOrtho(0, CELL, 0, CELL, -1, 1);
  glMatrixMode(TEXTURE); glPushMatrix(); glLoadIdentity();
  glMatrixMode(0x1700); glPushMatrix(); glLoadIdentity();
  color(1, 1, 1);
}
static void end() {
  for (U unit = 0x84c1; unit >= 0x84c0; unit--) {
    glActiveTextureARB(unit);
    glTexEnvi(ENV, MODE, MODULATE);
    glDisable(TEXTURE_2D);
  }
  glMatrixMode(TEXTURE); glPopMatrix();
  glMatrixMode(0x1701); glPopMatrix();
  glMatrixMode(0x1700); glPopMatrix();
  glPopAttrib();
}

static long SC window(void *w, U m, U a, long b) { return DefWindowProcA(w, m, a, b); }

extern "C" void start() {
  struct { U style; long(SC *procedure)(void *, U, U, long); int a, b; void *instance, *icon, *cursor, *brush; const char *menu, *name; } c = {};
  c.style = 0x20; c.procedure = window; c.instance = GetModuleHandleA(0); c.name = "pictures";
  RegisterClassA(&c);
  void *w = CreateWindowExA(0, "pictures", "pictures", 0x90000000, 0, 0, WIDTH, HEIGHT, 0, 0, c.instance, 0);
  void *dc = GetDC(w), *library = LoadLibraryA("opengl32.dll");
  struct { W size, version; U flags; B type, bits, rest[13], depth, stencil, more[3]; U masks[3]; } f = {40, 1, 0x25, 0, 32, {}, 24, 8};
  int format = ChoosePixelFormat(dc, &f);
  DescribePixelFormat(dc, format, sizeof f, &f);
  say("window formats", sizeof f == 40 && f.bits >= 24 && f.depth == 24 && f.stencil == 8 && (f.flags & 0x25) == 0x25);
  say("set", SetPixelFormat(dc, format, &f));
#define LOAD(result, name, arguments) name = (result(SC *) arguments)GetProcAddress(library, #name); if (!name) text("no " #name "\n");
  FUNCTIONS(LOAD)
  say("current", wglMakeCurrent(dc, wglCreateContext(dc)));
#define EXTRA(result, name, arguments) name = (result(SC *) arguments)wglGetProcAddress(#name); if (!name) text("no " #name "\n");
  EXTENSIONS(EXTRA)
  prepare();
  glClearColor(0.1f, 0.1f, 0.2f, 1);
  glClear(0x4500);
  for (int n = 0; n < 48; n++) { begin(n); draw(n); end(); }
  // What it says of its state.
  int v[16]; float m[16];
  glMatrixMode(0x1700); glLoadIdentity(); glTranslatef(1, 2, 3); glRotatef(90, 0, 0, 1); glScalef(2, 3, 4);
  glGetFloatv(0xba6, m);
  for (float x : m) { number((int)(x * 100 + (x < 0 ? -0.5f : 0.5f))); text(" "); }
  text("\n");
  glGetIntegerv(0xba0, v); say("matrix mode", v[0]);
  glGetIntegerv(0xba2, v); say("viewport", v[2] >= WIDTH);
  glBindTexture(TEXTURE_2D, mips); glGetIntegerv(0x8069, v); say("bound", v[0] == (int)mips);
  glGetTexLevelParameteriv(TEXTURE_2D, 1, 0x1000, v); say("width of a level", v[0]);
  say("blending", glIsEnabled(BLEND));
  glPixelStorei(0xd05, 4);
  glReadPixels(0, 0, WIDTH, HEIGHT, RGBA, BYTES, picture);
  say("error", (int)glGetError());
  file("picture.bin", picture, sizeof picture);
  file("report.txt", report, written);
  SwapBuffers(dc);
  // A person may look at it, if there is one.
  for (int i = 0; i < 20; i++) {
    B message[64];
    while (PeekMessageA(message, 0, 0, 0, 1)) DispatchMessageA(message);
    Sleep(50);
  }
  ExitProcess(0);
}
