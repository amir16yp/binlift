// What OpenGL 1.4 and 1.5 added: blending by parts, a second color, many draws
// at once, the raster position in the window, a coordinate for fog, points that
// shrink, textures of depths and counting what is drawn. Each square is read back and has a
// green bar under it if it is right, a red one if not; report.txt has what can
// be asked without a page to draw on.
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


#define FUNCTIONS(F) \
  F(void *, wglCreateContext, (void *)) F(int, wglMakeCurrent, (void *, void *)) F(void *, wglGetProcAddress, (const char *)) \
  F(void, glEnable, (U)) F(void, glDisable, (U)) F(void, glViewport, (int, int, int, int)) F(void, glScissor, (int, int, int, int)) \
  F(void, glClear, (U)) F(void, glClearColor, (float, float, float, float)) F(void, glBegin, (U)) F(void, glEnd, ()) \
  F(void, glVertex2f, (float, float)) F(void, glColor4f, (float, float, float, float)) F(void, glBlendFunc, (U, U)) \
  F(void, glEnableClientState, (U)) F(void, glDisableClientState, (U)) F(void, glVertexPointer, (int, U, int, const void *)) \
  F(void, glDrawPixels, (int, int, U, U, const void *)) F(void, glReadPixels, (int, int, int, int, U, U, void *)) \
  F(U, glGenLists, (int)) F(void, glNewList, (U, U)) F(void, glEndList, ()) F(void, glCallList, (U)) \
  F(void, glGetIntegerv, (U, int *)) F(U, glGetError, ()) \
  F(const char *, glGetString, (U)) F(void, glVertex3f, (float, float, float)) F(void, glTexCoord3f, (float, float, float)) \
  F(void, glFogi, (U, int)) F(void, glFogf, (U, float)) F(void, glFogfv, (U, const float *)) F(void, glPointSize, (float)) \
  F(void, glGenTextures, (int, U *)) F(void, glBindTexture, (U, U)) F(void, glTexParameteri, (U, U, int)) F(void, glTexEnvi, (U, U, int)) \
  F(void, glTexImage2D, (U, int, int, int, int, int, U, U, const void *)) F(void, glCopyTexImage2D, (U, int, U, int, int, int, int, int)) \
  F(void, glGetTexParameteriv, (U, U, int *))
#define EXTENSIONS(F) \
  F(void, glBlendColor, (float, float, float, float)) F(void, glBlendEquation, (U)) F(void, glBlendEquationSeparate, (U, U)) \
  F(void, glBlendFuncSeparate, (U, U, U, U)) F(void, glSecondaryColor3f, (float, float, float)) F(void, glSecondaryColor3ubv, (const B *)) \
  F(void, glSecondaryColorPointer, (int, U, int, const void *)) F(void, glMultiDrawArrays, (U, const int *, const int *, int)) \
  F(void, glMultiDrawElements, (U, const int *, U, const void *const *, int)) F(void, glWindowPos2i, (int, int)) \
  F(void, glFogCoordf, (float)) F(void, glFogCoordPointer, (U, int, const void *)) F(void, glPointParameterfv, (U, const float *)) \
  F(void, glGenQueries, (int, U *)) F(void, glBeginQuery, (U, U)) F(void, glEndQuery, (U)) F(void, glGetQueryObjectuiv, (U, U, U *)) \
  F(void, glGetQueryiv, (U, U, int *)) F(void, glActiveTexture, (U))
#define DECLARE(result, name, arguments) static result(SC *name) arguments;
FUNCTIONS(DECLARE)
EXTENSIONS(DECLARE)

static void glDrawArraysQuad() { static const float all[] = {-1, -1, 1, -1, 1, 1, -1, -1, 1, 1, -1, 1}; glVertexPointer(2, 0x1406, 0, all); const int first = 0, count = 6; glMultiDrawArrays(4, &first, &count, 1); }
static char report[4096];
static U written;
static void say(const char *what, int v) {
  while (*what) report[written++] = *what++;
  report[written++] = ' ';
  if (v < 0) { report[written++] = '-'; v = -v; }
  char d[12]; int n = 0;
  do d[n++] = (char)('0' + v % 10); while (v /= 10);
  while (n) report[written++] = d[--n];
  report[written++] = '\n';
}
static void quad() { glBegin(7); glVertex2f(-1, -1); glVertex2f(1, -1); glVertex2f(1, 1); glVertex2f(-1, 1); glEnd(); }
static int tile_x(int n) { return n % 4 * 64; }
static int tile_y(int n) { return n / 4 * 64; }
static void tile(int n, float r, float g, float b, float a) {
  glViewport(tile_x(n) + 4, tile_y(n) + 12, 56, 48); glScissor(tile_x(n) + 4, tile_y(n) + 12, 56, 48);
  glClearColor(r, g, b, a); glClear(0x4000);
}
static bool near(int a, int b) { return a - b < 4 && b - a < 4; }
static bool pixel(int x, int y, int r, int g, int b, int a) {
  B p[4] = {};
  glReadPixels(x, y, 1, 1, 0x1908, 0x1401, p);
  return near(p[0], r) && near(p[1], g) && near(p[2], b) && (a < 0 || near(p[3], a));
}
static void verdict(int n, bool right) {
  glDisable(0xbe2); glDisable(0x8458);
  glScissor(tile_x(n) + 4, tile_y(n) + 2, 56, 6); glClearColor(right ? 0.f : 1.f, right ? 1.f : 0.f, 0, 1); glClear(0x4000);
}
static bool middle(int n, int r, int g, int b, int a = -1) { return pixel(tile_x(n) + 32, tile_y(n) + 36, r, g, b, a); }

static long SC window(void *w, U m, U a, long b) { return DefWindowProcA(w, m, a, b); }
extern "C" void start() {
  struct { U style; long(SC *procedure)(void *, U, U, long); int a, b; void *instance, *icon, *cursor, *brush; const char *menu, *name; } c = {};
  c.style = 0x20; c.procedure = window; c.instance = GetModuleHandleA(0); c.name = "newer";
  RegisterClassA(&c);
  void *w = CreateWindowExA(0, "newer", "newer", 0x90000000, 0, 0, 256, 320, 0, 0, c.instance, 0);
  void *dc = GetDC(w), *library = LoadLibraryA("opengl32.dll");
  struct { W size, version; U flags; B type, bits, rest[8], accumulated, more[4], depth, stencil, last[3]; U masks[3]; } f = {40, 1, 0x25, 0, 32, {}, 0, {}, 24, 8};
  SetPixelFormat(dc, ChoosePixelFormat(dc, &f), &f);
#define LOAD(result, name, arguments) name = (result(SC *) arguments)GetProcAddress(library, #name); if (!name) say("no " #name, 0);
  FUNCTIONS(LOAD)
  wglMakeCurrent(dc, wglCreateContext(dc));
#define EXTRA(result, name, arguments) name = (result(SC *) arguments)wglGetProcAddress(#name); if (!name) say("no " #name, 0);
  EXTENSIONS(EXTRA)

  int v[4];
  { const char *version = glGetString(0x1f02); say("version", (version[0] - 48) * 10 + version[2] - 48); }
  auto ask = [&](const char *what, U name) { v[0] = -1; glGetIntegerv(name, v); say(what, v[0]); };
  glBlendFuncSeparate(0x302, 0x303, 1, 0); ask("source", 0x80c9); ask("target", 0x80c8); ask("source of alpha", 0x80cb); ask("target of alpha", 0x80ca);
  glBlendEquationSeparate(0x8007, 0x8008); ask("equation", 0x8009); ask("equation of alpha", 0x883d);
  glBlendEquation(0x1234); say("no such equation", glGetError());
  glBlendEquation(0x8006); glBlendFunc(1, 0); ask("source of alpha", 0x80cb);
  static const B green[3] = {0, 255, 0};
  glSecondaryColor3ubv(green); glGetIntegerv(0x8459, v); say("second color is green", v[0] == 0 && v[1] > 0 && v[2] == 0);
  glSecondaryColor3f(0, 0, 0);
  say("error", glGetError());

  glClearColor(0, 0, 0, 1); glClear(0x4000); glEnable(0xc11);
  static const float corners[] = {-1, -1, 1, -1, -1, 1, 1, -1, 1, 1, -1, 1};
  glEnableClientState(0x8074); glVertexPointer(2, 0x1406, 0, corners);

  tile(0, 0, 0, 0, 1); glEnable(0xbe2); glBlendColor(.5f, .25f, 1, 1); glBlendFunc(0x8001, 0); glColor4f(1, 1, 1, 1); quad(); verdict(0, middle(0, 128, 64, 255));
  tile(1, 0, 0, 0, 1); glEnable(0xbe2); glBlendColor(0, 0, 0, .25f); glBlendFunc(0x8003, 0); glColor4f(1, 1, 1, 1); quad(); verdict(1, middle(1, 64, 64, 64));
  tile(2, .8f, .8f, .8f, 1); glEnable(0xbe2); glBlendEquation(0x800b); glBlendFunc(1, 1); glColor4f(.2f, .4f, .6f, 1); quad(); verdict(2, middle(2, 153, 102, 51));
  tile(3, .4f, .4f, .4f, 1); glEnable(0xbe2); glBlendEquation(0x8008); glColor4f(.8f, .2f, .2f, 1); quad(); verdict(3, middle(3, 204, 102, 102));
  glBlendEquation(0x8006);
  tile(4, 0, 0, 0, .2f); glEnable(0xbe2); glBlendFuncSeparate(1, 0, 0, 1); glColor4f(1, .5f, 0, 1); quad(); verdict(4, middle(4, 255, 128, 0, 51));
  glBlendFunc(1, 0);
  tile(5, 0, 0, 0, 1); glEnable(0x8458); glColor4f(.2f, 0, 0, 1); glSecondaryColor3f(0, .6f, 0); quad(); verdict(5, middle(5, 51, 153, 0));
  static const B blue[18] = {0, 0, 200, 0, 0, 200, 0, 0, 200, 0, 0, 200, 0, 0, 200, 0, 0, 200};
  tile(6, 0, 0, 0, 1); glEnable(0x8458); glSecondaryColorPointer(3, 0x1401, 0, blue); glEnableClientState(0x845e); glColor4f(.2f, 0, 0, 1);
  { const int first = 0, count = 6; glMultiDrawArrays(4, &first, &count, 1); } glDisableClientState(0x845e); verdict(6, middle(6, 51, 0, 200));
  glSecondaryColor3f(0, 0, 0);
  tile(7, 0, 0, 0, 1); glColor4f(1, 1, 1, 1);
  { static const int first[2] = {0, 3}, count[2] = {3, 3}; glMultiDrawArrays(4, first, count, 2); }
  verdict(7, pixel(tile_x(7) + 16, tile_y(7) + 24, 255, 255, 255, -1) && pixel(tile_x(7) + 48, tile_y(7) + 48, 255, 255, 255, -1));
  tile(8, 0, 0, 0, 1); glColor4f(0, 1, 1, 1);
  { static const W one[3] = {0, 1, 2}, two[3] = {3, 4, 5}; static const void *const both[2] = {one, two}; static const int count[2] = {3, 3}; glMultiDrawElements(4, count, 0x1403, both, 2); }
  verdict(8, pixel(tile_x(8) + 16, tile_y(8) + 24, 0, 255, 255, -1) && pixel(tile_x(8) + 48, tile_y(8) + 48, 0, 255, 255, -1));
  tile(9, 0, 0, 0, 1); glColor4f(1, 1, 1, 1);
  { static U yellow[16 * 16]; for (U &p : yellow) p = 0xff00ffff; glWindowPos2i(tile_x(9) + 24, tile_y(9) + 28); glDrawPixels(16, 16, 0x1908, 0x1401, yellow); }
  verdict(9, middle(9, 255, 255, 0));
  U list = glGenLists(1);
  glNewList(list, 0x1300); glEnable(0xbe2); glBlendEquation(0x800b); glBlendFunc(1, 1); glEnable(0x8458); glColor4f(0, 0, 0, 1); glSecondaryColor3f(.2f, .2f, .2f); quad(); glEndList();
  tile(10, .8f, .8f, .8f, 1); glCallList(list); verdict(10, middle(10, 153, 153, 153));
  say("error", glGetError());

  const float blue_fog[4] = {0, 0, 1, 1};
  glEnable(0xb60); glFogi(0xb65, 0x2601); glFogf(0xb63, 0); glFogf(0xb64, 1); glFogfv(0xb66, blue_fog); glFogi(0x8450, 0x8451); ask("fog goes by", 0x8450);
  tile(11, 0, 0, 0, 1); glColor4f(1, 0, 0, 1); glFogCoordf(.5f); quad(); glDisable(0xb60); verdict(11, middle(11, 128, 0, 128));
  static const float far_off[6] = {1, 1, 1, 1, 1, 1};
  tile(12, 0, 0, 0, 1); glEnable(0xb60); glFogCoordf(0); glFogCoordPointer(0x1406, 0, far_off); glEnableClientState(0x8457); glDrawArraysQuad(); glDisableClientState(0x8457); glDisable(0xb60); verdict(12, middle(12, 0, 0, 255));
  glFogi(0x8450, 0x8452);

  static const float quarters[3] = {4, 0, 0}, none[3] = {1, 0, 0};
  tile(13, 0, 0, 0, 1); glColor4f(1, 1, 1, 1); glPointSize(40); glPointParameterfv(0x8129, quarters); glBegin(0); glVertex2f(0, 0); glEnd(); glPointParameterfv(0x8129, none); glPointSize(1);
  verdict(13, pixel(tile_x(13) + 40, tile_y(13) + 36, 255, 255, 255, -1) && pixel(tile_x(13) + 46, tile_y(13) + 36, 0, 0, 0, -1));

  U names[3];
  glGenTextures(3, names);
  static float depths[16];
  for (int i = 0; i < 16; i++) depths[i] = i % 4 < 2 ? .25f : .75f;
  auto compare = [&](U name) {
    glBindTexture(0xde1, name); glTexParameteri(0xde1, 0x2801, 0x2600); glTexParameteri(0xde1, 0x2800, 0x2600);
    glTexParameteri(0xde1, 0x884c, 0x884e); glTexParameteri(0xde1, 0x884d, 0x203);
  };
  auto textured = [&](float r) {
    glEnable(0xde1); glColor4f(1, 1, 1, 1); glBegin(7);
    glTexCoord3f(0, 0, r); glVertex2f(-1, -1); glTexCoord3f(1, 0, r); glVertex2f(1, -1); glTexCoord3f(1, 1, r); glVertex2f(1, 1); glTexCoord3f(0, 1, r); glVertex2f(-1, 1);
    glEnd(); glDisable(0xde1);
  };
  compare(names[0]); glTexImage2D(0xde1, 0, 0x81a6, 4, 4, 0, 0x1902, 0x1406, depths);
  glGetTexParameteriv(0xde1, 0x884d, v); say("compared by", v[0]);
  tile(14, 0, 0, 0, 1); textured(.5f);
  verdict(14, pixel(tile_x(14) + 16, tile_y(14) + 36, 0, 0, 0, -1) && pixel(tile_x(14) + 48, tile_y(14) + 36, 255, 255, 255, -1));

  // The depths of a square in the lower left, as a shadow map is made.
  tile(15, 0, 0, 0, 1); glClear(0x100); glEnable(0xb71);
  glBegin(7); glVertex3f(-1, -1, -.5f); glVertex3f(0, -1, -.5f); glVertex3f(0, 0, -.5f); glVertex3f(-1, 0, -.5f); glEnd();
  compare(names[1]); glCopyTexImage2D(0xde1, 0, 0x81a6, tile_x(15) + 4, tile_y(15) + 12, 56, 48, 0); glDisable(0xb71);
  tile(15, 0, 0, 0, 1); textured(.5f);
  verdict(15, pixel(tile_x(15) + 16, tile_y(15) + 24, 0, 0, 0, -1) && pixel(tile_x(15) + 16, tile_y(15) + 48, 255, 255, 255, -1)
    && pixel(tile_x(15) + 48, tile_y(15) + 24, 255, 255, 255, -1));

  U queries[2] = {}, drawn = 99, hidden = 99;
  glGenQueries(2, queries);
  tile(16, 0, 0, 0, 1); glClear(0x100); glEnable(0xb71); glColor4f(1, .5f, 0, 1);
  glBeginQuery(0x8914, queries[0]); glGetQueryiv(0x8914, 0x8865, v); say("query is the first", v[0] == (int)queries[0]);
  glBeginQuery(0x8914, queries[1]); say("one at a time", glGetError()); quad(); glEndQuery(0x8914);
  glBeginQuery(0x8914, queries[1]); glBegin(7); glVertex3f(-1, -1, .5f); glVertex3f(1, -1, .5f); glVertex3f(1, 1, .5f); glVertex3f(-1, 1, .5f); glEnd(); glEndQuery(0x8914);
  glDisable(0xb71);
  glGetQueryObjectuiv(queries[0], 0x8866, &drawn); glGetQueryObjectuiv(queries[1], 0x8866, &hidden);
  verdict(16, drawn != 0 && drawn != 99 && hidden == 0);

  // The second unit takes the texture of the first.
  static const B red_one[4] = {255, 0, 0, 255}, green_one[4] = {0, 255, 0, 255};
  glBindTexture(0xde1, names[2]); glTexParameteri(0xde1, 0x2801, 0x2600); glTexImage2D(0xde1, 0, 0x1908, 1, 1, 0, 0x1908, 0x1401, red_one); glEnable(0xde1);
  glActiveTexture(0x84c1); glBindTexture(0xde1, names[0]); glTexParameteri(0xde1, 0x884c, 0); glTexImage2D(0xde1, 0, 0x1908, 1, 1, 0, 0x1908, 0x1401, green_one); glEnable(0xde1);
  glTexEnvi(0x2300, 0x2200, 0x8570); glTexEnvi(0x2300, 0x8571, 0x1e01); glTexEnvi(0x2300, 0x8580, 0x84c0);
  tile(17, 0, 0, 0, 1); glColor4f(1, 1, 1, 1); quad(); glDisable(0xde1); glActiveTexture(0x84c0); glDisable(0xde1);
  verdict(17, middle(17, 255, 0, 0));
  say("error", glGetError());

  SwapBuffers(dc);
  void *out = CreateFileA("report.txt", 0x40000000, 0, 0, 2, 0x80, 0);
  U n; WriteFile(out, report, written, &n, 0); CloseHandle(out);
  struct { void *window; U message; U a; long b; U time; int x, y; } m;
  for (int i = 0; i < 20; i++) { while (PeekMessageA(&m, 0, 0, 0, 1)) DispatchMessageA(&m); SwapBuffers(dc); Sleep(100); }
  ExitProcess(0);
}
