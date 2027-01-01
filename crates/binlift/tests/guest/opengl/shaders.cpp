// OpenGL 2.0: shaders in GLSL with their programs, uniforms and attributes, and
// stencils of two sides. Each square is read back and has a green bar under it
// if it is right, a red one if not; report.txt has what can be asked without a
// page to draw on.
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
  F(void, glDrawArrays, (U, int, int)) F(void, glStencilFunc, (U, int, U)) F(void, glStencilOp, (U, U, U))
#define EXTENSIONS(F) \
  F(U, glCreateShader, (U)) F(U, glCreateProgram, ()) F(void, glShaderSource, (U, int, const char *const *, const int *)) \
  F(void, glCompileShader, (U)) F(void, glGetShaderiv, (U, U, int *)) F(void, glGetShaderInfoLog, (U, int, int *, char *)) \
  F(void, glAttachShader, (U, U)) F(void, glBindAttribLocation, (U, U, const char *)) F(void, glLinkProgram, (U)) \
  F(void, glGetProgramiv, (U, U, int *)) F(void, glGetProgramInfoLog, (U, int, int *, char *)) F(void, glUseProgram, (U)) \
  F(int, glGetUniformLocation, (U, const char *)) F(int, glGetAttribLocation, (U, const char *)) \
  F(void, glGetActiveUniform, (U, U, int, int *, int *, U *, char *)) F(void, glUniform1f, (int, float)) \
  F(void, glUniform1i, (int, int)) F(void, glUniform4f, (int, float, float, float, float)) F(void, glUniform1fv, (int, int, const float *)) \
  F(void, glUniform3fv, (int, int, const float *)) F(void, glUniformMatrix4fv, (int, int, B, const float *)) \
  F(void, glGetUniformfv, (U, int, float *)) F(void, glVertexAttrib4f, (U, float, float, float, float)) \
  F(void, glVertexAttribPointer, (U, int, U, B, int, const void *)) F(void, glEnableVertexAttribArray, (U)) \
  F(void, glDisableVertexAttribArray, (U)) F(void, glActiveTexture, (U)) F(void, glStencilFuncSeparate, (U, U, int, U)) \
  F(void, glStencilOpSeparate, (U, U, U, U)) F(U, glCreateShaderObjectARB, (U)) F(U, glCreateProgramObjectARB, ()) \
  F(void, glShaderSourceARB, (U, int, const char *const *, const int *)) F(void, glCompileShaderARB, (U)) F(void, glAttachObjectARB, (U, U)) \
  F(void, glLinkProgramARB, (U)) F(void, glUseProgramObjectARB, (U)) F(void, glGetObjectParameterivARB, (U, U, int *))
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
  glUseProgram(0); glDisable(0xbe2); glDisable(0xb90);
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

static long SC window(void *w, U m, U a, long b) { return DefWindowProcA(w, m, a, b); }
extern "C" void start() {
  struct { U style; long(SC *procedure)(void *, U, U, long); int a, b; void *instance, *icon, *cursor, *brush; const char *menu, *name; } c = {};
  c.style = 0x20; c.procedure = window; c.instance = GetModuleHandleA(0); c.name = "shaders";
  RegisterClassA(&c);
  void *w = CreateWindowExA(0, "shaders", "shaders", 0x90000000, 0, 0, 256, 320, 0, 0, c.instance, 0);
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
  { const char *version = glGetString(0x8b8c); say("shading language", (version[0] - 48) * 100 + (version[2] - 48) * 10 + version[3] - 48); }
  glClearColor(0, 0, 0, 1); glClear(0x4000); glEnable(0xc11);

  static const char *plain = "void main() { gl_Position = ftransform(); gl_FrontColor = gl_Color; }";
  static const char *colored = "void main() { gl_FragColor = gl_Color; }";

  // A stage for fragments alone.
  U p = linked(0, "uniform vec4 tint; uniform float much; void main() { gl_FragColor = tint * much; }");
  int tint = glGetUniformLocation(p, "tint"), much = glGetUniformLocation(p, "much");
  say("no such uniform", glGetUniformLocation(p, "other"));
  glGetProgramiv(p, 0x8b86, v); say("uniforms", v[0]);
  { char name[32]; int length = 0, size = 0; U kind = 0; glGetActiveUniform(p, 0, 32, &length, &size, &kind, name); say("first is long", length); say("first is of", (int)kind); }
  tile(0, 0, 0, 0, 1); glUseProgram(p); glGetIntegerv(0x8b8d, v); say("in use", v[0] == (int)p);
  glUniform4f(tint, 1, .5f, 0, 1); glUniform1f(much, 1); quad();
  { float back[4] = {}; glGetUniformfv(p, tint, back); say("kept", (int)(back[1] * 10)); }
  verdict(0, middle(0, 255, 128, 0));

  // Both stages, with a matrix and a varying of their own.
  p = linked("uniform mat4 place; varying vec3 shade; void main() { shade = vec3(0.0, 1.0, 0.5); gl_Position = place * gl_Vertex; }",
             "varying vec3 shade; void main() { gl_FragColor = vec4(shade, 1.0); }");
  static const float half[16] = {.5f, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1};
  tile(1, 0, 0, 0, 1); glUseProgram(p); glUniformMatrix4fv(glGetUniformLocation(p, "place"), 1, 0, half); quad();
  verdict(1, middle(1, 0, 255, 128) && pixel(tile_x(1) + 8, tile_y(1) + 36, 0, 0, 0, -1));

  // What OpenGL keeps, by its names in GLSL.
  p = linked("void main() { gl_Position = gl_ModelViewProjectionMatrix * gl_Vertex; }",
             "void main() { gl_FragColor = vec4(gl_FrontMaterial.diffuse.rgb * gl_NormalScale, 1.0); }");
  static const float brown[4] = {.6f, .4f, .2f, 1};
  glMaterialfv(0x404, 0x1201, brown);
  tile(2, 0, 0, 0, 1); glUseProgram(p); quad(); verdict(2, middle(2, 153, 102, 51));

  // Attributes of the program's own, from an array and one for all.
  p = linked("attribute vec2 at; attribute vec4 paint; varying vec4 c; void main() { c = paint; gl_Position = vec4(at, 0.0, 1.0); }",
             "varying vec4 c; void main() { gl_FragColor = c; }", "paint", 5);
  int at = glGetAttribLocation(p, "at");
  say("paint at", glGetAttribLocation(p, "paint"));
  static const float corners[] = {-1, -1, 1, -1, -1, 1, 1, -1, 1, 1, -1, 1};
  tile(3, 0, 0, 0, 1); glUseProgram(p); glVertexAttrib4f(5, .2f, .4f, 1, 1);
  glVertexAttribPointer(at, 2, 0x1406, 0, 0, corners); glEnableVertexAttribArray(at); glDrawArrays(4, 0, 6); glDisableVertexAttribArray(at);
  verdict(3, middle(3, 51, 102, 255));

  // A sampler of the second unit.
  U texture;
  static const B cyan[4] = {0, 255, 255, 255};
  glGenTextures(1, &texture); glActiveTexture(0x84c1); glBindTexture(0xde1, texture); glTexParameteri(0xde1, 0x2801, 0x2600);
  glTexImage2D(0xde1, 0, 0x1908, 1, 1, 0, 0x1908, 0x1401, cyan); glActiveTexture(0x84c0);
  p = linked(plain, "uniform sampler2D map; void main() { gl_FragColor = texture2D(map, vec2(0.5)) * gl_Color; }");
  tile(4, 0, 0, 0, 1); glUseProgram(p); glUniform1i(glGetUniformLocation(p, "map"), 1); glColor4f(1, 1, .5f, 1); quad(); verdict(4, middle(4, 0, 255, 128));

  // Arrays and structures, walked by a loop.
  p = linked(plain, "struct Part { vec3 color; float much; }; uniform Part parts[2]; uniform float weights[3];"
                    "void main() { vec3 all = vec3(0.0); for (int i = 0; i < 2; i++) all += parts[i].color * parts[i].much;"
                    "float w = 0.0; for (int i = 0; i < 3; ++i) w += weights[i]; gl_FragColor = vec4(all * w, 1.0); }");
  static const float red[3] = {1, 0, 0}, blue[3] = {0, 0, 1}, weights[3] = {.25f, .25f, .5f};
  tile(5, 0, 0, 0, 1); glUseProgram(p);
  glUniform3fv(glGetUniformLocation(p, "parts[0].color"), 1, red); glUniform1f(glGetUniformLocation(p, "parts[0].much"), .4f);
  glUniform3fv(glGetUniformLocation(p, "parts[1].color"), 1, blue); glUniform1f(glGetUniformLocation(p, "parts[1].much"), .8f);
  glUniform1fv(glGetUniformLocation(p, "weights"), 3, weights); quad(); verdict(5, middle(5, 102, 0, 204));

  // Where a fragment is, and fragments that are thrown away.
  p = linked(plain, "uniform float edge; void main() { if (gl_FragCoord.x < edge) discard; gl_FragColor = vec4(1.0); }");
  tile(6, 0, 0, 0, 1); glUseProgram(p); glUniform1f(glGetUniformLocation(p, "edge"), tile_x(6) + 32.f); quad();
  verdict(6, pixel(tile_x(6) + 16, tile_y(6) + 36, 0, 0, 0, -1) && pixel(tile_x(6) + 48, tile_y(6) + 36, 255, 255, 255, -1));

  // Functions, outputs of theirs, whole numbers, and another source's function.
  p = linked(plain, "#version 120\n#define TWICE(a) ((a) * 2)\nfloat other(float x);\n"
                    "void split(in int n, out int low, inout int sum) { low = n - (n / 10) * 10; sum += n / 10; }\n"
                    "void main() { int low, sum = TWICE(1); split(73, low, sum); gl_FragColor = vec4(float(low) / 5.0, other(float(sum)), sum > 8 ? 1.0 : 0.0, 1.0); }",
             0, 0, "float other(float x) { return x / 15.0; }");
  tile(7, 0, 0, 0, 1); glUseProgram(p); quad(); verdict(7, middle(7, 153, 153, 255));

  // A stage for vertices alone, whose colors OpenGL's own stage takes.
  p = linked("void main() { gl_Position = gl_Vertex; gl_FrontColor = vec4(1.0, 0.0, 1.0, 1.0); }", 0);
  tile(8, 0, 0, 0, 1); glUseProgram(p); glColor4f(0, 1, 0, 1); quad(); verdict(8, middle(8, 255, 0, 255));

  // Which side of a polygon is seen.
  p = linked(plain, "void main() { gl_FragColor = gl_FrontFacing ? vec4(0.0, 1.0, 0.0, 1.0) : vec4(1.0, 0.0, 0.0, 1.0); }");
  tile(9, 0, 0, 0, 1); glUseProgram(p); around(false, -1, 0); around(true, 0, 1);
  verdict(9, pixel(tile_x(9) + 16, tile_y(9) + 36, 0, 255, 0, -1) && pixel(tile_x(9) + 48, tile_y(9) + 36, 255, 0, 0, -1));

  // Fronts add one to the stencil and backs do not.
  glViewport(tile_x(10) + 4, tile_y(10) + 12, 56, 48); glScissor(tile_x(10) + 4, tile_y(10) + 12, 56, 48); glClear(0x400);
  tile(10, 0, 0, 0, 1); glEnable(0xb90); glStencilFunc(0x207, 0, 255);
  glStencilOpSeparate(0x404, 0x1e00, 0x1e00, 0x1e02); glStencilOpSeparate(0x405, 0x1e00, 0x1e00, 0x1e00);
  glColor4f(0, 0, 0, 1); around(false, -1, 0); around(true, 0, 1);
  glStencilFunc(0x202, 1, 255); glStencilOp(0x1e00, 0x1e00, 0x1e00); glColor4f(1, 1, 0, 1); quad();
  verdict(10, pixel(tile_x(10) + 16, tile_y(10) + 36, 255, 255, 0, -1) && pixel(tile_x(10) + 48, tile_y(10) + 36, 0, 0, 0, -1));

  // A point as large as its shader says.
  p = linked("void main() { gl_Position = gl_Vertex; gl_PointSize = 32.0; }", "void main() { gl_FragColor = vec4(1.0); }");
  tile(11, 0, 0, 0, 1); glUseProgram(p); glEnable(0x8642); glBegin(0); glVertex2f(0, 0); glEnd(); glDisable(0x8642);
  verdict(11, pixel(tile_x(11) + 42, tile_y(11) + 36, 255, 255, 255, -1) && pixel(tile_x(11) + 52, tile_y(11) + 36, 0, 0, 0, -1));

  // Coordinates for textures from OpenGL's own stage for vertices.
  p = linked(0, "void main() { gl_FragColor = vec4(gl_TexCoord[0].xy, 0.0, 1.0); }");
  tile(12, 0, 0, 0, 1); glUseProgram(p); glTexCoord3f(1, .6f, 0); quad(); verdict(12, middle(12, 255, 153, 0));

  // The names of the extension.
  U shader = glCreateShaderObjectARB(0x8b30), object = glCreateProgramObjectARB();
  const char *text = "void main() { gl_FragColor = vec4(0.4, 0.8, 0.2, 1.0); }";
  glShaderSourceARB(shader, 1, &text, 0); glCompileShaderARB(shader); glAttachObjectARB(object, shader); glLinkProgramARB(object);
  glGetObjectParameterivARB(object, 0x8b82, v); say("linked", v[0]);
  tile(13, 0, 0, 0, 1); glUseProgramObjectARB(object); quad(); verdict(13, middle(13, 102, 204, 51));
  say("error", glGetError());

  // What is wrong says so.
  shader = glCreateShader(0x8b30); text = "void main() { gl_FragColor = missing; }";
  glShaderSource(shader, 1, &text, 0); glCompileShader(shader);
  glGetShaderiv(shader, 0x8b81, v); say("compiled", v[0]); glGetShaderiv(shader, 0x8b84, v); say("has a log", v[0] > 1);
  glUseProgram(999); say("no such program", glGetError());

  SwapBuffers(dc);
  void *out = CreateFileA("report.txt", 0x40000000, 0, 0, 2, 0x80, 0);
  U n; WriteFile(out, report, written, &n, 0); CloseHandle(out);
  struct { void *window; U message; U a; long b; U time; int x, y; } m;
  for (int i = 0; i < 20; i++) { while (PeekMessageA(&m, 0, 0, 0, 1)) DispatchMessageA(&m); SwapBuffers(dc); Sleep(100); }
  ExitProcess(0);
}
