// What OpenGL 3.0 keeps of vertices, what it leaves out, and blending that differs
// between pictures.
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
  F(void, glStencilFunc, (U, int, U)) F(void, glStencilOp, (U, U, U)) F(void, glGetTexImage, (U, int, U, U, void *)) F(void, glCullFace, (U)) \
  F(void, glDrawBuffer, (U)) F(void, glVertex3f, (float, float, float)) F(void, glBlendFunc, (U, U))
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
  F(void, glBindBuffer, (U, U)) F(void, glBufferData, (U, int, const void *, U)) F(void *, glMapBuffer, (U, U)) \
  F(void, glGenVertexArrays, (int, U *)) F(void, glBindVertexArray, (U)) F(void *, glMapBufferRange, (U, int, int, U)) \
  F(void, glEnableVertexAttribArray, (U)) F(void, glVertexAttribPointer, (U, int, U, B, int, const void *)) \
  F(void, glClearBufferfv, (U, int, const float *)) F(void, glDrawArrays, (U, int, int)) F(void, glTransformFeedbackVaryings, (U, int, const char *const *, U)) \
  F(void, glBindBufferBase, (U, U, U)) F(void, glBeginTransformFeedback, (U)) F(void, glEndTransformFeedback, ()) \
  F(void, glGenQueries, (int, U *)) F(void, glBeginQuery, (U, U)) F(void, glEndQuery, (U)) F(void, glGetQueryObjectuiv, (U, U, U *)) \
  F(void, glBeginConditionalRender, (U, U)) F(void, glEndConditionalRender, ()) F(void, glEnablei, (U, U)) F(void, glDisablei, (U, U)) F(void, glTexImage3D, (U, int, int, int, int, int, int, U, U, const void *)) \
  F(void, glFramebufferTextureLayer, (U, U, U, int, int)) F(void, glColorMaski, (U, B, B, B, B)) F(const char *, glGetStringi, (U, U)) F(B, glUnmapBuffer, (U))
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
  c.style = 0x20; c.procedure = window; c.instance = GetModuleHandleA(0); c.name = "feedback";
  RegisterClassA(&c);
  void *w = CreateWindowExA(0, "feedback", "feedback", 0x90000000, 0, 0, 256, 320, 0, 0, c.instance, 0);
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

  // What vertices come to is kept, one after another.
  static const char *const both[2] = {"doubled", "pair"};
  U p = glCreateProgram(), vertex = compiled(0x8b31,
    "#version 130\nin float x; out float doubled; out vec2 pair;\nvoid main() { doubled = x * 2.0; pair = vec2(x + 100.0, float(gl_VertexID)); gl_Position = vec4(x, 0.0, 0.0, 1.0); }");
  glAttachShader(p, vertex); glTransformFeedbackVaryings(p, 2, both, 0x8c8c); glLinkProgram(p);
  int linked_well = 0; glGetProgramiv(p, 0x8b82, &linked_well); say("linked", linked_well);
  static const float xs[4] = {1.5f, -2.0f, 300.0f, 0.25f};
  U array, buffers[3], queries[2];
  glGenVertexArrays(1, &array); glBindVertexArray(array); glGenBuffers(3, buffers);
  glBindBuffer(0x8892, buffers[0]); glBufferData(0x8892, sizeof xs, xs, 0x88e4);
  glEnableVertexAttribArray(0); glVertexAttribPointer(0, 1, 0x1406, 0, 0, 0);
  glBindBuffer(0x8c8e, buffers[1]); glBufferData(0x8c8e, 256, 0, 0x88e4); glBindBufferBase(0x8c8e, 0, buffers[1]);
  glGenQueries(2, queries); glUseProgram(p); glEnable(0x8c89);
  glBeginQuery(0x8c88, queries[0]); glBeginTransformFeedback(0); glDrawArrays(0, 0, 4); glEndTransformFeedback(); glEndQuery(0x8c88);
  glDisable(0x8c89);
  bool kept = false;
  { const float *got = (const float *)glMapBufferRange(0x8c8e, 0, 48, 1);
    if (got) { kept = true; for (int i = 0; i < 4; i++) kept = kept && got[3 * i] == xs[i] * 2 && got[3 * i + 1] == xs[i] + 100 && got[3 * i + 2] == i; }
    glUnmapBuffer(0x8c8e); }
  U total = 0; glGetQueryObjectuiv(queries[0], 0x8866, &total); say("points written", total);

  // Triangles of a strip, with a buffer each, one of whole numbers.
  static const char *const apart[2] = {"gl_Position", "number"};
  U q = glCreateProgram();
  glAttachShader(q, compiled(0x8b31, "#version 130\nin float x; flat out int number;\nvoid main() { number = gl_VertexID * 100000001 - 5; gl_Position = vec4(x, 2.0, 3.0, 1.0); }"));
  glTransformFeedbackVaryings(q, 2, apart, 0x8c8d); glLinkProgram(q);
  glBindBuffer(0x8c8e, buffers[2]); glBufferData(0x8c8e, 256, 0, 0x88e4); glBindBufferBase(0x8c8e, 1, buffers[2]); glBindBufferBase(0x8c8e, 0, buffers[1]);
  glUseProgram(q); glEnable(0x8c89);
  glBeginQuery(0x8c88, queries[1]); glBeginTransformFeedback(4); glDrawArrays(5, 0, 4); glEndTransformFeedback(); glEndQuery(0x8c88);
  glDisable(0x8c89);
  bool apart_kept = false;
  { glBindBuffer(0x8c8e, buffers[1]); const float *places = (const float *)glMapBufferRange(0x8c8e, 0, 96, 1);
    glBindBuffer(0x8c8e, buffers[2]); const int *numbers = (const int *)glMapBufferRange(0x8c8e, 0, 24, 1);
    // The second triangle is turned, so that it faces as the first.
    static const int order[6] = {0, 1, 2, 2, 1, 3};
    if (places && numbers) { apart_kept = true; for (int i = 0; i < 6; i++) apart_kept = apart_kept && places[4 * i] == xs[order[i]] && places[4 * i + 2] == 3 && numbers[i] == order[i] * 100000001 - 5; }
    glUnmapBuffer(0x8c8e); glBindBuffer(0x8c8e, buffers[1]); glUnmapBuffer(0x8c8e); }
  glGetQueryObjectuiv(queries[1], 0x8866, &total); say("triangles written", total);
  glUseProgram(0); glBindVertexArray(0); glBindBuffer(0x8892, 0);

  glEnable(0xc11); tile(0, 0, 0, 0, 1); verdict(0, kept);
  tile(1, 0, 0, 0, 1); verdict(1, apart_kept);

  // Nothing is drawn while rasterizing is off.
  tile(2, 0, 0, 0, 1); glEnable(0x8c89); glColor4f(1, 1, 1, 1); quad(); glDisable(0x8c89); verdict(2, middle(2, 0, 0, 0));

  // Drawing on a condition: nothing of the first was seen, and all of the second.
  U seen[2];
  glGenQueries(2, seen);
  tile(3, 0, 0, 0, 1);
  glBeginQuery(0x8914, seen[0]); glEndQuery(0x8914);
  glBeginQuery(0x8914, seen[1]); glColor4f(0, 0, 1, 1); quad(); glEndQuery(0x8914);
  glBeginConditionalRender(seen[0], 0x8e13); glColor4f(1, 0, 0, 1); quad(); glEndConditionalRender();
  verdict(3, middle(3, 0, 0, 255));
  tile(4, 0, 0, 0, 1); glBeginConditionalRender(seen[1], 0x8e13); glColor4f(0, 1, 0, 1); quad(); glEndConditionalRender();
  verdict(4, middle(4, 0, 255, 0));

  // One picture of two blends.
  U color, fb = target(&color), second = texture(0x8058, 64, 0x1908, 0x1401);
  glBindFramebuffer(0x8d40, fb); glFramebufferTexture2D(0x8d40, 0x8ce1, 0xde1, second, 0);
  static const U two[2] = {0x8ce0, 0x8ce1};
  glDrawBuffers(2, two);
  U paint = linked("void main() { gl_Position = ftransform(); }", "void main() { gl_FragData[0] = vec4(0.0, 1.0, 0.0, 1.0); gl_FragData[1] = vec4(0.0, 1.0, 0.0, 1.0); }");
  into(fb); glClearColor(1, 0, 0, 1); glClear(0x4000);
  glEnable(0xbe2); glBlendFunc(1, 1); glDisablei(0xbe2, 1); glUseProgram(paint); quad(); glDisable(0xbe2);
  shown(5, color); verdict(5, middle(5, 255, 255, 0));
  shown(6, second); verdict(6, middle(6, 0, 255, 0));
  say("error", glGetError());

  SwapBuffers(dc);
  void *out = CreateFileA("report.txt", 0x40000000, 0, 0, 2, 0x80, 0);
  U n; WriteFile(out, report, written, &n, 0); CloseHandle(out);
  struct { void *window; U message; U a; long b; U time; int x, y; } m;
  for (int i = 0; i < 20; i++) { while (PeekMessageA(&m, 0, 0, 0, 1)) DispatchMessageA(&m); SwapBuffers(dc); Sleep(100); }
  ExitProcess(0);
}
