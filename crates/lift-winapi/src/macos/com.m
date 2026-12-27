// The parts of COM that stand alone: identifiers, its memory and its strings.
// No classes are registered, so no object can be made.
//
//= i32 CoInitialize(ptr) => 0
//= i32 CoInitializeEx(ptr, i32) => 0
//= i32 OleInitialize(ptr) => 0
//= void CoUninitialize() => 0
//= i32 CoCreateInstance(ptr, ptr, i32, ptr, ptr)
//= void CoTaskMemFree(ptr) = free
//= i32 StringFromGUID2(ptr, ptr, i32)
//= i32 PropVariantClear|VariantClear(ptr) = w_VariantClear
//= void ReleaseStgMedium(ptr) => 0
//= void SysFreeString#6(ptr)
//= i32 SafeArrayGetDim#17(ptr) => 0

#include "windows_api.h"
#import <Foundation/Foundation.h>

int w_CoCreateInstance(const void *class, void *outer, int context, const void *interface, void **to) {
    if (to) *to = 0;
    return (int)0x80040154;
}
int w_StringFromGUID2(const uint8_t *g, utf16 *to, int room) {
    char s[40];
    snprintf(s, sizeof s, "{%08X-%04X-%04X-%02X%02X-%02X%02X%02X%02X%02X%02X}", *(const uint32_t *)g,
             *(const uint16_t *)(g + 4), *(const uint16_t *)(g + 6), g[8], g[9], g[10], g[11], g[12], g[13], g[14], g[15]);
    if (room < 39) return 0;
    bl_give(s, to, room, true);
    return 39;
}
int w_VariantClear(uint8_t *v) { return memset(v, 0, 24), 0; }
// A string of COM has its length in bytes before it.
void w_SysFreeString(utf16 *s) {
    if (s) free((uint8_t *)s - 8);
}
