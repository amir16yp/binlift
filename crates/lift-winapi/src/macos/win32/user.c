// user32, gdi32, shell32 and advapi32 for 32-bit programs. What has no
// structure with pointers in it goes to the functions that 64-bit programs use;
// here the others are turned into theirs and back.
#include <ctype.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "guest.h"

typedef uint16_t utf16;
extern void bl_error(int) __asm("_bl.error");
extern utf16 *bl_widen(const char *) __asm("_bl.widen");
extern char *bl_narrow(const utf16 *) __asm("_bl.narrow");
extern char *bl_windows_path(const char *) __asm("_bl.windows_path");
extern int dialog_message(void *, const char *, const char *, int) __asm("_dialogs.message");

// ---- The same as for 64 bits ------------------------------------------------

//= i64 SetCursor(i64) = w_SetCursor
//= i16 GetAsyncKeyState(i32) = w_GetKeyState
//= i32 EnableWindow(i64, i32) = w_EnableWindow
//= i32 ScreenToClient(i64, ptr) = w_ScreenToClient
//= i32 GetCursorPos(ptr) = w_GetCursorPos
//= i32 ShowWindow(i64, i32) = w_ShowWindow
//= i32 EndDialog(i64, i64) = w_EndDialog
//= i32 GetSystemMetrics(i32) = w_GetSystemMetrics
//= i32 SetWindowPos(i64, i64, i32, i32, i32, i32, i32) = w_SetWindowPos
//= i32 MoveWindow(i64, i32, i32, i32, i32, i32) = w_MoveWindow
//= i32 GetClientRect(i64, ptr) = w_GetClientRect
//= i32 GetWindowRect(i64, ptr) = w_GetWindowRect
//= i32 DestroyWindow(i64) = w_DestroyWindow
//= i64 LoadIconA(ptr, ptr) = w_LoadIconA
//= i64 LoadCursorA(ptr, ptr) = w_LoadCursorA
//= i32 UpdateWindow(i64) = w_UpdateWindow
//= i64 GetDlgItem(i64, i32) = w_GetDlgItem
//= i32 CheckDlgButton(i64, i32, i32) = w_CheckDlgButton
//= i32 IsDlgButtonChecked(i64, i32) = w_IsDlgButtonChecked
//= void PostQuitMessage(i32) = w_PostQuitMessage
//= i64 GetDC|GetWindowDC(i64) = w_GetDC
//= i64 GetDCEx(i64, i64, i32) = w_GetDC
//= i32 ReleaseDC(i64, i64) = w_ReleaseDC
//= i64 WindowFromDC(i64) = w_WindowFromDC
//= i32 InvalidateRect(i64, ptr, i32) = w_InvalidateRect
//= i32 InvalidateRgn(i64, i64, i32) = w_InvalidateRgn
//= i32 ValidateRect(i64, ptr) = w_ValidateRect
//= i32 GetUpdateRect(i64, ptr, i32) = w_GetUpdateRect
//= i32 RedrawWindow(i64, ptr, i64, i32) = w_RedrawWindow
//= i32 ClientToScreen(i64, ptr) = w_ClientToScreen
//= i32 SetCursorPos(i32, i32) = w_SetCursorPos
//= i32 ShowCursor(i32) = w_ShowCursor
//= i32 ClipCursor(ptr) => 1
//= i16 GetKeyState(i32) = w_GetKeyState
//= i64 SetCapture(i64) = w_SetCapture
//= i32 ReleaseCapture() = w_ReleaseCapture
//= i64 GetCapture() = w_GetCapture
//= i64 SetFocus(i64) = w_SetFocus
//= i64 GetFocus() = w_GetFocus
//= i64 GetForegroundWindow|GetActiveWindow() = w_GetForegroundWindow
//= i32 SetForegroundWindow|BringWindowToTop(i64) = w_SetForegroundWindow
//= i64 GetParent(i64) = w_GetParent
//= i64 GetDesktopWindow() => 0
//= i32 IsWindow(i64) = w_IsWindow
//= i32 IsWindowVisible(i64) = w_IsWindowVisible
//= i32 IsIconic(i64) = w_IsIconic
//= i32 IsZoomed(i64) = w_IsZoomed
//= i64 SetTimer(i64, i64, i32, i64) = w_SetTimer
//= i32 KillTimer(i64, i64) = w_KillTimer
//= i32 GetSysColor(i32) = w_GetSysColor
//= i64 GetSysColorBrush(i32) = w_GetSysColorBrush
//= i32 MapVirtualKeyA|MapVirtualKeyW(i32, i32) = w_MapVirtualKeyW
//= i32 GetKeyboardState(ptr) = w_GetKeyboardState
//= i32 SetRect(ptr, i32, i32, i32, i32) = w_SetRect
//= i32 SetRectEmpty(ptr) = w_SetRectEmpty
//= i32 IsRectEmpty(ptr) = w_IsRectEmpty
//= i32 OffsetRect(ptr, i32, i32) = w_OffsetRect
//= i32 InflateRect(ptr, i32, i32) = w_InflateRect
//= i32 CopyRect(ptr, ptr) = w_CopyRect
//= i32 EqualRect(ptr, ptr) = w_EqualRect
//= i32 IntersectRect(ptr, ptr, ptr) = w_IntersectRect
//= i32 UnionRect(ptr, ptr, ptr) = w_UnionRect
//= i32 InvertRect(i64, ptr) = w_InvertRect
//= i32 DrawFocusRect(i64, ptr) => 1
//= i32 DrawIcon(i64, i32, i32, i64) = w_DrawIcon
//= i32 DestroyIcon(i64) = w_DestroyIcon
//= i32 DestroyCursor(i64) => 1
//= i32 AdjustWindowRect(ptr, i32, i32)
//= i32 AdjustWindowRectEx(ptr, i32, i32, i32) = w_AdjustWindowRectEx
extern int w_AdjustWindowRectEx(void *, uint32_t, int, uint32_t);
int x_AdjustWindowRect(void *r, uint32_t style, int menu) { return w_AdjustWindowRectEx(r, style, menu, 0); }

// ---- Classes and windows -------------------------------------------------------

struct wndclass { uint32_t size, style; uint64_t proc; int32_t class_extra, extra; uint64_t instance, icon, cursor, background; const utf16 *menu, *name; uint64_t small_icon; };
extern uint16_t w_RegisterClassExW(const struct wndclass *);

struct class32 { uint32_t style, proc; int32_t class_extra, extra; uint32_t instance, icon, cursor, background, menu, name; };
static const utf16 *resource_name(guest a) { return a < 0x10000 ? (const utf16 *)(uintptr_t)a : bl_widen(H(a)); }
//= i16 RegisterClassA(ptr)
uint16_t x_RegisterClassA(const struct class32 *c) {
    struct wndclass w = {80, c->style, c->proc, c->class_extra, c->extra, c->instance, c->icon, c->cursor, c->background,
        resource_name(c->menu), resource_name(c->name), 0};
    return w_RegisterClassExW(&w);
}
extern uint64_t w_CreateWindowExA(uint32_t, const char *, const char *, uint32_t, int, int, int, int, uint64_t, uint64_t, void *, void *);
//= i64 CreateWindowExA(i32, ptr, ptr, i32, i32, i32, i32, i32, i64, i64, ptr, ptr)
uint64_t x_CreateWindowExA(uint32_t extended, const char *class, const char *name, uint32_t style, int x, int y, int width, int height,
                           uint64_t parent, uint64_t menu, void *instance, void *parameter) {
    return w_CreateWindowExA(extended, class, name, style, x, y, width, height, parent, menu, instance, parameter);
}

extern int64_t w_SetWindowLongPtrW(uint64_t, int, int64_t), w_GetWindowLongPtrW(uint64_t, int);
//= i32 SetWindowLongA(i64, i32, i32)
int x_SetWindowLongA(uint64_t h, int index, int value) { return w_SetWindowLongPtrW(h, index, value); }
//= i32 GetWindowLongA(i64, i32)
int x_GetWindowLongA(uint64_t h, int index) { return w_GetWindowLongPtrW(h, index); }

extern int w_SetPropW(uint64_t, const utf16 *, uint64_t);
extern uint64_t w_GetPropW(uint64_t, const utf16 *), w_RemovePropW(uint64_t, const utf16 *);
// A name, or a number from a table of names.
static const utf16 *property(const void *name) { return (uintptr_t)name < 0x10000 ? name : bl_widen(name); }
static void done_with(const utf16 *name) {
    if ((uintptr_t)name >= 0x10000) guest_free((void *)name);
}
//= i32 SetPropA(i64, ptr, i64)
int x_SetPropA(uint64_t h, const void *name, uint64_t value) {
    const utf16 *w = property(name);
    int r = w_SetPropW(h, w, value);
    done_with(w);
    return r;
}
//= i64 GetPropA(i64, ptr)
uint64_t x_GetPropA(uint64_t h, const void *name) {
    const utf16 *w = property(name);
    uint64_t r = w_GetPropW(h, w);
    done_with(w);
    return r;
}
//= i64 RemovePropA(i64, ptr)
uint64_t x_RemovePropA(uint64_t h, const void *name) {
    const utf16 *w = property(name);
    uint64_t r = w_RemovePropW(h, w);
    done_with(w);
    return r;
}

extern int w_SetWindowTextW(uint64_t, const utf16 *);
//= i32 SetWindowTextA(i64, ptr)
int x_SetWindowTextA(uint64_t h, const char *text) {
    utf16 *w = bl_widen(text ? text : "");
    int r = w_SetWindowTextW(h, w);
    guest_free(w);
    return r;
}

extern int64_t w_DialogBoxParamA(void *, const char *, uint64_t, uint64_t, int64_t);
//= i32 DialogBoxParamA(ptr, ptr, i64, i32, i32)
int x_DialogBoxParamA(void *module, const char *name, uint64_t owner, uint32_t proc, uint32_t parameter) {
    return w_DialogBoxParamA(module, name, owner, proc, parameter);
}

// ---- Messages -------------------------------------------------------------------

struct message { uint64_t window; uint32_t message, pad; uint64_t wparam; int64_t lparam; uint32_t time; int x, y; uint32_t pad2; };
struct message32 { uint32_t window, message, wparam, lparam, time; int x, y; };
extern int w_GetMessageW(struct message *, uint64_t, uint32_t, uint32_t), w_TranslateMessage(const struct message *);
extern int w_PeekMessageW(struct message *, uint64_t, uint32_t, uint32_t, uint32_t);
extern int64_t w_DispatchMessageW(const struct message *), w_SendMessageW(uint64_t, uint32_t, uint64_t, int64_t);
extern int w_PostMessageW(uint64_t, uint32_t, uint64_t, int64_t);
extern int64_t w_DefWindowProcW(uint64_t, uint32_t, uint64_t, int64_t);

static void narrow_message(struct message32 *to, const struct message *m) {
    *to = (struct message32){m->window, m->message, m->wparam, m->lparam, m->time, m->x, m->y};
}
static struct message widen_message(const struct message32 *m) {
    return (struct message){m->window, m->message, 0, m->wparam, (int32_t)m->lparam, m->time, m->x, m->y, 0};
}
//= i32 GetMessageA(ptr, i64, i32, i32)
int x_GetMessageA(struct message32 *to, uint64_t window, uint32_t first, uint32_t last) {
    struct message m = {0};
    int r = w_GetMessageW(&m, window, first, last);
    narrow_message(to, &m);
    return r;
}
//= i32 PeekMessageA(ptr, i64, i32, i32, i32)
int x_PeekMessageA(struct message32 *to, uint64_t window, uint32_t first, uint32_t last, uint32_t how) {
    struct message m = {0};
    int r = w_PeekMessageW(&m, window, first, last, how);
    if (r) narrow_message(to, &m);
    return r;
}
//= i32 TranslateMessage(ptr)
int x_TranslateMessage(const struct message32 *m) {
    struct message w = widen_message(m);
    return w_TranslateMessage(&w);
}
//= i32 DispatchMessageA(ptr)
int x_DispatchMessageA(const struct message32 *m) {
    struct message w = widen_message(m);
    return w_DispatchMessageW(&w);
}
// Messages whose last argument is text.
static bool takes_text(uint32_t m) {
    return m == 0x0c || m == 0x143 || m == 0x14a || m == 0x14c || m == 0x14d || m == 0x158 || m == 0x180 || m == 0x181 || m == 0x18f;
}
//= i32 SendMessageA(i64, i32, i32, i32)
int x_SendMessageA(uint64_t h, uint32_t message, uint32_t wparam, uint32_t lparam) {
    if (takes_text(message) && lparam) {
        utf16 *w = bl_widen(H(lparam));
        int r = w_SendMessageW(h, message, wparam, (int64_t)(uintptr_t)w);
        guest_free(w);
        return r;
    }
    if ((message == 0x0d || message == 0x148 || message == 0x189) && lparam) {
        utf16 w[1024] = {0};
        int r = w_SendMessageW(h, message, message == 0x0d ? 1024 : wparam, (int64_t)(uintptr_t)w);
        char *s = bl_narrow(w);
        int room = message == 0x0d ? (int)wparam : 1024;
        if (room > 0) snprintf(H(lparam), room, "%s", s);
        guest_free(s);
        return r;
    }
    return w_SendMessageW(h, message, wparam, (int32_t)lparam);
}
//= i32 PostMessageA(i64, i32, i32, i32)
int x_PostMessageA(uint64_t h, uint32_t message, uint32_t wparam, uint32_t lparam) { return w_PostMessageW(h, message, wparam, (int32_t)lparam); }
//= i32 DefWindowProcA(i64, i32, i32, i32)
int x_DefWindowProcA(uint64_t h, uint32_t message, uint32_t wparam, uint32_t lparam) {
    // Those with a structure: rectangles are the same, the others are turned
    // into the layout of 64 bits.
    const uint32_t *g = lparam >= 0x10000 ? H(lparam) : NULL;
    if (message == 0x81 && g) {
        struct { uint64_t parameter, instance, menu, parent; int numbers[5]; int32_t style; uint64_t name, class; uint32_t extended; } c = {
            g[0], g[1], g[2], g[3], {g[4], g[5], g[6], g[7], g[8]}, g[8], (uintptr_t)H(g[9]), (uintptr_t)H(g[10]), g[11]};
        return w_DefWindowProcW(h, message, wparam, (int64_t)(uintptr_t)&c);
    }
    if ((message == 0x46 || message == 0x47) && g) {
        struct { uint64_t window, after; int numbers[5]; } p = {g[0], (int32_t)g[1], {g[2], g[3], g[4], g[5], g[6]}};
        return w_DefWindowProcW(h, message, wparam, (int64_t)(uintptr_t)&p);
    }
    if (message == 0x01 || message == 0x4e) return 0;
    // The text of the window, which came from here.
    if ((message == 0x0c || message == 0x0d) && g) return w_DefWindowProcW(h, message, wparam, (int64_t)(uintptr_t)g);
    if ((message == 0x24 || message == 0x83 || message == 0x214 || message == 0x216) && g)
        return w_DefWindowProcW(h, message, wparam, (int64_t)(uintptr_t)g);
    return w_DefWindowProcW(h, message, wparam, (int32_t)lparam);
}

// ---- Painting ------------------------------------------------------------------

struct paint { uint64_t dc; int32_t erase; int area[4]; int32_t unused[10]; };
struct paint32 { uint32_t dc; int32_t erase; int area[4]; int32_t unused[10]; };
extern uint64_t w_BeginPaint(uint64_t, struct paint *);
extern int w_EndPaint(uint64_t, const struct paint *);
//= i64 BeginPaint(i64, ptr)
uint64_t x_BeginPaint(uint64_t h, struct paint32 *to) {
    struct paint p;
    uint64_t dc = w_BeginPaint(h, &p);
    *to = (struct paint32){p.dc, p.erase};
    memcpy(to->area, p.area, 16);
    return dc;
}
//= i32 EndPaint(i64, ptr)
int x_EndPaint(uint64_t h, const struct paint32 *from) {
    struct paint p = {from->dc, from->erase};
    return w_EndPaint(h, &p);
}

// ---- Boxes and text ----------------------------------------------------------------

//= i32 MessageBoxA(ptr, ptr, ptr, i32) blocks
int x_MessageBoxA(void *owner, const char *text, const char *title, int how) { return dialog_message(owner, text, title, how); }
//= i32 MessageBoxW(ptr, wstr, wstr, i32) blocks
int x_MessageBoxW(void *owner, const char *text, const char *title, int how) { return dialog_message(owner, text, title, how); }

//= i32 CharToOemA|OemToCharA(ptr, ptr)
int x_CharToOemA(const char *from, char *to) {
    memmove(to, from, strlen(from) + 1);
    return 1;
}
int x_OemToCharA(const char *from, char *to) { return x_CharToOemA(from, to); }
//= i32 CharToOemBuffA(ptr, ptr, i32)
int x_CharToOemBuffA(const char *from, char *to, uint32_t n) {
    memmove(to, from, n);
    return 1;
}
static int change_case(void *p, int (*to)(int)) {
    // One character, or a string changed in place.
    if ((uintptr_t)p < 0x10000) return to((uintptr_t)p);
    for (uint8_t *c = p; *c; c++) *c = to(*c);
    return bl_guest(p);
}
//= i32 CharUpperA(ptr)
int x_CharUpperA(void *p) { return change_case(p, toupper); }
//= i32 CharLowerA(ptr)
int x_CharLowerA(void *p) { return change_case(p, tolower); }

// ---- The registry ----------------------------------------------------------------

extern int w_RegCloseKey(uint64_t), w_RegOpenKeyExA(uint64_t, const char *, uint32_t, uint32_t, uint64_t *);
extern int w_RegCreateKeyExA(uint64_t, const char *, uint32_t, const char *, uint32_t, uint32_t, void *, uint64_t *, uint32_t *);
//= i32 RegCloseKey(i64) = w_RegCloseKey
//= i32 RegSetValueExA(i64, ptr, i32, i32, ptr, i32) = w_RegSetValueExA
//= i32 RegQueryValueExA(i64, ptr, ptr, ptr, ptr, ptr) = w_RegQueryValueExA
//= i32 RegOpenKeyExA(i64, ptr, i32, i32, ptr)
int x_RegOpenKeyExA(uint64_t key, const char *sub, uint32_t options, uint32_t access, uint32_t *to) {
    uint64_t h = 0;
    int r = w_RegOpenKeyExA(key, sub, options, access, &h);
    *to = h;
    return r;
}
//= i32 RegOpenKeyA(i64, ptr, ptr)
int x_RegOpenKeyA(uint64_t key, const char *sub, uint32_t *to) { return x_RegOpenKeyExA(key, sub, 0, 0, to); }
//= i32 RegCreateKeyExA(i64, ptr, i32, ptr, i32, i32, ptr, ptr, ptr)
int x_RegCreateKeyExA(uint64_t key, const char *sub, uint32_t reserved, const char *class, uint32_t options, uint32_t access,
                      void *security, uint32_t *to, uint32_t *what) {
    uint64_t h = 0;
    int r = w_RegCreateKeyExA(key, sub, reserved, class, options, access, NULL, &h, what);
    *to = h;
    return r;
}

// ---- The shell ----------------------------------------------------------------

// A list of identifiers is here the path of the folder.
//= i32 SHGetSpecialFolderLocation(i64, i32, ptr)
int x_SHGetSpecialFolderLocation(uint64_t window, int which, uint32_t *to) {
    const char *home = getenv("HOME");
    char path[1100];
    which &= 0xff;
    const char *below = which == 0x05 ? "Documents" : which == 0x10 || which == 0 ? "Desktop" : which == 0x28 ? "" : "Library/Application Support";
    snprintf(path, sizeof path, "%s%s%s", home ? home : "/tmp", *below ? "/" : "", below);
    char *w = bl_windows_path(path);
    *to = bl_guest(w);
    return 0;
}
//= i32 SHGetPathFromIDListA(ptr, ptr)
int x_SHGetPathFromIDListA(const char *list, char *to) {
    if (!list) return 0;
    snprintf(to, 260, "%s", list);
    return 1;
}
//= i32 SHGetPathFromIDListW(ptr, ptr)
int x_SHGetPathFromIDListW(const char *list, utf16 *to) {
    if (!list) return 0;
    utf16 *w = bl_widen(list);
    size_t i = 0;
    for (; w[i] && i < 259; i++) to[i] = w[i];
    to[i] = 0;
    guest_free(w);
    return 1;
}
