// user32, gdi32, shell32 and advapi32 for 32-bit programs. What has no
// structure with pointers in it goes to the functions that 64-bit programs use;
// here the others are turned into theirs and back.
#include <pthread.h>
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
//= i32 ClipCursor(ptr) = w_ClipCursor
//= i32 GetClipCursor(ptr) = w_GetClipCursor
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
extern int bl_thread_message(uint32_t *, uint32_t *, uint32_t *, int, int);
// A thread without windows is given what was posted to it itself.
static int thread_message(struct message32 *to, int wait, int remove) {
    uint32_t message, wparam, lparam;
    int r = bl_thread_message(&message, &wparam, &lparam, wait, remove);
    if (r != 1) return r;
    memset(to, 0, sizeof *to);
    struct message m = {0};
    m.message = message, m.wparam = wparam, m.lparam = (int32_t)lparam;
    narrow_message(to, &m);
    return 1;
}
// Only the first thread has windows, and only it may talk to AppKit.
int x_GetMessageA(struct message32 *to, uint64_t window, uint32_t first, uint32_t last) {
    if (!pthread_main_np()) return thread_message(to, 1, 1) == 1 && to->message != 0x12;
    struct message m = {0};
    int r = w_GetMessageW(&m, window, first, last);
    narrow_message(to, &m);
    return r;
}
//= i32 PeekMessageA(ptr, i64, i32, i32, i32)
int x_PeekMessageA(struct message32 *to, uint64_t window, uint32_t first, uint32_t last, uint32_t how) {
    if (!pthread_main_np()) return thread_message(to, 0, how & 1) == 1;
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
    return m == 0x0c || m == 0xc2 || m == 0x18c || m == 0x1a2 || m == 0x143 || m == 0x14a || m == 0x14c || m == 0x14d || m == 0x158 || m == 0x180 || m == 0x181 || m == 0x18f;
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

// ---- More of windows and dialogs ---------------------------------------------

//= void InitCommonControls() => 0
//= i64 GetWindow(i64, i32) = w_GetWindow
//= i32 SetMenu(i64, i64) = w_SetMenu
//= i32 MapWindowPoints(i64, i64, ptr, i32) = w_MapWindowPoints
//= i32 LoadStringA(ptr, i32, ptr, i32) = w_LoadStringA
//= ptr FindResourceA(ptr, ptr, ptr) = w_FindResourceA
//= i32 WaitForInputIdle(i64, i32) => 0

extern uint64_t w_LoadImageA(void *, const char *, uint32_t, int, int, uint32_t);
//= i64 LoadBitmapA(ptr, ptr)
uint64_t x_LoadBitmapA(void *module, const char *name) { return w_LoadImageA(module, name, 0, 0, 0, 0); }

struct class32_ex { uint32_t size, style, proc; int32_t class_extra, extra; uint32_t instance, icon, cursor, background, menu, name, small_icon; };
//= i16 RegisterClassExA(ptr)
uint16_t x_RegisterClassExA(const struct class32_ex *c) {
    struct wndclass w = {80, c->style, c->proc, c->class_extra, c->extra, c->instance, c->icon, c->cursor, c->background,
        resource_name(c->menu), resource_name(c->name), c->small_icon};
    return w_RegisterClassExW(&w);
}

// Copy text of the program's to its own encoding, cut to fit; the length.
static int give_narrow(const utf16 *from, char *to, int room) {
    if (room < 1) return 0;
    char *s = bl_narrow(from);
    int n = snprintf(to, room, "%s", s);
    guest_free(s);
    return n < room ? n : room - 1;
}
extern int w_GetWindowTextW(uint64_t, utf16 *, int), w_GetClassNameW(uint64_t, utf16 *, int);
//= i32 GetWindowTextA(i64, ptr, i32)
int x_GetWindowTextA(uint64_t h, char *to, int room) {
    utf16 w[1024] = {0};
    w_GetWindowTextW(h, w, 1024);
    return give_narrow(w, to, room);
}
//= i32 GetClassNameA(i64, ptr, i32)
int x_GetClassNameA(uint64_t h, char *to, int room) {
    utf16 w[256] = {0};
    w_GetClassNameW(h, w, 256);
    return give_narrow(w, to, room);
}
extern uint64_t w_GetDlgItem(uint64_t, int);
//= i32 SetDlgItemTextA(i64, i32, ptr)
int x_SetDlgItemTextA(uint64_t dialog, int id, const char *text) {
    uint64_t h = w_GetDlgItem(dialog, id);
    return h ? x_SetWindowTextA(h, text) : 0;
}
//= i32 GetDlgItemTextA(i64, i32, ptr, i32)
int x_GetDlgItemTextA(uint64_t dialog, int id, char *to, int room) {
    if (room > 0) *to = 0;
    uint64_t h = w_GetDlgItem(dialog, id);
    return h ? x_GetWindowTextA(h, to, room) : 0;
}
//= i32 SendDlgItemMessageA(i64, i32, i32, i32, i32)
int x_SendDlgItemMessageA(uint64_t dialog, int id, uint32_t message, uint32_t wparam, uint32_t lparam) {
    uint64_t h = w_GetDlgItem(dialog, id);
    return h ? x_SendMessageA(h, message, wparam, lparam) : 0;
}
extern uint64_t w_FindWindowExW(uint64_t, uint64_t, const utf16 *, const utf16 *);
//= i64 FindWindowExA(i64, i64, ptr, ptr)
uint64_t x_FindWindowExA(uint64_t parent, uint64_t after, const void *class, const void *title) {
    const utf16 *c = class ? property(class) : NULL, *t = title ? property(title) : NULL;
    uint64_t h = w_FindWindowExW(parent, after, c, t);
    done_with(c);
    done_with(t);
    return h;
}
//= i32 OemToCharBuffA(ptr, ptr, i32)
int x_OemToCharBuffA(const char *from, char *to, uint32_t n) { return x_CharToOemBuffA(from, to, n); }

// ---- wsprintf -----------------------------------------------------------------

// As on Windows, at most 1024 bytes.
extern int bl_format(char *, size_t, const char *, const uint32_t *) __asm("_bl32.format");
static int format(char *to, const char *f, const uint32_t *slots) {
    int n = bl_format(to, 1024, f, slots);
    if (n > 1023) to[n = 1023] = 0;
    return n;
}
//= i32 wsprintfA(ptr, ptr, va)
int x_wsprintfA(char *to, const char *f, const uint32_t *slots) { return format(to, f, slots); }
//= i32 wvsprintfA(ptr, ptr, ptr)
int x_wvsprintfA(char *to, const char *f, const uint32_t *slots) { return format(to, f, slots); }

// ---- What is the same for 64 bits, and more of it ----------------------------

//= i32 GetClassNameW(i64, ptr, i32) = w_GetClassNameW
//= i64 CallWindowProcA|CallWindowProcW(i32, i64, i32, i32, i32) = x_CallWindowProc
//= i32 IsWindowEnabled(i64) = w_IsWindowEnabled
//= i32 GetWindowPlacement(i64, ptr) = w_GetWindowPlacement
//= i32 SetWindowPlacement(i64, ptr) = w_SetWindowPlacement
//= i64 GetAncestor(i64, i32) = w_GetAncestor
//= i32 SetWindowTextW(i64, ptr) = w_SetWindowTextW
//= i32 GetWindowTextW(i64, ptr, i32) = w_GetWindowTextW
//= i32 GetWindowTextLengthW|GetWindowTextLengthA(i64) = w_GetWindowTextLengthW
//= i32 SetPropW(i64, ptr, i32) = x_SetPropW
//= i64 GetPropW(i64, ptr) = w_GetPropW
//= i64 RemovePropW(i64, ptr) = w_RemovePropW
//= i32 PostMessageW(i64, i32, i32, i32) = x_PostMessageA
//= i32 RegisterWindowMessageW|RegisterClipboardFormatW(ptr) = w_RegisterWindowMessageW
//= i64 LoadCursorW(ptr, ptr) = w_LoadCursorW
//= i64 LoadIconW(ptr, ptr) = w_LoadIconW
//= i64 LoadImageW(ptr, ptr, i32, i32, i32, i32) = w_LoadImageW
//= i64 LoadImageA(ptr, ptr, i32, i32, i32, i32) = w_LoadImageA
//= i64 CreatePopupMenu|CreateMenu() = w_CreatePopupMenu
//= i32 DestroyMenu(i64) = w_DestroyMenu
//= i32 AppendMenuW(i64, i32, i64, ptr) = w_AppendMenuW
//= i32 InsertMenuW(i64, i32, i32, i64, ptr) = w_InsertMenuW
//= i32 GetMenuItemCount(i64) = w_GetMenuItemCount
//= i32 GetMenuItemID(i64, i32) = w_GetMenuItemID
//= i32 GetMenuState(i64, i32, i32) = w_GetMenuState
//= i32 CheckMenuItem(i64, i32, i32) = w_CheckMenuItem
//= i32 EnableMenuItem(i64, i32, i32) = w_EnableMenuItem
//= i32 CheckMenuRadioItem(i64, i32, i32, i32, i32) = w_CheckMenuRadioItem
//= i64 GetSubMenu(i64, i32) = w_GetSubMenu
//= i64 GetMenu(i64) = w_GetMenu
//= i32 DrawMenuBar(i64) = w_DrawMenuBar
//= i32 RemoveMenu|DeleteMenu(i64, i32, i32) = w_RemoveMenu
//= i32 SetMenuDefaultItem(i64, i32, i32) => 1
//= i64 GetSystemMenu(i64, i32) => 0
//= i32 TrackPopupMenuEx(i64, i32, i32, i32, i64, ptr) = w_TrackPopupMenuEx
//= i32 TrackPopupMenu(i64, i32, i32, i32, i32, i64, ptr) = w_TrackPopupMenu
//= i32 OpenClipboard(i64) => 1
//= i32 CloseClipboard() => 1
//= i32 EmptyClipboard() = w_EmptyClipboard
//= i64 GetClipboardData(i32) = w_GetClipboardData
//= i32 IsClipboardFormatAvailable(i32) = w_IsClipboardFormatAvailable
//= i32 GetSystemMetricsForDpi(i32, i32) = w_GetSystemMetricsForDpi
//= i32 SystemParametersInfoA|SystemParametersInfoW(i32, i32, ptr, i32) = w_SystemParametersInfoW
//= i32 GetDpiForSystem() = w_GetDpi
//= i32 GetDpiForWindow(i64) = w_GetDpiForWindow
//= i32 SetProcessDPIAware() => 1
//= i64 MonitorFromWindow(i64, i32) => 1
//= i64 MonitorFromRect(ptr, i32) => 1
//= i64 MonitorFromPoint(i32, i32, i32) => 1
//= i32 GetMonitorInfoA|GetMonitorInfoW(i64, ptr) = w_GetMonitorInfoW
//= i32 PtInRect(ptr, i32, i32) = x_PtInRect
//= i64 WindowFromPoint(i32, i32) => 0
//= i64 CopyIcon(i64) = w_CopyIcon
//= i64 CopyImage(i64, i32, i32, i32, i32) = w_CopyImage
//= i32 GetIconInfo(i64, ptr) => 0
//= i32 DrawIconEx(i64, i32, i32, i64, i32, i32, i32, i64, i32) = w_DrawIconEx
//= i64 SetWindowsHookExA|SetWindowsHookExW(i32, i32, ptr, i32) => 1
//= i32 UnhookWindowsHookEx(i64) => 1
//= i64 CallNextHookEx(i64, i32, i32, i32) => 0
//= i64 FindWindowW(ptr, ptr) = w_FindWindowW
//= i64 FindWindowExW(i64, i64, ptr, ptr) = w_FindWindowExW
//= i32 EnumWindows(i32, i32) = x_EnumWindows
//= i64 GetShellWindow() => 0
//= i32 IsChild(i64, i64) = w_IsChild
//= i64 SetActiveWindow(i64) = w_SetActiveWindow
//= i32 GetWindowThreadProcessId(i64, ptr) = w_GetWindowThreadProcessId
//= i64 BeginDeferWindowPos(i32) => 1
//= i64 DeferWindowPos(i64, i64, i64, i32, i32, i32, i32, i32) = w_DeferWindowPos
//= i32 EndDeferWindowPos(i64) => 1
//= i32 SetWindowRgn(i64, i64, i32) => 1
//= i32 ScrollWindow(i64, i32, i32, ptr, ptr) = w_ScrollWindow
//= i32 ScrollWindowEx(i64, i32, i32, ptr, ptr, i64, ptr, i32) = w_ScrollWindowEx
//= i32 SetScrollInfo(i64, i32, ptr, i32) = w_SetScrollInfo
//= i32 GetScrollInfo(i64, i32, ptr) = w_GetScrollInfo
//= i32 SetScrollPos(i64, i32, i32, i32) = w_SetScrollPos
//= i32 GetScrollPos(i64, i32) = w_GetScrollPos
//= i32 SetScrollRange(i64, i32, i32, i32, i32) = w_SetScrollRange
//= i32 ShowScrollBar(i64, i32, i32) => 1
//= i32 CreateCaret(i64, i64, i32, i32) => 1
//= i32 DestroyCaret() => 1
//= i32 ShowCaret|HideCaret(i64) => 1
//= i32 SetCaretPos(i32, i32) => 1
//= i64 GetKeyboardLayout(i32) => 67699721
//= i32 SendInput(i32, ptr, i32) => 0
//= i64 GetMessageExtraInfo() => 0
//= i32 SetProcessDefaultLayout(i32) => 1
//= i32 WinHelpA|WinHelpW(i64, ptr, i32, i32) => 0
//= i32 DrawEdge(i64, ptr, i32, i32) => 1
//= i32 DrawFrameControl(i64, ptr, i32, i32) => 1
//= i32 FlashWindow(i64, i32) => 0
//= i32 GetDoubleClickTime() => 500
//= i32 GetCaretBlinkTime() => 530
// DEVMODE names the size at 108, or at 172 where its names are of two bytes a
// letter. None restores the screen; 2 only asks whether it could be done.
extern int w_SetDisplayMode(int, int);
static int change_mode(const uint8_t *mode, uint32_t flags, int at) {
    uint32_t size[2] = {0, 0}, fields = 0;
    if (mode) {
        memcpy(&fields, mode + at - 68, 4);
        memcpy(size, mode + at, 8);
        if (!(fields & 0x180000)) return 0;
        if (size[0] < 320 || size[1] < 200 || size[0] > 8192 || size[1] > 8192) return -2;
    }
    return flags & 2 ? 0 : w_SetDisplayMode(size[0], size[1]);
}
//= i32 ChangeDisplaySettingsA(ptr, i32)
int x_ChangeDisplaySettingsA(const uint8_t *mode, uint32_t flags) { return change_mode(mode, flags, 108); }
//= i32 ChangeDisplaySettingsW(ptr, i32)
int x_ChangeDisplaySettingsW(const uint8_t *mode, uint32_t flags) { return change_mode(mode, flags, 172); }
//= i32 ChangeDisplaySettingsExA(ptr, ptr, i64, i32, ptr)
int x_ChangeDisplaySettingsExA(const char *device, const uint8_t *mode, uint64_t window, uint32_t flags, void *parameter) {
    return change_mode(mode, flags, 108);
}
//= i32 ChangeDisplaySettingsExW(ptr, ptr, i64, i32, ptr)
int x_ChangeDisplaySettingsExW(const void *device, const uint8_t *mode, uint64_t window, uint32_t flags, void *parameter) {
    return change_mode(mode, flags, 172);
}
//= i32 LockWindowUpdate(i64) => 1
//= i32 MessageBeep(i32) = x_MessageBeep
//= i64 DialogBoxParamW(ptr, ptr, i64, i32, i32) = x_DialogBoxParamW
//= i64 DialogBoxIndirectParamA|DialogBoxIndirectParamW(ptr, ptr, i64, i32, i32) = x_DialogBoxIndirectParam
//= i64 CreateDialogParamA(ptr, ptr, i64, i32, i32) = x_CreateDialogParamA
//= i64 CreateDialogParamW(ptr, ptr, i64, i32, i32) = x_CreateDialogParamW
//= i64 CreateDialogIndirectParamA|CreateDialogIndirectParamW(ptr, ptr, i64, i32, i32) = x_CreateDialogIndirectParam
//= i32 GetDlgCtrlID(i64) = w_GetDlgCtrlID
//= i64 GetNextDlgTabItem(i64, i64, i32) = w_GetNextDlgTabItem
//= i64 GetNextDlgGroupItem(i64, i64, i32) = w_GetNextDlgTabItem
//= i32 SetDlgItemTextW(i64, i32, ptr) = w_SetDlgItemTextW
//= i32 GetDlgItemTextW(i64, i32, ptr, i32) = w_GetDlgItemTextW
//= i32 SetDlgItemInt(i64, i32, i32, i32) = w_SetDlgItemInt
//= i32 GetDlgItemInt(i64, i32, ptr, i32) = w_GetDlgItemInt
//= i32 CheckRadioButton(i64, i32, i32, i32) = w_CheckRadioButton
//= i32 MapDialogRect(i64, ptr) = w_MapDialogRect
//= i64 LoadMenuW(ptr, ptr) = w_LoadMenuW
//= i64 LoadMenuA(ptr, ptr) = w_LoadMenuA
//= i64 LoadAcceleratorsW(ptr, ptr) = x_LoadAcceleratorsW
//= i64 LoadAcceleratorsA(ptr, ptr) = x_LoadAcceleratorsA
//= i32 DestroyAcceleratorTable(i64) => 1
//= ptr LoadResource(ptr, ptr) = w_LoadResource
//= ptr LockResource(ptr) = w_LockResource
//= i32 SizeofResource(ptr, ptr) = w_SizeofResource
//= i32 FreeResource(ptr) => 0
//= ptr FindResourceW(ptr, ptr, ptr) = w_FindResourceW
//= ptr FindResourceExW(ptr, ptr, ptr, i16) = w_FindResourceExW
//= i32 LoadStringW(ptr, i32, ptr, i32) = x_LoadStringW
//= i32 RegFlushKey(i64) => 0
//= i32 RegQueryValueExW(i64, ptr, ptr, ptr, ptr, ptr) = w_RegQueryValueExW
//= i32 RegSetValueExW(i64, ptr, i32, i32, ptr, i32) = w_RegSetValueExW
//= i32 RegGetValueW(i64, ptr, ptr, i32, ptr, ptr, ptr) = w_RegGetValueW
//= i32 RegDeleteValueW(i64, ptr) = w_RegDeleteValueW
//= i32 RegDeleteKeyW(i64, ptr) = w_RegDeleteKeyW
//= i32 RegEnumKeyExW(i64, i32, ptr, ptr, ptr, ptr, ptr, ptr) = w_RegEnumKeyExW
//= i32 RegEnumKeyExA(i64, i32, ptr, ptr, ptr, ptr, ptr, ptr) = w_RegEnumKeyExA
//= i32 RegEnumValueW(i64, i32, ptr, ptr, ptr, ptr, ptr, ptr) = w_RegEnumValueW
//= i32 RegQueryInfoKeyW(i64, ptr, ptr, ptr, ptr, ptr, ptr, ptr, ptr, ptr, ptr, ptr) = w_RegQueryInfoKeyW
//= i32 SHDeleteKeyW(i64, ptr) = w_SHDeleteKeyW
//= i32 RegOpenKeyExW(i64, ptr, i32, i32, ptr) = x_RegOpenKeyExW
//= i32 RegOpenKeyW(i64, ptr, ptr) = x_RegOpenKeyW
//= i32 RegCreateKeyExW(i64, ptr, i32, ptr, i32, i32, ptr, ptr, ptr) = x_RegCreateKeyExW
//= i32 RegCreateKeyW(i64, ptr, ptr) = x_RegCreateKeyW
//= i32 InitCommonControlsEx(ptr) => 1
//= i32 ImageList_Draw(ptr, i32, i64, i32, i32, i32) => 0
//= i32 ImageList_GetIconSize(ptr, ptr, ptr) => 0
//= i32 ImageList_Destroy(ptr) => 1
//= i32 ImageList_ReplaceIcon(ptr, i32, i64) => 0
//= i32 ImageList_Add(ptr, i64, i64) => 0
//= i32 ImageList_AddMasked(ptr, i64, i32) => 0
//= i32 ImageList_GetImageCount(ptr) => 0
//= i32 ImageList_Create(i32, i32, i32, i32, i32) => 1
//= i32 ImageList_LoadImageA|ImageList_LoadImageW(ptr, ptr, i32, i32, i32, i32, i32) => 1
//= i64 CreateStatusWindowW(i32, ptr, i64, i32) = w_CreateStatusWindowW

int x_PtInRect(const int *r, int x, int y) { return x >= r[0] && x < r[2] && y >= r[1] && y < r[3]; }
extern int64_t w_CallWindowProcW(uint64_t, uint64_t, uint32_t, uint64_t, int64_t);
uint64_t x_CallWindowProc(uint32_t proc, uint64_t h, uint32_t message, uint32_t wparam, uint32_t lparam) {
    return w_CallWindowProcW(proc, h, message, wparam, lparam >= 0x10000 ? (int64_t)(uintptr_t)H(lparam) : (int32_t)lparam);
}
int x_SetPropW(uint64_t h, const utf16 *name, uint32_t value) { return w_SetPropW(h, name, value); }
extern int w_EnumWindows(uint64_t, int64_t);
int x_EnumWindows(uint32_t f, uint32_t parameter) { return w_EnumWindows(f, parameter); }
extern int dialogs_beep(int) __asm("_dialogs.beep");
int x_MessageBeep(uint32_t type) { return dialogs_beep(type); }

// A window procedure is an address of the program's, and stays one.
extern int64_t w_DialogBoxParamW(void *, const utf16 *, uint64_t, uint64_t, int64_t);
extern int64_t w_DialogBoxIndirectParamW(void *, const void *, uint64_t, uint64_t, int64_t);
extern uint64_t w_CreateDialogParamA(void *, const char *, uint64_t, uint64_t, int64_t);
extern uint64_t w_CreateDialogParamW(void *, const utf16 *, uint64_t, uint64_t, int64_t);
extern uint64_t w_CreateDialogIndirectParamW(void *, const void *, uint64_t, uint64_t, int64_t);
int64_t x_DialogBoxParamW(void *m, const utf16 *name, uint64_t owner, uint32_t proc, uint32_t p) { return w_DialogBoxParamW(m, name, owner, proc, p); }
int64_t x_DialogBoxIndirectParam(void *m, const void *t, uint64_t owner, uint32_t proc, uint32_t p) { return w_DialogBoxIndirectParamW(m, t, owner, proc, p); }
uint64_t x_CreateDialogParamA(void *m, const char *name, uint64_t owner, uint32_t proc, uint32_t p) { return w_CreateDialogParamA(m, name, owner, proc, p); }
uint64_t x_CreateDialogParamW(void *m, const utf16 *name, uint64_t owner, uint32_t proc, uint32_t p) { return w_CreateDialogParamW(m, name, owner, proc, p); }
uint64_t x_CreateDialogIndirectParam(void *m, const void *t, uint64_t owner, uint32_t proc, uint32_t p) { return w_CreateDialogIndirectParamW(m, t, owner, proc, p); }

// An accelerator table is in the program's image, where the program can have it.
extern const void *w_LoadAcceleratorsW(void *, const utf16 *), *w_LoadAcceleratorsA(void *, const char *);
uint64_t x_LoadAcceleratorsW(void *m, const utf16 *name) {
    const void *t = w_LoadAcceleratorsW(m, name);
    return t ? bl_guest(t) : 0;
}
uint64_t x_LoadAcceleratorsA(void *m, const char *name) {
    const void *t = w_LoadAcceleratorsA(m, name);
    return t ? bl_guest(t) : 0;
}
extern int w_TranslateAcceleratorW(uint64_t, const void *, const void *), w_IsDialogMessageW(uint64_t, void *);
//= i32 TranslateAcceleratorA|TranslateAcceleratorW(i64, ptr, ptr)
int x_TranslateAcceleratorA(uint64_t h, const void *table, const struct message32 *m) {
    struct message w = widen_message(m);
    return w_TranslateAcceleratorW(h, table, &w);
}
int x_TranslateAcceleratorW(uint64_t h, const void *table, const struct message32 *m) { return x_TranslateAcceleratorA(h, table, m); }
//= i32 IsDialogMessageA|IsDialogMessageW(i64, ptr)
int x_IsDialogMessageA(uint64_t h, const struct message32 *m) {
    struct message w = widen_message(m);
    return w_IsDialogMessageW(h, &w);
}
int x_IsDialogMessageW(uint64_t h, const struct message32 *m) { return x_IsDialogMessageA(h, m); }

extern uint32_t w_RegisterWindowMessageW(const utf16 *);
// The same conversions for the wide forms; only text in messages differs.
//= i32 GetMessageW(ptr, i64, i32, i32) = x_GetMessageA
//= i32 PeekMessageW(ptr, i64, i32, i32, i32) = x_PeekMessageA
//= i32 DispatchMessageW(ptr) = x_DispatchMessageA
//= i32 SendMessageW(i64, i32, i32, i32)
int x_SendMessageW(uint64_t h, uint32_t message, uint32_t wparam, uint32_t lparam) {
    return w_SendMessageW(h, message, wparam, lparam >= 0x10000 ? (int64_t)(uintptr_t)H(lparam) : (int32_t)lparam);
}
//= i32 DefWindowProcW(i64, i32, i32, i32) = x_DefWindowProcA
//= i32 GetWindowLongW(i64, i32) = x_GetWindowLongA
//= i32 SetWindowLongW(i64, i32, i32) = x_SetWindowLongA
//= i64 CreateWindowExW(i32, ptr, ptr, i32, i32, i32, i32, i32, i64, i64, ptr, ptr) = w_CreateWindowExW
//= i16 RegisterClassW(ptr)
uint16_t x_RegisterClassW(const struct class32 *c) {
    struct wndclass w = {80, c->style, c->proc, c->class_extra, c->extra, c->instance, c->icon, c->cursor, c->background,
        c->menu < 0x10000 ? (const utf16 *)(uintptr_t)c->menu : H(c->menu), H(c->name), 0};
    return w_RegisterClassExW(&w);
}
//= i16 RegisterClassExW(ptr)
uint16_t x_RegisterClassExW(const struct class32_ex *c) {
    struct wndclass w = {80, c->style, c->proc, c->class_extra, c->extra, c->instance, c->icon, c->cursor, c->background,
        c->menu < 0x10000 ? (const utf16 *)(uintptr_t)c->menu : H(c->menu), H(c->name), c->small_icon};
    return w_RegisterClassExW(&w);
}
//= i32 UnregisterClassA|UnregisterClassW(ptr, ptr) => 1
//= i32 RegisterWindowMessageA|RegisterClipboardFormatA(ptr)
int x_RegisterWindowMessageA(const char *name) {
    utf16 *w = bl_widen(name);
    int r = w_RegisterWindowMessageW(w);
    guest_free(w);
    return r;
}
int x_RegisterClipboardFormatA(const char *name) { return x_RegisterWindowMessageA(name); }
//= i64 FindWindowA(ptr, ptr)
uint64_t x_FindWindowA(const void *class, const void *title) { return x_FindWindowExA(0, 0, class, title); }
//= i32 AppendMenuA(i64, i32, i32, i32)
extern int w_AppendMenuW(uint64_t, uint32_t, uint64_t, const utf16 *);
int x_AppendMenuA(uint64_t menu, uint32_t flags, uint32_t id, uint32_t text) {
    // Bitmaps and owner-drawn items have no text.
    utf16 *w = !(flags & 0x904) && text >= 0x10000 ? bl_widen(H(text)) : NULL;
    int r = w_AppendMenuW(menu, flags, id, w);
    guest_free(w);
    return r;
}
//= i32 InsertMenuA(i64, i32, i32, i32, i32)
extern int w_InsertMenuW(uint64_t, uint32_t, uint32_t, uint64_t, const utf16 *);
int x_InsertMenuA(uint64_t menu, uint32_t before, uint32_t flags, uint32_t id, uint32_t text) {
    utf16 *w = !(flags & 0x904) && text >= 0x10000 ? bl_widen(H(text)) : NULL;
    int r = w_InsertMenuW(menu, before, flags, id, w);
    guest_free(w);
    return r;
}
extern uint64_t w_SetClipboardData(uint32_t, uint64_t);
//= i64 SetClipboardData(i32, i32)
uint64_t x_SetClipboardData(uint32_t format, uint32_t memory) { return w_SetClipboardData(format, memory ? (uint64_t)H(memory) : 0) ? memory : 0; }
extern int w_LoadStringW(void *, uint32_t, utf16 *, int);
int x_LoadStringW(void *module, uint32_t id, utf16 *to, int room) {
    if (room) return w_LoadStringW(module, id, to, room);
    // Without room, the address of the resource is what is wanted.
    const utf16 *at = NULL;
    int n = w_LoadStringW(module, id, (utf16 *)&at, 0);
    if (n) *(uint32_t *)to = bl_guest(at);
    return n;
}
// The names that keys have, by their scan codes.
//= i32 GetKeyNameTextA(i32, ptr, i32)
int x_GetKeyNameTextA(uint32_t lparam, char *to, int room) {
    static const char *const keys[] = {"", "Esc", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "-", "=", "Backspace", "Tab", "Q", "W", "E",
        "R", "T", "Y", "U", "I", "O", "P", "[", "]", "Enter", "Ctrl", "A", "S", "D", "F", "G", "H", "J", "K", "L", ";", "'", "`", "Shift", "\\",
        "Z", "X", "C", "V", "B", "N", "M", ",", ".", "/", "Right Shift", "Num *", "Alt", "Space", "Caps Lock", "F1", "F2", "F3", "F4", "F5",
        "F6", "F7", "F8", "F9", "F10", "Pause", "Scroll Lock", "Num 7", "Num 8", "Num 9", "Num -", "Num 4", "Num 5", "Num 6", "Num +",
        "Num 1", "Num 2", "Num 3", "Num 0", "Num Del", "", "", "", "F11", "F12"};
    uint32_t scan = lparam >> 16 & 0xff;
    const char *name = scan < sizeof keys / sizeof *keys ? keys[scan] : "";
    if (lparam >> 24 & 1) {
        static const struct { uint32_t scan; const char *name; } extended[] = {{0x1c, "Num Enter"}, {0x1d, "Right Ctrl"}, {0x35, "Num /"},
            {0x38, "Right Alt"}, {0x47, "Home"}, {0x48, "Up"}, {0x49, "Page Up"}, {0x4b, "Left"}, {0x4d, "Right"}, {0x4f, "End"},
            {0x50, "Down"}, {0x51, "Page Down"}, {0x52, "Insert"}, {0x53, "Delete"}};
        for (size_t i = 0; i < sizeof extended / sizeof *extended; i++)
            if (extended[i].scan == scan) name = extended[i].name;
    }
    if (room < 1) return 0;
    int n = snprintf(to, room, "%s", name);
    return n < room ? n : room - 1;
}

// ---- More of the registry -----------------------------------------------------

extern int w_RegOpenKeyExW(uint64_t, const utf16 *, uint32_t, uint32_t, uint64_t *);
extern int w_RegCreateKeyExW(uint64_t, const utf16 *, uint32_t, const utf16 *, uint32_t, uint32_t, void *, uint64_t *, uint32_t *);
int x_RegOpenKeyExW(uint64_t key, const utf16 *sub, uint32_t options, uint32_t access, uint32_t *to) {
    uint64_t h = 0;
    int r = w_RegOpenKeyExW(key, sub, options, access, &h);
    *to = h;
    return r;
}
int x_RegOpenKeyW(uint64_t key, const utf16 *sub, uint32_t *to) { return x_RegOpenKeyExW(key, sub, 0, 0, to); }
int x_RegCreateKeyExW(uint64_t key, const utf16 *sub, uint32_t reserved, const utf16 *class, uint32_t options, uint32_t access,
                      void *security, uint32_t *to, uint32_t *what) {
    uint64_t h = 0;
    int r = w_RegCreateKeyExW(key, sub, reserved, class, options, access, NULL, &h, what);
    *to = h;
    return r;
}
int x_RegCreateKeyW(uint64_t key, const utf16 *sub, uint32_t *to) { return x_RegCreateKeyExW(key, sub, 0, 0, 0, 0, 0, to, 0); }
//= i32 RegCreateKeyA(i64, ptr, ptr)
int x_RegCreateKeyA(uint64_t key, const char *sub, uint32_t *to) { return x_RegCreateKeyExA(key, sub, 0, 0, 0, 0, 0, to, 0); }
extern int w_RegQueryValueExA(uint64_t, const char *, uint32_t *, uint32_t *, void *, uint32_t *);
extern int w_RegSetValueExA(uint64_t, const char *, uint32_t, uint32_t, const void *, uint32_t);
// The unnamed value of a key below this one.
//= i32 RegQueryValueA(i64, ptr, ptr, ptr)
int x_RegQueryValueA(uint64_t key, const char *sub, void *to, uint32_t *size) {
    uint64_t h = key;
    int r = sub && *sub ? w_RegOpenKeyExA(key, sub, 0, 0, &h) : 0;
    if (r) return r;
    r = w_RegQueryValueExA(h, NULL, NULL, NULL, to, size);
    if (sub && *sub) w_RegCloseKey(h);
    return r;
}
//= i32 RegSetValueA(i64, ptr, i32, ptr, i32)
int x_RegSetValueA(uint64_t key, const char *sub, uint32_t type, const char *value, uint32_t size) {
    uint64_t h = key;
    int r = sub && *sub ? w_RegCreateKeyExA(key, sub, 0, NULL, 0, 0, NULL, &h, NULL) : 0;
    if (r) return r;
    r = w_RegSetValueExA(h, NULL, 0, 1, value, strlen(value) + 1);
    if (sub && *sub) w_RegCloseKey(h);
    return r;
}
//= i32 RegDeleteValueA|RegDeleteKeyA(i64, ptr)
extern int w_RegDeleteValueW(uint64_t, const utf16 *), w_RegDeleteKeyW(uint64_t, const utf16 *);
static int with_wide(uint64_t key, const char *name, int (*f)(uint64_t, const utf16 *)) {
    utf16 *w = name ? bl_widen(name) : NULL;
    int r = f(key, w);
    guest_free(w);
    return r;
}
int x_RegDeleteValueA(uint64_t key, const char *name) { return with_wide(key, name, w_RegDeleteValueW); }
int x_RegDeleteKeyA(uint64_t key, const char *name) { return with_wide(key, name, w_RegDeleteKeyW); }
//= i32 GetUserNameA(ptr, ptr)
int x_GetUserNameA(char *to, uint32_t *room) {
    const char *name = getenv("USER") ? getenv("USER") : "user";
    uint32_t n = strlen(name) + 1;
    int fits = n <= *room;
    if (fits) memcpy(to, name, n);
    else bl_error(122);
    *room = n;
    return fits;
}

// ---- More of the shell ----------------------------------------------------------

//= i32 ShellAboutA(i64, ptr, ptr, i64)
extern int w_ShellAboutW(uint64_t, const utf16 *, const utf16 *, uint64_t);
int x_ShellAboutA(uint64_t window, const char *app, const char *other, uint64_t icon) {
    utf16 *a = app ? bl_widen(app) : NULL, *o = other ? bl_widen(other) : NULL;
    int r = w_ShellAboutW(window, a, o, icon);
    guest_free(a);
    guest_free(o);
    return r;
}
//= i32 ShellAboutW(i64, ptr, ptr, i64) = w_ShellAboutW
//= void DragAcceptFiles(i64, i32) => 0
//= i32 Shell_NotifyIconA|Shell_NotifyIconW(i32, ptr) => 1
//= i64 ExtractIconA(ptr, ptr, i32) => 0
//= i32 SHGetSpecialFolderPathA(i64, ptr, i32, i32)
int x_SHGetSpecialFolderPathA(uint64_t window, char *to, int which, int create) {
    uint32_t list = 0;
    x_SHGetSpecialFolderLocation(window, which, &list);
    if (!list) return 0;
    snprintf(to, 260, "%s", (const char *)H(list));
    guest_free(H(list));
    return 1;
}
//= i32 SHGetFolderPathA(i64, i32, i64, i32, ptr)
int x_SHGetFolderPathA(uint64_t window, int which, uint64_t token, uint32_t flags, char *to) {
    return x_SHGetSpecialFolderPathA(window, to, which, 0) ? 0 : (int)0x80004005;
}
//= i64 ShellExecuteA(i64, ptr, ptr, ptr, ptr, i32) blocks
extern int w_ShellExecuteExA(void *);
uint64_t x_ShellExecuteA(uint64_t window, const char *verb, const char *file, const char *parameters, const char *directory, int show) {
    uint32_t *e = guest_calloc(15, 4);
    e[0] = 60, e[4] = file ? bl_guest(file) : 0;
    w_ShellExecuteExA(e);
    uint32_t r = e[8];
    guest_free(e);
    return r;
}

// ---- What 64-bit programs have ------------------------------------------------

// Text, which is the same for both.
//= ptr CharLowerW(ptr) = text.lower
//= ptr CharUpperW(ptr) = text.upper
//= i32 CharLowerBuffW(ptr, i32) = text.lower_some
//= i32 CharUpperBuffW(ptr, i32) = text.upper_some
//= i32 lstrcmpW(ptr, ptr) = text.compare_w
//= i32 lstrcmpiW(ptr, ptr) = text.compare_folded_w
//= i32 CompareStringEx(ptr, i32, ptr, i32, ptr, i32, ptr, ptr, i32) = text.order_ex
//= i32 CompareStringOrdinal(ptr, i32, ptr, i32, i32) = text.order_ordinal
//= i32 LCMapStringEx(ptr, i32, ptr, i32, ptr, i32, ptr, ptr, i32) = text.map_ex
//= i32 GetUserDefaultLocaleName(ptr, i32) = text.locale
//= i32 IsTextUnicode(ptr, i32, ptr) = text.is_wide
//= i32 GetSystemDefaultLCID|GetThreadLocale() => 1033
//= i32 GetUserDefaultLangID|GetUserDefaultUILanguage|GetSystemDefaultLangID() => 1033
//= i32 IsDBCSLeadByteEx(i32, i32) => 0

// Message boxes and random numbers.
//= i32 MessageBoxExA(ptr, ptr, ptr, i32, i32) = dialogs.message blocks
//= i32 MessageBoxExW(ptr, wstr, wstr, i32, i32) = dialogs.message blocks
//= i8 SystemFunction036(ptr, i32)
int8_t x_SystemFunction036(void *to, uint32_t n) {
    arc4random_buf(to, n);
    return 1;
}
//= i32 ProcessPrng(ptr, i32)
int x_ProcessPrng(void *to, uint32_t n) {
    arc4random_buf(to, n);
    return 1;
}
//= i32 BCryptGenRandom(ptr, ptr, i32, i32)
int x_BCryptGenRandom(void *algorithm, void *to, uint32_t n, uint32_t flags) {
    arc4random_buf(to, n);
    return 0;
}

// Windows: those whose structures hold handles or pointers are turned into the
// ones that the shared functions take.
//= i32 AdjustWindowRectExForDpi(ptr, i32, i32, i32, i32) = w_AdjustWindowRectEx5
//= i32 CloseThemeData(ptr) => 0
//= i32 DwmDefWindowProc(i64, i32, i32, i32, ptr) => 0
//= i32 DwmExtendFrameIntoClientArea(i64, ptr) = w_DwmExtendFrameIntoClientArea
//= i32 DwmFlush() => 0
//= i32 DwmGetWindowAttribute(i64, i32, ptr, i32) = w_DwmGetWindowAttribute
//= i32 DwmIsCompositionEnabled(ptr) = w_DwmIsCompositionEnabled
//= i32 DwmSetWindowAttribute(i64, i32, ptr, i32) = w_DwmSetWindowAttribute
//= i32 EnableNonClientDpiScaling(i64) => 1
//= i32 GetGUIThreadInfo(i32, ptr) => 0
//= i32 GetGuiResources(i64, i32) => 0
//= i32 GetThemeBool|GetThemeColor|GetThemeInt(ptr, i32, i32, i32, ptr) => -2147467259
//= i32 GetThemeMetric(ptr, i64, i32, i32, i32, ptr) => -2147467259
//= i32 IsAppThemed|IsThemeActive() => 1
//= i32 IsCharAlphaNumericW(i16) = w_IsCharAlphaNumericW
//= i32 SetProcessDpiAwarenessContext(i64) => 1
//= i32 SetWindowTheme(i64, ptr, ptr) => 0
//= i32 ToUnicode(i32, i32, ptr, ptr, i32, i32) => 0
//= i64 ActivateKeyboardLayout(i64, i32) => 67699721
//= ptr OpenThemeData(i64, ptr) => 0

struct icon_of { int32_t is_icon; uint32_t x, y; uint64_t mask, color; };
extern uint64_t w_CreateIconIndirect(const struct icon_of *);
//= i64 CreateIconIndirect(ptr)
uint64_t x_CreateIconIndirect(const uint32_t *i) {
    struct icon_of wide = {i[0], i[1], i[2], i[3], i[4]};
    return w_CreateIconIndirect(&wide);
}
struct class_of { uint32_t size, style; uint64_t proc; int extra, window_extra; uint64_t instance, icon, cursor, background;
                  const utf16 *menu, *name; uint64_t small_icon; };
extern int w_GetClassInfoExW(void *, const utf16 *, struct class_of *);
//= i32 GetClassInfoExW(ptr, ptr, ptr)
int x_GetClassInfoExW(void *module, const utf16 *name, uint32_t *to) {
    struct class_of c;
    int atom = w_GetClassInfoExW(module, name, &c);
    if (!atom) return 0;
    uint32_t narrow[12] = {48, c.style, c.proc, c.extra, c.window_extra, c.instance, c.icon, c.cursor, c.background, 0,
                           bl_guest(name), c.small_icon};
    memcpy(to, narrow, sizeof narrow);
    return atom;
}
extern int w_GetCursorInfo(uint8_t *);
//= i32 GetCursorInfo(ptr)
int x_GetCursorInfo(uint32_t *to) {
    uint8_t wide[24] = {0};
    int r = w_GetCursorInfo(wide);
    to[1] = *(uint32_t *)(wide + 4);
    to[2] = *(uint64_t *)(wide + 8);
    memcpy(to + 3, wide + 16, 8);
    return r;
}
struct item_of { uint32_t size, mask, type, state, id; uint64_t menu, checked, unchecked, data; utf16 *text; uint32_t count; uint64_t picture; };
extern int w_GetMenuItemInfoW(uint64_t, uint32_t, int, struct item_of *);
extern int w_SetMenuItemInfoW(uint64_t, uint32_t, int, const struct item_of *);
extern int w_InsertMenuItemW(uint64_t, uint32_t, int, const struct item_of *);
// `MENUITEMINFOW` of 32 bits is twelve numbers; the last is not in older ones.
static struct item_of take_item(const uint32_t *from) {
    bool text = from[1] & 0x50 && from[9] >= 0x10000;
    return (struct item_of){sizeof(struct item_of), from[1], from[2], from[3], from[4], from[5], from[6], from[7], from[8],
                            text ? H(from[9]) : (utf16 *)(uintptr_t)from[9], from[10], from[0] >= 48 ? from[11] : 0};
}
//= i32 GetMenuItemInfoW(i64, i32, i32, ptr)
int x_GetMenuItemInfoW(uint64_t menu, uint32_t which, int place, uint32_t *to) {
    struct item_of wide = take_item(to);
    if (!(to[1] & 0x50)) wide.text = NULL;
    if (!w_GetMenuItemInfoW(menu, which, place, &wide)) return 0;
    uint32_t mask = to[1];
    if (mask & 0x110) to[2] = wide.type;
    if (mask & 1) to[3] = wide.state;
    if (mask & 2) to[4] = wide.id;
    if (mask & 4) to[5] = wide.menu;
    if (mask & 8) to[6] = to[7] = 0;
    if (mask & 0x20) to[8] = wide.data;
    if (mask & 0x50) to[10] = wide.count;
    if (mask & 0x80 && to[0] >= 48) to[11] = 0;
    return 1;
}
//= i32 SetMenuItemInfoW(i64, i32, i32, ptr)
int x_SetMenuItemInfoW(uint64_t menu, uint32_t which, int place, const uint32_t *from) {
    struct item_of wide = take_item(from);
    return w_SetMenuItemInfoW(menu, which, place, &wide);
}
//= i32 InsertMenuItemW(i64, i32, i32, ptr)
int x_InsertMenuItemW(uint64_t menu, uint32_t before, int place, const uint32_t *from) {
    struct item_of wide = take_item(from);
    return w_InsertMenuItemW(menu, before, place, &wide);
}
struct track_of { uint32_t size, flags; uint64_t window; uint32_t time; };
extern int w_TrackMouseEvent(const struct track_of *);
//= i32 TrackMouseEvent(ptr)
int x_TrackMouseEvent(const uint32_t *t) {
    struct track_of wide = {t[0], t[1], t[2], t[3]};
    return w_TrackMouseEvent(&wide);
}

// Dialogs.
extern int64_t w_DefDlgProcW(uint64_t, uint32_t, uint64_t, int64_t);
//= i32 DefDlgProcW(i64, i32, i32, i32)
int x_DefDlgProcW(uint64_t h, uint32_t message, uint32_t wparam, uint32_t lparam) {
    return w_DefDlgProcW(h, message, wparam, lparam >= 0x10000 ? (int64_t)(uintptr_t)H(lparam) : (int32_t)lparam);
}
//= i32 SendDlgItemMessageW(i64, i32, i32, i32, i32)
int x_SendDlgItemMessageW(uint64_t dialog, int id, uint32_t message, uint32_t wparam, uint32_t lparam) {
    uint64_t h = w_GetDlgItem(dialog, id);
    return h ? x_SendMessageW(h, message, wparam, lparam) : 0;
}
//= i32 CommDlgExtendedError() => 0
//= i32 ChooseFontW(ptr) => 0
//= i32 PageSetupDlgW(ptr) => 0
//= i32 PrintDlgW(ptr) => 0
//= i64 FindTextW(ptr) => 0
//= i64 ReplaceTextW(ptr) => 0
//= i32 GetFileTitleW(ptr, ptr, i16) = w_GetFileTitleW

struct filename_of {
    uint32_t size;
    uint64_t owner, instance;
    const utf16 *filter;
    utf16 *custom;
    uint32_t custom_room, filter_index;
    utf16 *file;
    uint32_t file_room;
    utf16 *title;
    uint32_t title_room;
    const utf16 *directory, *caption;
    uint32_t flags;
    uint16_t offset, extension;
    const utf16 *default_extension;
    int64_t data;
    void *hook;
    const utf16 *template_name;
};
extern int w_GetOpenFileNameW(struct filename_of *);
extern int w_GetSaveFileNameW(struct filename_of *);
// The structure of 32 bits is nineteen numbers, one of them two halves.
static int choose_file(uint32_t *f, int (*how)(struct filename_of *)) {
#define AT(n) (f[n] ? H(f[n]) : NULL)
    struct filename_of wide = {sizeof wide, f[1], f[2], AT(3), AT(4), f[5], f[6], AT(7), f[8], AT(9), f[10], AT(11), AT(12),
                               f[13], (uint16_t)f[14], (uint16_t)(f[14] >> 16), AT(15), (int32_t)f[16], NULL, NULL};
#undef AT
    int r = how(&wide);
    f[6] = wide.filter_index, f[13] = wide.flags;
    f[14] = wide.offset | (uint32_t)wide.extension << 16;
    return r;
}
//= i32 GetOpenFileNameW(ptr)
int x_GetOpenFileNameW(uint32_t *f) { return choose_file(f, w_GetOpenFileNameW); }
//= i32 GetSaveFileNameW(ptr)
int x_GetSaveFileNameW(uint32_t *f) { return choose_file(f, w_GetSaveFileNameW); }
struct colour_of { uint32_t size; uint64_t owner, instance; uint32_t result; uint32_t *custom; uint32_t flags; };
extern int w_ChooseColorW(struct colour_of *);
//= i32 ChooseColorW(ptr)
int x_ChooseColorW(uint32_t *c) {
    struct colour_of wide = {sizeof wide, c[1], c[2], c[3], c[4] ? H(c[4]) : NULL, c[5]};
    int r = w_ChooseColorW(&wide);
    c[3] = wide.result;
    return r;
}
extern int bl_format_wide(utf16 *, const utf16 *, const uint32_t *) __asm("_bl32.format_wide");
//= i32 wsprintfW(ptr, ptr, va)
int x_wsprintfW(utf16 *to, const utf16 *f, const uint32_t *slots) { return bl_format_wide(to, f, slots); }
//= i32 wvsprintfW(ptr, ptr, ptr) = x_wsprintfW
//= i32 WSAStartup#115(i16, ptr) => 0
//= i32 WSACleanup#116() => 0
//= i32 WSAGetLastError#111() = x_GetLastError

//= i32 GetLastActivePopup(i32)
int x_GetLastActivePopup(int window) { return window; }
//= i32 GetProcessWindowStation() => 65024
// `UOI_FLAGS`, of a `USEROBJECTFLAGS`: the station is visible.
//= i32 GetUserObjectInformationA(i32, i32, ptr, i32, ptr)
int x_GetUserObjectInformationA(uint32_t object, uint32_t what, uint32_t *to, uint32_t room, uint32_t *needed) {
    if (what != 1) return 0;
    if (needed) *needed = 12;
    if (room < 12) return 0;
    to[0] = to[1] = 0, to[2] = 1;
    return 1;
}
