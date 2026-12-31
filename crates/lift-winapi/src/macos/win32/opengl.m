// OpenGL for 32-bit programs. The list of functions is that of opengl.m, which
// is shared; here are those that give or take pointers in other ways than as
// the address of something to read or write.
//
//= i32 wglCreateContext(i64)
//= i32 wglCreateContextAttribsARB(i64, i32, ptr)
//= i32 wglDeleteContext(i32)
//= i32 wglMakeCurrent(i64, i32)
//= i32 wglGetCurrentContext()
//= i32 wglShareLists(i32, i32)
//= i32 wglCopyContext(i32, i32, i32)
//= i32 wglGetProcAddress(ptr)
//= i32 wglGetExtensionsStringARB(i64)
//= i32 wglGetExtensionsStringEXT()
//= i32 wglCreateLayerContext(i64, i32) => 0
//= i32 wglDescribeLayerPlane(i64, i32, i32, i32, ptr) => 0
//= i32 wglGetLayerPaletteEntries|wglSetLayerPaletteEntries(i64, i32, i32, i32, ptr) => 0
//= i32 wglRealizeLayerPalette(i64, i32, i32) => 0
//= i32 wglSwapLayerBuffers(i64, i32) => 0
#define GL_SILENCE_DEPRECATION 1
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#import <Foundation/Foundation.h>
#import <OpenGL/gl.h>
#import <OpenGL/glext.h>
#import <OpenGL/glu.h>
#include <stddef.h>
#include "guest.h"

extern void *w_wglCreateContext(uint64_t);
extern void *w_wglCreateContextAttribsARB(uint64_t, void *, const int *);
extern int w_wglDeleteContext(void *);
extern int w_wglMakeCurrent(uint64_t, void *);
extern void w_glReadPixels(int, int, int, int, uint32_t, uint32_t, void *);
extern _Thread_local void *bl_cpu __asm("_bl.cpu");
extern uint64_t bl_callback(void *cpu, uint64_t f, uint64_t a, uint64_t b, uint64_t c, uint64_t d) __asm("_bl.callback");
// Of newer versions of OpenGL, which the headers of the old one do not declare.
extern const GLubyte *glGetStringi(GLenum, GLuint);
extern void glTransformFeedbackVaryings(GLuint, GLsizei, const char *const *, GLenum);
extern void glGetUniformIndices(GLuint, GLsizei, const char *const *, GLuint *);
extern GLuint glCreateShaderProgramv(GLenum, GLsizei, const char *const *);

// Contexts are numbers to the program.
#define CONTEXTS 64
static void *contexts[CONTEXTS];
static _Thread_local uint32_t current;
static void *context(uint32_t h) { return h && h < CONTEXTS ? contexts[h] : NULL; }
static uint32_t keep(void *c) {
    for (uint32_t i = 1; c && i < CONTEXTS; i++)
        if (!contexts[i]) {
            contexts[i] = c;
            return i;
        }
    return 0;
}
int x_wglCreateContext(uint64_t dc) { return keep(w_wglCreateContext(dc)); }
int x_wglCreateContextAttribsARB(uint64_t dc, uint32_t share, const int *attributes) {
    return keep(w_wglCreateContextAttribsARB(dc, context(share), attributes));
}
int x_wglDeleteContext(uint32_t h) {
    if (!context(h)) return 0;
    w_wglDeleteContext(contexts[h]);
    contexts[h] = NULL;
    if (current == h) current = 0;
    return 1;
}
int x_wglMakeCurrent(uint64_t dc, uint32_t h) {
    if (!w_wglMakeCurrent(dc, context(h))) return 0;
    current = context(h) ? h : 0;
    return 1;
}
int x_wglGetCurrentContext(void) { return current; }
//= i32 wglMakeContextCurrentARB|wglMakeContextCurrentEXT(i64, i64, i32) = x_wglMakeContextCurrentARB
extern int w_wglMakeContextCurrentARB(uint64_t, uint64_t, void *);
int x_wglMakeContextCurrentARB(uint64_t draw, uint64_t read, uint32_t h) {
    if (!w_wglMakeContextCurrentARB(draw, read, context(h))) return 0;
    current = context(h) ? h : 0;
    return 1;
}
extern int w_wglShareLists(void *, void *);
extern int w_wglCopyContext(void *, void *, uint32_t);
int x_wglShareLists(uint32_t a, uint32_t b) { return w_wglShareLists(context(a), context(b)); }
int x_wglCopyContext(uint32_t from, uint32_t to, uint32_t mask) { return w_wglCopyContext(context(from), context(to), mask); }
int x_wglGetProcAddress(const char *name) { return bl_named(name); }

// Text that the system gives, copied to where the program can read it.
static uint32_t give(const void *text) {
    static struct { const void *theirs; char *ours; } given[2048];
    static int count;
    if (!text) return 0;
    for (int i = 0; i < count; i++)
        if (given[i].theirs == text && !strcmp(given[i].ours, text)) return bl_guest(given[i].ours);
    char *copy = guest_strdup(text);
    if (count < 2048) given[count].theirs = text, given[count].ours = copy, count++;
    return bl_guest(copy);
}
#define WGL_EXTENSIONS "WGL_ARB_extensions_string WGL_EXT_extensions_string WGL_EXT_swap_control WGL_ARB_pixel_format WGL_ARB_multisample WGL_ARB_pbuffer WGL_ARB_render_texture WGL_ARB_make_current_read"
int x_wglGetExtensionsStringARB(uint64_t dc) { return give(WGL_EXTENSIONS); }
int x_wglGetExtensionsStringEXT(void) { return give(WGL_EXTENSIONS); }

//= i32 gluGetString(i32)
int x_gluGetString(uint32_t what) { return give(gluGetString(what)); }
//= i32 gluErrorString(i32)
int x_gluErrorString(uint32_t what) { return give(gluErrorString(what)); }
//= i32 glGetStringi(i32, i32)
int x_glGetStringi(uint32_t what, uint32_t i) { return give(glGetStringi(what, i)); }
//= i32 glGetString(i32)
int x_glGetString(uint32_t what) {
    const char *theirs = (const char *)glGetString(what);
    if (what != GL_EXTENSIONS || !theirs) return give(theirs);
    // With those that are made here of what there is.
    static char *all;
    if (!all) asprintf(&all, "%s GL_ATI_fragment_shader GL_ATI_vertex_array_object GL_ATI_element_array GL_NV_vertex_array_range GL_NV_vertex_array_range2 GL_NV_fence", theirs);
    return give(all);
}

// ---- Arrays -----------------------------------------------------------------

// Where a buffer is bound, what looks like a pointer is a place in it.
static const void *place(uint32_t at, GLenum binding) {
    GLint bound = 0;
    glGetIntegerv(binding, &bound);
    return bound ? (const void *)(uintptr_t)at : H(at);
}
#define ARRAY(at) place(at, GL_ARRAY_BUFFER_BINDING)
#define ELEMENTS(at) place(at, GL_ELEMENT_ARRAY_BUFFER_BINDING)

//= void glVertexPointer(i32, i32, i32, i32)
void x_glVertexPointer(int size, uint32_t type, int stride, uint32_t at) { glVertexPointer(size, type, stride, ARRAY(at)); }
//= void glColorPointer(i32, i32, i32, i32)
void x_glColorPointer(int size, uint32_t type, int stride, uint32_t at) { glColorPointer(size, type, stride, ARRAY(at)); }
//= void glTexCoordPointer(i32, i32, i32, i32)
void x_glTexCoordPointer(int size, uint32_t type, int stride, uint32_t at) { glTexCoordPointer(size, type, stride, ARRAY(at)); }
//= void glNormalPointer(i32, i32, i32)
void x_glNormalPointer(uint32_t type, int stride, uint32_t at) { glNormalPointer(type, stride, ARRAY(at)); }
//= void glFogCoordPointer|glFogCoordPointerEXT(i32, i32, i32) = x_glFogCoordPointer
void x_glFogCoordPointer(uint32_t type, int stride, uint32_t at) { glFogCoordPointerEXT(type, stride, ARRAY(at)); }
//= void glSecondaryColorPointer|glSecondaryColorPointerEXT(i32, i32, i32, i32) = x_glSecondaryColorPointer
void x_glSecondaryColorPointer(int size, uint32_t type, int stride, uint32_t at) {
    glSecondaryColorPointerEXT(size, type, stride, ARRAY(at));
}
//= void glIndexPointer(i32, i32, i32)
void x_glIndexPointer(uint32_t type, int stride, uint32_t at) { glIndexPointer(type, stride, ARRAY(at)); }
//= void glEdgeFlagPointer(i32, i32)
void x_glEdgeFlagPointer(int stride, uint32_t at) { glEdgeFlagPointer(stride, ARRAY(at)); }
//= void glVertexAttribPointer|glVertexAttribPointerARB(i32, i32, i32, i8, i32, i32) = x_glVertexAttribPointer
void x_glVertexAttribPointer(uint32_t index, int size, uint32_t type, uint8_t normalized, int stride, uint32_t at) {
    glVertexAttribPointer(index, size, type, normalized, stride, ARRAY(at));
}
//= void glDrawElements(i32, i32, i32, i32)
void x_glDrawElements(uint32_t mode, int count, uint32_t type, uint32_t at) { glDrawElements(mode, count, type, ELEMENTS(at)); }
//= void glDrawRangeElements|glDrawRangeElementsEXT(i32, i32, i32, i32, i32, i32) = x_glDrawRangeElements
void x_glDrawRangeElements(uint32_t mode, uint32_t low, uint32_t high, int count, uint32_t type, uint32_t at) {
    glDrawRangeElements(mode, low, high, count, type, ELEMENTS(at));
}
//= void glMultiDrawElements|glMultiDrawElementsEXT(i32, ptr, i32, ptr, i32) = x_glMultiDrawElements
void x_glMultiDrawElements(uint32_t mode, const int *counts, uint32_t type, const uint32_t *at, int draws) {
    for (int i = 0; i < draws; i++) glDrawElements(mode, counts[i], type, ELEMENTS(at[i]));
}
//= void glShaderSource(i32, i32, ptr, ptr)
void x_glShaderSource(uint32_t shader, int count, const uint32_t *sources, const int *lengths) {
    const char **host = malloc(count * sizeof *host);
    for (int i = 0; i < count; i++) host[i] = H(sources[i]);
    glShaderSource(shader, count, host, lengths);
    free(host);
}
//= void glShaderSourceARB(i32, i32, ptr, ptr)
void x_glShaderSourceARB(uint32_t shader, int count, const uint32_t *sources, const int *lengths) {
    x_glShaderSource(shader, count, sources, lengths);
}

// ---- Mapped buffers ---------------------------------------------------------

// A buffer is mapped outside what the program can reach, so it is given a copy,
// which goes back when it is unmapped.
static struct mapping { uint32_t buffer; void *theirs, *ours; size_t size; bool writes; } mappings[64];
static uint32_t bound(uint32_t target) {
    static const struct { uint32_t target, binding; } bindings[] = {
        {0x8892, 0x8894}, {0x8893, 0x8895}, {0x88EB, 0x88ED}, {0x88EC, 0x88EF}, {0x8A11, 0x8A28},
        {0x8F36, 0x8F36}, {0x8F37, 0x8F37}, {0x8C8E, 0x8C8F}, {0x8C2A, 0x8C2A}};
    GLint b = 0;
    for (int i = 0; i < 9; i++)
        if (bindings[i].target == target) glGetIntegerv(bindings[i].binding, &b);
    return b;
}
// A copy of `size` bytes at `theirs`, filled if the program may read it or
// leave parts of it as they are.
static int copied(uint32_t target, void *theirs, size_t size, bool fill, bool writes) {
    for (int i = 0; i < 64; i++) {
        struct mapping *m = &mappings[i];
        if (m->theirs) continue;
        m->buffer = bound(target), m->theirs = theirs, m->size = size, m->writes = writes;
        m->ours = guest_malloc(size ? size : 1);
        if (fill) memcpy(m->ours, theirs, size);
        return bl_guest(m->ours);
    }
    glUnmapBuffer(target);
    return 0;
}
//= i32 glMapBuffer|glMapBufferARB(i32, i32) = x_glMapBuffer
int x_glMapBuffer(uint32_t target, uint32_t access) {
    void *theirs = glMapBuffer(target, access);
    if (!theirs) return 0;
    GLint size = 0;
    glGetBufferParameteriv(target, GL_BUFFER_SIZE, &size);
    return copied(target, theirs, size, access != GL_WRITE_ONLY, access != GL_READ_ONLY);
}
//= i32 glUnmapBuffer|glUnmapBufferARB(i32) = x_glUnmapBuffer
int x_glUnmapBuffer(uint32_t target) {
    uint32_t buffer = bound(target);
    for (int i = 0; i < 64; i++) {
        struct mapping *m = &mappings[i];
        if (!m->theirs || m->buffer != buffer) continue;
        if (m->writes) memcpy(m->theirs, m->ours, m->size);
        guest_free(m->ours);
        m->theirs = NULL;
    }
    return glUnmapBuffer(target);
}
//= i32 glMapBufferRange(i32, i32, i32, i32)
int x_glMapBufferRange(uint32_t target, uint32_t offset, uint32_t size, uint32_t access) {
    // The old contexts of macOS map only all of a buffer.
    void *theirs = glMapBuffer(target, !(access & 2) ? GL_READ_ONLY : access & 1 ? GL_READ_WRITE : GL_WRITE_ONLY);
    // What is written back is all of it, unless the program says which parts.
    return theirs ? copied(target, (char *)theirs + offset, size, !(access & 0xC), access & 2 && !(access & 0x10)) : 0;
}
static void flush(uint32_t target, uint32_t offset, uint32_t size) {
    uint32_t buffer = bound(target);
    for (int i = 0; i < 64; i++) {
        struct mapping *m = &mappings[i];
        if (m->theirs && m->buffer == buffer && offset + size <= m->size)
            memcpy((char *)m->theirs + offset, (char *)m->ours + offset, size);
    }
}
//= void glFlushMappedBufferRange(i32, i32, i32)
void x_glFlushMappedBufferRange(uint32_t target, uint32_t offset, uint32_t size) {
    flush(target, offset, size);
}
//= void glFlushMappedBufferRangeAPPLE(i32, i32, i32)
void x_glFlushMappedBufferRangeAPPLE(uint32_t target, uint32_t offset, uint32_t size) {
    flush(target, offset, size);
    glFlushMappedBufferRangeAPPLE(target, offset, size);
}
//= void glGetBufferPointerv|glGetBufferPointervARB(i32, i32, ptr) = x_glGetBufferPointerv
void x_glGetBufferPointerv(uint32_t target, uint32_t what, uint32_t *to) {
    uint32_t buffer = bound(target);
    *to = 0;
    for (int i = 0; i < 64; i++)
        if (mappings[i].theirs && mappings[i].buffer == buffer) *to = bl_guest(mappings[i].ours);
}


// ---- Where a pointer may be a place in a buffer ------------------------------------

//= void glBitmap(i32, i32, float, float, float, float, i32)
void x_glBitmap(uint32_t a0, uint32_t a1, float a2, float a3, float a4, float a5, uint32_t a6) { glBitmap(a0, a1, a2, a3, a4, a5, (void *)place(a6, 0x88EF)); }
//= void glColorSubTable(i32, i32, i32, i32, i32, i32)
void x_glColorSubTable(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5) { glColorSubTable(a0, a1, a2, a3, a4, (void *)place(a5, 0x88EF)); }
//= void glColorTable(i32, i32, i32, i32, i32, i32)
void x_glColorTable(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5) { glColorTable(a0, a1, a2, a3, a4, (void *)place(a5, 0x88EF)); }
//= void glCompressedTexImage1D(i32, i32, i32, i32, i32, i32, i32)
void x_glCompressedTexImage1D(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5, uint32_t a6) { glCompressedTexImage1D(a0, a1, a2, a3, a4, a5, (void *)place(a6, 0x88EF)); }
//= void glCompressedTexImage1DARB(i32, i32, i32, i32, i32, i32, i32)
void x_glCompressedTexImage1DARB(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5, uint32_t a6) { glCompressedTexImage1DARB(a0, a1, a2, a3, a4, a5, (void *)place(a6, 0x88EF)); }
//= void glCompressedTexImage2D(i32, i32, i32, i32, i32, i32, i32, i32)
void x_glCompressedTexImage2D(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5, uint32_t a6, uint32_t a7) { glCompressedTexImage2D(a0, a1, a2, a3, a4, a5, a6, (void *)place(a7, 0x88EF)); }
//= void glCompressedTexImage2DARB(i32, i32, i32, i32, i32, i32, i32, i32)
void x_glCompressedTexImage2DARB(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5, uint32_t a6, uint32_t a7) { glCompressedTexImage2DARB(a0, a1, a2, a3, a4, a5, a6, (void *)place(a7, 0x88EF)); }
//= void glCompressedTexImage3D(i32, i32, i32, i32, i32, i32, i32, i32, i32)
void x_glCompressedTexImage3D(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5, uint32_t a6, uint32_t a7, uint32_t a8) { glCompressedTexImage3D(a0, a1, a2, a3, a4, a5, a6, a7, (void *)place(a8, 0x88EF)); }
//= void glCompressedTexImage3DARB(i32, i32, i32, i32, i32, i32, i32, i32, i32)
void x_glCompressedTexImage3DARB(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5, uint32_t a6, uint32_t a7, uint32_t a8) { glCompressedTexImage3DARB(a0, a1, a2, a3, a4, a5, a6, a7, (void *)place(a8, 0x88EF)); }
//= void glCompressedTexSubImage1D(i32, i32, i32, i32, i32, i32, i32)
void x_glCompressedTexSubImage1D(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5, uint32_t a6) { glCompressedTexSubImage1D(a0, a1, a2, a3, a4, a5, (void *)place(a6, 0x88EF)); }
//= void glCompressedTexSubImage1DARB(i32, i32, i32, i32, i32, i32, i32)
void x_glCompressedTexSubImage1DARB(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5, uint32_t a6) { glCompressedTexSubImage1DARB(a0, a1, a2, a3, a4, a5, (void *)place(a6, 0x88EF)); }
//= void glCompressedTexSubImage2D(i32, i32, i32, i32, i32, i32, i32, i32, i32)
void x_glCompressedTexSubImage2D(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5, uint32_t a6, uint32_t a7, uint32_t a8) { glCompressedTexSubImage2D(a0, a1, a2, a3, a4, a5, a6, a7, (void *)place(a8, 0x88EF)); }
//= void glCompressedTexSubImage2DARB(i32, i32, i32, i32, i32, i32, i32, i32, i32)
void x_glCompressedTexSubImage2DARB(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5, uint32_t a6, uint32_t a7, uint32_t a8) { glCompressedTexSubImage2DARB(a0, a1, a2, a3, a4, a5, a6, a7, (void *)place(a8, 0x88EF)); }
//= void glCompressedTexSubImage3D(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32)
void x_glCompressedTexSubImage3D(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5, uint32_t a6, uint32_t a7, uint32_t a8, uint32_t a9, uint32_t a10) { glCompressedTexSubImage3D(a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, (void *)place(a10, 0x88EF)); }
//= void glCompressedTexSubImage3DARB(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32)
void x_glCompressedTexSubImage3DARB(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5, uint32_t a6, uint32_t a7, uint32_t a8, uint32_t a9, uint32_t a10) { glCompressedTexSubImage3DARB(a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, (void *)place(a10, 0x88EF)); }
//= void glConvolutionFilter1D(i32, i32, i32, i32, i32, i32)
void x_glConvolutionFilter1D(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5) { glConvolutionFilter1D(a0, a1, a2, a3, a4, (void *)place(a5, 0x88EF)); }
//= void glConvolutionFilter2D(i32, i32, i32, i32, i32, i32, i32)
void x_glConvolutionFilter2D(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5, uint32_t a6) { glConvolutionFilter2D(a0, a1, a2, a3, a4, a5, (void *)place(a6, 0x88EF)); }
//= void glDrawElementsBaseVertex(i32, i32, i32, i32, i32)
void x_glDrawElementsBaseVertex(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4) { glDrawElementsBaseVertex(a0, a1, a2, (void *)place(a3, GL_ELEMENT_ARRAY_BUFFER_BINDING), a4); }
//= void glDrawElementsInstancedARB(i32, i32, i32, i32, i32)
void x_glDrawElementsInstancedARB(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4) { glDrawElementsInstancedARB(a0, a1, a2, (void *)place(a3, GL_ELEMENT_ARRAY_BUFFER_BINDING), a4); }
//= void glDrawElementsInstancedBaseVertex(i32, i32, i32, i32, i32, i32)
void x_glDrawElementsInstancedBaseVertex(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5) { glDrawElementsInstancedBaseVertex(a0, a1, a2, (void *)place(a3, GL_ELEMENT_ARRAY_BUFFER_BINDING), a4, a5); }
//= void glDrawPixels(i32, i32, i32, i32, i32)
void x_glDrawPixels(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4) { glDrawPixels(a0, a1, a2, a3, (void *)place(a4, 0x88EF)); }
//= void glDrawRangeElementsBaseVertex(i32, i32, i32, i32, i32, i32, i32)
void x_glDrawRangeElementsBaseVertex(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5, uint32_t a6) { glDrawRangeElementsBaseVertex(a0, a1, a2, a3, a4, (void *)place(a5, GL_ELEMENT_ARRAY_BUFFER_BINDING), a6); }
//= void glGetColorTable(i32, i32, i32, i32)
void x_glGetColorTable(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3) { glGetColorTable(a0, a1, a2, (void *)place(a3, 0x88ED)); }
//= void glGetCompressedTexImage(i32, i32, i32)
void x_glGetCompressedTexImage(uint32_t a0, uint32_t a1, uint32_t a2) { glGetCompressedTexImage(a0, a1, (void *)place(a2, 0x88ED)); }
//= void glGetCompressedTexImageARB(i32, i32, i32)
void x_glGetCompressedTexImageARB(uint32_t a0, uint32_t a1, uint32_t a2) { glGetCompressedTexImageARB(a0, a1, (void *)place(a2, 0x88ED)); }
//= void glGetConvolutionFilter(i32, i32, i32, i32)
void x_glGetConvolutionFilter(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3) { glGetConvolutionFilter(a0, a1, a2, (void *)place(a3, 0x88ED)); }
//= void glGetPixelMapfv(i32, i32)
void x_glGetPixelMapfv(uint32_t a0, uint32_t a1) { glGetPixelMapfv(a0, (void *)place(a1, 0x88ED)); }
//= void glGetPixelMapuiv(i32, i32)
void x_glGetPixelMapuiv(uint32_t a0, uint32_t a1) { glGetPixelMapuiv(a0, (void *)place(a1, 0x88ED)); }
//= void glGetPixelMapusv(i32, i32)
void x_glGetPixelMapusv(uint32_t a0, uint32_t a1) { glGetPixelMapusv(a0, (void *)place(a1, 0x88ED)); }
//= void glGetPolygonStipple(i32)
void x_glGetPolygonStipple(uint32_t a0) { glGetPolygonStipple((void *)place(a0, 0x88ED)); }
//= void glGetTexImage(i32, i32, i32, i32, i32)
void x_glGetTexImage(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4) { glGetTexImage(a0, a1, a2, a3, (void *)place(a4, 0x88ED)); }
//= void glInterleavedArrays(i32, i32, i32)
void x_glInterleavedArrays(uint32_t a0, uint32_t a1, uint32_t a2) { glInterleavedArrays(a0, a1, (void *)place(a2, GL_ARRAY_BUFFER_BINDING)); }
//= void glPixelMapfv(i32, i32, i32)
void x_glPixelMapfv(uint32_t a0, uint32_t a1, uint32_t a2) { glPixelMapfv(a0, a1, (void *)place(a2, 0x88EF)); }
//= void glPixelMapuiv(i32, i32, i32)
void x_glPixelMapuiv(uint32_t a0, uint32_t a1, uint32_t a2) { glPixelMapuiv(a0, a1, (void *)place(a2, 0x88EF)); }
//= void glPixelMapusv(i32, i32, i32)
void x_glPixelMapusv(uint32_t a0, uint32_t a1, uint32_t a2) { glPixelMapusv(a0, a1, (void *)place(a2, 0x88EF)); }
//= void glPointSizePointerAPPLE(i32, i32, i32)
void x_glPointSizePointerAPPLE(uint32_t a0, uint32_t a1, uint32_t a2) { glPointSizePointerAPPLE(a0, a1, (void *)place(a2, GL_ARRAY_BUFFER_BINDING)); }
//= void glPolygonStipple(i32)
void x_glPolygonStipple(uint32_t a0) { glPolygonStipple((void *)place(a0, 0x88EF)); }
//= void glReadPixels(i32, i32, i32, i32, i32, i32, i32)
void x_glReadPixels(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5, uint32_t a6)  { w_glReadPixels(a0, a1, a2, a3, a4, a5, (void *)place(a6, 0x88ED)); }
//= void glSeparableFilter2D(i32, i32, i32, i32, i32, i32, ptr, i32)
void x_glSeparableFilter2D(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5, void *a6, uint32_t a7) { glSeparableFilter2D(a0, a1, a2, a3, a4, a5, a6, (void *)place(a7, 0x88EF)); }
//= void glTexImage1D(i32, i32, i32, i32, i32, i32, i32, i32)
void x_glTexImage1D(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5, uint32_t a6, uint32_t a7) { glTexImage1D(a0, a1, a2, a3, a4, a5, a6, (void *)place(a7, 0x88EF)); }
//= void glTexImage2D(i32, i32, i32, i32, i32, i32, i32, i32, i32)
void x_glTexImage2D(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5, uint32_t a6, uint32_t a7, uint32_t a8) { glTexImage2D(a0, a1, a2, a3, a4, a5, a6, a7, (void *)place(a8, 0x88EF)); }
//= void glTexImage3D(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32)
void x_glTexImage3D(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5, uint32_t a6, uint32_t a7, uint32_t a8, uint32_t a9) { glTexImage3D(a0, a1, a2, a3, a4, a5, a6, a7, a8, (void *)place(a9, 0x88EF)); }
//= void glTexSubImage1D(i32, i32, i32, i32, i32, i32, i32)
void x_glTexSubImage1D(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5, uint32_t a6) { glTexSubImage1D(a0, a1, a2, a3, a4, a5, (void *)place(a6, 0x88EF)); }
//= void glTexSubImage2D(i32, i32, i32, i32, i32, i32, i32, i32, i32)
void x_glTexSubImage2D(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5, uint32_t a6, uint32_t a7, uint32_t a8) { glTexSubImage2D(a0, a1, a2, a3, a4, a5, a6, a7, (void *)place(a8, 0x88EF)); }
//= void glTexSubImage3D(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32)
void x_glTexSubImage3D(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4, uint32_t a5, uint32_t a6, uint32_t a7, uint32_t a8, uint32_t a9, uint32_t a10) { glTexSubImage3D(a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, (void *)place(a10, 0x88EF)); }
//= void glVertexAttribIPointerEXT(i32, i32, i32, i32, i32)
void x_glVertexAttribIPointerEXT(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3, uint32_t a4) { glVertexAttribIPointerEXT(a0, a1, a2, a3, (void *)place(a4, GL_ARRAY_BUFFER_BINDING)); }
//= void glWeightPointerARB(i32, i32, i32, i32)
void x_glWeightPointerARB(uint32_t a0, uint32_t a1, uint32_t a2, uint32_t a3) { glWeightPointerARB(a0, a1, a2, (void *)place(a3, GL_ARRAY_BUFFER_BINDING)); }

// ---- Arrays of pointers, and pointers that are given back -------------------------

//= void glMultiDrawElementsBaseVertex(i32, ptr, i32, ptr, i32, ptr)
void x_glMultiDrawElementsBaseVertex(uint32_t mode, const int *counts, uint32_t type, const uint32_t *at, int draws, const int *bases) {
    for (int i = 0; i < draws; i++) glDrawElementsBaseVertex(mode, counts[i], type, ELEMENTS(at[i]), bases[i]);
}
static const char **texts(const uint32_t *at, int count) {
    const char **host = malloc((count > 0 ? count : 1) * sizeof *host);
    for (int i = 0; i < count; i++) host[i] = H(at[i]);
    return host;
}
//= void glTransformFeedbackVaryings(i32, i32, ptr, i32)
void x_glTransformFeedbackVaryings(uint32_t program, int count, const uint32_t *names, uint32_t mode) {
    const char **host = texts(names, count);
    glTransformFeedbackVaryings(program, count, host, mode);
    free(host);
}
//= void glTransformFeedbackVaryingsEXT(i32, i32, ptr, i32)
void x_glTransformFeedbackVaryingsEXT(uint32_t program, int count, const uint32_t *names, uint32_t mode) {
    x_glTransformFeedbackVaryings(program, count, names, mode);
}
//= void glGetUniformIndices(i32, i32, ptr, ptr)
void x_glGetUniformIndices(uint32_t program, int count, const uint32_t *names, uint32_t *to) {
    const char **host = texts(names, count);
    glGetUniformIndices(program, count, host, to);
    free(host);
}
//= i32 glCreateShaderProgramv(i32, i32, ptr)
uint32_t x_glCreateShaderProgramv(uint32_t type, int count, const uint32_t *sources) {
    const char **host = texts(sources, count);
    uint32_t program = glCreateShaderProgramv(type, count, host);
    free(host);
    return program;
}
// A place in a buffer is a small number, as the program gave it.
static uint32_t back(const void *p) { return (uintptr_t)p < 0x100000000ull ? (uint32_t)(uintptr_t)p : bl_guest(p); }
//= void glGetPointerv(i32, ptr)
void x_glGetPointerv(uint32_t what, uint32_t *to) {
    void *p = NULL;
    glGetPointerv(what, &p);
    *to = back(p);
}
//= void glGetVertexAttribPointerv|glGetVertexAttribPointervARB|glGetVertexAttribPointervNV(i32, i32, ptr) = x_glGetVertexAttribPointerv
void x_glGetVertexAttribPointerv(uint32_t index, uint32_t what, uint32_t *to) {
    void *p = NULL;
    glGetVertexAttribPointerv(index, what, &p);
    *to = back(p);
}

// ---- Sync objects, which are numbers to the program -------------------------

#define SYNCS 1024
static GLsync syncs[SYNCS];
static GLsync sync_of(uint32_t h) { return h && h < SYNCS ? syncs[h] : NULL; }
//= i32 glFenceSync(i32, i32)
uint32_t x_glFenceSync(uint32_t condition, uint32_t flags) {
    for (uint32_t i = 1; i < SYNCS; i++)
        if (!syncs[i]) return (syncs[i] = glFenceSync(condition, flags)) ? i : 0;
    return 0;
}
//= i8 glIsSync(i32)
uint8_t x_glIsSync(uint32_t h) { return sync_of(h) && glIsSync(syncs[h]); }
//= void glDeleteSync(i32)
void x_glDeleteSync(uint32_t h) {
    if (!sync_of(h)) return;
    glDeleteSync(syncs[h]);
    syncs[h] = NULL;
}
// The time to wait is 8 bytes, which are two slots.
//= i32 glClientWaitSync(i32, i32, i32, i32)
uint32_t x_glClientWaitSync(uint32_t h, uint32_t flags, uint32_t low, uint32_t high) {
    return sync_of(h) ? glClientWaitSync(syncs[h], flags, (uint64_t)high << 32 | low) : 0x911D;
}
//= void glWaitSync(i32, i32, i32, i32)
void x_glWaitSync(uint32_t h, uint32_t flags, uint32_t low, uint32_t high) {
    if (sync_of(h)) glWaitSync(syncs[h], flags, (uint64_t)high << 32 | low);
}
//= void glGetSynciv(i32, i32, i32, ptr, ptr)
void x_glGetSynciv(uint32_t h, uint32_t what, int room, int *length, int *to) {
    if (sync_of(h)) glGetSynciv(syncs[h], what, room, length, to);
}

// ---- GLU: quadrics, tessellators and NURBS -------------------------------------------

// Each is a number to the program. The functions of the program that GLU is to
// call are kept with it, and are called through functions of this side.
struct object {
    void *theirs;
    uint32_t calls[12], data;
};
#define OBJECTS 256
static struct object quadrics[OBJECTS], tesses[OBJECTS], nurbs[OBJECTS];
static struct object *object(struct object *all, uint32_t h) { return h && h < OBJECTS && all[h].theirs ? &all[h] : NULL; }
static uint32_t made(struct object *all, void *theirs) {
    for (uint32_t i = 1; theirs && i < OBJECTS; i++)
        if (!all[i].theirs) {
            all[i] = (struct object){theirs};
            return i;
        }
    return 0;
}
static void call(uint32_t f, uint64_t a, uint64_t b, uint64_t c, uint64_t d) {
    if (f) bl_callback(bl_cpu, f, a, b, c, d);
}

#define WITH(all, type, name) struct object *o = object(all, h); if (!o) return; type *name = o->theirs
static _Thread_local struct object *drawing;
static void quadric_error(GLenum what) { if (drawing) call(drawing->calls[0], what, 0, 0, 0); }
//= i32 gluNewQuadric()
uint32_t x_gluNewQuadric(void) { return made(quadrics, gluNewQuadric()); }
//= void gluDeleteQuadric(i32)
void x_gluDeleteQuadric(uint32_t h) { WITH(quadrics, GLUquadric, q); gluDeleteQuadric(q); o->theirs = NULL; }
//= void gluQuadricCallback(i32, i32, i32)
void x_gluQuadricCallback(uint32_t h, uint32_t which, uint32_t f) {
    WITH(quadrics, GLUquadric, q);
    if (which != GLU_ERROR) return;
    o->calls[0] = f;
    gluQuadricCallback(q, which, f ? (void (*)())quadric_error : NULL);
}
//= void gluQuadricDrawStyle(i32, i32)
void x_gluQuadricDrawStyle(uint32_t h, uint32_t v) { WITH(quadrics, GLUquadric, q); gluQuadricDrawStyle(q, v); }
//= void gluQuadricNormals(i32, i32)
void x_gluQuadricNormals(uint32_t h, uint32_t v) { WITH(quadrics, GLUquadric, q); gluQuadricNormals(q, v); }
//= void gluQuadricOrientation(i32, i32)
void x_gluQuadricOrientation(uint32_t h, uint32_t v) { WITH(quadrics, GLUquadric, q); gluQuadricOrientation(q, v); }
//= void gluQuadricTexture(i32, i32)
void x_gluQuadricTexture(uint32_t h, uint32_t v) { WITH(quadrics, GLUquadric, q); gluQuadricTexture(q, v); }
//= void gluSphere(i32, double, i32, i32)
void x_gluSphere(uint32_t h, double radius, int slices, int stacks) {
    WITH(quadrics, GLUquadric, q);
    drawing = o;
    gluSphere(q, radius, slices, stacks);
}
//= void gluCylinder(i32, double, double, double, i32, i32)
void x_gluCylinder(uint32_t h, double base, double top, double height, int slices, int stacks) {
    WITH(quadrics, GLUquadric, q);
    drawing = o;
    gluCylinder(q, base, top, height, slices, stacks);
}
//= void gluDisk(i32, double, double, i32, i32)
void x_gluDisk(uint32_t h, double inner, double outer, int slices, int loops) {
    WITH(quadrics, GLUquadric, q);
    drawing = o;
    gluDisk(q, inner, outer, slices, loops);
}
//= void gluPartialDisk(i32, double, double, i32, i32, double, double)
void x_gluPartialDisk(uint32_t h, double inner, double outer, int slices, int loops, double start, double sweep) {
    WITH(quadrics, GLUquadric, q);
    drawing = o;
    gluPartialDisk(q, inner, outer, slices, loops, start, sweep);
}

// A tessellator is given itself as the data of its polygon, and passes on what
// the program gave. The calls are begin, vertex, end, error, edge flag and
// combine, then the same with data.
static void tess_call(struct object *o, int k, uint64_t a, uint64_t b, uint64_t c, uint64_t d) {
    if (o->calls[k + 6]) {
        if (k == 2) call(o->calls[8], o->data, 0, 0, 0);
        else call(o->calls[k + 6], a, o->data, 0, 0);
    } else if (k == 2) call(o->calls[2], 0, 0, 0, 0);
    else call(o->calls[k], a, 0, 0, 0);
}
static void tess_begin(GLenum type, struct object *o) { tess_call(o, 0, type, 0, 0, 0); }
static void tess_vertex(void *data, struct object *o) { tess_call(o, 1, (uintptr_t)data, 0, 0, 0); }
static void tess_end(struct object *o) { tess_call(o, 2, 0, 0, 0, 0); }
static void tess_error(GLenum what, struct object *o) { tess_call(o, 3, what, 0, 0, 0); }
static void tess_edge(GLboolean flag, struct object *o) { tess_call(o, 4, flag, 0, 0, 0); }
static void tess_combine(GLdouble at[3], void *data[4], GLfloat weights[4], void **out, struct object *o) {
    struct given { double at[3]; uint32_t data[4]; float weights[4]; uint32_t out; } *g = guest_malloc(sizeof *g);
    memcpy(g->at, at, sizeof g->at);
    for (int i = 0; i < 4; i++) g->data[i] = (uintptr_t)data[i], g->weights[i] = weights[i];
    g->out = 0;
    uint32_t base = bl_guest(g);
    uint32_t f = o->calls[11] ? o->calls[11] : o->calls[5];
    if (f)
        bl_callback6(bl_cpu, f, base + offsetof(struct given, at), base + offsetof(struct given, data),
                     base + offsetof(struct given, weights), base + offsetof(struct given, out), o->data, 0);
    *out = (void *)(uintptr_t)g->out;
    guest_free(g);
}
//= i32 gluNewTess()
uint32_t x_gluNewTess(void) { return made(tesses, gluNewTess()); }
//= void gluDeleteTess(i32)
void x_gluDeleteTess(uint32_t h) { WITH(tesses, GLUtesselator, t); gluDeleteTess(t); o->theirs = NULL; }
//= void gluTessCallback(i32, i32, i32)
void x_gluTessCallback(uint32_t h, uint32_t which, uint32_t f) {
    WITH(tesses, GLUtesselator, t);
    int k = which - GLU_TESS_BEGIN;
    if (k < 0 || k >= 12) return;
    o->calls[k] = f;
    static void (*const ours[6])() = {(void (*)())tess_begin, (void (*)())tess_vertex, (void (*)())tess_end,
                                      (void (*)())tess_error, (void (*)())tess_edge,   (void (*)())tess_combine};
    k %= 6;
    gluTessCallback(t, GLU_TESS_BEGIN_DATA + k, o->calls[k] || o->calls[k + 6] ? ours[k] : NULL);
}
//= void gluTessBeginPolygon(i32, i32)
void x_gluTessBeginPolygon(uint32_t h, uint32_t data) { WITH(tesses, GLUtesselator, t); o->data = data; gluTessBeginPolygon(t, o); }
//= void gluTessBeginContour(i32)
void x_gluTessBeginContour(uint32_t h) { WITH(tesses, GLUtesselator, t); gluTessBeginContour(t); }
//= void gluTessVertex(i32, ptr, i32)
void x_gluTessVertex(uint32_t h, double *at, uint32_t data) { WITH(tesses, GLUtesselator, t); gluTessVertex(t, at, (void *)(uintptr_t)data); }
//= void gluTessEndContour(i32)
void x_gluTessEndContour(uint32_t h) { WITH(tesses, GLUtesselator, t); gluTessEndContour(t); }
//= void gluTessEndPolygon(i32)
void x_gluTessEndPolygon(uint32_t h) { WITH(tesses, GLUtesselator, t); gluTessEndPolygon(t); }
//= void gluBeginPolygon(i32)
void x_gluBeginPolygon(uint32_t h) { x_gluTessBeginPolygon(h, 0); x_gluTessBeginContour(h); }
//= void gluNextContour(i32, i32)
void x_gluNextContour(uint32_t h, uint32_t type) { x_gluTessEndContour(h); x_gluTessBeginContour(h); }
//= void gluEndPolygon(i32)
void x_gluEndPolygon(uint32_t h) { x_gluTessEndContour(h); x_gluTessEndPolygon(h); }
//= void gluTessNormal(i32, double, double, double)
void x_gluTessNormal(uint32_t h, double x, double y, double z) { WITH(tesses, GLUtesselator, t); gluTessNormal(t, x, y, z); }
//= void gluTessProperty(i32, i32, double)
void x_gluTessProperty(uint32_t h, uint32_t what, double v) { WITH(tesses, GLUtesselator, t); gluTessProperty(t, what, v); }
//= void gluGetTessProperty(i32, i32, ptr)
void x_gluGetTessProperty(uint32_t h, uint32_t what, double *to) { WITH(tesses, GLUtesselator, t); gluGetTessProperty(t, what, to); }

// NURBS: begin, vertex, normal, color, texture coordinate and end, then the
// same with data.
static void nurbs_values(struct object *o, int k, const float *v, int n) {
    float *copy = guest_malloc(4 * sizeof *copy);
    memcpy(copy, v, n * sizeof *copy);
    call(o->calls[k + 6] ? o->calls[k + 6] : o->calls[k], bl_guest(copy), o->calls[k + 6] ? o->data : 0, 0, 0);
    guest_free(copy);
}
static void nurbs_begin(GLenum type, struct object *o) {
    call(o->calls[6] ? o->calls[6] : o->calls[0], type, o->calls[6] ? o->data : 0, 0, 0);
}
static void nurbs_vertex(float *v, struct object *o) { nurbs_values(o, 1, v, 3); }
static void nurbs_normal(float *v, struct object *o) { nurbs_values(o, 2, v, 3); }
static void nurbs_color(float *v, struct object *o) { nurbs_values(o, 3, v, 4); }
static void nurbs_texture(float *v, struct object *o) { nurbs_values(o, 4, v, 4); }
static void nurbs_end(struct object *o) { call(o->calls[11] ? o->calls[11] : o->calls[5], o->calls[11] ? o->data : 0, 0, 0, 0); }
static uint32_t nurbs_error_call;
static void nurbs_error(GLenum what) { call(nurbs_error_call, what, 0, 0, 0); }
//= i32 gluNewNurbsRenderer()
uint32_t x_gluNewNurbsRenderer(void) {
    uint32_t h = made(nurbs, gluNewNurbsRenderer());
    if (h) gluNurbsCallbackData(nurbs[h].theirs, (void *)&nurbs[h]);
    return h;
}
//= void gluDeleteNurbsRenderer(i32)
void x_gluDeleteNurbsRenderer(uint32_t h) { WITH(nurbs, GLUnurbs, n); gluDeleteNurbsRenderer(n); o->theirs = NULL; }
//= void gluNurbsCallback(i32, i32, i32)
void x_gluNurbsCallback(uint32_t h, uint32_t which, uint32_t f) {
    WITH(nurbs, GLUnurbs, n);
    if (which == GLU_ERROR) {
        nurbs_error_call = f;
        gluNurbsCallback(n, which, f ? (void (*)())nurbs_error : NULL);
        return;
    }
    int k = which - 100164;
    if (k < 0 || k >= 12) return;
    o->calls[k] = f;
    static void (*const ours[6])() = {(void (*)())nurbs_begin, (void (*)())nurbs_vertex,  (void (*)())nurbs_normal,
                                      (void (*)())nurbs_color, (void (*)())nurbs_texture, (void (*)())nurbs_end};
    k %= 6;
    gluNurbsCallback(n, 100170 + k, o->calls[k] || o->calls[k + 6] ? ours[k] : NULL);
}
//= void gluNurbsCallbackData|gluNurbsCallbackDataEXT(i32, i32) = x_gluNurbsCallbackData
void x_gluNurbsCallbackData(uint32_t h, uint32_t data) { WITH(nurbs, GLUnurbs, n); o->data = data; }
//= void gluNurbsProperty(i32, i32, float)
void x_gluNurbsProperty(uint32_t h, uint32_t what, float v) { WITH(nurbs, GLUnurbs, n); gluNurbsProperty(n, what, v); }
//= void gluGetNurbsProperty(i32, i32, ptr)
void x_gluGetNurbsProperty(uint32_t h, uint32_t what, float *to) { WITH(nurbs, GLUnurbs, n); gluGetNurbsProperty(n, what, to); }
//= void gluLoadSamplingMatrices(i32, ptr, ptr, ptr)
void x_gluLoadSamplingMatrices(uint32_t h, const float *model, const float *projection, const int *view) {
    WITH(nurbs, GLUnurbs, n);
    gluLoadSamplingMatrices(n, model, projection, view);
}
//= void gluBeginCurve(i32)
void x_gluBeginCurve(uint32_t h) { WITH(nurbs, GLUnurbs, n); gluBeginCurve(n); }
//= void gluEndCurve(i32)
void x_gluEndCurve(uint32_t h) { WITH(nurbs, GLUnurbs, n); gluEndCurve(n); }
//= void gluBeginSurface(i32)
void x_gluBeginSurface(uint32_t h) { WITH(nurbs, GLUnurbs, n); gluBeginSurface(n); }
//= void gluEndSurface(i32)
void x_gluEndSurface(uint32_t h) { WITH(nurbs, GLUnurbs, n); gluEndSurface(n); }
//= void gluBeginTrim(i32)
void x_gluBeginTrim(uint32_t h) { WITH(nurbs, GLUnurbs, n); gluBeginTrim(n); }
//= void gluEndTrim(i32)
void x_gluEndTrim(uint32_t h) { WITH(nurbs, GLUnurbs, n); gluEndTrim(n); }
//= void gluPwlCurve(i32, i32, ptr, i32, i32)
void x_gluPwlCurve(uint32_t h, int count, float *at, int stride, uint32_t type) {
    WITH(nurbs, GLUnurbs, n);
    gluPwlCurve(n, count, at, stride, type);
}
//= void gluNurbsCurve(i32, i32, ptr, i32, ptr, i32, i32)
void x_gluNurbsCurve(uint32_t h, int knots, float *knot, int stride, float *control, int order, uint32_t type) {
    WITH(nurbs, GLUnurbs, n);
    gluNurbsCurve(n, knots, knot, stride, control, order, type);
}
//= void gluNurbsSurface(i32, i32, ptr, i32, ptr, i32, i32, ptr, i32, i32, i32)
void x_gluNurbsSurface(uint32_t h, int s_knots, float *s_knot, int t_knots, float *t_knot, int s_stride, int t_stride, float *control,
                       int s_order, int t_order, uint32_t type) {
    WITH(nurbs, GLUnurbs, n);
    gluNurbsSurface(n, s_knots, s_knot, t_knots, t_knot, s_stride, t_stride, control, s_order, t_order, type);
}

// ---- ATI's fragment shaders, as fragment programs of the ARB's ----------------
//
//= i32 glGenFragmentShadersATI(i32)
//= void glBindFragmentShaderATI(i32)
//= void glDeleteFragmentShaderATI(i32)
//= void glBeginFragmentShaderATI()
//= void glEndFragmentShaderATI()
//= void glPassTexCoordATI(i32, i32, i32)
//= void glSampleMapATI(i32, i32, i32)
//= void glColorFragmentOp1ATI(i32, i32, i32, i32, i32, i32, i32)
//= void glColorFragmentOp2ATI(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32)
//= void glColorFragmentOp3ATI(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32)
//= void glAlphaFragmentOp1ATI(i32, i32, i32, i32, i32, i32)
//= void glAlphaFragmentOp2ATI(i32, i32, i32, i32, i32, i32, i32, i32, i32)
//= void glAlphaFragmentOp3ATI(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32)
//= void glSetFragmentShaderConstantATI(i32, ptr)
//= void glEnable(i32)
//= void glDisable(i32)
//= i8 glIsEnabled(i32)

#define FRAGMENT_SHADER_ATI 0x8920
// A read into a register from coordinates or another, or work on registers.
struct step {
    bool work, alpha, sampled;
    uint32_t op, to, from, swizzle, mask, change, count, arguments[3][3];
};
struct shader {
    uint32_t name;
    struct step steps[64];
    int count;
    bool own[8];
    float constants[8][4];
    GLuint program;
    GLenum kinds[8];
    struct shader *next;
};
static struct shader *shaders, *building;
static uint32_t shader_bound;
static bool shader_on;

static struct shader *shader_named(uint32_t name) {
    for (struct shader *s = shaders; s; s = s->next)
        if (s->name == name) return s;
    struct shader *s = calloc(1, sizeof *s);
    s->name = name, s->next = shaders, shaders = s;
    return s;
}

// An argument into the temporary `x<i>`.
static void argument(NSMutableString *t, int i, const uint32_t *a, bool alpha, const struct shader *s) {
    uint32_t from = a[0], part = a[1], change = a[2];
    NSString *v;
    if (from == 0) v = @"{0, 0, 0, 0}";
    else if (from == 1) v = @"{1, 1, 1, 1}";
    else if (from >= 0x8921 && from <= 0x8926) v = [NSString stringWithFormat:@"r%d", from - 0x8921];
    else if (from >= 0x8941 && from <= 0x8948) v = [NSString stringWithFormat:@"c%d", from - 0x8941];
    else if (from == 0x8577) v = @"fragment.color.primary";
    else v = @"fragment.color.secondary";
    const char *swizzle = part >= 0x1903 && part <= 0x1906 ? (const char *[]){".x", ".y", ".z", ".w"}[part - 0x1903] : alpha ? ".w" : "";
    [t appendFormat:@"MOV x%d, %@;\n", i, v];
    if (*swizzle) [t appendFormat:@"MOV x%d, x%d%s;\n", i, i, swizzle];
    if (change & 2) [t appendFormat:@"SUB x%d, 1, x%d;\n", i, i];
    if (change & 8) [t appendFormat:@"SUB x%d, x%d, 0.5;\n", i, i];
    if (change & 1) [t appendFormat:@"ADD x%d, x%d, x%d;\n", i, i, i];
    if (change & 4) [t appendFormat:@"SUB x%d, 0, x%d;\n", i, i];
}
// A step's result into `n<k>`.
static void worked(NSMutableString *t, int k, const struct step *p, const struct shader *s) {
    bool dots = p->op == 0x8966 || p->op == 0x8967 || p->op == 0x896c;
    for (int i = 0; i < p->count; i++) argument(t, i, p->arguments[i], p->alpha && !dots, s);
    switch (p->op) {
    case 0x8963: [t appendFormat:@"ADD n%d, x0, x1;\n", k]; break;
    case 0x8964: [t appendFormat:@"MUL n%d, x0, x1;\n", k]; break;
    case 0x8965: [t appendFormat:@"SUB n%d, x0, x1;\n", k]; break;
    case 0x8966: [t appendFormat:@"DP3 n%d, x0, x1;\n", k]; break;
    case 0x8967: [t appendFormat:@"DP4 n%d, x0, x1;\n", k]; break;
    case 0x8968: [t appendFormat:@"MAD n%d, x0, x1, x2;\n", k]; break;
    case 0x8969: [t appendFormat:@"LRP n%d, x0, x1, x2;\n", k]; break;
    case 0x896a: [t appendFormat:@"SUB x2, 0.5, x2;\nCMP n%d, x2, x0, x1;\n", k]; break;
    case 0x896b: [t appendFormat:@"CMP n%d, x2, x1, x0;\n", k]; break;
    case 0x896c: [t appendFormat:@"MUL x0, x0, x1;\nADD x0, x0.x, x0.y;\nADD n%d, x0, x2.z;\n", k]; break;
    default: [t appendFormat:@"MOV n%d, x0;\n", k];
    }
    static const struct { int bit; float by; } scales[] = {{1, 2}, {2, 4}, {4, 8}, {8, 0.5}, {16, 0.25}, {32, 0.125}};
    for (int i = 0; i < 6; i++)
        if (p->change & scales[i].bit) {
            [t appendFormat:@"MUL n%d, n%d, %g;\n", k, k, scales[i].by];
            break;
        }
    // The hardware has numbers up to 8.
    if (p->change & 64) [t appendFormat:@"MOV_SAT n%d, n%d;\n", k, k];
    else [t appendFormat:@"MIN n%d, n%d, 8;\nMAX n%d, n%d, -8;\n", k, k, k, k];
}
static NSString *program_of(const struct shader *s, const GLenum *kinds) {
    NSMutableString *t = [NSMutableString stringWithString:@"!!ARBfp1.0\n"];
    if (glIsEnabled(GL_FOG)) {
        GLint mode = GL_EXP;
        glGetIntegerv(GL_FOG_MODE, &mode);
        [t appendFormat:@"OPTION ARB_fog_%s;\n", mode == GL_LINEAR ? "linear" : mode == GL_EXP2 ? "exp2" : "exp"];
    }
    for (int i = 0; i < 8; i++) {
        if (s->own[i])
            [t appendFormat:@"PARAM c%d = {%f, %f, %f, %f};\n", i, s->constants[i][0], s->constants[i][1], s->constants[i][2], s->constants[i][3]];
        else [t appendFormat:@"PARAM c%d = program.env[%d];\n", i, i];
    }
    [t appendString:@"TEMP r0, r1, r2, r3, r4, r5, x0, x1, x2, n0, n1, n2, n3, n4, n5;\n"];
    for (int i = 0; i < 6; i++) [t appendFormat:@"MOV r%d, 0;\n", i];
    for (int i = 0; i < s->count;) {
        // What comes together reads its registers before any writes.
        int last = i + 1;
        if (!s->steps[i].work)
            while (last < s->count && !s->steps[last].work && last - i < 6) last++;
        else if (!s->steps[i].alpha && last < s->count && s->steps[last].work && s->steps[last].alpha) last++;
        for (int k = i; k < last; k++) {
            const struct step *p = &s->steps[k];
            if (p->work) {
                worked(t, k - i, p, s);
                continue;
            }
            if (p->from >= 0x84c0 && p->from < 0x84c8) [t appendFormat:@"MOV x0, fragment.texcoord[%d];\n", p->from - 0x84c0];
            else [t appendFormat:@"MOV x0, r%d;\n", p->from - 0x8921];
            if (p->swizzle == 0x8977) [t appendString:@"MOV x0.z, x0.w;\n"];
            if (p->swizzle >= 0x8978) {
                [t appendFormat:@"RCP x1, x0.%s;\nMUL x0.xy, x0, x1;\nMOV x0.z, x1.x;\n", p->swizzle == 0x8978 ? "z" : "w"];
            }
            [t appendString:@"MOV x0.w, 1;\n"];
            if (p->sampled) {
                GLenum kind = kinds[p->to];
                [t appendFormat:@"TEX n%d, x0, texture[%d], %s;\n", k - i, p->to,
                                kind == GL_TEXTURE_CUBE_MAP ? "CUBE" : kind == GL_TEXTURE_3D ? "3D" : kind == GL_TEXTURE_1D ? "1D" : "2D"];
            } else {
                [t appendFormat:@"MOV n%d, x0;\n", k - i];
            }
        }
        for (int k = i; k < last; k++) {
            const struct step *p = &s->steps[k];
            if (!p->work) {
                [t appendFormat:@"MOV r%d, n%d;\n", p->to, k - i];
                continue;
            }
            for (int bit = 0; bit < 4; bit++)
                if (p->mask >> bit & 1) [t appendFormat:@"MOV r%d.%c, n%d.%c;\n", p->to, "xyzw"[bit], k - i, "xyzw"[bit]];
        }
        i = last;
    }
    [t appendString:@"MOV_SAT result.color, r0;\nEND\n"];
    return t;
}
// The program of the shader that is bound, for the textures that are bound.
static void use_shader(void) {
    struct shader *s = shader_named(shader_bound);
    GLenum kinds[8];
    GLint unit = GL_TEXTURE0;
    glGetIntegerv(GL_ACTIVE_TEXTURE, &unit);
    for (int i = 0; i < 8; i++) {
        static const struct { GLenum binding, kind; } all[] = {{GL_TEXTURE_BINDING_CUBE_MAP, GL_TEXTURE_CUBE_MAP},
            {GL_TEXTURE_BINDING_3D, GL_TEXTURE_3D}, {GL_TEXTURE_BINDING_2D, GL_TEXTURE_2D}, {GL_TEXTURE_BINDING_1D, GL_TEXTURE_1D}};
        glActiveTexture(GL_TEXTURE0 + i);
        kinds[i] = GL_TEXTURE_2D;
        for (int k = 0; k < 4; k++) {
            GLint bound = 0;
            if (glIsEnabled(all[k].kind)) {
                kinds[i] = all[k].kind;
                break;
            }
            glGetIntegerv(all[k].binding, &bound);
            if (bound && kinds[i] == GL_TEXTURE_2D) kinds[i] = all[k].kind;
        }
    }
    glActiveTexture(unit);
    glEnable(GL_FRAGMENT_PROGRAM_ARB);
    if (!s->program || memcmp(kinds, s->kinds, sizeof kinds)) {
        if (!s->program) glGenProgramsARB(1, &s->program);
        memcpy(s->kinds, kinds, sizeof kinds);
        glBindProgramARB(GL_FRAGMENT_PROGRAM_ARB, s->program);
        const char *code = program_of(s, kinds).UTF8String;
        glProgramStringARB(GL_FRAGMENT_PROGRAM_ARB, GL_PROGRAM_FORMAT_ASCII_ARB, strlen(code), code);
        GLint wrong = -1;
        glGetIntegerv(GL_PROGRAM_ERROR_POSITION_ARB, &wrong);
        if (wrong >= 0) fprintf(stderr, "binlift: an ATI fragment shader: %s\n%s", glGetString(GL_PROGRAM_ERROR_STRING_ARB), code);
    }
    glBindProgramARB(GL_FRAGMENT_PROGRAM_ARB, s->program);
}

int x_glGenFragmentShadersATI(uint32_t count) {
    static uint32_t next = 1;
    uint32_t first = next;
    for (next += count; first < next; first++) shader_named(first);
    return next - count;
}
void x_glBindFragmentShaderATI(uint32_t name) {
    shader_bound = name;
    if (shader_on) use_shader();
}
void x_glDeleteFragmentShaderATI(uint32_t name) {
    for (struct shader **s = &shaders; name && *s; s = &(*s)->next) {
        if ((*s)->name != name) continue;
        struct shader *gone = *s;
        *s = gone->next;
        if (gone->program) glDeleteProgramsARB(1, &gone->program);
        free(gone);
        break;
    }
    if (shader_bound == name) shader_bound = 0;
}
void x_glBeginFragmentShaderATI(void) {
    building = shader_named(shader_bound);
    building->count = 0;
    memset(building->own, 0, sizeof building->own);
}
void x_glEndFragmentShaderATI(void) {
    struct shader *s = building;
    building = NULL;
    if (!s) return;
    if (s->program) glDeleteProgramsARB(1, &s->program), s->program = 0;
    if (shader_on) use_shader();
}
static struct step *new_step(void) {
    if (!building || building->count == 64) return NULL;
    struct step *p = &building->steps[building->count++];
    memset(p, 0, sizeof *p);
    return p;
}
static void read_into(uint32_t to, uint32_t from, uint32_t swizzle, bool sampled) {
    struct step *p = to - 0x8921 < 6 ? new_step() : NULL;
    if (p) p->to = to - 0x8921, p->from = from, p->swizzle = swizzle, p->sampled = sampled;
}
void x_glPassTexCoordATI(uint32_t to, uint32_t from, uint32_t swizzle) { read_into(to, from, swizzle, false); }
void x_glSampleMapATI(uint32_t to, uint32_t from, uint32_t swizzle) { read_into(to, from, swizzle, true); }
static void work(bool alpha, uint32_t op, uint32_t to, uint32_t mask, uint32_t change, int count, const uint32_t (*from)[3]) {
    struct step *p = to - 0x8921 < 6 ? new_step() : NULL;
    if (!p) return;
    p->work = true, p->alpha = alpha, p->op = op, p->to = to - 0x8921, p->mask = mask ? mask : 7, p->change = change, p->count = count;
    memcpy(p->arguments, from, count * sizeof *from);
}
void x_glColorFragmentOp1ATI(uint32_t op, uint32_t to, uint32_t mask, uint32_t change, uint32_t a, uint32_t a1, uint32_t a2) {
    uint32_t from[1][3] = {{a, a1, a2}};
    work(false, op, to, mask, change, 1, from);
}
void x_glColorFragmentOp2ATI(uint32_t op, uint32_t to, uint32_t mask, uint32_t change, uint32_t a, uint32_t a1, uint32_t a2,
                             uint32_t b, uint32_t b1, uint32_t b2) {
    uint32_t from[2][3] = {{a, a1, a2}, {b, b1, b2}};
    work(false, op, to, mask, change, 2, from);
}
void x_glColorFragmentOp3ATI(uint32_t op, uint32_t to, uint32_t mask, uint32_t change, uint32_t a, uint32_t a1, uint32_t a2,
                             uint32_t b, uint32_t b1, uint32_t b2, uint32_t c, uint32_t c1, uint32_t c2) {
    uint32_t from[3][3] = {{a, a1, a2}, {b, b1, b2}, {c, c1, c2}};
    work(false, op, to, mask, change, 3, from);
}
void x_glAlphaFragmentOp1ATI(uint32_t op, uint32_t to, uint32_t change, uint32_t a, uint32_t a1, uint32_t a2) {
    uint32_t from[1][3] = {{a, a1, a2}};
    work(true, op, to, 8, change, 1, from);
}
void x_glAlphaFragmentOp2ATI(uint32_t op, uint32_t to, uint32_t change, uint32_t a, uint32_t a1, uint32_t a2,
                             uint32_t b, uint32_t b1, uint32_t b2) {
    uint32_t from[2][3] = {{a, a1, a2}, {b, b1, b2}};
    work(true, op, to, 8, change, 2, from);
}
void x_glAlphaFragmentOp3ATI(uint32_t op, uint32_t to, uint32_t change, uint32_t a, uint32_t a1, uint32_t a2,
                             uint32_t b, uint32_t b1, uint32_t b2, uint32_t c, uint32_t c1, uint32_t c2) {
    uint32_t from[3][3] = {{a, a1, a2}, {b, b1, b2}, {c, c1, c2}};
    work(true, op, to, 8, change, 3, from);
}
// One that is set inside of a shader is always its.
void x_glSetFragmentShaderConstantATI(uint32_t to, const float *v) {
    uint32_t n = to - 0x8941;
    if (n >= 8) return;
    if (building) building->own[n] = true, memcpy(building->constants[n], v, 16);
    else glProgramEnvParameter4fvARB(GL_FRAGMENT_PROGRAM_ARB, n, v);
}
void x_glEnable(uint32_t what) {
    if (what != FRAGMENT_SHADER_ATI) return glEnable(what);
    shader_on = true;
    use_shader();
}
void x_glDisable(uint32_t what) {
    if (what != FRAGMENT_SHADER_ATI) return glDisable(what);
    shader_on = false;
    glDisable(GL_FRAGMENT_PROGRAM_ARB);
}
uint8_t x_glIsEnabled(uint32_t what) { return what == FRAGMENT_SHADER_ATI ? shader_on : glIsEnabled(what); }

// ---- ATI's objects and elements, NVIDIA's memory and fences -------------------
//
// An object is memory of the program's, from which arrays are read as they are
// drawn.
//
//= i32 glNewObjectBufferATI(i32, ptr, i32)
//= i8 glIsObjectBufferATI(i32)
//= void glUpdateObjectBufferATI(i32, i32, i32, ptr, i32)
//= void glGetObjectBufferivATI(i32, i32, ptr)
//= void glGetObjectBufferfvATI(i32, i32, ptr)
//= void glFreeObjectBufferATI|glDeleteObjectBufferATI(i32) = x_glFreeObjectBufferATI
//= void glArrayObjectATI(i32, i32, i32, i32, i32, i32)
//= void glGetArrayObjectivATI(i32, i32, ptr)
//= void glGetArrayObjectfvATI(i32, i32, ptr)
//= void glVariantArrayObjectATI(i32, i32, i32, i32, i32) => 0
//= void glGetVariantArrayObjectivATI|glGetVariantArrayObjectfvATI(i32, i32, ptr) => 0
//= void glElementPointerATI(i32, ptr)
//= void glDrawElementArrayATI(i32, i32)
//= void glDrawRangeElementArrayATI(i32, i32, i32, i32)
//= void glEnableClientState(i32)
//= void glDisableClientState(i32)
//= void glVertexArrayRangeNV(i32, ptr) => 0
//= void glFlushVertexArrayRangeNV() => 0
//= i32 wglAllocateMemoryNV(i32, float, float, float)
//= void wglFreeMemoryNV(ptr)
//= void glGenFencesNV(i32, ptr)
//= void glDeleteFencesNV(i32, ptr)
//= void glSetFenceNV(i32, i32)
//= i8 glTestFenceNV(i32)
//= void glFinishFenceNV(i32)
//= i8 glIsFenceNV(i32)
//= void glGetFenceivNV(i32, i32, ptr)

#define ATI_OBJECTS 1024
static struct { void *bytes; uint32_t size, usage; } ati_objects[ATI_OBJECTS];
static bool is_object(uint32_t name) { return name && name < ATI_OBJECTS && ati_objects[name].bytes; }
int x_glNewObjectBufferATI(int size, const void *from, uint32_t usage) {
    for (uint32_t i = 1; size >= 0 && i < ATI_OBJECTS; i++) {
        if (ati_objects[i].bytes) continue;
        ati_objects[i].bytes = guest_calloc(1, size ? size : 1), ati_objects[i].size = size, ati_objects[i].usage = usage;
        if (from) memcpy(ati_objects[i].bytes, from, size);
        return i;
    }
    return 0;
}
uint8_t x_glIsObjectBufferATI(uint32_t name) { return is_object(name); }
void x_glUpdateObjectBufferATI(uint32_t name, uint32_t at, int size, const void *from, uint32_t keep) {
    if (is_object(name) && size >= 0 && (uint64_t)at + size <= ati_objects[name].size) memcpy((char *)ati_objects[name].bytes + at, from, size);
}
static uint32_t about_object(uint32_t name, uint32_t what) {
    return !is_object(name) ? 0 : what == 0x8764 ? ati_objects[name].size : ati_objects[name].usage;
}
void x_glGetObjectBufferivATI(uint32_t name, uint32_t what, uint32_t *to) { *to = about_object(name, what); }
void x_glGetObjectBufferfvATI(uint32_t name, uint32_t what, float *to) { *to = about_object(name, what); }
void x_glFreeObjectBufferATI(uint32_t name) {
    if (is_object(name)) guest_free(ati_objects[name].bytes), ati_objects[name].bytes = NULL;
}
// What an array is read from: a number for each kind, and one for each unit's
// coordinates.
static struct { uint32_t buffer, at; } arrays[16];
static int array_number(uint32_t which) {
    if (which != GL_TEXTURE_COORD_ARRAY) return which - GL_VERTEX_ARRAY < 6 ? (int)(which - GL_VERTEX_ARRAY) : -1;
    GLint unit = GL_TEXTURE0;
    glGetIntegerv(GL_CLIENT_ACTIVE_TEXTURE, &unit);
    return 8 + (unit - GL_TEXTURE0) % 8;
}
void x_glArrayObjectATI(uint32_t which, int size, uint32_t type, int stride, uint32_t buffer, uint32_t at) {
    if (!is_object(buffer)) return;
    int n = array_number(which);
    if (n >= 0) arrays[n].buffer = buffer, arrays[n].at = at;
    const void *from = (const char *)ati_objects[buffer].bytes + at;
    GLint bound = 0;
    glGetIntegerv(GL_ARRAY_BUFFER_BINDING, &bound);
    glBindBuffer(GL_ARRAY_BUFFER, 0);
    if (which == GL_VERTEX_ARRAY) glVertexPointer(size, type, stride, from);
    else if (which == GL_NORMAL_ARRAY) glNormalPointer(type, stride, from);
    else if (which == GL_COLOR_ARRAY) glColorPointer(size, type, stride, from);
    else if (which == GL_INDEX_ARRAY) glIndexPointer(type, stride, from);
    else if (which == GL_TEXTURE_COORD_ARRAY) glTexCoordPointer(size, type, stride, from);
    else if (which == GL_EDGE_FLAG_ARRAY) glEdgeFlagPointer(stride, from);
    glBindBuffer(GL_ARRAY_BUFFER, bound);
}
static uint32_t about_array(uint32_t which, uint32_t what) {
    int n = array_number(which);
    return n < 0 ? 0 : what == 0x8766 ? arrays[n].buffer : arrays[n].at;
}
void x_glGetArrayObjectivATI(uint32_t which, uint32_t what, uint32_t *to) { *to = about_array(which, what); }
void x_glGetArrayObjectfvATI(uint32_t which, uint32_t what, float *to) { *to = about_array(which, what); }
static uint32_t element_type, element_at;
static bool elements_on;
void x_glElementPointerATI(uint32_t type, const void *at) { element_type = type, element_at = bl_guest(at); }
void x_glDrawElementArrayATI(uint32_t mode, int count) {
    if (elements_on) glDrawElements(mode, count, element_type, H(element_at));
}
void x_glDrawRangeElementArrayATI(uint32_t mode, uint32_t low, uint32_t high, int count) { x_glDrawElementArrayATI(mode, count); }
// 0x8768 is the elements' array, and 0x851D NVIDIA's range, which is nothing here.
void x_glEnableClientState(uint32_t which) {
    if (which == 0x8768) elements_on = true;
    else if (which != 0x851D && which != 0x8533) glEnableClientState(which);
}
void x_glDisableClientState(uint32_t which) {
    if (which == 0x8768) elements_on = false;
    else if (which != 0x851D && which != 0x8533) glDisableClientState(which);
}
int x_wglAllocateMemoryNV(int size, float read, float write, float priority) { return size > 0 ? bl_guest(guest_malloc(size)) : 0; }
void x_wglFreeMemoryNV(void *at) {
    if (at) guest_free(at);
}
// A fence is passed once all before it is done, which is waited for.
#define FENCES 1024
static uint32_t fences[FENCES];
static bool fence_named[FENCES];
void x_glGenFencesNV(int count, uint32_t *to) {
    for (uint32_t i = 1; count > 0 && i < FENCES; i++)
        if (!fence_named[i]) fence_named[i] = true, *to++ = i, count--;
}
void x_glDeleteFencesNV(int count, const uint32_t *names) {
    for (int i = 0; i < count; i++)
        if (names[i] < FENCES) fences[names[i]] = 0, fence_named[names[i]] = false;
}
// The errors of OpenGL, which are raised by calls that are as wrong.
static void invalid_enum(void) { glEnable(0xFFFF); }
static void invalid_operation(void) { glEnd(); }
void x_glSetFenceNV(uint32_t name, uint32_t condition) {
    if (condition != 0x84f2) return invalid_enum();
    if (name < FENCES) fences[name] = condition;
    glFlush();
}
uint8_t x_glTestFenceNV(uint32_t name) {
    if (name >= FENCES || !fences[name]) invalid_operation();
    else glFinish();
    return 1;
}
void x_glFinishFenceNV(uint32_t name) {
    if (name >= FENCES || !fences[name]) invalid_operation();
    else glFinish();
}
uint8_t x_glIsFenceNV(uint32_t name) { return name < FENCES && fences[name]; }
void x_glGetFenceivNV(uint32_t name, uint32_t what, uint32_t *to) {
    if (name < FENCES && fences[name]) *to = what == 0x84f4 ? fences[name] : 1;
}

// ---- WGL's own names of the pixel formats --------------------------------------
//
//= i32 wglChoosePixelFormat(i64, ptr) => 1
//= i32 wglDescribePixelFormat(i64, i32, i32, ptr) = w_DescribePixelFormat
//= i32 wglSetPixelFormat(i64, i32, ptr) = w_SetPixelFormat
//= i32 wglGetPixelFormat(i64) = w_GetPixelFormat
//= i32 wglGetDefaultProcAddress(ptr) = x_wglGetProcAddress
