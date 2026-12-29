// The parts of OpenGL that few programs use, each in a small picture: lists,
// evaluators, pixels, stipples, the accumulation buffer and so on. picture.bin
// has the grid and report.txt what is told without a page to draw on. The same
// program runs on Windows and recompiled.
typedef unsigned U;
typedef unsigned char B;
typedef unsigned short W;
typedef const void *P;
#define SC __stdcall
#define IMPORT extern "C" __declspec(dllimport)

extern "C" {
int _fltused;
void *__cdecl memset(void *p, int v, U n) { for (volatile B *b = (B *)p; n--;) *b++ = (B)v; return p; }
void *__cdecl memcpy(void *p, const void *q, U n) { volatile B *b = (B *)p; const B *c = (const B *)q; while (n--) *b++ = *c++; return p; }
}
IMPORT void SC ExitProcess(U);
IMPORT void *SC GetModuleHandleA(const char *);
IMPORT void *SC LoadLibraryA(const char *);
IMPORT void *SC GetProcAddress(void *, const char *);
IMPORT void *SC CreateFileA(const char *, U, U, void *, U, U, void *);
IMPORT int SC WriteFile(void *, const void *, U, U *, void *);
IMPORT int SC CloseHandle(void *);
IMPORT W SC RegisterClassA(const void *);
IMPORT void *SC CreateWindowExA(U, const char *, const char *, U, int, int, int, int, void *, void *, void *, void *);
IMPORT long SC DefWindowProcA(void *, U, U, long);
IMPORT void *SC GetDC(void *);
IMPORT int SC ChoosePixelFormat(void *, const void *);
IMPORT int SC SetPixelFormat(void *, int, const void *);
IMPORT int SC DescribePixelFormat(void *, int, U, void *);
IMPORT int SC SwapBuffers(void *);

typedef float F;
typedef double D;
typedef short S;
#define FUNCTIONS(X) \
  X(void *, wglCreateContext, (void *)) X(int, wglMakeCurrent, (void *, void *)) X(void *, wglGetProcAddress, (const char *)) \
  X(int, wglSwapLayerBuffers, (void *, U)) X(int, wglDescribeLayerPlane, (void *, int, int, U, void *)) \
  X(void, glEnable, (U)) X(void, glDisable, (U)) X(B, glIsEnabled, (U)) X(void, glViewport, (int, int, int, int)) X(void, glScissor, (int, int, int, int)) \
  X(void, glClear, (U)) X(void, glClearColor, (F, F, F, F)) X(void, glClearDepth, (D)) X(void, glClearStencil, (int)) X(void, glClearAccum, (F, F, F, F)) \
  X(void, glMatrixMode, (U)) X(void, glLoadIdentity, ()) X(void, glOrtho, (D, D, D, D, D, D)) X(void, glFrustum, (D, D, D, D, D, D)) \
  X(void, glTranslatef, (F, F, F)) X(void, glRotatef, (F, F, F, F)) X(void, glScalef, (F, F, F)) X(void, glPushMatrix, ()) X(void, glPopMatrix, ()) \
  X(void, glBegin, (U)) X(void, glEnd, ()) X(void, glVertex2f, (F, F)) X(void, glVertex3f, (F, F, F)) X(void, glColor4f, (F, F, F, F)) \
  X(void, glNormal3f, (F, F, F)) X(void, glTexCoord2f, (F, F)) X(void, glTexCoord3f, (F, F, F)) \
  X(void, glVertex2dv, (P)) X(void, glVertex2iv, (P)) X(void, glVertex2s, (S, S)) X(void, glVertex2sv, (P)) X(void, glVertex3dv, (P)) X(void, glVertex3i, (int, int, int)) \
  X(void, glVertex3iv, (P)) X(void, glVertex3s, (S, S, S)) X(void, glVertex3sv, (P)) X(void, glVertex4d, (D, D, D, D)) X(void, glVertex4dv, (P)) X(void, glVertex4fv, (P)) \
  X(void, glVertex4i, (int, int, int, int)) X(void, glVertex4iv, (P)) X(void, glVertex4s, (S, S, S, S)) X(void, glVertex4sv, (P)) \
  X(void, glColor3b, (B, B, B)) X(void, glColor3bv, (P)) X(void, glColor3d, (D, D, D)) X(void, glColor3dv, (P)) X(void, glColor3i, (int, int, int)) X(void, glColor3iv, (P)) \
  X(void, glColor3s, (S, S, S)) X(void, glColor3sv, (P)) X(void, glColor3ui, (U, U, U)) X(void, glColor3uiv, (P)) X(void, glColor3us, (W, W, W)) X(void, glColor3usv, (P)) \
  X(void, glColor4b, (B, B, B, B)) X(void, glColor4bv, (P)) X(void, glColor4d, (D, D, D, D)) X(void, glColor4dv, (P)) X(void, glColor4i, (int, int, int, int)) X(void, glColor4iv, (P)) \
  X(void, glColor4s, (S, S, S, S)) X(void, glColor4sv, (P)) X(void, glColor4ui, (U, U, U, U)) X(void, glColor4uiv, (P)) X(void, glColor4us, (W, W, W, W)) X(void, glColor4usv, (P)) \
  X(void, glNormal3b, (B, B, B)) X(void, glNormal3bv, (P)) X(void, glNormal3d, (D, D, D)) X(void, glNormal3dv, (P)) X(void, glNormal3i, (int, int, int)) \
  X(void, glNormal3iv, (P)) X(void, glNormal3s, (S, S, S)) X(void, glNormal3sv, (P)) \
  X(void, glTexCoord1d, (D)) X(void, glTexCoord1fv, (P)) X(void, glTexCoord1i, (int)) X(void, glTexCoord1sv, (P)) X(void, glTexCoord2d, (D, D)) X(void, glTexCoord2iv, (P)) \
  X(void, glTexCoord2s, (S, S)) X(void, glTexCoord3dv, (P)) X(void, glTexCoord3i, (int, int, int)) X(void, glTexCoord3sv, (P)) X(void, glTexCoord4d, (D, D, D, D)) \
  X(void, glTexCoord4fv, (P)) X(void, glTexCoord4iv, (P)) X(void, glTexCoord4s, (S, S, S, S)) \
  X(void, glRasterPos2f, (F, F)) X(void, glRasterPos2i, (int, int)) X(void, glRasterPos2dv, (P)) X(void, glRasterPos3f, (F, F, F)) X(void, glRasterPos3sv, (P)) X(void, glRasterPos4d, (D, D, D, D)) \
  X(void, glRectd, (D, D, D, D)) X(void, glRectdv, (P, P)) X(void, glRectf, (F, F, F, F)) X(void, glRectfv, (P, P)) X(void, glRecti, (int, int, int, int)) X(void, glRectiv, (P, P)) \
  X(void, glRects, (S, S, S, S)) X(void, glRectsv, (P, P)) X(void, glIndexf, (F)) X(void, glIndexubv, (P)) X(void, glEdgeFlag, (B)) X(void, glEdgeFlagPointer, (int, P)) \
  X(void, glVertexPointer, (int, U, int, P)) X(void, glColorPointer, (int, U, int, P)) X(void, glEnableClientState, (U)) X(void, glDisableClientState, (U)) \
  X(void, glDrawElements, (U, int, U, P)) X(void, glDrawArrays, (U, int, int)) X(void, glInterleavedArrays, (U, int, P)) X(void, glPushClientAttrib, (U)) X(void, glPopClientAttrib, ()) \
  X(void, glGenTextures, (int, U *)) X(void, glDeleteTextures, (int, const U *)) X(void, glBindTexture, (U, U)) X(void, glTexParameteri, (U, U, int)) X(void, glTexParameteriv, (U, U, P)) \
  X(void, glTexImage1D, (U, int, int, int, int, U, U, P)) X(void, glTexImage2D, (U, int, int, int, int, int, U, U, P)) X(void, glTexEnvi, (U, U, int)) X(void, glTexEnviv, (U, U, P)) \
  X(void, glCopyTexImage1D, (U, int, U, int, int, int, int)) X(void, glCopyTexSubImage1D, (U, int, int, int, int, int)) \
  X(void, glTexGeni, (U, U, int)) X(void, glTexGeniv, (U, U, P)) X(void, glTexGendv, (U, U, P)) X(void, glTexGend, (U, U, D)) \
  X(void, glBlendFunc, (U, U)) X(void, glDepthFunc, (U)) X(void, glDepthMask, (B)) X(void, glCullFace, (U)) X(void, glColorMask, (B, B, B, B)) X(void, glShadeModel, (U)) \
  X(void, glPolygonMode, (U, U)) X(void, glPolygonStipple, (P)) X(void, glGetPolygonStipple, (B *)) X(void, glLineWidth, (F)) X(void, glLineStipple, (int, W)) X(void, glPointSize, (F)) \
  X(void, glLogicOp, (U)) X(void, glStencilFunc, (U, int, U)) X(void, glStencilOp, (U, U, U)) X(void, glStencilMask, (U)) X(void, glDrawBuffer, (U)) X(void, glHint, (U, U)) \
  X(void, glFogiv, (U, P)) X(void, glLightfv, (U, U, P)) X(void, glLightiv, (U, U, P)) X(void, glLightModelfv, (U, P)) X(void, glLightModeli, (U, int)) X(void, glLightModeliv, (U, P)) \
  X(void, glMaterialfv, (U, U, P)) X(void, glMaterialf, (U, U, F)) X(void, glMateriali, (U, U, int)) X(void, glMaterialiv, (U, U, P)) X(void, glClipPlane, (U, P)) \
  X(void, glPushAttrib, (U)) X(void, glPopAttrib, ()) X(void, glPixelStorei, (U, int)) X(void, glPixelTransferf, (U, F)) X(void, glPixelTransferi, (U, int)) X(void, glPixelZoom, (F, F)) \
  X(void, glPixelMapfv, (U, int, P)) X(void, glPixelMapuiv, (U, int, P)) X(void, glPixelMapusv, (U, int, P)) X(void, glGetPixelMapfv, (U, F *)) X(void, glGetPixelMapuiv, (U, U *)) X(void, glGetPixelMapusv, (U, W *)) \
  X(void, glDrawPixels, (int, int, U, U, P)) X(void, glCopyPixels, (int, int, int, int, U)) X(void, glBitmap, (int, int, F, F, F, F, P)) X(void, glReadPixels, (int, int, int, int, U, U, void *)) \
  X(void, glAccum, (U, F)) X(U, glGenLists, (int)) X(void, glNewList, (U, U)) X(void, glEndList, ()) X(void, glCallList, (U)) X(void, glCallLists, (int, U, P)) X(void, glListBase, (U)) \
  X(void, glDeleteLists, (U, int)) X(B, glIsList, (U)) \
  X(void, glMap1f, (U, F, F, int, int, P)) X(void, glMap1d, (U, D, D, int, int, P)) X(void, glMap2f, (U, F, F, int, int, F, F, int, int, P)) X(void, glMap2d, (U, D, D, int, int, D, D, int, int, P)) \
  X(void, glEvalCoord1f, (F)) X(void, glEvalCoord1dv, (P)) X(void, glEvalCoord2f, (F, F)) X(void, glEvalPoint1, (int)) X(void, glMapGrid1f, (int, F, F)) X(void, glMapGrid2d, (int, D, D, int, D, D)) \
  X(void, glEvalMesh1, (U, int, int)) X(void, glEvalMesh2, (U, int, int, int, int)) X(void, glGetMapfv, (U, U, F *)) X(void, glGetMapiv, (U, U, int *)) X(void, glGetMapdv, (U, U, D *)) \
  X(int, glRenderMode, (U)) X(void, glSelectBuffer, (int, U *)) X(void, glFeedbackBuffer, (int, U, F *)) X(void, glPassThrough, (F)) X(void, glInitNames, ()) X(void, glPushName, (U)) \
  X(void, glPopName, ()) X(void, glLoadName, (U)) \
  X(void, glGetIntegerv, (U, int *)) X(void, glGetFloatv, (U, F *)) X(void, glGetPointerv, (U, void **)) X(U, glGetError, ()) X(void, glGetClipPlane, (U, D *)) \
  X(void, glGetLightfv, (U, U, F *)) X(void, glGetLightiv, (U, U, int *)) X(void, glGetMaterialfv, (U, U, F *)) X(void, glGetMaterialiv, (U, U, int *)) X(void, glGetTexEnvfv, (U, U, F *)) \
  X(void, glGetTexEnviv, (U, U, int *)) X(void, glGetTexGendv, (U, U, D *)) X(void, glGetTexGenfv, (U, U, F *)) X(void, glGetTexGeniv, (U, U, int *)) X(void, glGetTexParameterfv, (U, U, F *)) \
  X(void, glGetTexParameteriv, (U, U, int *)) X(void, glGetTexLevelParameterfv, (U, int, U, F *)) X(void, glGetTexImage, (U, int, U, U, void *)) X(B, glAreTexturesResident, (int, const U *, B *)) \
  X(void, glClearIndex, (F)) X(void, glIndexMask, (U))
#define EXTENSIONS(X) \
  X(void, glTexImage3D, (U, int, int, int, int, int, int, U, U, P)) X(void, glTexSubImage3D, (U, int, int, int, int, int, int, int, U, U, P)) \
  X(void, glCopyTexSubImage3D, (U, int, int, int, int, int, int, int, int)) X(void, glCompressedTexImage2D, (U, int, U, int, int, int, int, P)) X(void, glGetCompressedTexImage, (U, int, void *)) \
  X(void, glLoadTransposeMatrixf, (P)) X(void, glMultTransposeMatrixd, (P)) X(void, glActiveTexture, (U)) X(void, glMultiTexCoord3sv, (U, P)) X(void, glMultiTexCoord1f, (U, F))
#define DECLARE(result, name, arguments) static result(SC *name) arguments;
FUNCTIONS(DECLARE)
EXTENSIONS(DECLARE)

enum { SIZE = 512, CELL = 64 };
enum { TEXTURE_2D = 0xde1, TEXTURE_3D = 0x806f, BLEND = 0xbe2, DEPTH_TEST = 0xb71, STENCIL_TEST = 0xb90, ENV = 0x2300, MODE = 0x2200, RGBA = 0x1908, RGB = 0x1907, BYTES = 0x1401, REAL = 0x1406 };
enum { LINES = 1, LOOP, ROW, TRIANGLES, STRIP, FAN, QUADS, QUAD_STRIP, POLYGON };

static char report[16384];
static U written;
static void text(const char *s) { while (*s) report[written++] = *s++; }
static void number(int v) {
  char d[12]; int n = 0; U u = v < 0 ? 0u - v : v;
  if (v < 0) text("-");
  do d[n++] = '0' + u % 10; while (u /= 10);
  while (n) report[written++] = d[--n];
}
static void say(const char *what, int v) { text(what); text(" "); number(v); text("\n"); }
template <class T> static void row(const char *what, const T *v, int n, int by = 1) {
  text(what);
  for (int i = 0; i < n; i++) { D x = (D)v[i] * by; text(" "); number((int)(x + (x < 0 ? -0.5 : 0.5))); }
  text("\n");
}
static void file(const char *name, const void *data, U size) {
  U done;
  void *f = CreateFileA(name, 0x40000000, 0, 0, 2, 0x80, 0);
  WriteFile(f, data, size, &done, 0);
  CloseHandle(f);
}
static B picture[SIZE * SIZE * 4], pixels[64 * 64 * 4];
static U checks;

static void color(F r, F g, F b, F a = 1) { glColor4f(r, g, b, a); }
static void quad(F x0, F y0, F x1, F y1, F z = 0) {
  glBegin(QUADS);
  glTexCoord2f(0, 0); glVertex3f(x0, y0, z); glTexCoord2f(1, 0); glVertex3f(x1, y0, z);
  glTexCoord2f(1, 1); glVertex3f(x1, y1, z); glTexCoord2f(0, 1); glVertex3f(x0, y1, z);
  glEnd();
}
static void lines(U mode, const F (*at)[2], int n) { glBegin(mode); while (n--) { glVertex2f(at[0][0], at[0][1]); at++; } glEnd(); }
static U texture(U kind) {
  U name; glGenTextures(1, &name); glEnable(kind); glBindTexture(kind, name);
  glTexParameteri(kind, 0x2800, 0x2600); glTexParameteri(kind, 0x2801, 0x2600);
  return name;
}
// A picture whose pixels all differ.
static void fill(int w, int h, int parts) {
  for (int i = 0; i < w * h; i++) {
    int x = i % w, y = i / w;
    const B p[4] = {(B)(x * 255 / w), (B)(y * 255 / h), (B)((x ^ y) & 1 ? 200 : 40), (B)(255 - x * 128 / w)};
    for (int c = 0; c < parts; c++) pixels[i * parts + c] = p[c];
  }
}
static const B letter[12] = {0x18, 0x24, 0x42, 0x81, 0xff, 0x81, 0x81, 0x81, 0x80, 0xc0, 0xe0, 0xf0};
static const F surface[4][4][3] = {
  {{4, 4, 0}, {20, 0, 0}, {40, 8, 0}, {60, 4, 0}}, {{0, 20, 0}, {24, 24, 8}, {40, 20, 8}, {64, 20, 0}},
  {{8, 40, 0}, {24, 44, 8}, {44, 40, 8}, {60, 44, 0}}, {{4, 60, 0}, {20, 56, 0}, {40, 62, 0}, {60, 60, 0}}};
static void lit(F shine) {
  static const F at[] = {0, 0, 1, 0}, white[] = {1, 1, 1, 1}, mostly[] = {0.5f, 0.3f, 0.1f, 1};
  glMatrixMode(0x1701); glLoadIdentity(); glFrustum(-1, 1, -1, 1, 1, 20); glMatrixMode(0x1700); glLoadIdentity();
  glEnable(0xb50); glEnable(0x4000); glLightfv(0x4000, 0x1203, at); glLightfv(0x4000, 0x1202, white);
  glMaterialfv(0x408, 0x1602, mostly); glMaterialfv(0x408, 0x1202, white); glMaterialf(0x408, 0x1601, shine);
  glTranslatef(0, 0, -2);
}
static void sheet() {
  for (int i = 0; i < 64; i++) {
    int x = i % 8, y = i / 8;
    glBegin(QUADS);
    for (int c = 0; c < 4; c++) {
      F u = (x + (c == 1 || c == 2)) / 4.f - 1, v = (y + (c > 1)) / 4.f - 1;
      glNormal3f(u * 0.6f, v * 0.6f, 0.8f); glTexCoord2f(u * 2, v * 2); glVertex3f(u * 1.8f, v * 1.8f, 0);
    }
    glEnd();
  }
}

static void draw(int n, int x, int y) {
  switch (n) {
    case 0: { // Lists in lists, by a base and by bytes.
      U first = glGenLists(3);
      glNewList(first, 0x1300); quad(0, 0, 10, 10); glTranslatef(12, 0, 0); glEndList();
      glNewList(first + 1, 0x1300); color(0, 1, 0); glCallList(first); glTranslatef(0, 14, 0); glEndList();
      glNewList(first + 2, 0x1300); color(1, 0, 1); glPushMatrix(); glCallList(first); glCallList(first); glPopMatrix(); glEndList();
      static const B order[] = {0, 1, 0, 2, 1}; static const B twice[] = {0, 1, 0, 2};
      glTranslatef(2, 2, 0); glListBase(first); glCallLists(5, BYTES, order); glLoadIdentity(); glTranslatef(2, 46, 0); glCallLists(2, 0x1407, twice);
      glDeleteLists(first, 3); break; }
    case 1: { // What a list was made of may change after.
      F at[] = {4, 4, 60, 4, 60, 30, 4, 30, 4, 34, 60, 34, 60, 60, 4, 60}; W order[] = {4, 5, 6, 7};
      U list = glGenLists(1);
      fill(4, 4, 4);
      glVertexPointer(2, REAL, 0, at); glEnableClientState(0x8074);
      glNewList(list, 0x1300);
      U name = 77; glEnable(TEXTURE_2D); glBindTexture(TEXTURE_2D, name); glTexParameteri(TEXTURE_2D, 0x2800, 0x2600); glTexParameteri(TEXTURE_2D, 0x2801, 0x2600);
      glTexImage2D(TEXTURE_2D, 0, 4, 4, 4, 0, RGBA, BYTES, pixels); quad(4, 4, 60, 30); glDisable(TEXTURE_2D);
      color(1, 0.5f, 0); glDrawElements(QUADS, 4, 0x1403, order);
      glEndList();
      for (F &v : at) v = 0;
      for (W &v : order) v = 0;
      for (B &v : pixels) v = 0;
      glDisableClientState(0x8074);
      glCallList(list); glDeleteLists(list, 1); glDeleteTextures(1, &name); break; }
    case 2: { // Made and called at once.
      U list = glGenLists(1);
      glNewList(list, 0x1301); color(1, 1, 0); quad(4, 4, 28, 28); glEndList();
      quad(36, 4, 60, 28); color(0, 0, 1); glTranslatef(0, 32, 0); glCallList(list); glDeleteLists(list, 1); break; }
    case 3: { static const D at[] = {4, 4, 0, 10, 80, 0, 50, -40, 0, 60, 60, 0}; static const F shades[] = {1, 0, 0, 1, 0, 1, 0, 1};
      glMap1d(0xd97, 0, 1, 3, 4, at); glMap1f(0xd90, 0, 1, 4, 2, shades); glEnable(0xd97); glEnable(0xd90); glLineWidth(3);
      glBegin(ROW); for (int i = 0; i <= 20; i++) glEvalCoord1f(i / 20.f); glEnd(); break; }
    case 4: { static const F shades[2][2][4] = {{{1, 0, 0, 1}, {0, 1, 0, 1}}, {{0, 0, 1, 1}, {1, 1, 0, 1}}};
      glMap2f(0xdb7, 0, 1, 3, 4, 0, 1, 12, 4, surface); glMap2f(0xdb0, 0, 1, 4, 2, 0, 1, 8, 2, shades);
      glEnable(0xdb7); glEnable(0xdb0); glMapGrid2d(10, 0, 1, 10, 0, 1); glEvalMesh2(0x1b02, 0, 10, 0, 10); break; }
    case 5: { static const F to[] = {0.3f, 0.3f, 1, 0}; glEnable(0xb50); glEnable(0x4000); glLightfv(0x4000, 0x1203, to);
      glMap2f(0xdb7, 0, 1, 3, 4, 0, 1, 12, 4, surface); glEnable(0xdb7); glEnable(0xd80); glScalef(1, 1, 0.1f); glEnable(0xba1);
      glMapGrid2d(8, 0, 1, 8, 0, 1); glEvalMesh2(0x1b02, 0, 8, 0, 8); break; }
    case 6: glPixelStorei(0xcf5, 1); color(1, 1, 0); glRasterPos2i(4, 4); for (int i = 0; i < 5; i++) glBitmap(8, 12, 0, 0, 11, i == 2 ? 14.f : 0.f, letter);
      color(0, 1, 1); glRasterPos2f(20, 50); glBitmap(8, 12, 4, 6, 0, 0, letter); glBitmap(0, 0, 0, 0, 20, 0, 0); glBitmap(8, 12, 0, 6, 0, 0, letter); break;
    case 7: fill(40, 40, 4); glRasterPos2i(10, 12); glDrawPixels(40, 40, RGBA, BYTES, pixels); break;
    case 8: { static W small[8 * 8]; for (int i = 0; i < 64; i++) small[i] = (W)((i % 8 * 4) << 11 | (i / 8 * 8) << 5 | 20);
      glPixelZoom(6, 5); glRasterPos2i(6, 10); glDrawPixels(8, 8, RGB, 0x8363, small); glPixelZoom(1, 1); break; }
    case 9: fill(48, 48, 3); glPixelTransferf(0xd14, 0.5f); glPixelTransferf(0xd15, 0.4f); glPixelTransferf(0xd1a, -1); glPixelTransferf(0xd1b, 1); glRasterPos2i(8, 8);
      glDrawPixels(48, 48, RGB, BYTES, pixels); break;
    case 10: { static const F r[] = {0, 1, 0, 1}, g[] = {0, 0, 1, 1}, b[] = {0.5f, 0, 0, 1}; for (int i = 0; i < 32 * 32; i++) pixels[i] = (B)((i % 32 / 8 + i / 32 / 8) % 4);
      glPixelMapfv(0xc72, 4, r); glPixelMapfv(0xc73, 4, g); glPixelMapfv(0xc74, 4, b); glRasterPos2i(16, 16); glDrawPixels(32, 32, 0x1900, BYTES, pixels); break; }
    case 11: glPixelStorei(0xcf5, 1); glPixelZoom(4, 4); glRasterPos2i(8, 8); glDrawPixels(8, 12, 0x1900, 0x1a00, letter); glPixelZoom(1, 1); break;
    case 12: fill(24, 24, 3); glRasterPos2i(4, 4); glDrawPixels(24, 24, RGB, BYTES, pixels); glPixelZoom(-1, 1); glRasterPos2i(60, 34); glCopyPixels(x + 4, y + 4, 24, 24, 0x1800); glPixelZoom(1, 1); break;
    case 13: { static F far[32 * 32]; for (int i = 0; i < 1024; i++) far[i] = (i % 32 / 4 + i / 32 / 4) % 2 ? 0.2f : 0.8f;
      glEnable(DEPTH_TEST); glDepthFunc(0x207); glColorMask(0, 0, 0, 0); glRasterPos2i(16, 16); glDrawPixels(32, 32, 0x1902, REAL, far); glColorMask(1, 1, 1, 1);
      glDepthFunc(0x201); color(1, 0.5f, 0); quad(4, 4, 60, 60); break; }
    case 14: for (int i = 0; i < 32 * 32; i++) pixels[i] = (B)(i % 32 / 4 % 3); glEnable(STENCIL_TEST); glRasterPos2i(16, 16); glDrawPixels(32, 32, 0x1901, BYTES, pixels);
      glRasterPos2i(16, 50); glCopyPixels(x + 16, y + 16, 32, 8, 0x1802);
      glStencilFunc(0x202, 1, 255); color(0, 1, 0); quad(4, 4, 60, 60); glStencilFunc(0x202, 2, 255); color(1, 0, 1); quad(4, 4, 60, 60); break;
    case 15: { glEnable(DEPTH_TEST); color(1, 0, 0); quad(4, 4, 30, 30, 0.5f); quad(10, 10, 20, 20, -0.5f); glDepthFunc(0x207); glRasterPos2i(34, 4); glColorMask(0, 0, 0, 0);
      glCopyPixels(x + 4, y + 4, 26, 26, 0x1801); glColorMask(1, 1, 1, 1); glDepthFunc(0x201); color(1, 1, 1); quad(32, 0, 64, 32); break; }
    case 16: color(0.6f, 0.2f, 1); quad(4, 4, 40, 40); glEnable(0xbf2); glLogicOp(0x1506); color(1, 1, 0); quad(20, 20, 60, 60); quad(30, 30, 50, 50); break;
    case 17: { static const W all[] = {0x1500, 0x1501, 0x1502, 0x1504, 0x1505, 0x1507, 0x1508, 0x1509, 0x150a, 0x150b, 0x150c, 0x150d, 0x150e, 0x150f, 0x1503, 0x1506};
      color(0.8f, 0.4f, 0.2f); quad(0, 0, 64, 64); glEnable(0xbf2); color(0.6f, 0.6f, 0.9f); for (int i = 0; i < 16; i++) { glLogicOp(all[i]); quad(i % 4 * 16.f + 2, i / 4 * 16.f + 2, i % 4 * 16.f + 14, i / 4 * 16.f + 14); } break; }
    case 18: { static B holes[128]; for (int i = 0; i < 128; i++) holes[i] = (B)(i / 4 % 8 < 4 ? 0xf0 >> (i % 4) : i); glEnable(0xb42); glPolygonStipple(holes); color(1, 1, 1); quad(4, 4, 60, 60); break; }
    case 19: { glEnable(0xb24); static const F at[][2] = {{4, 6.5f}, {60, 6.5f}, {4, 14.5f}, {60, 14.5f}, {6.5f, 20}, {6.5f, 60}};
      glLineStipple(1, 0x0f3f); lines(LINES, at, 2); glLineStipple(3, 0x5555); color(1, 1, 0); lines(LINES, at + 2, 2); glLineStipple(2, 0x00ff); color(0, 1, 0); glLineWidth(4); lines(LINES, at + 4, 2);
      static const F around[][2] = {{20.5f, 24.5f}, {58.5f, 24.5f}, {58.5f, 58.5f}, {20.5f, 58.5f}}; glLineWidth(1); glLineStipple(1, 0x3fff); color(0, 1, 1); lines(LOOP, around, 4); break; }
    case 20: { static const F at[][2] = {{8, 10}, {56, 10}, {8, 20}, {56, 20}, {8, 30}, {56, 56}, {14, 34}, {14, 60}}; for (int i = 0; i < 4; i++) { glLineWidth(1.f + 2 * i); color(1, i / 3.f, 0); lines(LINES, at + 2 * i, 2); } break; }
    case 21: glPolygonMode(0x408, 0x1b01); quad(4.5f, 4.5f, 28.5f, 28.5f); glBegin(POLYGON); glVertex2f(36.5f, 4.5f); glEdgeFlag(0); glVertex2f(58.5f, 4.5f); glEdgeFlag(1); glVertex2f(58.5f, 28.5f); glVertex2f(36.5f, 28.5f); glEnd();
      glBegin(QUAD_STRIP); for (int i = 0; i < 4; i++) { glVertex2f(6.5f + 16 * i, 36.5f); glVertex2f(6.5f + 16 * i, 58.5f); } glEnd(); break;
    case 22: glPolygonMode(0x408, 0x1b00); glPointSize(4); color(1, 1, 0); quad(10, 10, 54, 54); glBegin(FAN); color(0, 1, 1); glVertex2f(32, 32); glVertex2f(40, 24); glVertex2f(40, 40); glVertex2f(24, 40); glEnd(); break;
    case 23: glPolygonMode(0x408, 0x1b01); glEnable(0xb44); quad(4.5f, 4.5f, 28.5f, 28.5f); color(1, 0, 0); quad(58.5f, 4.5f, 36.5f, 28.5f); glCullFace(0x404); color(0, 1, 0); quad(58.5f, 36.5f, 36.5f, 58.5f); break;
    case 24: { U name = texture(TEXTURE_3D); for (int i = 0; i < 4 * 4 * 4; i++) { pixels[4 * i] = (B)(i % 4 * 80); pixels[4 * i + 1] = (B)(i / 4 % 4 * 80); pixels[4 * i + 2] = (B)(i / 16 * 80); pixels[4 * i + 3] = 255; }
      glTexImage3D(TEXTURE_3D, 0, 4, 4, 4, 4, 0, RGBA, BYTES, pixels); static const B red[] = {255, 0, 0, 255, 255, 0, 0, 255}; glTexSubImage3D(TEXTURE_3D, 0, 1, 1, 2, 2, 1, 1, RGBA, BYTES, red);
      for (int i = 0; i < 4; i++) { F u = i % 2 * 32.f + 2, v = i / 2 * 32.f + 2, r = i / 4.f + 0.1f; glBegin(QUADS); glTexCoord3f(0, 0, r); glVertex2f(u, v); glTexCoord3f(1, 0, r); glVertex2f(u + 28, v); glTexCoord3f(1, 1, r); glVertex2f(u + 28, v + 28); glTexCoord3f(0, 1, r); glVertex2f(u, v + 28); glEnd(); }
      glDisable(TEXTURE_3D); glDeleteTextures(1, &name); break; }
    case 25: { color(1, 0, 0); quad(0, 0, 8, 16); color(0, 1, 0); quad(8, 0, 16, 8); U name = texture(TEXTURE_3D); glTexImage3D(TEXTURE_3D, 0, 4, 16, 16, 2, 0, RGBA, BYTES, pixels); glCopyTexSubImage3D(TEXTURE_3D, 0, 0, 0, 1, x, y, 16, 16);
      color(1, 1, 1); glBegin(QUADS); glTexCoord3f(0, 0, 0.75f); glVertex2f(24, 24); glTexCoord3f(1, 0, 0.75f); glVertex2f(56, 24); glTexCoord3f(1, 1, 0.75f); glVertex2f(56, 56); glTexCoord3f(0, 1, 0.75f); glVertex2f(24, 56); glEnd(); glDisable(TEXTURE_3D); glDeleteTextures(1, &name); break; }
    case 26: { fill(16, 16, 4); U name = texture(TEXTURE_2D); glPixelStorei(0xcf2, 16); glPixelStorei(0xcf3, 4); glPixelStorei(0xcf4, 3); glTexImage2D(TEXTURE_2D, 0, 4, 8, 8, 0, RGBA, BYTES, pixels); quad(4, 4, 60, 60); glDeleteTextures(1, &name); break; }
    case 27: { static W wide[16]; for (int i = 0; i < 16; i++) wide[i] = (W)(i * 4369 >> 8 | i * 4369 << 8); for (int i = 0; i < 16; i++) wide[i] = (W)(i * 17); U name = texture(TEXTURE_2D); glPixelStorei(0xcf0, 1); glTexImage2D(TEXTURE_2D, 0, 0x1909, 4, 4, 0, 0x1909, 0x1403, wide); quad(4, 4, 60, 60); glDeleteTextures(1, &name); break; }
    case 28: glEnable(0xc11); glScissor(x, y, CELL, CELL); glClearAccum(0, 0, 0.25f, 0); glClear(0x200); color(1, 0, 0); quad(4, 4, 40, 40); glAccum(0x100, 0.5f); color(0, 1, 0); quad(20, 20, 60, 60); glAccum(0x100, 0.5f); glAccum(0x102, 1); break;
    case 29: glEnable(0xc11); glScissor(x + 8, y + 8, 48, 48); glColorMask(1, 0, 0, 1); glClearColor(1, 1, 1, 1); glClear(0x4000); glColorMask(1, 1, 1, 1); glEnable(STENCIL_TEST); glStencilMask(0xf0); glClearStencil(255); glClear(0x400); glStencilMask(255);
      glStencilFunc(0x202, 0xf0, 255); color(0, 1, 0); quad(20, 20, 44, 64); break;
    case 30: { static const F blue[] = {0.1f, 0.2f, 0.9f, 1}; lit(8); glMaterialfv(0x405, 0x1602, blue); glLightModeli(0xb52, 1); glRotatef(180, 0, 1, 0); glTranslatef(0.9f, 0, 0); glScalef(0.45f, 1, 1); sheet(); glLoadIdentity(); glTranslatef(0.9f, 0, -2); glScalef(0.45f, 1, 1); sheet(); break; }
    case 31: lit(10); glLightModeli(0xb51, 1); sheet(); break;
    case 32: lit(10); glEnable(TEXTURE_2D); glBindTexture(TEXTURE_2D, checks); glLightModeli(0x81f8, 0x81fa); sheet(); break;
    case 33: lit(10); glEnable(TEXTURE_2D); glBindTexture(TEXTURE_2D, checks); sheet(); break;
    case 34: { static const struct { F s, t; B c[4]; F x, y, z; } v[4] = {{0, 0, {255, 0, 0, 255}, 4, 4, 0}, {1, 0, {0, 255, 0, 255}, 60, 4, 0}, {1, 1, {255, 255, 255, 255}, 60, 60, 0}, {0, 1, {0, 0, 255, 255}, 4, 60, 0}};
      glPushClientAttrib(~0u); glEnable(TEXTURE_2D); glBindTexture(TEXTURE_2D, checks); glInterleavedArrays(0x2a29, 0, v); glDrawArrays(QUADS, 0, 4); glPopClientAttrib(); break; }
    case 35: { static const S s[] = {4, 4}, s3[] = {28, 4, 0}, s4[] = {56, 56, 0, 2}; static const int i2[] = {36, 4}, i3[] = {60, 4, 0}, i4[] = {120, 56, 0, 2}; static const D d2[] = {4, 36}, d3[] = {28, 36, 0}, d4[] = {14, 30, 0, 0.5}; static const F f4[] = {2, 30, 0, 0.5f};
      glBegin(QUADS); glVertex2sv(s); glVertex3sv(s3); glVertex4sv(s4); glVertex2s(4, 28); color(1, 0, 0); glVertex2iv(i2); glVertex3iv(i3); glVertex4iv(i4); glVertex3i(36, 28, 0);
      color(0, 1, 0); glVertex2dv(d2); glVertex3dv(d3); glVertex4dv(d4); glVertex4fv(f4); color(1, 1, 0); glVertex4d(36, 36, 0, 1); glVertex4i(120, 72, 0, 2); glVertex4s(60, 60, 0, 1); glVertex3s(36, 60, 0); glEnd(); break; }
    case 36: { static const F a[] = {4, 4}, b[] = {20, 20}; static const D c[] = {24, 4}, d[] = {40, 20}; static const int e[] = {44, 4}, f[] = {60, 20}; static const S g[] = {4, 24}, h[] = {20, 40};
      glRectfv(a, b); color(1, 0, 0); glRectdv(c, d); color(0, 1, 0); glRectiv(e, f); color(0, 0, 1); glRectsv(g, h); color(1, 1, 0); glRectf(24, 24, 40, 40); color(0, 1, 1); glRectd(44, 24, 60, 40); color(1, 0, 1); glRecti(4, 44, 20, 60); color(0.5f, 0.5f, 0.5f); glRects(24, 44, 40, 60); break; }
    case 37: { static const B b[] = {127, 64, 0, 127}; static const D d[] = {0.2, 0.4, 0.8, 1}; static const int i[] = {0x7fffffff, 0, 0x40000000, 0x7fffffff}; static const S s[] = {0, 32767, 16384, 32767}; static const U u[] = {~0u, 0x80000000, 0, ~0u}; static const W w[] = {0, 32768, 65535, 65535};
      for (int k = 0; k < 24; k++) { switch (k) { case 0: glColor3b(127, 0, 64); break; case 1: glColor3bv(b); break; case 2: glColor3d(1, 0.5, 0); break; case 3: glColor3dv(d); break; case 4: glColor3i(0, 0x7fffffff, 0); break; case 5: glColor3iv(i); break; case 6: glColor3s(32767, 0, 0); break; case 7: glColor3sv(s); break;
        case 8: glColor3ui(~0u, 0, ~0u); break; case 9: glColor3uiv(u); break; case 10: glColor3us(65535, 65535, 0); break; case 11: glColor3usv(w); break; case 12: glColor4b(0, 127, 0, 127); break; case 13: glColor4bv(b); break; case 14: glColor4d(0, 0.5, 1, 1); break; case 15: glColor4dv(d); break;
        case 16: glColor4i(0, 0, 0x7fffffff, 0x7fffffff); break; case 17: glColor4iv(i); break; case 18: glColor4s(32767, 32767, 0, 32767); break; case 19: glColor4sv(s); break; case 20: glColor4ui(0, ~0u, ~0u, ~0u); break; case 21: glColor4uiv(u); break; case 22: glColor4us(65535, 0, 0, 65535); break; default: glColor4usv(w); }
        glRecti(k % 5 * 12 + 2, k / 5 * 12 + 2, k % 5 * 12 + 12, k / 5 * 12 + 12); } break; }
    case 38: { static const F f1[] = {1}, f4[] = {0, 2, 0, 2}; static const S s1[] = {0}, s3[] = {1, 1, 0}; static const int i2[] = {1, 0}, i4[] = {2, 2, 0, 2}; static const D d3[] = {0, 1, 0}; glEnable(TEXTURE_2D); glBindTexture(TEXTURE_2D, checks); glBegin(QUADS);
      glTexCoord1sv(s1); glVertex2f(4, 4); glTexCoord1fv(f1); glVertex2f(28, 4); glTexCoord4iv(i4); glVertex2f(28, 28); glTexCoord4fv(f4); glVertex2f(4, 28); glTexCoord1i(0); glVertex2f(36, 4); glTexCoord2iv(i2); glVertex2f(60, 4); glTexCoord3sv(s3); glVertex2f(60, 28); glTexCoord3dv(d3); glVertex2f(36, 28);
      glTexCoord1d(0); glVertex2f(4, 36); glTexCoord2d(1, 0); glVertex2f(28, 36); glTexCoord2s(1, 1); glVertex2f(28, 60); glTexCoord3i(0, 1, 0); glVertex2f(4, 60); glTexCoord4d(0, 0, 0, 1); glVertex2f(36, 36); glMultiTexCoord1f(0x84c0, 1); glVertex2f(60, 36); glTexCoord4s(1, 1, 0, 1); glVertex2f(60, 60); glTexCoord2d(0, 1); glVertex2f(36, 60); glEnd(); break; }
    case 39: { static const F m[] = {0.5f, 0, 0, 10, 0, 0.5f, 0, 20, 0, 0, 1, 0, 0, 0, 0, 1}; static const D t[] = {1, 0, 0, 20, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1}; glLoadTransposeMatrixf(m); glMultTransposeMatrixd(t); quad(0, 0, 60, 60); break; }
    case 40: { for (int i = 0; i < 8; i++) { color(i / 7.f, 1 - i / 7.f, i % 2); quad(i * 8.f, 0, i * 8.f + 8, 4); } color(1, 1, 1); U name = texture(0xde0); glCopyTexImage1D(0xde0, 0, RGBA, x, y + 1, 64, 0); glCopyTexSubImage1D(0xde0, 0, 0, x + 48, y + 1, 8);
      glBegin(QUADS); glTexCoord2f(0, 0); glVertex2f(0, 10); glVertex2f(64, 10); glTexCoord2f(1, 0); glVertex2f(64, 61); glVertex2f(0, 61); glEnd(); glDisable(0xde0); glDeleteTextures(1, &name); break; }
    case 41: glShadeModel(0x1d00); static const U modes[] = {QUADS, POLYGON, FAN, QUAD_STRIP}; for (U mode : modes) { F u = mode == QUADS || mode == FAN ? 4.f : 36.f, v = mode == QUADS || mode == POLYGON ? 4.f : 36.f; static const int across[] = {0, 24, 24, 0}, up[] = {0, 0, 24, 24}; glBegin(mode);
      for (int i = 0; i < 4; i++) { int c = mode == QUAD_STRIP && i > 1 ? 5 - i : i; color(i == 0, i == 1 || i == 3, i > 1); glVertex2f(u + across[c], v + up[c]); } glEnd(); } break;
    case 42: { glEnable(TEXTURE_2D); glBindTexture(TEXTURE_2D, checks); quad(4, 4, 28, 28); glDisable(TEXTURE_2D); glPixelStorei(0xd03, 2); glPixelStorei(0xd02, 40); glPixelStorei(0xcf3, 2); glPixelStorei(0xcf2, 40); glGetTexImage(TEXTURE_2D, 0, 0x80e0, BYTES, pixels); glPixelZoom(3, 3); glRasterPos2i(32, 32); glDrawPixels(8, 8, 0x80e0, BYTES, pixels); glPixelZoom(1, 1); glPixelStorei(0xd03, 0); glPixelStorei(0xd02, 0); break; }
    case 43: { static const B blocks[2][8] = {{0, 0xf8, 0x1f, 0, 0x1b, 0x1b, 0x1b, 0x1b}, {0xe0, 7, 0, 0xf8, 0, 0x55, 0xaa, 0xff}}; static B again[16]; U name = texture(TEXTURE_2D); glCompressedTexImage2D(TEXTURE_2D, 0, 0x83f0, 8, 4, 0, 16, blocks); glGetCompressedTexImage(TEXTURE_2D, 0, again);
      glCompressedTexImage2D(TEXTURE_2D, 0, 0x83f0, 8, 4, 0, 16, again); quad(4, 4, 60, 28); glGetTexImage(TEXTURE_2D, 0, RGBA, BYTES, pixels); glDisable(TEXTURE_2D); glPixelZoom(7, 6); glRasterPos2i(4, 36); glDrawPixels(8, 4, RGBA, BYTES, pixels); glPixelZoom(1, 1); glDeleteTextures(1, &name); break; }
    case 44: { static W small[32 * 32]; color(0.2f, 0.3f, 0.1f); quad(0, 0, 20, 32); color(1, 0, 0.6f); quad(20, 0, 32, 32); glReadPixels(x, y, 32, 32, 0x1909, BYTES, pixels); glReadPixels(x, y, 32, 32, RGB, 0x8363, small); glRasterPos2i(32, 0); glDrawPixels(32, 32, 0x1909, BYTES, pixels); glRasterPos2i(16, 32); glDrawPixels(32, 32, RGB, 0x8363, small); break; }
    case 45: { static const F green[] = {0, 0.8f, 0, 1}, to[] = {0, 0, 1, 0}; glEnable(0xb50); glEnable(0x4000); glLightfv(0x4000, 0x1203, to); glMaterialfv(0x408, 0x1602, green); glPixelStorei(0xcf5, 1); glNormal3f(0, 0, 1); glRasterPos2i(4, 4); glBitmap(8, 12, 0, 0, 0, 0, letter);
      glRasterPos2i(-1, 20); glBitmap(8, 12, 0, 0, 0, 0, letter); glRasterPos2i(40, 40); glBitmap(8, 12, 0, 0, -10, -10, letter); glBitmap(8, 12, 0, 0, 0, 0, letter); break; }
    case 46: glDrawBuffer(0); quad(0, 0, 64, 64); glClear(0x4000); glDrawBuffer(0x405); color(1, 1, 0); quad(20, 20, 44, 44); break;
    case 47: { static const D s[] = {1 / 56.0, 0, 0, -4 / 56.0}; static const int t[] = {0, 1, 0, 0}; glEnable(TEXTURE_2D); glBindTexture(TEXTURE_2D, checks); glEnable(0xc60); glEnable(0xc61); glTexGend(0x2000, 0x2500, 0x2401); glTexGendv(0x2000, 0x2501, s); glTexGeni(0x2001, 0x2500, 0x2401); glTexGeniv(0x2001, 0x2501, t);
      glMatrixMode(0x1702); glScalef(1, 1 / 56.f, 1); glTranslatef(0, -4, 0); glMatrixMode(0x1700); quad(4, 4, 60, 60); break; }
  }
}

static void begin(int n) {
  glPushAttrib(0xfffff); glPushClientAttrib(1);
  glViewport(n % 8 * CELL, n / 8 * CELL, CELL, CELL);
  glMatrixMode(0x1701); glPushMatrix(); glLoadIdentity(); glOrtho(0, CELL, 0, CELL, -1, 1);
  glMatrixMode(0x1702); glPushMatrix(); glLoadIdentity();
  glMatrixMode(0x1700); glPushMatrix(); glLoadIdentity();
  color(1, 1, 1);
}
static void end() {
  glMatrixMode(0x1702); glPopMatrix(); glMatrixMode(0x1701); glPopMatrix(); glMatrixMode(0x1700); glPopMatrix();
  glPopClientAttrib(); glPopAttrib();
}

static void ask() {
  int v[16]; F f[256]; D d[16]; U u[64];
  auto whole = [&](const char *what, U name, int n) { glGetIntegerv(name, v); row(what, v, n); };
  auto real = [&](const char *what, U name, int n) { glGetFloatv(name, f); row(what, f, n, 100); };
  // Selection: two things in the way of a small volume, and one that is not.
  glMatrixMode(0x1701); glPushMatrix(); glLoadIdentity(); glOrtho(10, 20, 10, 20, -1, 1); glMatrixMode(0x1700); glPushMatrix(); glLoadIdentity();
  for (U &x : u) x = 0;
  glSelectBuffer(64, u); glRenderMode(0x1c02); glInitNames(); glPushName(1); quad(0, 0, 30, 30, 0.5f); glLoadName(2); quad(40, 40, 50, 50); glLoadName(3); glPushName(4); quad(12, 12, 14, 14, -0.5f); quad(12, 12, 14, 14, 0); glPopName(); glPopName();
  say("hits", glRenderMode(0x1c00));
  int near[] = {(int)u[0], (int)(u[1] >> 16), (int)(u[2] >> 16), (int)u[3], (int)u[4], (int)(u[5] >> 16), (int)(u[6] >> 16), (int)u[7], (int)u[8]}; row("records", near, 9);
  glSelectBuffer(3, u); glRenderMode(0x1c02); glInitNames(); glPushName(1); quad(0, 0, 30, 30); say("too many", glRenderMode(0x1c00));
  // Feedback, with a triangle that is cut.
  glLoadIdentity(); glMatrixMode(0x1701); glLoadIdentity(); glOrtho(0, 64, 0, 64, -1, 1); glMatrixMode(0x1700); glViewport(0, 0, 64, 64);
  glFeedbackBuffer(256, 0x601, f); glRenderMode(0x1c01); glPassThrough(5); quad(8, 8, 24, 16, 0.5f); glBegin(LOOP); glVertex2f(1, 1); glVertex2f(9, 1); glVertex2f(9, 9); glEnd(); glBegin(LINES); glVertex2f(-32, 8); glVertex2f(32, 24); glEnd(); glRasterPos2i(7, 7); glBitmap(0, 0, 0, 0, 0, 0, 0);
  int count = glRenderMode(0x1c00); say("told", count); row("feedback", f, count > 0 ? count : 0, 10);
  glFeedbackBuffer(256, 0x602, f); glRenderMode(0x1c01); color(1, 0, 1); glBegin(0); glVertex3f(3, 4, 0); glEnd(); count = glRenderMode(0x1c00); row("colors", f, count > 0 ? count : 0, 10);
  glMatrixMode(0x1701); glPopMatrix(); glMatrixMode(0x1700); glPopMatrix();
  // Evaluators
  static const F line[] = {1, 2, 3, 4, 5, 6}; glMap1f(0xd97, 2, 4, 3, 2, line); glGetMapiv(0xd97, 0xa01, v); row("order", v, 1); glGetMapfv(0xd97, 0xa02, f); row("domain", f, 2); glGetMapdv(0xd97, 0xa00, d); row("points", d, 6);
  glMapGrid1f(5, 1, 2); whole("grid", 0xdd1, 1); real("grid domain", 0xdd0, 2);
  // Lists
  U list = glGenLists(3); say("lists", glIsList(list) && glIsList(list + 2) && !glIsList(list + 3)); glNewList(list, 0x1301); whole("made", 0xb30, 1); glLineWidth(3); glEndList(); real("width", 0xb21, 1); glDeleteLists(list, 3); say("deleted", glIsList(list)); glLineWidth(1);
  // Lights and materials
  static const int half[] = {0x40000000, 0x7fffffff, 0, 0x7fffffff}, place[] = {1, 2, 3, 1}; static const int sides[] = {1};
  glLoadIdentity(); glTranslatef(1, 1, 1); glLightiv(0x4001, 0x1201, half); glLightiv(0x4001, 0x1203, place); glGetLightfv(0x4001, 0x1201, f); row("light", f, 4, 100); glGetLightiv(0x4001, 0x1203, v); row("at", v, 4); glGetLightiv(0x4001, 0x1206, v); row("cutoff", v, 1); glLoadIdentity();
  glLightModeliv(0xb52, sides); whole("both sides", 0xb52, 1); glLightModeli(0xb52, 0); whole("model", 0x81f8, 1);
  glMaterialiv(0x405, 0x1202, half); glMateriali(0x404, 0x1601, 9); glGetMaterialfv(0x405, 0x1202, f); row("material", f, 4, 100); glGetMaterialiv(0x404, 0x1601, v); row("shine", v, 1); glGetMaterialfv(0x404, 0x1200, f); row("first", f, 4, 100);
  static const D plane[] = {1, 2, 3, 4}; glClipPlane(0x3001, plane); glGetClipPlane(0x3001, d); row("plane", d, 4);
  // Textures
  static const int tint[] = {0x7fffffff, 0, 0x7fffffff, 0}, by[] = {0x104}; glTexEnviv(ENV, 0x2201, tint); glTexEnviv(ENV, MODE, by); glGetTexEnvfv(ENV, 0x2201, f); row("tint", f, 4, 100); glGetTexEnviv(ENV, MODE, v); row("mode", v, 1); glTexEnvi(ENV, MODE, 0x2100);
  static const D eye[] = {1, 0, 2, 5}; glTexGendv(0x2002, 0x2502, eye); glGetTexGendv(0x2002, 0x2502, d); row("eye", d, 4); glGetTexGenfv(0x2001, 0x2501, f); row("object", f, 4); glGetTexGeniv(0x2002, 0x2500, v); row("generated", v, 1);
  glBindTexture(TEXTURE_2D, checks); glTexParameteriv(TEXTURE_2D, 0x1004, tint); glGetTexParameterfv(TEXTURE_2D, 0x1004, f); row("border", f, 4, 100); glGetTexParameteriv(TEXTURE_2D, 0x2801, v); row("least", v, 1); glGetTexLevelParameterfv(TEXTURE_2D, 0, 0x1001, f); row("height", f, 1);
  B there[2]; say("resident", glAreTexturesResident(1, &checks, there));
  // Pixels and the rest
  static const F map[] = {0, 0.25f, 0.5f, 1}; static const U two[] = {3, 9}; W small[4]; glPixelMapfv(0xc76, 4, map); glGetPixelMapfv(0xc76, f); row("map", f, 4, 100); static const W shorts[] = {5, 6, 7, 8}; glPixelMapusv(0xc71, 4, shorts); glGetPixelMapusv(0xc71, small); row("small", small, 4); glPixelMapuiv(0xc71, 2, two); glGetPixelMapuiv(0xc71, u); row("stencils", u, 2); whole("sizes", 0xcb6, 1);
  whole("client depth", 0xbb1, 1); glPushClientAttrib(1); whole("client depth", 0xbb1, 1); glPixelStorei(0xcf2, 9); glPopClientAttrib(); whole("length", 0xcf2, 1); whole("depth", 0xbb0, 1);
  void *p; glVertexPointer(3, REAL, 16, f); glGetPointerv(0x808e, &p); say("pointer", p == f); whole("array", 0x807a, 1); whole("array type", 0x807b, 1); whole("array stride", 0x807c, 1); say("array on", glIsEnabled(0x8074));
  B holes[128], again[128]; for (int i = 0; i < 128; i++) holes[i] = (B)(i * 7); glPolygonStipple(holes); glGetPolygonStipple(again); bool same = true; for (int i = 0; i < 128; i++) same &= holes[i] == again[i]; say("stipple", same);
  glRasterPos4d(0.5, 0.5, 0, 1); whole("raster valid", 0xb08, 1); glRasterPos2i(5, 5); whole("raster valid", 0xb08, 1); glLineStipple(3, 0x1234); whole("line pattern", 0xb25, 1); whole("repeat", 0xb26, 1); glHint(0xc50, 0x1102); whole("hint", 0xc50, 1);
  whole("logic", 0xbf0, 1); whole("stencil mask", 0xb98, 1); whole("draw buffer", 0xc01, 1); whole("dither", 0xbd0, 1); whole("poly mode", 0xb40, 2); glNormal3b(127, 0, 0); real("normal", 0xb02, 3); static const S n[] = {0, 32767, 0}; glNormal3sv(n); real("normal", 0xb02, 3); glNormal3d(0, 0.5, 0.25); real("normal", 0xb02, 3); glIndexf(7); real("index", 0xb01, 1);
  glGetIntegerv(0xb00, v); say("whole color", v[0] >> 24); static const int fog[] = {0x7fffffff, 0, 0, 0}; glFogiv(0xb66, fog); real("fog", 0xb66, 4);
  // Errors, of which the first is told
  say("error", glGetError()); glLightModeli(0x1234, 1); glPixelStorei(0xcf5, 3); say("error", glGetError()); say("error", glGetError()); glNewList(0, 0x1300); say("error", glGetError()); glEndList(); say("error", glGetError()); glPopClientAttrib(); say("error", glGetError()); glLineWidth(0); say("error", glGetError()); glMap1f(0xd97, 1, 1, 3, 2, line); say("error", glGetError());
  glSelectBuffer(64, u); glRenderMode(0x1c02); glLoadName(1); say("error", glGetError()); glPopName(); say("error", glGetError()); glRenderMode(0x1c00);
}

static long SC window(void *w, U m, U a, long b) { return DefWindowProcA(w, m, a, b); }

extern "C" void start() {
  struct { U style; long(SC *procedure)(void *, U, U, long); int a, b; void *instance, *icon, *cursor, *brush; const char *menu, *name; } c = {};
  c.style = 0x20; c.procedure = window; c.instance = GetModuleHandleA(0); c.name = "rest";
  RegisterClassA(&c);
  void *w = CreateWindowExA(0, "rest", "rest", 0x90000000, 0, 0, SIZE, SIZE, 0, 0, c.instance, 0);
  void *dc = GetDC(w), *library = LoadLibraryA("opengl32.dll");
  struct { W size, version; U flags; B type, bits, rest[8], accumulated, more[4], depth, stencil, last[3]; U masks[3]; } f = {40, 1, 0x25, 0, 32, {}, 64, {}, 24, 8};
  SetPixelFormat(dc, ChoosePixelFormat(dc, &f), &f);
#define LOAD(result, name, arguments) name = (result(SC *) arguments)GetProcAddress(library, #name); if (!name) text("no " #name "\n");
  FUNCTIONS(LOAD)
  say("fonts", GetProcAddress(library, "wglUseFontBitmaps") != 0);
  say("current", wglMakeCurrent(dc, wglCreateContext(dc)));
#define EXTRA(result, name, arguments) name = (result(SC *) arguments)wglGetProcAddress(#name); if (!name) text("no " #name "\n");
  EXTENSIONS(EXTRA)
  fill(8, 8, 4); checks = texture(TEXTURE_2D); glTexImage2D(TEXTURE_2D, 0, 4, 8, 8, 0, RGBA, BYTES, pixels); glDisable(TEXTURE_2D);
  glClearColor(0.1f, 0.1f, 0.2f, 1); glClear(0x4500);
  static char errors[64]; int bad = 0;
  for (int n = 0; n < 48; n++) { begin(n); draw(n, n % 8 * CELL, n / 8 * CELL); end(); if (glGetError()) errors[bad++] = (char)n; }
  row("bad", errors, bad);
  ask();
  glPixelStorei(0xd05, 4); glPixelStorei(0xd04, 0);
  glReadPixels(0, 0, SIZE, SIZE, RGBA, BYTES, picture);
  say("layers", wglDescribeLayerPlane(dc, 1, 1, 0, 0));
  say("swapped", wglSwapLayerBuffers(dc, 1));
  file("picture.bin", picture, sizeof picture);
  file("report.txt", report, written);
  ExitProcess(0);
}
