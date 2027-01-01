// What there is of OpenGL 3.0: GLSL 1.30, vertex array objects, parts of
// buffers that are mapped, and clearing and masking one picture of several.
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
  F(void, glStencilFunc, (U, int, U)) F(void, glStencilOp, (U, U, U)) F(void, glGetTexImage, (U, int, U, U, void *)) F(void, glCullFace, (U)) \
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
  F(void, glBindBuffer, (U, U)) F(void, glBufferData, (U, int, const void *, U)) F(void *, glMapBuffer, (U, U)) \
  F(void, glGenVertexArrays, (int, U *)) F(void, glBindVertexArray, (U)) F(void *, glMapBufferRange, (U, int, int, U)) \
  F(void, glEnableVertexAttribArray, (U)) F(void, glVertexAttribPointer, (U, int, U, B, int, const void *)) \
  F(void, glClearBufferfv, (U, int, const float *)) F(void, glDrawArrays, (U, int, int)) F(void, glTexImage3D, (U, int, int, int, int, int, int, U, U, const void *)) \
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
  c.style = 0x20; c.procedure = window; c.instance = GetModuleHandleA(0); c.name = "three";
  RegisterClassA(&c);
  void *w = CreateWindowExA(0, "three", "three", 0x90000000, 0, 0, 256, 320, 0, 0, c.instance, 0);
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

  glGetIntegerv(0x821d, v); say("extensions", v[0] > 10 && glGetStringi(0x1f03, 0) != 0 && glGetStringi(0x1f03, v[0] - 1) != 0);

  // GLSL 1.30, whole numbers and choosing among them.
  U p = linked("#version 130\nout vec2 uv;\nvoid main() { uv = gl_MultiTexCoord0.xy; gl_Position = ftransform(); }",
    "#version 130\nin vec2 uv;\nout vec4 color;\nvoid main() {\n"
    "  uint bits = (uint(gl_FragCoord.x) << 1u) ^ 5u;\n  int n = int(bits % 3u) * 0 + 2;\n  color = vec4(0.0, 0.0, 0.0, 1.0);\n"
    "  for (int i = 0; i < 4; i++) {\n    switch (i) {\n      case 0: continue;\n      case 1: color.r += 0.5;\n      case 2: color.g += 0.5; break;\n      default: if (n == 2) color.b = 1.0;\n    }\n  }\n}\n");
  glUseProgram(p); glEnable(0xc11); tile(0, 0, 0, 0, 1); quad(); verdict(0, middle(0, 128, 255, 255));

  // A vertex array object keeps the attributes, of a buffer written through a map.
  U array, buffer;
  glGenVertexArrays(1, &array); glBindVertexArray(array); glGenBuffers(1, &buffer); glBindBuffer(0x8892, buffer);
  glBufferData(0x8892, 64, 0, 0x88e4);
  { float *to = (float *)glMapBufferRange(0x8892, 16, 32, 2); static const float square[8] = {-1, -1, 1, -1, -1, 1, 1, 1};
    for (int i = 0; to && i < 8; i++) to[i] = square[i]; glUnmapBuffer(0x8892); }
  glEnableVertexAttribArray(0); glVertexAttribPointer(0, 2, 0x1406, 0, 0, (const void *)16);
  glBindVertexArray(0); glBindBuffer(0x8892, 0); glBindVertexArray(array);
  p = linked("#version 130\nin vec2 at;\nvoid main() { gl_Position = vec4(at * (gl_VertexID > 7 ? 0.0 : 1.0), 0.0, 1.0); }",
    "#version 130\nout vec4 color;\nvoid main() { color = vec4(1.0, 1.0, 0.0, 1.0); }");
  glUseProgram(p); glEnable(0xc11); tile(1, 0, 0, 0, 1); glDrawArrays(5, 0, 4); verdict(1, middle(1, 255, 255, 0));
  glBindVertexArray(0);

  // One picture of two is cleared, and another keeps a color from being written.
  U color, fb = target(&color), second = texture(0x8058, 64, 0x1908, 0x1401);
  glBindFramebuffer(0x8d40, fb); glFramebufferTexture2D(0x8d40, 0x8ce1, 0xde1, second, 0);
  static const U both[2] = {0x8ce0, 0x8ce1};
  glDrawBuffers(2, both);
  into(fb); static const float red[4] = {1, 0, 0, 1}; glClearBufferfv(0x1800, 1, red);
  shown(2, second); verdict(2, middle(2, 255, 0, 0));
  shown(3, color); verdict(3, middle(3, 0, 0, 0));
  p = linked("void main() { gl_Position = ftransform(); }", "void main() { gl_FragData[0] = vec4(1.0); gl_FragData[1] = vec4(1.0); }");
  into(fb); glColorMaski(1, 0, 1, 0, 1); glUseProgram(p); quad(); glColorMaski(1, 1, 1, 1, 1);
  shown(4, second); verdict(4, middle(4, 0, 255, 0));
  shown(5, color); verdict(5, middle(5, 255, 255, 255));
  say("error", glGetError());

  // Floating numbers keep what is outside of 0 to 1: given, ...
  glBindFramebuffer(0x8d40, 0);
  static const float big[4] = {2.0f, 4.0f, 1.0f, 1.0f};
  U given = texture(0x881a, 1, 0x1908, 0x1406);
  glTexImage2D(0xde1, 0, 0x881a, 1, 1, 0, 0x1908, 0x1406, big);
  U quarter = linked("void main() { gl_Position = ftransform(); gl_TexCoord[0] = gl_MultiTexCoord0; }",
    "uniform sampler2D map; void main() { gl_FragColor = vec4(texture2D(map, vec2(0.5)).rgb * 0.25, 1.0); }");
  glUseProgram(quarter); glBindTexture(0xde1, given); glEnable(0xc11); tile(6, 0, 0, 0, 1); quad(); verdict(6, middle(6, 128, 255, 64));

  // ... drawn, read back, and sampled.
  U wide = texture(0x8814, 64, 0x1908, 0x1406), holder;
  glGenFramebuffers(1, &holder); glBindFramebuffer(0x8d40, holder); glFramebufferTexture2D(0x8d40, 0x8ce0, 0xde1, wide, 0);
  say("float status", (int)glCheckFramebufferStatus(0x8d40));
  p = linked("void main() { gl_Position = ftransform(); }", "void main() { gl_FragColor = vec4(4.0, -2.0, 2.0, 1.0); }");
  into(holder); glUseProgram(p); quad();
  bool floats_read, halves_read;
  { float got[4] = {}; glReadPixels(32, 32, 1, 1, 0x1908, 0x1406, got); floats_read = got[0] == 4.0f && got[1] == -2.0f && got[2] == 2.0f; }
  { unsigned short got[4] = {}; glReadPixels(32, 32, 1, 1, 0x1908, 0x140b, got); halves_read = got[0] == 0x4400 && got[1] == 0xc000; }
  glBindFramebuffer(0x8d40, 0); glBindTexture(0xde1, wide); glUseProgram(quarter); glEnable(0xc11); tile(7, 0, 0, 0, 1); quad(); verdict(7, middle(7, 255, 0, 128));

  // Red alone, from halves.
  static const unsigned short three_quarters[1] = {0x3a00};
  U red_only = texture(0x822e, 1, 0x1903, 0x1406);
  glTexImage2D(0xde1, 0, 0x822e, 1, 1, 0, 0x1903, 0x140b, three_quarters);
  bool kept;
  { float got[4] = {}; glGetTexImage(0xde1, 0, 0x1908, 0x1406, got); kept = got[0] == 0.75f && got[1] == 0.0f && got[3] == 1.0f; }
  glUseProgram(0); glEnable(0xc11); shown(8, red_only); verdict(8, middle(8, 191, 0, 0));
  glEnable(0xc11); tile(9, 0, 0, 0, 1); verdict(9, floats_read);
  tile(10, 0, 0, 0, 1); verdict(10, halves_read);
  tile(11, 0, 0, 0, 1); verdict(11, kept);
  say("error after", glGetError());

  // A layer of an array of pictures, by its number.
  glBindFramebuffer(0x8d40, 0);
  static const B layers[12] = {255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255};
  U pile;
  glGenTextures(1, &pile); glBindTexture(0x8c1a, pile); glTexParameteri(0x8c1a, 0x2801, 0x2600); glTexParameteri(0x8c1a, 0x2800, 0x2600);
  glTexImage3D(0x8c1a, 0, 0x8058, 1, 1, 3, 0, 0x1908, 0x1401, layers);
  U layer = linked("#version 130\nvoid main() { gl_Position = ftransform(); }",
    "#version 130\nuniform sampler2DArray pile; out vec4 color; void main() { color = texture(pile, vec3(0.5, 0.5, float(textureSize(pile, 0).z - 1))); }");
  glUseProgram(layer); glEnable(0xc11); tile(12, 0, 0, 0, 1); quad(); verdict(12, middle(12, 0, 0, 255));

  // A layer is drawn to.
  U layered;
  glGenFramebuffers(1, &layered); glBindFramebuffer(0x8d40, layered); glFramebufferTextureLayer(0x8d40, 0x8ce0, pile, 0, 2);
  say("layer status", (int)glCheckFramebufferStatus(0x8d40));
  glUseProgram(0); into(layered); glColor4f(1, 1, 0, 1); quad();
  glBindFramebuffer(0x8d40, 0); glBindTexture(0x8c1a, pile); glUseProgram(layer); glEnable(0xc11); tile(13, 0, 0, 0, 1); quad(); verdict(13, middle(13, 255, 255, 0));

  // Whole numbers are read as they are.
  static const B numbers[4] = {10, 200, 30, 255};
  U whole = texture(0x8d7c, 1, 0x8d99, 0x1401);
  glTexImage2D(0xde1, 0, 0x8d7c, 1, 1, 0, 0x8d99, 0x1401, numbers);
  p = linked("#version 130\nvoid main() { gl_Position = ftransform(); }",
    "#version 130\nuniform usampler2D map; out vec4 color; void main() { uvec4 v = texelFetch(map, ivec2(0), 0); color = vec4(float(v.r + 100u), float(v.g - 100u), float(v.b * 2u), 255.0) / 255.0; }");
  glUseProgram(p); glBindTexture(0xde1, whole); glEnable(0xc11); tile(14, 0, 0, 0, 1); quad(); verdict(14, middle(14, 110, 100, 60));

  // And drawn.
  U counts = texture(0x8d76, 64, 0x8d99, 0x1403), counting;
  glGenFramebuffers(1, &counting); glBindFramebuffer(0x8d40, counting); glFramebufferTexture2D(0x8d40, 0x8ce0, 0xde1, counts, 0);
  U count = linked("#version 130\nvoid main() { gl_Position = ftransform(); }",
    "#version 130\nout uvec4 n; void main() { n = uvec4(1000u, 2000u, 3u, 1u); }");
  into(counting); glUseProgram(count); quad(); glBindFramebuffer(0x8d40, 0);
  p = linked("#version 130\nvoid main() { gl_Position = ftransform(); }",
    "#version 130\nuniform usampler2D map; out vec4 color; void main() { uvec4 v = texture(map, vec2(0.5)); color = vec4(v.r == 1000u ? 1.0 : 0.0, v.g == 2000u ? 1.0 : 0.0, 0.0, 1.0); }");
  glUseProgram(p); glBindTexture(0xde1, counts); glEnable(0xc11); tile(15, 0, 0, 0, 1); quad(); verdict(15, middle(15, 255, 255, 0));
  say("error at the end", glGetError());

  SwapBuffers(dc);
  void *out = CreateFileA("report.txt", 0x40000000, 0, 0, 2, 0x80, 0);
  U n; WriteFile(out, report, written, &n, 0); CloseHandle(out);
  struct { void *window; U message; U a; long b; U time; int x, y; } m;
  for (int i = 0; i < 20; i++) { while (PeekMessageA(&m, 0, 0, 0, 1)) DispatchMessageA(&m); SwapBuffers(dc); Sleep(100); }
  ExitProcess(0);
}
