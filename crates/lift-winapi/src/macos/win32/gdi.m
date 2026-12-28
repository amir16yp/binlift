// GDI for 32-bit programs: the functions of drawing.m, and here those whose
// structures have pointers in them.
#define BL32 1
#include "windows_api.h"

extern int w_GetObjectW(handle, int, void *), w_GetObjectA(handle, int, void *);
extern handle w_CreateDIBSection(handle, const void *, uint32_t, void **, handle, uint32_t);
extern handle w_CreateBitmap(int, int, int, int, const void *);

//= i64 CreateDIBSection(i64, ptr, i32, ptr, i64, i32)
handle x_CreateDIBSection(handle dc, const void *info, uint32_t use, uint32_t *bits, handle section, uint32_t offset) {
    void *p = NULL;
    handle h = w_CreateDIBSection(dc, info, use, bits ? &p : NULL, section, offset);
    if (bits) *bits = bl_guest(p);
    return h;
}
//= i64 CreateBitmapIndirect(ptr)
handle x_CreateBitmapIndirect(const uint32_t *b) { return w_CreateBitmap(b[1], b[2], b[4] & 0xffff, b[4] >> 16, H(b[5])); }

// BITMAP ends in a pointer, at 20 here and at 24 for 64 bits, and DIBSECTION
// goes on after it; LOGBRUSH ends in a number as wide as a pointer.
static int describe(handle h, int size, void *to, int (*f)(handle, int, void *)) {
    int kind = kind_of(h), need = kind == BITMAP ? size >= 84 ? 84 : 24 : kind == BRUSH ? 12 : 0;
    if (!need) return f(h, size, to);
    if (!to) return need;
    uint8_t wide[104] = {0};
    uint32_t narrow[21] = {0};
    f(h, sizeof wide, wide);
    if (kind == BRUSH) {
        memcpy(narrow, wide, 12);
    } else {
        void *bits;
        memcpy(narrow, wide, 20);
        memcpy(&bits, wide + 24, 8);
        // Only sections show where their pixels are.
        narrow[5] = size >= 84 ? bl_guest(bits) : 0;
        memcpy(narrow + 6, wide + 32, 52);
    }
    if (size < need) need = size;
    memcpy(to, narrow, need);
    return need;
}
//= i32 GetObjectA(i64, i32, ptr)
int x_GetObjectA(handle h, int size, void *to) { return describe(h, size, to, w_GetObjectA); }
//= i32 GetObjectW(i64, i32, ptr)
int x_GetObjectW(handle h, int size, void *to) { return describe(h, size, to, w_GetObjectW); }
