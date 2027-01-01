// The rest of what OpenGL 3.0 asks for.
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
  F(void *, wglCreateContext, (void *)) F(int, wglMakeCurrent, (void *, void *)) F(void *, wglGetCurrentContext, ()) F(void *, wglGetProcAddress, (const char *)) \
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
  F(void, glClearBufferfv, (U, int, const float *)) F(void, glClearBufferuiv, (U, int, const U *)) F(void, glDrawArrays, (U, int, int)) F(int, glGetUniformLocation, (U, const char *)) F(void, glUniform1i, (int, int)) \
  F(void, glActiveTexture, (U)) F(void, glRenderbufferStorageMultisample, (U, int, U, int, int)) F(void, glGetRenderbufferParameteriv, (U, U, int *)) F(void, glClipPlane, (U, const double *)) F(void, glVertexAttribI2ui, (U, U, U)) F(void, glVertexAttribIPointer, (U, int, U, int, const void *)) F(int, glGetAttribLocation, (U, const char *)) F(void, glGetUniformiv, (U, int, int *)) F(void, glUniform1ui, (int, U)) F(void, glLogicOp, (U)) F(void, glFramebufferTexture3D, (U, U, U, U, int, int)) F(void, glGetTexParameterIiv, (U, U, int *)) F(void, glTexParameterIiv, (U, U, const int *)) F(void, glGetIntegeri_v, (U, U, int *)) F(void, glBindBufferRange, (U, U, U, int, int)) F(void, glGetBooleani_v, (U, U, B *)) F(void, glDisablei, (U, U)) F(void, glEnablei, (U, U)) F(void, glGetUniformuiv, (U, int, U *)) F(void, glDisableVertexAttribArray, (U)) F(void, glGetVertexAttribIuiv, (U, U, U *)) F(void, glGetVertexAttribIiv, (U, U, int *)) F(void, glGetVertexAttribfv, (U, U, float *)) F(void, glVertexAttribI2i, (U, int, int)) F(void, glVertexAttribI4usv, (U, const unsigned short *)) F(void, glVertexAttribI4iv, (U, const int *)) F(void, glTexImage3D, (U, int, int, int, int, int, int, U, U, const void *)) \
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
  c.style = 0x20; c.procedure = window; c.instance = GetModuleHandleA(0); c.name = "rest30";
  RegisterClassA(&c);
  void *w = CreateWindowExA(0, "rest30", "rest30", 0x90000000, 0, 0, 256, 320, 0, 0, c.instance, 0);
  void *dc = GetDC(w), *library = LoadLibraryA("opengl32.dll");
  struct { W size, version; U flags; B type, bits, rest[8], accumulated, more[4], depth, stencil, last[3]; U masks[3]; } f = {40, 1, 0x25, 0, 32, {}, 0, {}, 24, 8};
  SetPixelFormat(dc, ChoosePixelFormat(dc, &f), &f);
#define LOAD(result, name, arguments) name = (result(SC *) arguments)GetProcAddress(library, #name); if (!name) say("no " #name, 0);
  FUNCTIONS(LOAD)
  wglMakeCurrent(dc, wglCreateContext(dc));
#define EXTRA(result, name, arguments) name = (result(SC *) arguments)wglGetProcAddress(#name); if (!name) say("no " #name, 0);
  EXTENSIONS(EXTRA)

  int v[4];
  // A window of the format that has samples: its edges are smooth, and what is
  // copied into it stays when more is drawn.
  int window_edge, window_copy;
  { SetPixelFormat(dc, 2, &f); wglMakeCurrent(dc, wglGetCurrentContext());
    glGetIntegerv(0x80a9, v); say("window samples", v[0]);
    glViewport(0, 0, 64, 64); glClearColor(0, 0, 0, 1); glClear(0x4100);
    glColor4f(1, 1, 1, 1); glBegin(4); glVertex3f(-1, -1, 0); glVertex3f(1, -1, 0); glVertex3f(1, 1, 0); glEnd();
    B got[4] = {}; glReadPixels(32, 32, 1, 1, 0x1908, 0x1401, got); window_edge = got[0] > 40 && got[0] < 215;
    U small = texture(0x8058, 64, 0x1908, 0x1401), fb;
    glGenFramebuffers(1, &fb); glBindFramebuffer(0x8d40, fb); glFramebufferTexture2D(0x8d40, 0x8ce0, 0xde1, small, 0);
    glClearColor(0, 1, 0, 1); glClear(0x4000);
    glBindFramebuffer(0x8ca8, fb); glBindFramebuffer(0x8ca9, 0); glBlitFramebuffer(0, 0, 64, 64, 64, 0, 128, 64, 0x4000, 0x2600);
    glBindFramebuffer(0x8d40, 0); glViewport(0, 0, 8, 8); glBegin(4); glVertex3f(-1, -1, 0); glVertex3f(1, -1, 0); glVertex3f(1, 1, 0); glEnd();
    glReadPixels(96, 32, 1, 1, 0x1908, 0x1401, got); window_copy = got[1] == 255 && got[0] == 0;
    SetPixelFormat(dc, 1, &f); wglMakeCurrent(dc, wglGetCurrentContext()); }
  { const char *version = glGetString(0x1f02); say("version", (version[0] - 48) * 10 + version[2] - 48); }
  glGetIntegerv(0x821b, v); say("major", v[0]);
  glGetIntegerv(0x8b4c, v); say("vertex textures", v[0]);
  glGetIntegerv(0x8cdf, v); say("colors", v[0]);
  glGetIntegerv(0x8d57, v); say("samples", v[0]);
  glClearColor(0, 0, 0, 1); glClear(0x4000);

  // A vertex shader reads a texture.
  static const B teal[4] = {0, 128, 128, 255};
  U t = texture(0x8058, 1, 0x1908, 0x1401);
  glTexImage2D(0xde1, 0, 0x8058, 1, 1, 0, 0x1908, 0x1401, teal);
  U p = linked("#version 130\nuniform sampler2D map; out vec4 c; void main() { c = texture(map, vec2(0.5)); gl_Position = ftransform(); }",
    "#version 130\nin vec4 c; out vec4 color; void main() { color = c; }");
  glUseProgram(p); glEnable(0xc11); tile(0, 0, 0, 0, 1); quad(); verdict(0, middle(0, 0, 128, 128));

  // An array of pictures of one row.
  static const B rows[8] = {255, 0, 0, 255, 255, 0, 255, 255};
  U lines;
  glGenTextures(1, &lines); glBindTexture(0x8c18, lines); glTexParameteri(0x8c18, 0x2801, 0x2600); glTexParameteri(0x8c18, 0x2800, 0x2600);
  glTexImage2D(0x8c18, 0, 0x8058, 1, 2, 0, 0x1908, 0x1401, rows);
  p = linked("#version 130\nvoid main() { gl_Position = ftransform(); }",
    "#version 130\nuniform sampler1DArray lines; out vec4 color; void main() { color = texture(lines, vec2(0.5, 1.0)); }");
  glUseProgram(p); glEnable(0xc11); tile(1, 0, 0, 0, 1); quad(); verdict(1, middle(1, 255, 0, 255));

  // Depths of a layer are compared.
  static const float depths[2] = {0.2f, 0.8f};
  U piled;
  glGenTextures(1, &piled); glBindTexture(0x8c1a, piled); glTexParameteri(0x8c1a, 0x2801, 0x2600); glTexParameteri(0x8c1a, 0x2800, 0x2600);
  glTexParameteri(0x8c1a, 0x884c, 0x884e); glTexParameteri(0x8c1a, 0x884d, 0x203);
  glTexImage3D(0x8c1a, 0, 0x8cac, 1, 1, 2, 0, 0x1902, 0x1406, 0);
  { U holder; glGenFramebuffers(1, &holder); glBindFramebuffer(0x8d40, holder); glDrawBuffer(0);
    for (int layer = 0; layer < 2; layer++) {
      glFramebufferTextureLayer(0x8d40, 0x8d00, piled, 0, layer);
      glViewport(0, 0, 1, 1); glDisable(0xc11); glEnable(0xb71); glClear(0x100); glUseProgram(0);
      glBegin(7); float z = depths[layer] * 2 - 1; glVertex3f(-1, -1, z); glVertex3f(1, -1, z); glVertex3f(1, 1, z); glVertex3f(-1, 1, z); glEnd(); glDisable(0xb71);
    }
    glBindFramebuffer(0x8d40, 0); }
  p = linked("#version 130\nvoid main() { gl_Position = ftransform(); }",
    "#version 130\nuniform sampler2DArrayShadow maps; out vec4 color; void main() { color = vec4(texture(maps, vec4(0.5, 0.5, 0.0, 0.5)), texture(maps, vec4(0.5, 0.5, 1.0, 0.5)), 0.0, 1.0); }");
  glUseProgram(p); glBindTexture(0x8c1a, piled); glEnable(0xc11); tile(2, 0, 0, 0, 1); quad(); verdict(2, middle(2, 0, 255, 0));

  // The eighth color.
  U color, fb = target(&color), eighth = texture(0x8058, 64, 0x1908, 0x1401);
  glFramebufferTexture2D(0x8d40, 0x8ce7, 0xde1, eighth, 0);
  static const U ends[8] = {0x8ce0, 0, 0, 0, 0, 0, 0, 0x8ce7};
  glDrawBuffers(8, ends);
  say("eight status", (int)glCheckFramebufferStatus(0x8d40));
  p = linked("void main() { gl_Position = ftransform(); }", "void main() { gl_FragData[0] = vec4(1.0, 0.0, 0.0, 1.0); gl_FragData[7] = vec4(0.0, 1.0, 1.0, 1.0); }");
  into(fb); glUseProgram(p); quad(); shown(3, eighth); verdict(3, middle(3, 0, 255, 255));

  // Multisampling, with one sample.
  U buffer, many;
  glGenRenderbuffers(1, &buffer); glBindRenderbuffer(0x8d41, buffer); glRenderbufferStorageMultisample(0x8d41, 4, 0x8058, 64, 64);
  glGetRenderbufferParameteriv(0x8d41, 0x8cab, v); say("its samples", v[0]);
  glGenFramebuffers(1, &many); glBindFramebuffer(0x8d40, many); glFramebufferRenderbuffer(0x8d40, 0x8ce0, 0x8d41, buffer);
  into(many); glColor4f(1, 0.5f, 0, 1); quad();
  glBindFramebuffer(0x8d40, 0); glEnable(0xc11); tile(4, 0, 0, 0, 1); glDisable(0xc11);
  glBindFramebuffer(0x8ca8, many); glBindFramebuffer(0x8ca9, 0);
  glBlitFramebuffer(0, 0, 64, 64, tile_x(4), tile_y(4) + 8, tile_x(4) + 64, tile_y(4) + 64, 0x4000, 0x2600);
  glBindFramebuffer(0x8d40, 0); glEnable(0xc11); verdict(4, middle(4, 255, 128, 0));

  // Positions of half numbers.
  static const unsigned short halves[8] = {0xbc00, 0xbc00, 0x3c00, 0xbc00, 0xbc00, 0x3c00, 0x3c00, 0x3c00};
  glEnableVertexAttribArray(0); glVertexAttribPointer(0, 2, 0x140b, 0, 0, halves);
  p = linked("attribute vec2 at; void main() { gl_Position = vec4(at, 0.0, 1.0); }", "void main() { gl_FragColor = vec4(0.0, 0.0, 1.0, 1.0); }");
  glUseProgram(p); tile(5, 0, 0, 0, 1); glDrawArrays(5, 0, 4); verdict(5, middle(5, 0, 0, 255));

  // Three numbers packed in 32 bits: 1, 0.5 and 0.25.
  static const U packed[1] = {0x3c0u | 0x380u << 11 | 0x1a0u << 22};
  U small = texture(0x8c3a, 1, 0x1907, 0x1406);
  glTexImage2D(0xde1, 0, 0x8c3a, 1, 1, 0, 0x1907, 0x8c3b, packed);
  glUseProgram(0); glEnable(0xc11); shown(6, small); verdict(6, middle(6, 255, 128, 64));

  // A framebuffer of sRGB encodes what is written, if that is asked for.
  U encoded = texture(0x8c43, 64, 0x1908, 0x1401), encoding;
  glGenFramebuffers(1, &encoding); glBindFramebuffer(0x8d40, encoding); glFramebufferTexture2D(0x8d40, 0x8ce0, 0xde1, encoded, 0);
  into(encoding); glEnable(0x8db9); glColor4f(0.2158f, 0.2158f, 0.2158f, 1); quad(); glDisable(0x8db9);
  { B got[4] = {}; glReadPixels(32, 32, 1, 1, 0x1908, 0x1401, got); glBindFramebuffer(0x8d40, 0); glEnable(0xc11); tile(7, 0, 0, 0, 1); verdict(7, near(got[0], 128)); }
  // An edge through the middle of a pixel covers half of its samples.
  U deep, edges, flat_color, flat_fb;
  glGenRenderbuffers(1, &deep); glBindRenderbuffer(0x8d41, deep); glRenderbufferStorageMultisample(0x8d41, 4, 0x81a6, 64, 64);
  glGenFramebuffers(1, &edges); glBindFramebuffer(0x8d40, edges);
  glFramebufferRenderbuffer(0x8d40, 0x8ce0, 0x8d41, buffer); glFramebufferRenderbuffer(0x8d40, 0x8d00, 0x8d41, deep);
  say("samples status", (int)glCheckFramebufferStatus(0x8d40));
  glGetIntegerv(0x80a9, v); say("drawn samples", v[0]);
  flat_color = texture(0x8058, 64, 0x1908, 0x1401);
  glGenFramebuffers(1, &flat_fb); glBindFramebuffer(0x8d40, flat_fb); glFramebufferTexture2D(0x8d40, 0x8ce0, 0xde1, flat_color, 0);
  glBindFramebuffer(0x8d40, edges);
  glViewport(0, 0, 64, 64); glDisable(0xc11); glUseProgram(0); glEnable(0xb71); glClear(0x4100);
  glColor4f(1, 1, 1, 1); glBegin(4); glVertex3f(-1, -1, 0); glVertex3f(1, -1, 0); glVertex3f(1, 1, 0); glEnd(); glDisable(0xb71);
  glBindFramebuffer(0x8ca8, edges); glBindFramebuffer(0x8ca9, flat_fb);
  glBlitFramebuffer(0, 0, 64, 64, 0, 0, 64, 64, 0x4000, 0x2600);
  { B got[4] = {}; glBindFramebuffer(0x8d40, flat_fb); glReadPixels(32, 32, 1, 1, 0x1908, 0x1401, got); glBindFramebuffer(0x8d40, 0); glEnable(0xc11); tile(8, 0, 0, 0, 1); verdict(8, got[0] > 40 && got[0] < 215); }
  // Depths are copied, and what is behind them is not drawn; floating numbers
  // are cleared to what is given.
  { U near_deep, far_deep, one, two, a, b;
    glGenRenderbuffers(1, &near_deep); glBindRenderbuffer(0x8d41, near_deep); glRenderbufferStorage(0x8d41, 0x88f0, 64, 64);
    glGenRenderbuffers(1, &far_deep); glBindRenderbuffer(0x8d41, far_deep); glRenderbufferStorage(0x8d41, 0x88f0, 64, 64);
    a = texture(0x8058, 64, 0x1908, 0x1401); b = texture(0x8058, 64, 0x1908, 0x1401);
    glGenFramebuffers(1, &one); glBindFramebuffer(0x8d40, one); glFramebufferTexture2D(0x8d40, 0x8ce0, 0xde1, a, 0); glFramebufferRenderbuffer(0x8d40, 0x821a, 0x8d41, near_deep);
    glViewport(0, 0, 64, 64); glDisable(0xc11); glEnable(0xb71); glClear(0x4100);
    glColor4f(1, 1, 1, 1); glBegin(7); glVertex3f(-1, -1, -0.5f); glVertex3f(1, -1, -0.5f); glVertex3f(1, 1, -0.5f); glVertex3f(-1, 1, -0.5f); glEnd();
    glGenFramebuffers(1, &two); glBindFramebuffer(0x8d40, two); glFramebufferTexture2D(0x8d40, 0x8ce0, 0xde1, b, 0); glFramebufferRenderbuffer(0x8d40, 0x821a, 0x8d41, far_deep);
    glClear(0x4100);
    glBindFramebuffer(0x8ca8, one); glBindFramebuffer(0x8ca9, two); glBlitFramebuffer(0, 0, 64, 64, 0, 0, 64, 64, 0x500, 0x2600);
    glBindFramebuffer(0x8d40, two); quad();
    B got[4] = {9, 9, 9, 9}; glReadPixels(32, 32, 1, 1, 0x1908, 0x1401, got); glDisable(0xb71);
    glBindFramebuffer(0x8d40, 0); glEnable(0xc11); tile(9, 0, 0, 0, 1); verdict(9, got[0] == 0); }
  { U floats = texture(0x8814, 64, 0x1908, 0x1406), fb;
    glGenFramebuffers(1, &fb); glBindFramebuffer(0x8d40, fb); glFramebufferTexture2D(0x8d40, 0x8ce0, 0xde1, floats, 0);
    static const float given[4] = {1000.0f, -2.5f, 16777216.0f, 1};
    glDisable(0xc11); glClearBufferfv(0x1800, 0, given);
    float got[4] = {}; glReadPixels(3, 3, 1, 1, 0x1908, 0x1406, got);
    glBindFramebuffer(0x8d40, 0); glEnable(0xc11); tile(10, 0, 0, 0, 1); verdict(10, got[0] == 1000.0f && got[1] == -2.5f && got[2] == 16777216.0f); }
  // A comparison of depths that is asked to be smooth mixes those around.
  { static const float pair[2] = {0.2f, 0.8f};
    U map, p;
    glGenTextures(1, &map); glBindTexture(0xde1, map); glTexParameteri(0xde1, 0x2801, 0x2601); glTexParameteri(0xde1, 0x2800, 0x2601);
    glTexParameteri(0xde1, 0x2802, 0x812f); glTexParameteri(0xde1, 0x884c, 0x884e); glTexParameteri(0xde1, 0x884d, 0x203);
    glTexImage2D(0xde1, 0, 0x81a6, 2, 1, 0, 0x1902, 0x1406, pair);
    p = linked("#version 130\nvoid main() { gl_Position = ftransform(); }",
      "#version 130\nuniform sampler2DShadow map; out vec4 color; void main() { color = vec4(vec3(texture(map, vec3(0.5, 0.5, 0.5)).r), 1.0); }");
    glUseProgram(p); glEnable(0xc11); tile(11, 0, 0, 0, 1); quad(); verdict(11, middle(11, 128, 128, 128)); }
  // A plane cuts what a vertex shader says is where it is.
  { static const double right[4] = {1, 0, 0, 0};
    U p = linked("void main() { gl_ClipVertex = gl_ModelViewMatrix * gl_Vertex; gl_Position = ftransform(); }", "void main() { gl_FragColor = vec4(1.0); }");
    glClipPlane(0x3000, right);
    glUseProgram(p); glEnable(0xc11); tile(12, 0, 0, 0, 1); glEnable(0x3000); quad(); glDisable(0x3000);
    B l[4] = {}, r[4] = {}; glReadPixels(tile_x(12) + 12, tile_y(12) + 32, 1, 1, 0x1908, 0x1401, l); glReadPixels(tile_x(12) + 52, tile_y(12) + 32, 1, 1, 0x1908, 0x1401, r);
    verdict(12, l[0] == 0 && r[0] == 255); }
  // The calls that only tell.
  { glEnableVertexAttribArray(3);
    static const int whole[4] = {-7, 8, -9, 10};
    static const unsigned short small[4] = {1, 2, 3, 4};
    float held[4]; int told[4];
    glDisableVertexAttribArray(3);
    glVertexAttribI4iv(3, whole); glGetVertexAttribfv(3, 0x8626, held); say("whole attribute", (int)(held[0] * 1000 + held[3]));
    glVertexAttribI4usv(3, small); glGetVertexAttribIiv(3, 0x8626, told); say("short attribute", told[0] * 1000 + told[3]);
    glVertexAttribI2i(3, 5, 6); glGetVertexAttribIuiv(3, 0x8626, (U *)told); say("two of four", told[0] * 1000 + told[1] * 100 + told[3]);
    U p = linked("uniform int n; void main() { gl_Position = vec4(float(n)); }", "void main() { gl_FragColor = vec4(1.0); }");
    glUseProgram(p); int at = glGetUniformLocation(p, "n"); glUniform1i(at, 42); U u[4] = {}; glGetUniformuiv(p, at, u); say("uniform", (int)u[0]);
    glEnablei(0x0be2, 2); B on[4] = {}; glGetBooleani_v(0x0be2, 2, on); say("blend of the third", on[0]); glDisablei(0x0be2, 2);
    glColorMaski(1, 1, 0, 1, 0); glGetBooleani_v(0x0c23, 1, on); say("mask of the second", on[0] * 8 + on[1] * 4 + on[2] * 2 + on[3]);
    U buffer; glGenBuffers(1, &buffer); glBindBuffer(0x8c8e, buffer); glBufferData(0x8c8e, 256, 0, 0x88e4);
    glBindBufferRange(0x8c8e, 1, buffer, 16, 64); glGetIntegeri_v(0x8c8f, 1, told); say("bound by number", told[0] == (int)buffer);
    glGetIntegeri_v(0x8c84, 1, told); say("from", told[0]); glGetIntegeri_v(0x8c85, 1, told); say("size", told[0]);
    U t = texture(0x8058, 1, 0x1908, 0x1401); glBindTexture(0xde1, t);
    glTexParameterIiv(0xde1, 0x2801, (const int[]){0x2600}); glGetTexParameterIiv(0xde1, 0x2801, told); say("filter", told[0]); }
  // A slice of a block is drawn to, and read back alone.
  { U block, fb; glGenTextures(1, &block); glBindTexture(0x806f, block); glTexParameteri(0x806f, 0x2801, 0x2600); glTexParameteri(0x806f, 0x2800, 0x2600);
    glTexImage3D(0x806f, 0, 0x8058, 64, 64, 2, 0, 0x1908, 0x1401, 0);
    glGenFramebuffers(1, &fb); glBindFramebuffer(0x8d40, fb); glFramebufferTexture3D(0x8d40, 0x8ce0, 0x806f, block, 0, 1);
    say("block status", (int)glCheckFramebufferStatus(0x8d40));
    glViewport(0, 0, 64, 64); glDisable(0xc11); glUseProgram(0); glClearColor(0, 0, 0, 1); glClear(0x4000); glColor4f(0, 1, 0, 1);
    glBegin(7); glVertex3f(-1, -1, 0); glVertex3f(1, -1, 0); glVertex3f(1, 1, 0); glVertex3f(-1, 1, 0); glEnd();
    B got[4] = {}; glReadPixels(32, 32, 1, 1, 0x1908, 0x1401, got); glBindFramebuffer(0x8d40, 0); glEnable(0xc11); tile(13, 0, 0, 0, 1); verdict(13, got[1] == 255 && got[0] == 0); }
  // A texture of colors alone keeps alpha 1, and logic operations work in it.
  { U plain = texture(0x8051, 64, 0x1907, 0x1401), fb;
    glGenFramebuffers(1, &fb); glBindFramebuffer(0x8d40, fb); glFramebufferTexture2D(0x8d40, 0x8ce0, 0xde1, plain, 0);
    glViewport(0, 0, 64, 64); glDisable(0xc11);
    glBegin(7); glColor4f(1, 0, 0, 0); glVertex3f(-1, -1, 0); glVertex3f(1, -1, 0); glVertex3f(1, 1, 0); glVertex3f(-1, 1, 0); glEnd();
    B got[4] = {}; glReadPixels(32, 32, 1, 1, 0x1908, 0x1401, got); int kept = got[3];
    glEnable(0x0bf2); glLogicOp(0x1506); glColor4f(1, 1, 0, 1);
    glBegin(7); glVertex3f(-1, -1, 0); glVertex3f(1, -1, 0); glVertex3f(1, 1, 0); glVertex3f(-1, 1, 0); glEnd(); glDisable(0x0bf2);
    B mixed[4] = {}; glReadPixels(32, 32, 1, 1, 0x1908, 0x1401, mixed);
    glBindFramebuffer(0x8d40, 0); glEnable(0xc11); tile(14, 0, 0, 0, 1); verdict(14, kept == 255 && mixed[0] == 0 && mixed[1] == 255); }
  // Noise is neither one number nor beyond 1.
  { U p = linked("void main() { gl_Position = ftransform(); }",
      "void main() { float least = 1.0, most = -1.0; for (int i = 0; i < 16; i++) { float n = noise1(gl_FragCoord.x * 0.37 + float(i) * 1.7); least = min(least, n); most = max(most, n); }"
      " gl_FragColor = vec4(float(most - least > 0.2 && least >= -1.0 && most <= 1.0), float(noise2(vec2(1.5, 2.5)).x != 0.0), 0.0, 1.0); }");
    glUseProgram(p); glEnable(0xc11); tile(15, 0, 0, 0, 1); quad(); verdict(15, middle(15, 255, 255, 0)); }
  glEnable(0xc11); tile(16, 0, 0, 0, 1); verdict(16, window_edge);
  tile(17, 0, 0, 0, 1); verdict(17, window_copy);
  // Whole numbers of uniforms keep all of their 32 bits.
  { U p = linked("#version 130\nvoid main() { gl_Position = ftransform(); }",
      "#version 130\nuniform int big; uniform uint all; out vec4 color; void main() { color = vec4(float(big == 16777217), float(all == 0xfedcba98u), float((big & 1) == 1), 1.0); }");
    glUseProgram(p); glUniform1i(glGetUniformLocation(p, "big"), 16777217); glUniform1ui(glGetUniformLocation(p, "all"), 0xfedcba98u);
    int back = 0; glGetUniformiv(p, glGetUniformLocation(p, "big"), &back); say("big uniform", back);
    glEnable(0xc11); tile(18, 0, 0, 0, 1); quad(); verdict(18, middle(18, 255, 255, 255)); }
  // And of attributes, and of what passes from vertices to pixels.
  static bool whole_right;
  { static const int many[4] = {16777217, 16777217, 16777217, 16777217};
    static const float square[8] = {-1, -1, 1, -1, -1, 1, 1, 1};
    U p = linked("#version 130\nin vec2 at; in int big; in uvec2 both; flat out int one; flat out uvec2 two; void main() { one = big; two = both; gl_Position = vec4(at, 0.0, 1.0); }",
      "#version 130\nflat in int one; flat in uvec2 two; out vec4 color; void main() { color = vec4(float(one == 16777217), float(two.x == 0xfedcba98u), float(two.y == 1u), 1.0); }");
    int where = glGetAttribLocation(p, "at"), big = glGetAttribLocation(p, "big"), both = glGetAttribLocation(p, "both");
    glUseProgram(p);
    glEnableVertexAttribArray(where); glVertexAttribPointer(where, 2, 0x1406, 0, 0, square);
    glEnableVertexAttribArray(big); glVertexAttribIPointer(big, 1, 0x1404, 0, many);
    glVertexAttribI2ui(both, 0xfedcba98u, 1u);
    glEnable(0xc11); tile(19, 0, 0, 0, 1); glDrawArrays(5, 0, 4); whole_right = middle(19, 255, 255, 255); verdict(19, whole_right);
    glDisableVertexAttribArray(where); glDisableVertexAttribArray(big); }
  // Textures and outputs of whole numbers.
  { static const float square[8] = {-1, -1, 1, -1, -1, 1, 1, 1};
    static const unsigned given[4] = {16777217u, 0xfedcba98u, 3u, 0x80000001u};
    unsigned made[4] = {0, 0, 0, 0}, source = 0, target = 0, frame = 0;
    U p = linked("#version 130\nin vec2 at; void main() { gl_Position = vec4(at, 0.0, 1.0); }",
      "#version 130\nuniform usampler2D from; out uvec4 color; void main() { color = texture(from, vec2(0.5)) + uvec4(2u, 0u, 0u, 0u); }");
    glGenTextures(1, &source); glBindTexture(0xde1, source); glTexImage2D(0xde1, 0, 0x8d70, 1, 1, 0, 0x8d99, 0x1405, given);
    glTexParameteri(0xde1, 0x2801, 0x2600); glTexParameteri(0xde1, 0x2800, 0x2600);
    glGenTextures(1, &target); glBindTexture(0xde1, target); glTexImage2D(0xde1, 0, 0x8d70, 4, 4, 0, 0x8d99, 0x1405, 0);
    glGenFramebuffers(1, &frame); glBindFramebuffer(0x8d40, frame); glFramebufferTexture2D(0x8d40, 0x8ce0, 0xde1, target, 0);
    glBindTexture(0xde1, source); glDisable(0xc11); glViewport(0, 0, 4, 4);
    glUseProgram(p); int where = glGetAttribLocation(p, "at");
    glEnableVertexAttribArray(where); glVertexAttribPointer(where, 2, 0x1406, 0, 0, square); glDrawArrays(5, 0, 4);
    glDisableVertexAttribArray(where);
    glReadPixels(0, 0, 1, 1, 0x8d99, 0x1405, made);
    whole_right = whole_right && made[0] == 16777219u && made[1] == 0xfedcba98u && made[3] == 0x80000001u;
    static const unsigned cleared[4] = {4000000001u, 7u, 16777217u, 1u}; glClearBufferuiv(0x1800, 0, cleared);
    glReadPixels(0, 0, 1, 1, 0x8d99, 0x1405, made);
    glBindFramebuffer(0x8d40, 0);
    // The bar of tile 19 is for all of these.
    whole_right = whole_right && made[0] == 4000000001u && made[2] == 16777217u;
    glEnable(0xc11); verdict(19, whole_right); }
  say("error", glGetError());

  SwapBuffers(dc);
  void *out = CreateFileA("report.txt", 0x40000000, 0, 0, 2, 0x80, 0);
  U n; WriteFile(out, report, written, &n, 0); CloseHandle(out);
  struct { void *window; U message; U a; long b; U time; int x, y; } m;
  for (int i = 0; i < 20; i++) { while (PeekMessageA(&m, 0, 0, 0, 1)) DispatchMessageA(&m); SwapBuffers(dc); Sleep(100); }
  ExitProcess(0);
}
