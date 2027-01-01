// OpenGL 2.1: framebuffer objects, buffers of pixels and textures of sRGB.
// Each square is read back and has a green bar under it if it is right, a red
// one if not; report.txt has what can be asked without a page to draw on.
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
  F(void, glVertex2f, (float, float)) F(void, glColor4f, (float, float, float, float)) F(void, glTexCoord3f, (float, float, float)) \
  F(void, glReadPixels, (int, int, int, int, U, U, void *)) F(void, glGetIntegerv, (U, int *)) F(U, glGetError, ()) \
  F(const char *, glGetString, (U)) F(void, glGenTextures, (int, U *)) F(void, glBindTexture, (U, U)) F(void, glTexParameteri, (U, U, int)) \
  F(void, glTexImage2D, (U, int, int, int, int, int, U, U, const void *)) F(void, glMaterialfv, (U, U, const float *)) \
  F(void, glDrawArrays, (U, int, int)) F(void, glStencilFunc, (U, int, U)) F(void, glStencilOp, (U, U, U)) F(void, glGetTexImage, (U, int, U, U, void *)) F(void, glCullFace, (U)) \
  F(void, glDrawBuffer, (U)) F(void, glVertex3f, (float, float, float))
#define EXTENSIONS(F) \
  F(U, glCreateShader, (U)) F(U, glCreateProgram, ()) F(void, glShaderSource, (U, int, const char *const *, const int *)) \
  F(void, glCompileShader, (U)) F(void, glGetShaderiv, (U, U, int *)) F(void, glGetShaderInfoLog, (U, int, int *, char *)) \
  F(void, glAttachShader, (U, U)) F(void, glBindAttribLocation, (U, U, const char *)) F(void, glLinkProgram, (U)) \
  F(void, glGetProgramiv, (U, U, int *)) F(void, glGetProgramInfoLog, (U, int, int *, char *)) F(void, glUseProgram, (U)) \
  F(void, glGenFramebuffers, (int, U *)) F(void, glBindFramebuffer, (U, U)) F(void, glFramebufferTexture2D, (U, U, U, U, int)) \
  F(U, glCheckFramebufferStatus, (U)) F(void, glGenRenderbuffers, (int, U *)) F(void, glBindRenderbuffer, (U, U)) \
  F(void, glRenderbufferStorage, (U, U, int, int)) F(void, glFramebufferRenderbuffer, (U, U, U, U)) \
  F(void, glBlitFramebuffer, (int, int, int, int, int, int, int, int, U, U)) F(void, glGenerateMipmap, (U)) \
  F(void, glDrawBuffers, (int, const U *)) F(void, glDeleteFramebuffers, (int, const U *)) F(void, glGenBuffers, (int, U *)) \
  F(void, glBindBuffer, (U, U)) F(void, glBufferData, (U, int, const void *, U)) F(void *, glMapBuffer, (U, U)) F(B, glUnmapBuffer, (U))
#define DECLARE(result, name, arguments) static result(SC *name) arguments;
FUNCTIONS(DECLARE)
EXTENSIONS(DECLARE)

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
  glBindFramebuffer(0x8d40, 0); glUseProgram(0); glDisable(0xde1); glDisable(0xb71); glDisable(0xbe2); glDisable(0xb90);
  glScissor(tile_x(n) + 4, tile_y(n) + 2, 56, 6); glClearColor(right ? 0.f : 1.f, right ? 1.f : 0.f, 0, 1); glClear(0x4000);
}
static bool middle(int n, int r, int g, int b, int a = -1) { return pixel(tile_x(n) + 32, tile_y(n) + 36, r, g, b, a); }

static U compiled(U kind, const char *text) {
  U s = glCreateShader(kind);
  glShaderSource(s, 1, &text, 0);
  glCompileShader(s);
  int ok = 0;
  glGetShaderiv(s, 0x8b81, &ok);
  if (!ok) { say("does not compile", (int)kind); char log[200]; int n = 0; glGetShaderInfoLog(s, 200, &n, log); for (int i = 0; i < n; i++) report[written++] = log[i]; }
  return s;
}
static U linked(const char *vertex, const char *fragment, const char *attribute = 0, U place = 0, const char *second = 0) {
  U p = glCreateProgram();
  if (vertex) glAttachShader(p, compiled(0x8b31, vertex));
  if (fragment) glAttachShader(p, compiled(0x8b30, fragment));
  if (second) glAttachShader(p, compiled(0x8b30, second));
  if (attribute) glBindAttribLocation(p, place, attribute);
  glLinkProgram(p);
  int ok = 0;
  glGetProgramiv(p, 0x8b82, &ok);
  if (!ok) { say("does not link", (int)p); char log[200]; int n = 0; glGetProgramInfoLog(p, 200, &n, log); for (int i = 0; i < n; i++) report[written++] = log[i]; }
  return p;
}
static void around(bool clockwise, float left, float right) {
  glBegin(7); glVertex2f(left, -1);
  if (clockwise) { glVertex2f(left, 1); glVertex2f(right, 1); glVertex2f(right, -1); }
  else { glVertex2f(right, -1); glVertex2f(right, 1); glVertex2f(left, 1); }
  glEnd();
}

static U texture(U format, int size, U layout, U kind) {
  U t;
  glGenTextures(1, &t); glBindTexture(0xde1, t); glTexParameteri(0xde1, 0x2801, 0x2600); glTexParameteri(0xde1, 0x2800, 0x2600);
  glTexImage2D(0xde1, 0, format, size, size, 0, layout, kind, 0);
  return t;
}
// A framebuffer of 64 by 64 with a texture for its color.
static U target(U *color) {
  U f;
  *color = texture(0x8058, 64, 0x1908, 0x1401);
  glGenFramebuffers(1, &f); glBindFramebuffer(0x8d40, f); glFramebufferTexture2D(0x8d40, 0x8ce0, 0xde1, *color, 0);
  return f;
}
static void into(U f) { glBindFramebuffer(0x8d40, f); glDisable(0xc11); glViewport(0, 0, 64, 64); glClearColor(0, 0, 0, 1); glClear(0x4100); }
static void shown(int n, U t) {
  glBindFramebuffer(0x8d40, 0); glUseProgram(0); glEnable(0xc11); tile(n, 0, 0, 0, 1);
  glBindTexture(0xde1, t); glEnable(0xde1); glColor4f(1, 1, 1, 1); glBegin(7);
  glTexCoord3f(0, 0, 0); glVertex2f(-1, -1); glTexCoord3f(1, 0, 0); glVertex2f(1, -1); glTexCoord3f(1, 1, 0); glVertex2f(1, 1); glTexCoord3f(0, 1, 0); glVertex2f(-1, 1);
  glEnd(); glDisable(0xde1);
}
static bool low(int n, int r, int g, int b) { return pixel(tile_x(n) + 32, tile_y(n) + 20, r, g, b, -1); }
static bool high(int n, int r, int g, int b) { return pixel(tile_x(n) + 32, tile_y(n) + 52, r, g, b, -1); }
static bool read_is(int x, int y, int r, int g, int b) { return pixel(x, y, r, g, b, -1); }
static void part(float l, float b, float r, float t) { glBegin(7); glVertex2f(l, b); glVertex2f(r, b); glVertex2f(r, t); glVertex2f(l, t); glEnd(); }
static void at_depth(float z) { glBegin(7); glVertex3f(-1, -1, z); glVertex3f(1, -1, z); glVertex3f(1, 1, z); glVertex3f(-1, 1, z); glEnd(); }

static long SC window(void *w, U m, U a, long b) { return DefWindowProcA(w, m, a, b); }
extern "C" void start() {
  struct { U style; long(SC *procedure)(void *, U, U, long); int a, b; void *instance, *icon, *cursor, *brush; const char *menu, *name; } c = {};
  c.style = 0x20; c.procedure = window; c.instance = GetModuleHandleA(0); c.name = "framebuffers";
  RegisterClassA(&c);
  void *w = CreateWindowExA(0, "framebuffers", "framebuffers", 0x90000000, 0, 0, 256, 320, 0, 0, c.instance, 0);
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
  glClearColor(0, 0, 0, 1); glClear(0x4000);

  // A texture is drawn to and then read.
  U color, fb = target(&color);
  say("status", (int)glCheckFramebufferStatus(0x8d40));
  glGetIntegerv(0x8ca6, v); say("bound", v[0] == (int)fb);
  into(fb); glColor4f(1, 0, 0, 1); quad(); shown(0, color); verdict(0, middle(0, 255, 0, 0));

  // Its lowest row is OpenGL's lowest.
  into(fb); glColor4f(0, 1, 0, 1); part(-1, -1, 1, 0);
  bool read = read_is(32, 16, 0, 255, 0) && read_is(32, 48, 0, 0, 0);
  shown(1, color); verdict(1, read && low(1, 0, 255, 0) && high(1, 0, 0, 0));

  // The scissor is counted from there too.
  into(fb); glEnable(0xc11); glScissor(0, 0, 64, 16); glClearColor(0, 0, 1, 1); glClear(0x4000);
  read = read_is(32, 8, 0, 0, 255) && read_is(32, 24, 0, 0, 0);
  shown(2, color); verdict(2, read && pixel(tile_x(2) + 32, tile_y(2) + 16, 0, 0, 255, -1) && middle(2, 0, 0, 0));

  // A renderbuffer is copied to the window.
  U buffer, other;
  glGenRenderbuffers(1, &buffer); glBindRenderbuffer(0x8d41, buffer); glRenderbufferStorage(0x8d41, 0x8058, 64, 64);
  glGenFramebuffers(1, &other); glBindFramebuffer(0x8d40, other); glFramebufferRenderbuffer(0x8d40, 0x8ce0, 0x8d41, buffer);
  into(other); glColor4f(1, 1, 0, 1); part(-1, -1, 1, 0);
  glBindFramebuffer(0x8d40, 0); glEnable(0xc11); tile(3, 0, 0, 0, 1); glDisable(0xc11);
  glBindFramebuffer(0x8ca8, other); glBindFramebuffer(0x8ca9, 0);
  glBlitFramebuffer(0, 0, 64, 64, tile_x(3) + 4, tile_y(3) + 12, tile_x(3) + 60, tile_y(3) + 60, 0x4000, 0x2600);
  glBindFramebuffer(0x8d40, 0); glEnable(0xc11); verdict(3, low(3, 255, 255, 0) && high(3, 0, 0, 0));

  // A renderbuffer of depths hides what is behind.
  U deep;
  glGenRenderbuffers(1, &deep); glBindRenderbuffer(0x8d41, deep); glRenderbufferStorage(0x8d41, 0x81a6, 64, 64);
  glBindFramebuffer(0x8d40, fb); glFramebufferRenderbuffer(0x8d40, 0x8d00, 0x8d41, deep);
  into(fb); glEnable(0xb71); glColor4f(0, 1, 1, 1); at_depth(-.5f); glColor4f(1, 0, 1, 1); at_depth(.5f); glDisable(0xb71);
  shown(4, color); verdict(4, middle(4, 0, 255, 255));

  // Depths alone, into a texture that is read after.
  U map = texture(0x81a6, 64, 0x1902, 0x1406), shadow;
  glGenFramebuffers(1, &shadow); glBindFramebuffer(0x8d40, shadow); glDrawBuffer(0);
  glFramebufferTexture2D(0x8d40, 0x8d00, 0xde1, map, 0);
  say("depth status", (int)glCheckFramebufferStatus(0x8d40));
  into(shadow); glEnable(0xb71); glBegin(7); glVertex3f(-1, -1, 0); glVertex3f(1, -1, 0); glVertex3f(1, 0, 0); glVertex3f(-1, 0, 0); glEnd(); glDisable(0xb71);
  glBindFramebuffer(0x8d40, 0); shown(5, map); verdict(5, low(5, 128, 128, 128) && high(5, 255, 255, 255));

  // Which polygons are turned away stays.
  into(fb); glEnable(0xb44); glCullFace(0x405); glColor4f(1, 1, 1, 1); around(false, -1, 0); around(true, 0, 1); glDisable(0xb44);
  shown(6, color); verdict(6, pixel(tile_x(6) + 16, tile_y(6) + 36, 255, 255, 255, -1) && pixel(tile_x(6) + 48, tile_y(6) + 36, 0, 0, 0, -1));

  // Where a fragment is, and which side it is of.
  U p = linked("void main() { gl_Position = ftransform(); }",
               "void main() { if (gl_FragCoord.y < 32.0) discard; gl_FragColor = gl_FrontFacing ? vec4(0.0, 1.0, 0.0, 1.0) : vec4(1.0, 0.0, 0.0, 1.0); }");
  into(fb); glUseProgram(p); quad(); shown(7, color); verdict(7, low(7, 0, 0, 0) && high(7, 0, 255, 0));

  // Two pictures at once.
  U second = texture(0x8058, 64, 0x1908, 0x1401);
  glBindFramebuffer(0x8d40, fb); glFramebufferTexture2D(0x8d40, 0x8ce1, 0xde1, second, 0);
  static const U both[2] = {0x8ce0, 0x8ce1};
  glDrawBuffers(2, both);
  p = linked("void main() { gl_Position = ftransform(); }",
             "void main() { gl_FragData[0] = vec4(1.0, 0.0, 0.0, 1.0); gl_FragData[1] = vec4(0.0, 0.0, 1.0, 1.0); }");
  into(fb); glUseProgram(p); quad(); shown(8, second); verdict(8, middle(8, 0, 0, 255));
  shown(9, color); verdict(9, middle(9, 255, 0, 0));

  // Smaller levels of what was drawn.
  glBindFramebuffer(0x8d40, fb); static const U one[1] = {0x8ce0}; glDrawBuffers(1, one);
  into(fb); glColor4f(0, 1, 0, 1); quad(); glBindFramebuffer(0x8d40, 0);
  glBindTexture(0xde1, color); glGenerateMipmap(0xde1);
  { B last[4] = {}; glGetTexImage(0xde1, 6, 0x1908, 0x1401, last); glEnable(0xc11); tile(10, 0, 0, 0, 1); verdict(10, last[0] == 0 && last[1] == 255); }

  // Pixels from a buffer, and into one.
  U buffers[2];
  static const B orange[16] = {255, 128, 0, 255, 255, 128, 0, 255, 255, 128, 0, 255, 255, 128, 0, 255};
  glGenBuffers(2, buffers); glBindBuffer(0x88ec, buffers[0]); glBufferData(0x88ec, 16, orange, 0x88e4);
  U from = texture(0x8058, 2, 0x1908, 0x1401);
  glBindBuffer(0x88ec, 0);
  glBindBuffer(0x88ec, buffers[0]); glTexImage2D(0xde1, 0, 0x8058, 2, 2, 0, 0x1908, 0x1401, 0); glBindBuffer(0x88ec, 0);
  shown(11, from);
  glBindBuffer(0x88eb, buffers[1]); glBufferData(0x88eb, 4, 0, 0x88e1);
  glReadPixels(tile_x(11) + 32, tile_y(11) + 36, 1, 1, 0x1908, 0x1401, 0);
  { const B *got = (const B *)glMapBuffer(0x88eb, 0x88b8); bool right = got && near(got[0], 255) && near(got[1], 128); glUnmapBuffer(0x88eb); glBindBuffer(0x88eb, 0); verdict(11, right); }

  // A texture of sRGB is made straight when it is read.
  static const B grey[4] = {188, 188, 188, 255};
  U srgb = texture(0x8c43, 1, 0x1908, 0x1401);
  glTexImage2D(0xde1, 0, 0x8c43, 1, 1, 0, 0x1908, 0x1401, grey);
  shown(12, srgb); verdict(12, middle(12, 128, 128, 128));
  say("error", glGetError());

  // What cannot be drawn to says so.
  U empty;
  glGenFramebuffers(1, &empty); glBindFramebuffer(0x8d40, empty);
  say("empty status", (int)glCheckFramebufferStatus(0x8d40));
  glClear(0x4000); say("drawing there", (int)glGetError());
  glDeleteFramebuffers(1, &empty); glGetIntegerv(0x8ca6, v); say("bound after", v[0]);

  SwapBuffers(dc);
  void *out = CreateFileA("report.txt", 0x40000000, 0, 0, 2, 0x80, 0);
  U n; WriteFile(out, report, written, &n, 0); CloseHandle(out);
  struct { void *window; U message; U a; long b; U time; int x, y; } m;
  for (int i = 0; i < 20; i++) { while (PeekMessageA(&m, 0, 0, 0, 1)) DispatchMessageA(&m); SwapBuffers(dc); Sleep(100); }
  ExitProcess(0);
}
