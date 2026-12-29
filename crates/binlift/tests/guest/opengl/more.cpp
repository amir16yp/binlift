// The extensions of OpenGL that games of 2003 look for, each in a small picture:
// buffers, programs for vertices and fragments, NVIDIA's combiners and what ATI
// had. picture.bin has the grid and report.txt what is told without a page to
// draw on. The same program runs on Windows and recompiled; where a driver has
// none of ATI's functions, the same picture is made by other means.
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
IMPORT int SC SwapBuffers(void *);

typedef float F;
typedef double D;
#define FUNCTIONS(X) \
  X(void *, wglCreateContext, (void *)) X(int, wglMakeCurrent, (void *, void *)) X(void *, wglGetProcAddress, (const char *)) \
  X(void, glEnable, (U)) X(void, glDisable, (U)) X(B, glIsEnabled, (U)) X(void, glViewport, (int, int, int, int)) X(void, glClear, (U)) X(void, glClearColor, (F, F, F, F)) \
  X(void, glMatrixMode, (U)) X(void, glLoadIdentity, ()) X(void, glOrtho, (D, D, D, D, D, D)) X(void, glFrustum, (D, D, D, D, D, D)) X(void, glTranslatef, (F, F, F)) \
  X(void, glRotatef, (F, F, F, F)) X(void, glScalef, (F, F, F)) X(void, glPushMatrix, ()) X(void, glPopMatrix, ()) X(void, glLoadMatrixf, (P)) \
  X(void, glBegin, (U)) X(void, glEnd, ()) X(void, glVertex2f, (F, F)) X(void, glVertex3f, (F, F, F)) X(void, glVertex4f, (F, F, F, F)) X(void, glColor4f, (F, F, F, F)) \
  X(void, glNormal3f, (F, F, F)) X(void, glTexCoord2f, (F, F)) X(void, glTexCoord3f, (F, F, F)) X(void, glTexCoord4f, (F, F, F, F)) \
  X(void, glVertexPointer, (int, U, int, P)) X(void, glColorPointer, (int, U, int, P)) X(void, glNormalPointer, (U, int, P)) X(void, glTexCoordPointer, (int, U, int, P)) \
  X(void, glEnableClientState, (U)) X(void, glDisableClientState, (U)) X(void, glDrawElements, (U, int, U, P)) X(void, glDrawArrays, (U, int, int)) X(void, glArrayElement, (int)) \
  X(void, glGenTextures, (int, U *)) X(void, glBindTexture, (U, U)) X(void, glTexParameteri, (U, U, int)) X(void, glTexImage2D, (U, int, int, int, int, int, U, U, P)) \
  X(void, glTexEnvi, (U, U, int)) X(void, glTexGeni, (U, U, int)) X(void, glTexGenfv, (U, U, P)) X(void, glDepthFunc, (U)) X(void, glAlphaFunc, (U, F)) X(void, glCullFace, (U)) \
  X(void, glPolygonMode, (U, U)) X(void, glPointSize, (F)) X(void, glFogi, (U, int)) X(void, glFogf, (U, F)) X(void, glFogfv, (U, P)) \
  X(void, glLightfv, (U, U, P)) X(void, glLightModeli, (U, int)) X(void, glMaterialfv, (U, U, P)) X(void, glMaterialf, (U, U, F)) X(void, glShadeModel, (U)) \
  X(void, glPushAttrib, (U)) X(void, glPopAttrib, ()) X(void, glPushClientAttrib, (U)) X(void, glPopClientAttrib, ()) X(void, glReadPixels, (int, int, int, int, U, U, void *)) \
  X(U, glGenLists, (int)) X(void, glNewList, (U, U)) X(void, glEndList, ()) X(void, glCallList, (U)) X(void, glGetIntegerv, (U, int *)) X(void, glGetFloatv, (U, F *)) \
  X(void, glGetPointerv, (U, void **)) X(U, glGetError, ()) X(const char *, glGetString, (U))
#define EXTENSIONS(X) \
  X(void, glActiveTextureARB, (U)) X(void, glMultiTexCoord2fARB, (U, F, F)) X(void, glMultiTexCoord3fARB, (U, F, F, F)) X(void, glTexImage3DEXT, (U, int, int, int, int, int, int, U, U, P)) \
  X(void, glBindBufferARB, (U, U)) X(void, glDeleteBuffersARB, (int, const U *)) X(void, glGenBuffersARB, (int, U *)) X(B, glIsBufferARB, (U)) X(void, glBufferDataARB, (U, int, P, U)) \
  X(void, glBufferSubDataARB, (U, int, int, P)) X(void, glGetBufferSubDataARB, (U, int, int, void *)) X(void *, glMapBufferARB, (U, U)) X(B, glUnmapBufferARB, (U)) \
  X(void, glGetBufferParameterivARB, (U, U, int *)) X(void, glGetBufferPointervARB, (U, U, void **)) \
  X(void, glProgramStringARB, (U, U, int, P)) X(void, glBindProgramARB, (U, U)) X(void, glDeleteProgramsARB, (int, const U *)) X(void, glGenProgramsARB, (int, U *)) X(B, glIsProgramARB, (U)) \
  X(void, glProgramEnvParameter4fARB, (U, U, F, F, F, F)) X(void, glProgramEnvParameter4fvARB, (U, U, P)) X(void, glProgramEnvParameter4dvARB, (U, U, P)) \
  X(void, glProgramLocalParameter4fARB, (U, U, F, F, F, F)) X(void, glProgramLocalParameter4dARB, (U, U, D, D, D, D)) X(void, glGetProgramEnvParameterfvARB, (U, U, F *)) \
  X(void, glGetProgramLocalParameterdvARB, (U, U, D *)) X(void, glGetProgramivARB, (U, U, int *)) X(void, glGetProgramStringARB, (U, U, void *)) \
  X(void, glVertexAttrib1fARB, (U, F)) X(void, glVertexAttrib2dARB, (U, D, D)) X(void, glVertexAttrib3svARB, (U, P)) X(void, glVertexAttrib4fARB, (U, F, F, F, F)) \
  X(void, glVertexAttrib4NubARB, (U, B, B, B, B)) X(void, glVertexAttrib4NusvARB, (U, P)) X(void, glVertexAttrib4bvARB, (U, P)) \
  X(void, glVertexAttribPointerARB, (U, int, U, B, int, P)) X(void, glEnableVertexAttribArrayARB, (U)) X(void, glDisableVertexAttribArrayARB, (U)) \
  X(void, glGetVertexAttribfvARB, (U, U, F *)) X(void, glGetVertexAttribivARB, (U, U, int *)) X(void, glGetVertexAttribPointervARB, (U, U, void **)) \
  X(void, glCombinerParameterfvNV, (U, P)) X(void, glCombinerParameteriNV, (U, int)) X(void, glCombinerInputNV, (U, U, U, U, U, U)) \
  X(void, glCombinerOutputNV, (U, U, U, U, U, U, U, B, B, B)) X(void, glFinalCombinerInputNV, (U, U, U, U)) X(void, glCombinerStageParameterfvNV, (U, U, P)) \
  X(void, glGetCombinerInputParameterivNV, (U, U, U, U, int *)) X(void, glGetCombinerOutputParameterivNV, (U, U, U, int *)) X(void, glGetFinalCombinerInputParameterivNV, (U, U, int *)) \
  X(void, glGetCombinerStageParameterfvNV, (U, U, F *)) \
  X(void, glGenFencesNV, (int, U *)) X(void, glDeleteFencesNV, (int, const U *)) X(void, glSetFenceNV, (U, U)) X(B, glTestFenceNV, (U)) X(void, glFinishFenceNV, (U)) X(B, glIsFenceNV, (U)) \
  X(void, glGetFenceivNV, (U, U, int *)) X(void, glVertexArrayRangeNV, (int, P)) X(void, glFlushVertexArrayRangeNV, ()) X(void *, wglAllocateMemoryNV, (int, F, F, F)) X(void, wglFreeMemoryNV, (void *))
#define ATI(X) \
  X(U, glGenFragmentShadersATI, (U)) X(void, glBindFragmentShaderATI, (U)) X(void, glDeleteFragmentShaderATI, (U)) X(void, glBeginFragmentShaderATI, ()) X(void, glEndFragmentShaderATI, ()) \
  X(void, glPassTexCoordATI, (U, U, U)) X(void, glSampleMapATI, (U, U, U)) X(void, glColorFragmentOp1ATI, (U, U, U, U, U, U, U)) X(void, glColorFragmentOp2ATI, (U, U, U, U, U, U, U, U, U, U)) \
  X(void, glColorFragmentOp3ATI, (U, U, U, U, U, U, U, U, U, U, U, U, U)) X(void, glAlphaFragmentOp1ATI, (U, U, U, U, U, U)) X(void, glAlphaFragmentOp2ATI, (U, U, U, U, U, U, U, U, U)) \
  X(void, glSetFragmentShaderConstantATI, (U, P)) X(U, glNewObjectBufferATI, (int, P, U)) X(void, glUpdateObjectBufferATI, (U, U, int, P, U)) X(void, glFreeObjectBufferATI, (U)) \
  X(void, glArrayObjectATI, (U, int, U, int, U, U)) X(void, glElementPointerATI, (U, P)) X(void, glDrawElementArrayATI, (U, int)) X(void, glPNTrianglesiATI, (U, int))
#define DECLARE(result, name, arguments) static result(SC *name) arguments;
FUNCTIONS(DECLARE)
EXTENSIONS(DECLARE)
ATI(DECLARE)

enum { SIZE = 512, CELL = 64 };
enum { TEXTURE_2D = 0xde1, ENV = 0x2300, MODE = 0x2200, RGBA = 0x1908, RGB = 0x1907, ALPHA = 0x1906, BLUE = 0x1905, BYTES = 0x1401, SHORTS = 0x1403, REAL = 0x1406 };
enum { TRIANGLES = 4, STRIP, FAN, QUADS, ARRAYS = 0x8892, ELEMENTS = 0x8893, VP = 0x8620, FP = 0x8804, COMBINERS = 0x8522, SHADER = 0x8920, ASCII = 0x8875 };
enum { ZERO = 0, C0 = 0x852a, C1, FIRST, SECOND, SPARE0, SPARE1, DISCARD, PRODUCT, TOTAL, T0 = 0x84c0, T1 };
enum { PLAIN = 0x8536, INVERT, EXPAND, UNEXPAND, HALF, UNHALF, SIGNED, NEGATED, TWICE, FOUR, HALVED, LESS };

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
static U checks, bumps, faint, grey, cube, block, small;
static bool ati;

static void color(F r, F g, F b, F a = 1) { glColor4f(r, g, b, a); }
static void quad(F x0, F y0, F x1, F y1, F z = 0) {
  glBegin(QUADS);
  glMultiTexCoord2fARB(T1, 0, 0); glTexCoord2f(0, 0); glVertex3f(x0, y0, z); glMultiTexCoord2fARB(T1, 1.7f, 0); glTexCoord2f(1, 0); glVertex3f(x1, y0, z);
  glMultiTexCoord2fARB(T1, 1.7f, 1.7f); glTexCoord2f(1, 1); glVertex3f(x1, y1, z); glMultiTexCoord2fARB(T1, 0, 1.7f); glTexCoord2f(0, 1); glVertex3f(x0, y1, z);
  glEnd();
}
// A quad whose corners are red, green, blue and grey.
static void corners(F z = 0) {
  glBegin(QUADS);
  color(1, 0, 0, 0.2f); glTexCoord2f(0, 0); glVertex3f(4, 4, z); color(0, 1, 0, 0.6f); glTexCoord2f(1, 0); glVertex3f(60, 4, z);
  color(0, 0, 1, 1); glTexCoord2f(1, 1); glVertex3f(60, 60, z); color(0.7f, 0.7f, 0.7f, 0.4f); glTexCoord2f(0, 1); glVertex3f(4, 60, z);
  glEnd();
}
static U length(const char *s) { U n = 0; while (s[n]) n++; return n; }
static U program(U target, const char *s) {
  U name; glGenProgramsARB(1, &name); glBindProgramARB(target, name); glProgramStringARB(target, ASCII, length(s), s);
  int at; glGetIntegerv(0x864b, &at);
  if (at >= 0) { say("a program is wrong at", at); text(s); text("\n"); }
  glEnable(target);
  return name;
}
#define PLACE "PARAM m[4] = { state.matrix.mvp }; DP4 result.position.x, m[0], vertex.position; DP4 result.position.y, m[1], vertex.position;" \
  "DP4 result.position.z, m[2], vertex.position; DP4 result.position.w, m[3], vertex.position;\n"
static U texture(U kind, U unit = T0) {
  U name; glActiveTextureARB(unit); glGenTextures(1, &name); glBindTexture(kind, name);
  glTexParameteri(kind, 0x2800, 0x2600); glTexParameteri(kind, 0x2801, 0x2600);
  return name;
}
static void use(U unit, U name, U kind = TEXTURE_2D) { glActiveTextureARB(unit); glBindTexture(kind, name); glEnable(kind); }
static void deep() {
  glMatrixMode(0x1701); glLoadIdentity(); glFrustum(-1, 1, -1, 1, 1, 20); glMatrixMode(0x1700); glLoadIdentity(); glTranslatef(0, 0, -2);
}
static void lit() {
  static const F at[] = {0.3f, 0.5f, 1, 0}, white[] = {1, 1, 1, 1}, diffuse[] = {0.6f, 0.3f, 0.1f, 1}, ambient[] = {0.2f, 0.2f, 0.4f, 1}, shine[] = {0.5f, 0.6f, 0.7f, 1};
  deep(); glEnable(0xb50); glEnable(0x4000); glLightfv(0x4000, 0x1203, at); glLightfv(0x4000, 0x1202, white);
  glMaterialfv(0x408, 0x1201, diffuse); glMaterialfv(0x408, 0x1200, ambient); glMaterialfv(0x408, 0x1202, shine); glMaterialf(0x408, 0x1601, 12);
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
static void in(int stage, U half, int v, U from, U how, U part) { glCombinerInputNV(0x8550 + stage, half, 0x8523 + v, from, how, part); }
static void last(int v, U from, U how, U part) { glFinalCombinerInputNV(0x8523 + v, from, how, part); }

struct Corner { F at[3]; B tint[4]; F uv[2]; };
static const Corner ring[8] = {{{4, 4, 0}, {255, 0, 0, 255}, {0, 0}}, {{60, 4, 0}, {0, 255, 0, 255}, {1, 0}}, {{60, 60, 0}, {0, 0, 255, 255}, {1, 1}}, {{4, 60, 0}, {255, 255, 0, 255}, {0, 1}},
  {{20, 20, 0}, {0, 255, 255, 255}, {0, 0}}, {{44, 20, 0}, {255, 0, 255, 255}, {1, 0}}, {{44, 44, 0}, {255, 255, 255, 255}, {1, 1}}, {{20, 44, 0}, {0, 0, 0, 255}, {0, 1}}};

static void draw(int n) {
  switch (n) {
    case 0: { // Vertices and indices in buffers, at places in these.
      U b[2]; glGenBuffersARB(2, b); static const W order[] = {9, 9, 0, 1, 2, 3, 4, 5, 6, 7};
      glBindBufferARB(ARRAYS, b[0]); glBufferDataARB(ARRAYS, sizeof ring, ring, 0x88e4); glBindBufferARB(ELEMENTS, b[1]); glBufferDataARB(ELEMENTS, sizeof order, order, 0x88e4);
      glVertexPointer(3, REAL, sizeof(Corner), 0); glColorPointer(4, BYTES, sizeof(Corner), (P)12); glEnableClientState(0x8074); glEnableClientState(0x8076);
      glDrawElements(QUADS, 8, SHORTS, (P)4); glDisableClientState(0x8074); glDisableClientState(0x8076); glDeleteBuffersARB(2, b); break; }
    case 1: { // A buffer that is written to by a part, and mapped, with colors outside of it.
      U b; glGenBuffersARB(1, &b); static const F two[] = {40, 40}; static const B tints[] = {255, 128, 0, 0, 128, 255, 128, 255, 128, 200, 0, 200};
      glColorPointer(3, BYTES, 0, tints); glBindBufferARB(ARRAYS, b); glBufferDataARB(ARRAYS, 32, 0, 0x88e8); glVertexPointer(2, REAL, 0, 0);
      F *at = (F *)glMapBufferARB(ARRAYS, 0x88b9); const F all[] = {4, 4, 60, 10, 0, 0, 10, 60}; for (int i = 0; i < 8; i++) at[i] = all[i]; glUnmapBufferARB(ARRAYS);
      glBufferSubDataARB(ARRAYS, 16, 8, two); glEnableClientState(0x8074); glEnableClientState(0x8076); glDrawArrays(QUADS, 0, 4); glBindBufferARB(ARRAYS, 0);
      glDisableClientState(0x8074); glDisableClientState(0x8076); glDeleteBuffersARB(1, &b); break; }
    case 2: program(VP, "!!ARBvp1.0\n# a comment\nTEMP r;" PLACE "MOV r, vertex.color; MOV result.color, r.yzxw;\nEND"); corners(); break;
    case 3: // Light as a program has it from the state.
      lit(); program(VP, "!!ARBvp1.0\nTEMP n, l; PARAM i[4] = { state.matrix.modelview.invtrans };" PLACE
        "DP3 n.x, i[0], vertex.normal; DP3 n.y, i[1], vertex.normal; DP3 n.z, i[2], vertex.normal; DP3 n.w, n, n; RSQ n.w, n.w; MUL n.xyz, n.w, n;"
        "DP3 l.x, n, state.light[0].position; DP3 l.y, n, state.light[0].half; MOV l.w, state.material.shininess.x; LIT l, l; MOV n, state.lightmodel.scenecolor;"
        "MAD n, l.y, state.lightprod[0].diffuse, n; MAD result.color.xyz, l.z, state.lightprod[0].specular, n; MOV result.color.w, {1}.x;\nEND"); sheet(); break;
    case 4: { // Attributes by number, and an array that these say the place in.
      program(VP, "!!ARBvp1.0\nATTRIB at = vertex.attrib[1]; ATTRIB which = vertex.attrib[6]; ADDRESS a; TEMP p; PARAM move[4] = { program.env[4..6], { 0, 0, 0, 0 } };"
        "PARAM m[4] = { state.matrix.mvp }; ARL a.x, which.x; ADD p, at, move[a.x + 1]; DP4 result.position.x, m[0], p; DP4 result.position.y, m[1], p; DP4 result.position.z, m[2], p; DP4 result.position.w, m[3], p;"
        "MUL result.color, vertex.attrib[3], move[a.x].w;\nEND");
      static const F at[] = {0, 0, 24, 0, 24, 24, 0, 24, 0, 0, 24, 0, 24, 24, 0, 24}; static const W which[] = {0, 0, 0, 0, 1, 1, 1, 1}; static const D far[] = {30, 30, 0, 0.5}; static const int used[] = {0, 1, 3, 6};
      glProgramEnvParameter4fARB(VP, 4, 0, 0, 0, 1); glProgramEnvParameter4fARB(VP, 5, 6, 6, 0, 0.7f); glProgramEnvParameter4dvARB(VP, 6, far);
      glVertexAttribPointerARB(1, 2, REAL, 0, 0, at); glVertexAttribPointerARB(6, 1, SHORTS, 0, 0, which); glVertexAttribPointerARB(3, 4, BYTES, 1, sizeof(Corner), ring[0].tint);
      glVertexAttribPointerARB(0, 2, REAL, 0, 0, at); for (int i : used) glEnableVertexAttribArrayARB(i);
      glDrawArrays(QUADS, 0, 8); for (int i : used) glDisableVertexAttribArrayARB(i); break; }
    case 5: { // Attributes one by one, with OpenGL's own textures.
      program(VP, "!!ARBvp1.0\n" PLACE "MOV result.texcoord[0], vertex.attrib[9]; ADD result.color, vertex.attrib[7], vertex.attrib[6];\nEND"); use(T0, checks);
      static const W half[] = {32768, 65535, 65535, 65535}; static const signed char little[] = {1, 0, 0, 0}; glVertexAttrib4NusvARB(7, half); glVertexAttrib4bvARB(6, little);
      glBegin(QUADS); glVertexAttrib2dARB(9, 0, 0); glVertexAttrib4fARB(0, 4, 4, 0, 1); glVertexAttrib2dARB(9, 1, 0); glVertexAttrib4fARB(0, 120, 8, 0, 2);
      glVertexAttrib4bvARB(6, "\0\0\0\0"); glVertexAttrib2dARB(9, 1, 1); glVertexAttrib4fARB(0, 60, 60, 0, 1); glVertexAttrib2dARB(9, 0, 1); glVertexAttrib4fARB(0, 4, 60, 0, 1); glEnd(); break; }
    case 6: // Only the second unit has a texture, whose coordinates are divided.
      program(VP, "!!ARBvp1.0\n" PLACE "MOV result.color, vertex.color; MUL result.texcoord[1], vertex.texcoord[0], {3.4, 3.4, 0, 2};\nEND"); use(T1, checks); corners(); break;
    case 7: { // Where OpenGL puts vertices, with fog as the program says.
      static const F mist[] = {0.8f, 0.9f, 1, 1}; glEnable(0xb60); glFogi(0xb65, 0x2601); glFogf(0xb63, 0); glFogf(0xb64, 64); glFogfv(0xb66, mist);
      program(VP, "!!ARBvp1.0\nOPTION ARB_position_invariant;\nMOV result.color, vertex.color; MOV result.fogcoord.x, vertex.position.x;\nEND"); glEnable(0xb71); glDepthFunc(0x203); glRotatef(3, 0, 0, 1); color(0.8f, 0, 0); quad(4, 4, 60, 60);
      glDisable(VP); glDepthFunc(0x202); glDisable(0xb60); color(0, 0.6f, 0); quad(4, 4, 60, 30); break; }
    case 8: { // Most of the instructions.
      static const char *const all[] = {"MOV r.x, v.x; EXP r.y, v.x; MOV r.z, 0;", "EXP r, v.x; MUL r, r, 0.5; ", "LOG r, v.y; MUL r, r, {0.2, 0.5, 0.2, 1};", "POW r, v.x, v.y;", "DST r, v, v.yxzw; MUL r, r, 0.5;",
        "XPD r, v, {0, 0.5, 1}; ABS r, r;", "SGE r, v, 0.5;", "SLT r, v, {1, 0.5, 2, 0};", "FRC r, v; ", "FLR r, v; MUL r, r, 0.4;", "SWZ r, v, y, 1, -x, 0; MAX r, r, {0.2, 0, 0.3};", "MIN r, v, 0.7; SUB r, r, 0.1;",
        "EX2 r.x, -v.y; LG2 r.y, v.x; RCP r.z, v.x;", "DPH r, v, {0.1, 0.2, 0.3, 0.4};", "MAD r, v.wzyx, {0.5, 1, 0.5}, .125;", "LIT r, v; MUL r, r, {0.3, 0.3, 1};"};
      for (int i = 0; i < 16; i++) {
        char s[900]; char *to = s; auto put = [&](const char *t) { while (*t) *to++ = *t++; *to = 0; };
        put("!!ARBvp1.0\nTEMP r; ATTRIB v = vertex.texcoord[0]; MOV r, 0;" PLACE); put(all[i]); put("MOV result.color, r;\nEND"); program(VP, s);
        F x = 2.f + i % 4 * 15, y = 2.f + i / 4 * 15; glTexCoord4f(1.75f - i % 3 * 0.5f, 0.25f + i % 4 * 0.3f, 0.6f, 3); glBegin(QUADS); glVertex2f(x, y); glVertex2f(x + 14, y); glVertex2f(x + 14, y + 14); glVertex2f(x, y + 14); glEnd();
      } break; }
    case 9: // How large points are.
      program(VP, "!!ARBvp1.0\n" PLACE "MOV result.color, vertex.color; MUL result.pointsize.x, vertex.position.x, 0.25;\nEND"); glPointSize(4); glEnable(0x8642);
      glBegin(0); color(1, 1, 0); glVertex2f(16, 20); color(0, 1, 1); glVertex2f(48, 24); glEnd(); glDisable(0x8642); glBegin(0); glVertex2f(48, 50); glEnd(); break;
    case 10: // Colors for each side.
      program(VP, "!!ARBvp1.0\n" PLACE "MOV result.color, {1, 0.5, 0, 1}; MOV result.color.back, {0, 0.5, 1, 1};\nEND"); glEnable(0x8643); quad(4, 4, 30, 60); quad(60, 4, 34, 60); break;
    case 11: // The second color, which is added after textures.
      program(VP, "!!ARBvp1.0\n" PLACE "MOV result.color, vertex.color; MOV result.color.secondary, {0, 0, 0.6, 0}; MOV result.texcoord, vertex.texcoord;\nEND"); use(T0, checks); glEnable(0x8458); quad(4, 4, 60, 30); glDisable(0x8458); quad(4, 34, 60, 60); break;
    case 12: // Fragments: arithmetic on colors.
      program(FP, "!!ARBfp1.0\nTEMP a, b; ATTRIB c = fragment.color; PARAM k = {0.5, 0.25, 1, 1};\nLRP a, c.a, c, k; CMP b, c.xxxx, k, a; SUB b.x, c.g, 0.5; CMP a.rgb, b.x, a, 1; MUL_SAT a.g, a, 3; MOV result.color, a;\nEND"); corners(); break;
    case 13: // Textures, one by the other, and pixels that are left out.
      use(T0, checks); use(T1, bumps); program(FP, "!!ARBfp1.0\nTEMP n, t; TEX n, fragment.texcoord[1], texture[1], 2D; MAD n, n, 2, -1; MAD t, n, 0.05, fragment.texcoord[0]; TEX t, t, texture[0], 2D;"
        "SUB n.x, t.b, 0.3; KIL n.x; DP3 n.x, n, {0.6, 0, 0.8}; MOV result.color, t; MOV result.color.b, n.x;\nEND"); quad(4, 4, 60, 60); break;
    case 14: // Where a fragment is, and a depth of its own.
      program(FP, "!!ARBfp1.0\nTEMP r; MUL r, fragment.position, 0.015625; FRC r.xy, r; MOV result.color, r; MOV result.depth.z, r.x;\nEND"); glEnable(0xb71); quad(4, 4, 60, 60); glDisable(FP); color(1, 1, 1); quad(4, 20, 60, 28); break;
    case 15: { // More instructions.
      static const char *const all[] = {"SCS r.xy, t.x;", "SIN r, t.x; COS r.y, t.y;", "POW r, t.x, {2.5}.x;", "EX2 r, -t.x; LG2 r.y, t.x; ABS r.y, r.y; MUL r.y, r.y, 0.3;", "FRC r, t.yxyx; ", "FLR r, t.yxyx; MUL r, r, 0.4;",
        "LIT r, t.xyxw; MUL r, r, {0.3, 0.3, 1};", "RCP r.x, t.x; RSQ r.y, t.y; MUL r, r, 0.4;", "XPD r, t, {0.5, 1, 1};", "DST r, t, t; ", "SGE r, t.xyxy, 0.8; SLT r.z, t.x, 1;", "SWZ r, t, -y, x, 1, 0; ADD_SAT r, r, {0.9};"};
      for (int i = 0; i < 12; i++) {
        char s[900]; char *to = s; auto put = [&](const char *t) { while (*t) *to++ = *t++; *to = 0; };
        put("!!ARBfp1.0\nTEMP r; ATTRIB t = fragment.texcoord[0]; MOV r, 0;"); put(all[i]); put("MOV result.color, r;\nEND"); program(FP, s);
        F x = 2.f + i % 4 * 15, y = 2.f + i / 4 * 20; glBegin(QUADS); glTexCoord4f(0.2f, 0.2f, 0.3f, 4); glVertex2f(x, y); glTexCoord4f(2, 0.2f, 0.3f, 4); glVertex2f(x + 14, y); glTexCoord4f(2, 2, 0.3f, 4); glVertex2f(x + 14, y + 18); glTexCoord4f(0.2f, 2, 0.3f, 4); glVertex2f(x, y + 18); glEnd();
      } break; }
    case 16: { // Fog that a program asks for, and one that it makes.
      static const F mist[] = {0.2f, 0.9f, 0.4f, 1}; deep(); glFogf(0xb62, 0.3f); glFogf(0xb63, 1); glFogf(0xb64, 6); glFogfv(0xb66, mist); glEnable(0xb60);
      static const char *const all[] = {"OPTION ARB_fog_linear; MOV result.color, fragment.color;", "OPTION ARB_fog_exp; MOV result.color, fragment.color;", "OPTION ARB_fog_exp2; MOV result.color, fragment.color;",
        "TEMP f; PARAM p = state.fog.params; ABS f.x, fragment.fogcoord.x; SUB f.x, p.z, f.x; MUL_SAT f.x, f.x, p.w; LRP result.color, f.x, fragment.color, state.fog.color;"};
      for (int i = 0; i < 4; i++) {
        char s[400]; char *to = s; auto put = [&](const char *t) { while (*t) *to++ = *t++; *to = 0; };
        put("!!ARBfp1.0\n"); put(all[i]); put("\nEND"); program(FP, s); F y = i * 0.9f - 1.8f; color(0.8f, 0.1f, 0.1f); glBegin(QUADS); glVertex3f(-1.8f, y, 0); glVertex3f(8, y * 5, -8); glVertex3f(8, (y + 0.8f) * 5, -8); glVertex3f(-1.8f, y + 0.8f, 0); glEnd();
      } break; }
    case 17: // What textures of alpha or grey only read as.
      program(FP, "!!ARBfp1.0\nTEMP a, b; TEX a, fragment.texcoord[0], texture[0], 2D; TEX b, fragment.texcoord[0], texture[1], 2D; ADD a.rgb, a, {0.2, 0.4, 0.1}; MUL a.g, a, a.a; MUL b.g, b, b.a; MAD result.color, b, 0.5, a;\nEND"); use(T0, faint); use(T1, grey); quad(4, 4, 60, 60); break;
    case 18: // The other kinds of textures, division and levels.
      use(T0, cube, 0x8513); use(T1, block, 0x806f); use(T0 + 2, small);
      program(FP, "!!ARBfp1.0\nTEMP a, b, c; ATTRIB t = fragment.texcoord[0]; MAD a, t, 2, -1; MOV a.z, 0.5; TEX a, a, texture[0], CUBE; MOV b.xy, t; MOV b.z, t.x; TEX b, b, texture[1], 3D; MUL c, t, 3; MOV c.w, 1.5; TXP c, c, texture[2], 2D;"
        "MUL b, b, {0.5, 0.5, 0.5}; MAD a, a, 0.4, b; MAD result.color, c, 0.2, a;\nEND"); quad(4, 34, 60, 60);
      program(FP, "!!ARBfp1.0\nTEMP a; MOV a, fragment.texcoord[0]; MOV a.w, 1; TXB result.color, a, texture[2], 2D;\nEND"); quad(4, 4, 30, 30);
      program(FP, "!!ARBfp1.0\nTEX result.color, fragment.texcoord[0], texture[2], 2D;\nEND"); quad(34, 4, 60, 30); break;
    case 19: { // OpenGL's own light and coordinates for a program.
      static const F s[] = {0.3f, 0, 0, 0.5f}, t[] = {0, 0.3f, 0, 0.5f}; lit(); glLightModeli(0x81f8, 0x81fa); use(T0, checks); glEnable(0xc60); glEnable(0xc61); glTexGeni(0x2000, 0x2500, 0x2401); glTexGenfv(0x2000, 0x2501, s); glTexGeni(0x2001, 0x2500, 0x2401); glTexGenfv(0x2001, 0x2501, t);
      glMatrixMode(0x1702); glScalef(2, 1, 1); glMatrixMode(0x1700); program(FP, "!!ARBfp1.0\nTEMP t; TXP t, fragment.texcoord[0], texture[0], 2D; MAD result.color, t, fragment.color, fragment.color.secondary;\nEND"); sheet(); break; }
    case 20: { // Both programs with constants of their own, and a matrix.
      glMatrixMode(0x88c1); glLoadIdentity(); glTranslatef(0.25f, 0, 0); glScalef(0.5f, 1, 1); glMatrixMode(0x1700);
      program(VP, "!!ARBvp1.0\nPARAM t[4] = { state.matrix.program[1] }; PARAM p = program.local[3]; " PLACE "DP4 result.texcoord[2].x, t[0], vertex.texcoord[0]; DP4 result.texcoord[2].y, t[1], vertex.texcoord[0]; MOV result.texcoord[2].zw, t[3]; MUL result.color, p, vertex.color;\nEND");
      glProgramLocalParameter4dARB(VP, 3, 1, 0.5, 0.25, 1); program(FP, "!!ARBfp1.0\nOPTION ARB_precision_hint_nicest; TEMP t; TEX t, fragment.texcoord[2], texture[0], 2D; MUL t, t, program.env[9]; ADD result.color, t, fragment.color;\nEND");
      glProgramEnvParameter4fARB(FP, 9, 0.2f, 1, 1, 1); use(T0, checks); quad(4, 4, 60, 60); glMatrixMode(0x88c1); glLoadIdentity(); glMatrixMode(0x1700); break; }
    case 21: glEnable(COMBINERS); corners(); break; // Combiners as they are at first.
    case 22: { // A light on a bumped surface: dot products of two textures and a constant.
      static const F way[] = {0.8f, 0.6f, 0.9f, 1}; glEnable(COMBINERS); use(T0, bumps); use(T1, checks); glCombinerParameterfvNV(C0, way);
      in(0, RGB, 0, T0, EXPAND, RGB); in(0, RGB, 1, C0, EXPAND, RGB); in(0, RGB, 2, T0, EXPAND, RGB); in(0, RGB, 3, T0, EXPAND, RGB); glCombinerOutputNV(0x8550, RGB, SPARE0, SPARE1, DISCARD, 0, 0, 1, 1, 0);
      last(0, SPARE0, PLAIN, RGB); last(1, T1, PLAIN, RGB); last(2, SPARE1, INVERT, RGB); last(3, ZERO, PLAIN, RGB); last(6, ZERO, INVERT, ALPHA); quad(4, 4, 60, 60); break; }
    case 23: { // Three steps with constants of their own, a choice, and scales.
      static const F one[] = {1, 0.5f, 0, 0.5f}, two[] = {0, 0.5f, 1, 1}, three[] = {0.3f, 0.3f, 0.3f, 1}; glEnable(COMBINERS); glEnable(0x8535); glCombinerParameteriNV(0x854e, 3);
      glCombinerStageParameterfvNV(0x8550, C0, three); glCombinerStageParameterfvNV(0x8551, C0, one); glCombinerStageParameterfvNV(0x8551, C1, two); glCombinerStageParameterfvNV(0x8552, C1, three);
      in(0, RGB, 0, FIRST, PLAIN, RGB); in(0, RGB, 1, ZERO, INVERT, RGB); in(0, RGB, 2, C0, NEGATED, RGB); in(0, RGB, 3, ZERO, INVERT, RGB); glCombinerOutputNV(0x8550, RGB, DISCARD, DISCARD, SPARE1, TWICE, 0, 0, 0, 0);
      in(0, ALPHA, 0, FIRST, PLAIN, ALPHA); in(0, ALPHA, 1, ZERO, INVERT, ALPHA); glCombinerOutputNV(0x8550, ALPHA, SPARE0, DISCARD, DISCARD, 0, 0, 0, 0, 0);
      in(1, RGB, 0, C0, PLAIN, RGB); in(1, RGB, 1, SPARE1, PLAIN, RGB); in(1, RGB, 2, C1, PLAIN, RGB); in(1, RGB, 3, SPARE1, SIGNED, RGB); glCombinerOutputNV(0x8551, RGB, DISCARD, DISCARD, SPARE0, 0, 0, 0, 0, 1);
      in(1, ALPHA, 0, ZERO, PLAIN, ALPHA); glCombinerOutputNV(0x8551, ALPHA, DISCARD, DISCARD, DISCARD, 0, 0, 0, 0, 0);
      in(2, RGB, 0, SPARE0, UNHALF, RGB); in(2, RGB, 1, ZERO, INVERT, RGB); in(2, RGB, 2, C1, HALF, ALPHA); in(2, RGB, 3, SPARE0, UNEXPAND, RGB); glCombinerOutputNV(0x8552, RGB, DISCARD, DISCARD, SPARE1, TWICE, 0, 0, 0, 0);
      last(0, SPARE1, INVERT, RGB); last(1, SPARE0, PLAIN, RGB); last(2, ZERO, PLAIN, RGB); last(3, ZERO, PLAIN, RGB); last(6, ZERO, INVERT, ALPHA); corners(); break; }
    case 24: // The last step's product and sum, with OpenGL's own light.
      lit(); glLightModeli(0x81f8, 0x81fa); glEnable(COMBINERS); use(T0, checks); in(0, RGB, 0, FIRST, PLAIN, RGB); in(0, RGB, 1, T0, PLAIN, RGB); in(0, RGB, 2, ZERO, PLAIN, RGB); glCombinerOutputNV(0x8550, RGB, SPARE0, DISCARD, DISCARD, FOUR, 0, 0, 0, 0);
      last(0, T0, PLAIN, ALPHA); last(1, TOTAL, PLAIN, RGB); last(2, PRODUCT, PLAIN, RGB); last(3, ZERO, PLAIN, RGB); last(4, FIRST, PLAIN, RGB); last(5, T0, INVERT, RGB); last(6, ZERO, INVERT, ALPHA); glCombinerParameteriNV(0x854f, 0); sheet(); break;
    case 25: { // Fog is the last step's.
      static const F mist[] = {0.2f, 0.9f, 0.4f, 1}; deep(); glFogi(0xb65, 0x2601); glFogf(0xb63, 1); glFogf(0xb64, 6); glFogfv(0xb66, mist); glEnable(0xb60); glEnable(COMBINERS); color(0.8f, 0.1f, 0.1f);
      glBegin(QUADS); glVertex3f(-1.8f, -1.8f, 0); glVertex3f(8, -8, -8); glVertex3f(8, 8, -8); glVertex3f(-1.8f, 1.8f, 0); glEnd(); break; }
    case 26: // Alpha by itself, of a blue, with a bias.
      glEnable(COMBINERS); use(T0, checks); in(0, ALPHA, 0, FIRST, PLAIN, BLUE); in(0, ALPHA, 1, T0, PLAIN, ALPHA); in(0, ALPHA, 2, FIRST, PLAIN, ALPHA); in(0, ALPHA, 3, ZERO, INVERT, ALPHA); glCombinerOutputNV(0x8550, ALPHA, DISCARD, DISCARD, SPARE1, TWICE, LESS, 0, 0, 0);
      last(0, SPARE1, PLAIN, ALPHA); last(1, FIRST, PLAIN, RGB); last(2, T0, PLAIN, RGB); last(6, SPARE1, PLAIN, ALPHA); glEnable(0xbc0); glAlphaFunc(0x204, 0.2f); corners(); break;
    case 27: { // ATI's shaders: a texture with constants.
      static const F tint[] = {0.5f, 1, 0.25f, 0.5f}, more[] = {0.2f, 0, 0.3f, 0}; use(T0, checks);
      if (ati) {
        U s = glGenFragmentShadersATI(1); glBindFragmentShaderATI(s); glBeginFragmentShaderATI(); glSampleMapATI(0x8921, T0, 0x8976); glSetFragmentShaderConstantATI(0x8942, more);
        glColorFragmentOp3ATI(0x8968, 0x8921, 0, 0, 0x8921, 0, 0, 0x8941, 0, 0, 0x8942, 0, 0); glEndFragmentShaderATI(); glSetFragmentShaderConstantATI(0x8941, tint); glEnable(SHADER);
      } else program(FP, "!!ARBfp1.0\nTEMP t; TEX t, fragment.texcoord[0], texture[0], 2D; MAD result.color, t, {0.5, 1, 0.25, 0.5}, {0.2, 0, 0.3, 0};\nEND");
      quad(4, 4, 60, 60); break; }
    case 28: // Two passes, where the first moves what the second reads.
      use(T0, checks); use(T1, bumps);
      if (ati) {
        glBindFragmentShaderATI(glGenFragmentShadersATI(1)); glBeginFragmentShaderATI(); glSampleMapATI(0x8922, T1, 0x8976); glPassTexCoordATI(0x8921, T0, 0x8976);
        glColorFragmentOp3ATI(0x8968, 0x8921, 0, 0, 0x8922, 0, 9, 0x8941, 0, 0, 0x8921, 0, 0); static const F little[] = {0.05f, 0.05f, 0.05f, 0}; glSetFragmentShaderConstantATI(0x8941, little);
        glSampleMapATI(0x8921, 0x8921, 0x8976); glPassTexCoordATI(0x8922, 0x8922, 0x8976); glColorFragmentOp2ATI(0x8964, 0x8921, 0, 0, 0x8921, 0, 0, 0x8922, 0x1905, 0); glEndFragmentShaderATI(); glEnable(SHADER);
      } else program(FP, "!!ARBfp1.0\nTEMP n, t; TEX n, fragment.texcoord[1], texture[1], 2D; MAD t, n, 2, -1; MAD t, t, 0.05, fragment.texcoord[0]; TEX t, t, texture[0], 2D; MUL result.color, t, n.b;\nEND");
      quad(4, 4, 60, 60); break;
    case 29: // Operations of ATI's on colors and alpha at once, and what changes these.
      if (ati) {
        glBindFragmentShaderATI(glGenFragmentShadersATI(1)); glBeginFragmentShaderATI(); glPassTexCoordATI(0x8921, T0, 0x8976); glPassTexCoordATI(0x8922, T0, 0x8976);
        glColorFragmentOp2ATI(0x8966, 0x8922, 0, 64, 0x8577, 0, 9, 0x8577, 0, 1); glAlphaFragmentOp1ATI(0x8961, 0x8922, 0, 0x8577, 0x1904, 2);
        glColorFragmentOp3ATI(0x896a, 0x8921, 6, 0, 0x8922, 0, 0, 0x8577, 0, 0, 0x8922, ALPHA, 0); glColorFragmentOp3ATI(0x8969, 0x8921, 1, 8, 0x8577, ALPHA, 0, 1, 0, 0, 0x8922, 0x1903, 0); glAlphaFragmentOp1ATI(0x8961, 0x8921, 0, 1, 0, 0);
        glEndFragmentShaderATI(); glEnable(SHADER);
      } else program(FP, "!!ARBfp1.0\nTEMP a, b, c; ATTRIB p = fragment.color; MAD a, p, 2, -1; ADD c, p, p; DP3_SAT b.rgb, a, c; SUB b.a, 1, p.g; SUB c, 0.5, b.a; CMP a, c, b, p; LRP a.r, p.a, 1, b.r; MUL a.r, a, 0.5; MOV a.a, 1; MOV result.color, a;\nEND");
      corners(); break;
    case 30: { // Arrays in ATI's objects, and indices that are an array too.
      static const W order[] = {3, 2, 1, 0, 7, 6, 5, 4}; glEnableClientState(0x8074); glEnableClientState(0x8076);
      if (ati) {
        U o = glNewObjectBufferATI(sizeof ring, 0, 0x8761); glUpdateObjectBufferATI(o, 0, sizeof ring, ring, 0x8763); glArrayObjectATI(0x8074, 3, REAL, sizeof(Corner), o, 0); glArrayObjectATI(0x8076, 4, BYTES, sizeof(Corner), o, 12);
        glEnableClientState(0x8768); glElementPointerATI(SHORTS, order); glDrawElementArrayATI(QUADS, 8); glDisableClientState(0x8768); glVertexPointer(3, REAL, 0, 0); glColorPointer(4, BYTES, 0, 0); glFreeObjectBufferATI(o);
      } else { glVertexPointer(3, REAL, sizeof(Corner), ring); glColorPointer(4, BYTES, sizeof(Corner), ring[0].tint); glDrawElements(QUADS, 8, SHORTS, order); }
      glDisableClientState(0x8074); glDisableClientState(0x8076); break; }
    case 31: { // NVIDIA's memory for arrays, with a fence before it is used again.
      U f; glGenFencesNV(1, &f); Corner *m = (Corner *)wglAllocateMemoryNV(sizeof ring, 0, 0.5f, 1); bool own = !m; static Corner other[8]; if (own) m = other;
      glVertexArrayRangeNV(sizeof ring, m); glEnableClientState(0x851d); glVertexPointer(3, REAL, sizeof(Corner), m); glColorPointer(4, BYTES, sizeof(Corner), m->tint); glEnableClientState(0x8074); glEnableClientState(0x8076);
      for (int k = 0; k < 2; k++) { for (int i = 0; i < 4; i++) { m[i] = ring[4 * k + i]; } glFlushVertexArrayRangeNV(); glDrawArrays(QUADS, 0, 4); glSetFenceNV(f, 0x84f2); glFinishFenceNV(f); }
      glDisableClientState(0x8074); glDisableClientState(0x8076); glDisableClientState(0x851d); glVertexArrayRangeNV(0, 0); if (!own) wglFreeMemoryNV(m); glDeleteFencesNV(1, &f); break; }
    case 32: { // A rounded triangle.
      static const F p[3][3] = {{-1.8f, -1.5f, 0}, {1.8f, -1.5f, 0}, {0, 1, -1}}, m[3][3] = {{-0.6f, 0, 0.8f}, {0.6f, 0, 0.8f}, {0, 0.6f, 0.8f}}; lit(); const int n = 5;
      if (ati) { glEnable(0x87f0); glPNTrianglesiATI(0x87f4, n - 1); glPNTrianglesiATI(0x87f2, 0x87f6); glPNTrianglesiATI(0x87f3, 0x87f7); glBegin(TRIANGLES); for (int i = 0; i < 3; i++) { glNormal3f(m[i][0], m[i][1], m[i][2]); glVertex3f(p[i][0], p[i][1], p[i][2]); } glEnd(); break; }
      F e[3][3][3], mid[3] = {}, sum[3] = {};
      for (int i = 0; i < 3; i++) for (int j = 0; j < 3; j++) if (i != j) {
        F w = 0; for (int c = 0; c < 3; c++) w += (p[j][c] - p[i][c]) * m[i][c];
        for (int c = 0; c < 3; c++) { e[i][j][c] = (2 * p[i][c] + p[j][c] - w * m[i][c]) / 3; sum[c] += e[i][j][c] / 6; }
      }
      for (int c = 0; c < 3; c++) mid[c] = sum[c] + (sum[c] - (p[0][c] + p[1][c] + p[2][c]) / 3) / 2;
      auto put = [&](int x, int y) {
        F b[3] = {(n - x - y) / (F)n, x / (F)n, y / (F)n}, q[3], o[3], l = 0;
        for (int c = 0; c < 3; c++) {
          q[c] = 6 * b[0] * b[1] * b[2] * mid[c]; o[c] = 0;
          for (int i = 0; i < 3; i++) { q[c] += b[i] * b[i] * b[i] * p[i][c]; o[c] += b[i] * m[i][c]; for (int j = 0; j < 3; j++) if (i != j) q[c] += 3 * b[i] * b[i] * b[j] * e[i][j][c]; }
          l += o[c] * o[c];
        }
        F r = l; for (int i = 0; i < 20; i++) r = (r + l / r) / 2;
        glNormal3f(o[0] / r, o[1] / r, o[2] / r); glVertex3f(q[0], q[1], q[2]);
      };
      glBegin(TRIANGLES); for (int y = 0; y < n; y++) for (int x = 0; x < n - y; x++) { put(x, y); put(x + 1, y); put(x, y + 1); if (x + 1 < n - y) { put(x + 1, y); put(x + 1, y + 1); put(x, y + 1); } } glEnd(); break; }
    case 33: lit(); glScalef(0.5f, 0.5f, 0.5f); sheet(); glEnable(0x803a); glTranslatef(1.5f, 0, 0); sheet(); break; // Normals are as long as they were.
    case 34: { // Fog by the distance from the eye.
      static const F mist[] = {0.9f, 0.9f, 0.9f, 1}; deep(); glFogi(0xb65, 0x2601); glFogf(0xb63, 1); glFogf(0xb64, 4); glFogfv(0xb66, mist); glEnable(0xb60); glFogi(0x855a, 0x855b); color(0.1f, 0.1f, 0.6f); sheet(); break; }
    case 35: { // Programs and attributes in a list.
      U list = glGenLists(1); U p = program(VP, "!!ARBvp1.0\n" PLACE "MUL result.color, vertex.attrib[7], program.local[0];\nEND"); static const F at[] = {4, 34, 60, 34, 60, 60, 4, 60}; glBindProgramARB(VP, 0);
      glNewList(list, 0x1300); glBindProgramARB(VP, p); glProgramLocalParameter4fARB(VP, 0, 1, 1, 0.5f, 1); glVertexAttrib4NubARB(7, 255, 100, 200, 255); quad(4, 4, 60, 30);
      glEnableClientState(0x8074); glVertexPointer(2, REAL, 0, at); glVertexAttribPointerARB(7, 4, BYTES, 1, sizeof(Corner), ring[0].tint); glEnableVertexAttribArrayARB(7); glDrawArrays(QUADS, 0, 4); glEndList();
      glDisableVertexAttribArrayARB(7); glDisableClientState(0x8074); glCallList(list); break; }
    case 36: { // Strips, elements one by one, and lines of polygons.
      program(VP, "!!ARBvp1.0\nOUTPUT o = result.color; ALIAS out = o; " PLACE "MOV out, vertex.color;\nEND"); glVertexPointer(3, REAL, sizeof(Corner), ring); glColorPointer(4, BYTES, sizeof(Corner), ring[0].tint); glEnableClientState(0x8074); glEnableClientState(0x8076);
      static const B order[] = {0, 1, 3, 2}; glDrawElements(STRIP, 4, BYTES, order); glPolygonMode(0x408, 0x1b01); glBegin(QUADS); for (int i = 4; i < 8; i++) glArrayElement(i); glEnd(); glDisableClientState(0x8074); glDisableClientState(0x8076); break; }
    case 37: // Vertices whose fourth part says whether they are moved, as those of shadows.
      program(VP, "!!ARBvp1.0\nTEMP p; PARAM m[4] = { state.matrix.mvp }; ATTRIB v = vertex.position; SUB p.x, 1, v.w; MAD p, p.x, program.local[1], v; MOV p.w, 1; DP4 result.position.x, m[0], p; DP4 result.position.y, m[1], p; DP4 result.position.z, m[2], p; DP4 result.position.w, m[3], p; MOV result.color, v.w; MOV result.color.z, 1;\nEND");
      glProgramLocalParameter4fARB(VP, 1, 24, 12, 0, 0); glBegin(QUADS); glVertex4f(8, 8, 0, 1); glVertex4f(8, 8, 0, 0); glVertex4f(8, 40, 0, 0); glVertex4f(8, 40, 0, 1); glEnd(); break;
    case 38: { // Nothing is drawn with a program that is wrong.
      static const char wrong[] = "!!ARBfp1.0\nMOV result.color, nothing;\nEND"; U name; glGenProgramsARB(1, &name); glBindProgramARB(FP, name); glGetError(); glProgramStringARB(FP, ASCII, sizeof wrong - 1, wrong); say("wrong", glGetError());
      int at; glGetIntegerv(0x864b, &at); say("is known", at > 0); say("is said", glGetString(0x8874)[0] != 0); quad(4, 4, 60, 30); glEnable(FP); glBegin(QUADS); say("in vain", glGetError()); glEnd(); glGetError(); glDisable(FP); break; }
    case 39: { // Culling and flat colors after a program.
      program(VP, "!!ARBvp1.0\n" PLACE "MOV result.color, vertex.color;\nEND"); glEnable(0xb44); glShadeModel(0x1d00); corners(); color(1, 1, 1); quad(50, 20, 20, 50); glCullFace(0x404); color(1, 0.5f, 0); quad(50, 25, 25, 45); break; }
  }
}

static void begin(int n) {
  glPushAttrib(0xfffff); glPushClientAttrib(3);
  glViewport(n % 8 * CELL, n / 8 * CELL, CELL, CELL);
  glMatrixMode(0x1701); glPushMatrix(); glLoadIdentity(); glOrtho(0, CELL, 0, CELL, -1, 1);
  glActiveTextureARB(T0); glMatrixMode(0x1702); glPushMatrix(); glLoadIdentity();
  glMatrixMode(0x1700); glPushMatrix(); glLoadIdentity();
  color(1, 1, 1);
}
static void end() {
  static const U all[] = {VP, FP, COMBINERS, SHADER, 0x8642, 0x8643, 0x8458, 0x8535, 0x87f0}, halves[] = {RGB, ALPHA};
  for (U what : all) if (ati || (what != SHADER && what != 0x87f0)) glDisable(what);
  glCombinerParameteriNV(0x854e, 1); glCombinerParameteriNV(0x854f, 1);
  for (int i = 0; i < 3; i++) for (U half : halves) {
    in(i, half, 0, FIRST, PLAIN, half); in(i, half, 1, ZERO, INVERT, half); in(i, half, 2, ZERO, PLAIN, half); in(i, half, 3, ZERO, PLAIN, half); glCombinerOutputNV(0x8550 + i, half, DISCARD, DISCARD, SPARE0, 0, 0, 0, 0, 0);
  }
  last(0, 0xb60, PLAIN, ALPHA); last(1, TOTAL, PLAIN, RGB); last(2, 0xb60, PLAIN, RGB); for (int i = 3; i < 6; i++) last(i, ZERO, PLAIN, RGB); last(6, SPARE0, PLAIN, ALPHA);
  glFogi(0x855a, 0x855c);
  glActiveTextureARB(T0); glMatrixMode(0x1702); glPopMatrix(); glMatrixMode(0x1701); glPopMatrix(); glMatrixMode(0x1700); glPopMatrix();
  glPopClientAttrib(); glPopAttrib();
}

static void ask() {
  int v[16]; F f[16]; D d[4]; void *p;
  auto whole = [&](const char *what, U name, int n = 1) { glGetIntegerv(name, v); row(what, v, n); };
  auto error = [&](const char *what) { say(what, glGetError()); };
  // Buffers
  U b[3]; glGenBuffersARB(3, b); say("made", glIsBufferARB(b[0])); glBindBufferARB(ARRAYS, b[0]); say("bound", glIsBufferARB(b[0])); glGetIntegerv(0x8894, v); say("binding", v[0] == (int)b[0]);
  auto of = [&](const char *what, U name) { glGetBufferParameterivARB(ARRAYS, name, v); row(what, v, 1); };
  of("size", 0x8764); of("usage", 0x8765); of("access", 0x88bb); of("mapped", 0x88bc);
  static const F some[] = {1, 2, 3, 4}; glBufferDataARB(ARRAYS, 16, some, 0x88e8); of("size", 0x8764); of("usage", 0x8765); glGetBufferSubDataARB(ARRAYS, 4, 8, f); row("part", f, 2);
  F *at = (F *)glMapBufferARB(ARRAYS, 0x88ba); row("contents", at, 4); glGetBufferPointervARB(ARRAYS, 0x88bd, &p); say("where", p == at); of("mapped", 0x88bc); glBufferSubDataARB(ARRAYS, 0, 4, some); error("while mapped"); say("nothing", glMapBufferARB(ARRAYS, 0x88b8) == 0); error("twice");
  say("unmapped", glUnmapBufferARB(ARRAYS)); say("again", glUnmapBufferARB(ARRAYS)); error("not mapped"); glBufferSubDataARB(ARRAYS, 12, 8, some); error("too far"); glBufferDataARB(ARRAYS, -1, 0, 0x88e8); error("less than nothing"); glBufferDataARB(ARRAYS, 4, 0, 0x1234); error("no usage"); glBindBufferARB(0x1234, 0); error("no target");
  glVertexPointer(3, REAL, 0, (P)8); glGetIntegerv(0x8896, v); say("of vertices", v[0] == (int)b[0]); glGetPointerv(0x808e, &p); say("pointer", (int)p); glDeleteBuffersARB(1, b); say("deleted", glIsBufferARB(b[0])); whole("binding", 0x8894); glBufferDataARB(ARRAYS, 4, 0, 0x88e8); error("none is bound");
  // Programs
  static const char s[] = "!!ARBvp1.0\nTEMP a, b; PARAM p = program.env[2]; PARAM q[2] = { program.local[0..1] };\nADD a, vertex.position, p; MUL b, a, q[1]; MOV result.position, b; MOV result.color, vertex.color;\nEND";
  U name; glGenProgramsARB(1, &name); say("a program", glIsProgramARB(name)); glBindProgramARB(VP, name); glProgramStringARB(VP, ASCII, sizeof s - 1, s); error("taken"); say("a program", glIsProgramARB(name)); whole("wrong at", 0x864b);
  auto its = [&](const char *what, U target, U which) { glGetProgramivARB(target, which, v); row(what, v, 1); };
  its("length", VP, 0x8627); its("format", VP, 0x8876); glGetProgramivARB(VP, 0x8677, v); say("is bound", v[0] == (int)name); its("within limits", VP, 0x88b6); its("attributes", VP, 0x88ac); its("addresses", VP, 0x88b0);
  char back[sizeof s]; back[sizeof s - 1] = 0; glGetProgramStringARB(VP, 0x8628, back); bool same = true; for (U i = 0; i < sizeof s; i++) same &= back[i] == s[i]; say("the same text", same);
  glProgramEnvParameter4fvARB(VP, 2, some); glGetProgramEnvParameterfvARB(VP, 2, f); row("environment", f, 4); glProgramLocalParameter4dARB(VP, 5, 4, 3, 2, 1); glGetProgramLocalParameterdvARB(VP, 5, d); row("local", d, 4); glProgramEnvParameter4fvARB(VP, 99999, some); error("no such constant");
  glBindProgramARB(FP, name); error("of the other kind"); glBindProgramARB(0x1234, 0); error("of no kind"); glProgramStringARB(VP, 1, 4, "none"); error("no format"); glDeleteProgramsARB(1, &name); say("a program", glIsProgramARB(name)); glGetProgramivARB(VP, 0x8677, v); say("bound", v[0]);
  // Attributes
  auto attribute = [&](const char *what, U i, U which, int n = 1) { glGetVertexAttribivARB(i, which, v); row(what, v, n); };
  attribute("on", 5, 0x8622); glEnableVertexAttribArrayARB(5); attribute("on", 5, 0x8622); glDisableVertexAttribArrayARB(5); glVertexAttribPointerARB(5, 3, SHORTS, 1, 20, f); attribute("size", 5, 0x8623); attribute("stride", 5, 0x8624); attribute("type", 5, 0x8625); attribute("parts", 5, 0x886a);
  glGetVertexAttribPointervARB(5, 0x8645, &p); say("place", p == f); static const short three[] = {7, -8, 9}; glVertexAttrib3svARB(6, three); glGetVertexAttribfvARB(6, 0x8626, f); row("current", f, 4); glVertexAttrib1fARB(6, 2.5f); glGetVertexAttribfvARB(6, 0x8626, f); row("current", f, 4, 10);
  glEnableVertexAttribArrayARB(16); error("no such attribute"); glVertexAttribPointerARB(5, 5, REAL, 0, 0, 0); error("too many parts"); whole("attributes", 0x8869); whole("matrices", 0x862f);
  glMatrixMode(0x88c2); glLoadIdentity(); glTranslatef(1, 2, 3); whole("the current one", 0x8641, 16); glLoadIdentity(); glMatrixMode(0x1700);
  // Combiners
  auto input = [&](const char *what, U half, int i) { for (int k = 0; k < 3; k++) glGetCombinerInputParameterivNV(0x8553, half, 0x8523 + i, 0x8542 + k, v + k); row(what, v, 3); };
  auto output = [&](const char *what, U half) { for (int k = 0; k < 8; k++) glGetCombinerOutputParameterivNV(0x8553, half, 0x8545 + k, v + k); row(what, v, 8); };
  whole("combiners", 0x854d); whole("used", 0x854e); whole("clamped", 0x854f); for (int i = 0; i < 4; i++) { input("colors", RGB, i); input("alpha", ALPHA, i); } output("colors", RGB); output("alpha", ALPHA);
  for (int i = 0; i < 7; i++) { for (int k = 0; k < 3; k++) glGetFinalCombinerInputParameterivNV(0x8523 + i, 0x8542 + k, v + k); row("last", v, 3); }
  in(3, RGB, 1, T0, HALF, ALPHA); input("set", RGB, 1); glCombinerOutputNV(0x8553, RGB, SPARE0, SPARE1, DISCARD, FOUR, 0, 1, 1, 0); output("set", RGB); glCombinerStageParameterfvNV(0x8553, C1, some); glGetCombinerStageParameterfvNV(0x8553, C1, f); row("clamped", f, 4);
  in(3, RGB, 1, T0, HALF, BLUE); error("no blue"); in(3, RGB, 1, 0xb60, PLAIN, ALPHA); error("no fog"); in(3, ALPHA, 1, T0, PLAIN, RGB); error("no colors"); glCombinerOutputNV(0x8553, RGB, SPARE0, SPARE0, DISCARD, 0, 0, 0, 0, 0); error("twice");
  glCombinerOutputNV(0x8553, RGB, SPARE0, DISCARD, DISCARD, FOUR, LESS, 0, 0, 0); error("scale and bias"); glCombinerParameteriNV(0x854e, 9); error("too many"); last(4, TOTAL, PLAIN, RGB); error("no total"); last(0, TOTAL, PLAIN, RGB); error("not the first"); last(6, SPARE0, PLAIN, RGB); error("alpha only"); last(1, SPARE0, EXPAND, RGB); error("no mapping");
  // Fences and the rest
  U fence; glGenFencesNV(1, &fence); say("a fence", glIsFenceNV(fence)); glTestFenceNV(fence); error("not set"); glSetFenceNV(fence, 1); error("no condition"); glSetFenceNV(fence, 0x84f2); say("a fence", glIsFenceNV(fence)); glFinishFenceNV(fence); say("done", glTestFenceNV(fence)); glGetFenceivNV(fence, 0x84f3, v); row("status", v, 1); glGetFenceivNV(fence, 0x84f4, v); row("condition", v, 1);
  glDeleteFencesNV(1, &fence); say("a fence", glIsFenceNV(fence)); whole("range", 0x851e); whole("fog by", 0x855a); glFogi(0x855a, 0x855b); whole("fog by", 0x855a); glFogi(0x855a, 0x855c); say("rescaled", glIsEnabled(0x803a)); error("error");
}

static long SC window(void *w, U m, U a, long b) { return DefWindowProcA(w, m, a, b); }
static bool has(const char *all, const char *name) {
  U n = length(name);
  for (const char *s = all; *s; s++) {
    U i = 0;
    while (i < n && s[i] == name[i]) i++;
    if (i == n && (s == all || s[-1] == ' ') && (s[n] == ' ' || !s[n])) return true;
  }
  return false;
}

extern "C" void start() {
  struct { U style; long(SC *procedure)(void *, U, U, long); int a, b; void *instance, *icon, *cursor, *brush; const char *menu, *name; } c = {};
  c.style = 0x20; c.procedure = window; c.instance = GetModuleHandleA(0); c.name = "more";
  RegisterClassA(&c);
  void *w = CreateWindowExA(0, "more", "more", 0x90000000, 0, 0, SIZE, SIZE, 0, 0, c.instance, 0);
  void *dc = GetDC(w), *library = LoadLibraryA("opengl32.dll");
  struct { W size, version; U flags; B type, bits, rest[8], accumulated, more[4], depth, stencil, last[3]; U masks[3]; } f = {40, 1, 0x25, 0, 32, {}, 0, {}, 24, 8};
  SetPixelFormat(dc, ChoosePixelFormat(dc, &f), &f);
#define LOAD(result, name, arguments) name = (result(SC *) arguments)GetProcAddress(library, #name); if (!name) text("no " #name "\n");
  FUNCTIONS(LOAD)
  wglMakeCurrent(dc, wglCreateContext(dc));
#define EXTRA(result, name, arguments) name = (result(SC *) arguments)wglGetProcAddress(#name); if (!name) text("no " #name "\n");
  EXTENSIONS(EXTRA)
  const char *all = glGetString(0x1f03);
  static const char *const names[] = {"GL_ARB_vertex_buffer_object", "GL_ARB_vertex_program", "GL_ARB_fragment_program", "GL_EXT_rescale_normal", "GL_NV_fence", "GL_NV_fog_distance", "GL_NV_register_combiners", "GL_NV_register_combiners2", "GL_NV_vertex_array_range", "GL_NV_vertex_array_range2"};
  for (const char *name : names) say(name, has(all, name));
  ati = has(all, "GL_ATI_fragment_shader") && has(all, "GL_ATI_vertex_array_object") && has(all, "GL_ATI_element_array") && has(all, "GL_ATI_pn_triangles");
#define MAYBE(result, name, arguments) name = (result(SC *) arguments)wglGetProcAddress(#name); if (!name && ati) text("no " #name "\n");
  ATI(MAYBE)

  for (int i = 0; i < 64; i++) { int x = i % 8, y = i / 8; const B p[4] = {(B)(x * 255 / 8), (B)(y * 255 / 8), (B)((x ^ y) & 1 ? 200 : 40), (B)(255 - x * 16)}; for (int k = 0; k < 4; k++) pixels[4 * i + k] = p[k]; }
  checks = texture(TEXTURE_2D); glTexImage2D(TEXTURE_2D, 0, 4, 8, 8, 0, RGBA, BYTES, pixels);
  cube = texture(0x8513); for (int i = 0; i < 6; i++) { const B p[4] = {(B)(i & 1 ? 255 : 80), (B)(i & 2 ? 255 : 80), (B)(i & 4 ? 255 : 80), 255}; glTexImage2D(0x8515 + i, 0, 4, 1, 1, 0, RGBA, BYTES, p); }
  block = texture(0x806f); glTexImage3DEXT(0x806f, 0, 4, 4, 4, 4, 0, RGBA, BYTES, pixels);
  for (int i = 0; i < 16; i++) pixels[i] = (B)(i * 17);
  faint = texture(TEXTURE_2D); glTexImage2D(TEXTURE_2D, 0, ALPHA, 4, 4, 0, ALPHA, BYTES, pixels);
  for (int i = 0; i < 16; i++) pixels[i] = (B)(255 - i * 13);
  grey = texture(TEXTURE_2D); glTexImage2D(TEXTURE_2D, 0, 0x1909, 4, 4, 0, 0x1909, BYTES, pixels);
  for (int i = 0; i < 64; i++) { int x = i % 8 % 4, y = i / 8 % 4; pixels[4 * i] = (B)(x == 0 ? 60 : x == 2 ? 196 : 128); pixels[4 * i + 1] = (B)(y == 0 ? 60 : y == 2 ? 196 : 128); pixels[4 * i + 2] = (B)(220 + x * 8); pixels[4 * i + 3] = 255; }
  bumps = texture(TEXTURE_2D); glTexImage2D(TEXTURE_2D, 0, 4, 8, 8, 0, RGBA, BYTES, pixels);
  small = texture(TEXTURE_2D); glTexParameteri(TEXTURE_2D, 0x2801, 0x2700);
  for (int level = 0; level < 6; level++) { int n = 32 >> level; for (int i = 0; i < n * n; i++) { const B p[4] = {(B)(level * 50), (B)(i % n * 255 / n), (B)(255 - level * 40), 255}; for (int k = 0; k < 4; k++) pixels[4 * i + k] = p[k]; } glTexImage2D(TEXTURE_2D, level, 4, n, n, 0, RGBA, BYTES, pixels); }

  glClearColor(0.1f, 0.1f, 0.2f, 1); glClear(0x4100);
  say("before", glGetError());
  static char errors[128]; int bad = 0;
  for (int n = 0; n < 40; n++) { begin(n); draw(n); end(); if (U e = glGetError()) { errors[bad++] = (char)n; errors[bad++] = (char)(e - 0x500); } }
  row("bad", errors, bad);
  ask();
  glReadPixels(0, 0, SIZE, SIZE, RGBA, BYTES, picture);
  SwapBuffers(dc);
  file("picture.bin", picture, sizeof picture);
  file("report.txt", report, written);
  ExitProcess(0);
}
