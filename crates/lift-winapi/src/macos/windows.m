// Windows, messages, menus, the mouse and the keyboard, with AppKit.
//
// The program sees pixels: a point has one or two of them, which is what its
// DPI says. All windows inside one of AppKit's share its picture.
//
//= i16 RegisterClassExW(ptr)
//= i16 RegisterClassW(ptr)
//= i32 UnregisterClassW(ptr, ptr) => 1
//= i32 GetClassInfoExW(ptr, ptr, ptr)
//= i32 GetClassNameW(i64, ptr, i32)
//= i64 CreateWindowExW(i32, ptr, ptr, i32, i32, i32, i32, i32, i64, i64, ptr, ptr)
//= i32 DestroyWindow(i64)
//= i64 DefWindowProcW(i64, i32, i64, i64)
//= i64 CallWindowProcW(i64, i64, i32, i64, i64)
//= i32 IsWindow(i64)
//= i32 IsWindowVisible(i64)
//= i32 IsWindowEnabled(i64)
//= i32 EnableWindow(i64, i32)
//= i32 IsZoomed(i64)
//= i32 IsIconic(i64)
//= i32 ShowWindow(i64, i32)
//= i32 UpdateWindow(i64)
//= i32 SetWindowPos(i64, i64, i32, i32, i32, i32, i32)
//= i32 MoveWindow(i64, i32, i32, i32, i32, i32)
//= i32 GetWindowPlacement(i64, ptr)
//= i32 SetWindowPlacement(i64, ptr)
//= i32 GetWindowRect(i64, ptr)
//= i32 GetClientRect(i64, ptr)
//= i32 AdjustWindowRectEx(ptr, i32, i32, i32)
//= i32 AdjustWindowRectExForDpi(ptr, i32, i32, i32, i32) = w_AdjustWindowRectEx5
//= i32 ClientToScreen(i64, ptr)
//= i32 ScreenToClient(i64, ptr)
//= i32 MapWindowPoints(i64, i64, ptr, i32)
//= i64 GetParent(i64)
//= i64 GetAncestor(i64, i32)
//= i64 GetDesktopWindow() => 0
//= i64 GetWindowLongPtrW(i64, i32)
//= i64 SetWindowLongPtrW(i64, i32, i64)
//= i32 GetWindowLongW(i64, i32)
//= i32 SetWindowLongW(i64, i32, i32)
//= i32 SetWindowTextW(i64, ptr)
//= i32 GetWindowTextW(i64, ptr, i32)
//= i32 GetWindowTextLengthW(i64)
//= i32 SetPropW(i64, ptr, i64)
//= i64 GetPropW(i64, ptr)
//= i64 RemovePropW(i64, ptr)
//= i64 SetFocus(i64)
//= i64 GetFocus()
//= i64 GetActiveWindow() = w_GetForegroundWindow
//= i64 GetForegroundWindow()
//= i32 SetForegroundWindow(i64)
//= i32 GetMessageW(ptr, i64, i32, i32)
//= i32 PeekMessageW(ptr, i64, i32, i32, i32)
//= i32 TranslateMessage(ptr)
//= i64 DispatchMessageW(ptr)
//= i64 SendMessageW(i64, i32, i64, i64)
//= i32 PostMessageW(i64, i32, i64, i64)
//= void PostQuitMessage(i32)
//= i32 RegisterWindowMessageW(ptr)
//= i64 SetTimer(i64, i64, i32, i64)
//= i32 KillTimer(i64, i64)
//= i64 BeginPaint(i64, ptr)
//= i32 EndPaint(i64, ptr)
//= i64 GetDC|GetWindowDC(i64) = w_GetDC
//= i32 ReleaseDC(i64, i64)
//= i64 WindowFromDC(i64)
//= i32 InvalidateRect(i64, ptr, i32)
//= i32 ValidateRect(i64, ptr)
//= i32 RedrawWindow(i64, ptr, i64, i32)
//= i64 SetCapture(i64)
//= i32 ReleaseCapture()
//= i64 GetCapture()
//= i32 TrackMouseEvent(ptr)
//= i32 GetCursorPos(ptr)
//= i16 GetKeyState(i32)
//= i16 GetAsyncKeyState(i32) = w_GetKeyState
//= i64 LoadCursorW(ptr, ptr)
//= i64 SetCursor(i64)
//= i64 LoadIconW(ptr, ptr)
//= i64 LoadImageW(ptr, ptr, i32, i32, i32, i32)
//= i64 CreateIconIndirect(ptr)
//= i32 DestroyIcon(i64)
//= i64 CreatePopupMenu()
//= i64 CreateMenu() = w_CreatePopupMenu
//= i32 DestroyMenu(i64)
//= i32 AppendMenuW(i64, i32, i64, ptr)
//= i32 GetMenuItemCount(i64)
//= i32 GetMenuItemID(i64, i32)
//= i32 GetMenuItemInfoW(i64, i32, i32, ptr)
//= i32 SetMenuItemInfoW(i64, i32, i32, ptr)
//= i32 CheckMenuItem(i64, i32, i32)
//= i32 EnableMenuItem(i64, i32, i32)
//= i32 CheckMenuRadioItem(i64, i32, i32, i32, i32)
//= i64 GetSubMenu(i64, i32)
//= i32 TrackPopupMenuEx(i64, i32, i32, i32, i64, ptr)
//= i32 OpenClipboard(i64) => 1
//= i32 CloseClipboard() => 1
//= i32 EmptyClipboard()
//= i64 SetClipboardData(i32, i64)
//= i64 GetClipboardData(i32)
//= i32 IsClipboardFormatAvailable(i32)
//= i32 GetSysColor(i32)
//= i64 GetSysColorBrush(i32)
//= i32 GetSystemMetrics(i32)
//= i32 GetSystemMetricsForDpi(i32, i32)
//= i32 SystemParametersInfoW(i32, i32, ptr, i32)
//= i32 GetDpiForSystem() = w_GetDpi
//= i32 GetDpiForWindow(i64) = w_GetDpiForWindow
//= i32 SetProcessDPIAware() => 1
//= i32 SetProcessDpiAwarenessContext(i64) => 1
//= i64 MonitorFromWindow(i64, i32) => 1
//= i64 MonitorFromPoint(i64, i32) => 1
//= i64 MonitorFromRect(ptr, i32) => 1
//= i32 GetMonitorInfoW(i64, ptr)
//= i32 SetRect(ptr, i32, i32, i32, i32)
//= i32 SetRectEmpty(ptr)
//= i32 IsRectEmpty(ptr)
//= i32 PtInRect(ptr, i64)
//= i32 OffsetRect(ptr, i32, i32)
//= i32 InflateRect(ptr, i32, i32)
//= i32 CopyRect(ptr, ptr)
//= i32 EqualRect(ptr, ptr)
//= i32 IntersectRect(ptr, ptr, ptr)
//= i32 UnionRect(ptr, ptr, ptr)
//
// The desktop window manager and themes. There is one, or programs would do
// without their own title bars, but it has no parts to draw with.
//= i32 DwmDefWindowProc(i64, i32, i64, i64, ptr) => 0
//= i32 DwmExtendFrameIntoClientArea(i64, ptr)
//= i32 DwmIsCompositionEnabled(ptr)
//= i32 DwmGetWindowAttribute(i64, i32, ptr, i32)
//= i32 DwmSetWindowAttribute(i64, i32, ptr, i32)
//= i32 DwmFlush() => 0
//= ptr OpenThemeData(i64, ptr) => 0
//= i32 CloseThemeData(ptr) => 0
//= i32 IsAppThemed|IsThemeActive() => 1
//= i32 GetThemeMetric(ptr, i64, i32, i32, i32, ptr) => -2147467259
//= i32 SetWindowTheme(i64, ptr, ptr) => 0
//= i32 ImageList_Draw(ptr, i32, i64, i32, i32, i32) => 0
//= i32 ImageList_GetIconSize(ptr, ptr, ptr) => 0
//= i32 ShellAboutW(i64, ptr, ptr, i64)
//= i32 InitCommonControlsEx(ptr) => 1
//
// The older forms of the same, and the rest.
//= i64 CreateWindowExA(i32, ptr, ptr, i32, i32, i32, i32, i32, i64, i64, ptr, ptr)
//= i16 RegisterClassA(ptr)
//= i16 RegisterClassExA(ptr)
//= i32 UnregisterClassA(ptr, ptr) => 1
//= i64 DefWindowProcA(i64, i32, i64, i64) = w_DefWindowProcW
//= i64 SendMessageA(i64, i32, i64, i64) = w_SendMessageW
//= i32 PostMessageA(i64, i32, i64, i64) = w_PostMessageW
//= i32 GetMessageA(ptr, i64, i32, i32) = w_GetMessageW
//= i32 PeekMessageA(ptr, i64, i32, i32, i32) = w_PeekMessageW
//= i64 DispatchMessageA(ptr) = w_DispatchMessageW
//= i64 GetWindowLongPtrA(i64, i32) = w_GetWindowLongPtrW
//= i64 SetWindowLongPtrA(i64, i32, i64) = w_SetWindowLongPtrW
//= i32 SystemParametersInfoA(i32, i32, ptr, i32) = w_SystemParametersInfoW
//= i32 GetMonitorInfoA(i64, ptr) = w_GetMonitorInfoW
//= i64 LoadCursorA(ptr, ptr)
//= i64 LoadIconA(ptr, ptr)
//= i64 LoadImageA(ptr, ptr, i32, i32, i32, i32)
//= i64 CopyIcon(i64)
//= i64 CopyImage(i64, i32, i32, i32, i32)
//= i32 DestroyCursor(i64) => 1
//= i32 GetIconInfo(i64, ptr) => 0
//= i32 DrawIcon(i64, i32, i32, i64)
//= i32 DrawIconEx(i64, i32, i32, i64, i32, i32, i32, i64, i32)
//= i64 SetWindowsHookExW(i32, ptr, ptr, i32) => 1
//= i32 UnhookWindowsHookEx(i64) => 1
//= i64 CallNextHookEx(i64, i32, i64, i64) => 0
//= i64 FindWindowW(ptr, ptr)
//= i64 FindWindowExW(i64, i64, ptr, ptr)
//= i32 EnumWindows(ptr, i64)
//= i64 GetShellWindow() => 0
//= i64 GetWindow(i64, i32)
//= i32 IsChild(i64, i64)
//= i32 BringWindowToTop(i64) = w_SetForegroundWindow
//= i64 SetActiveWindow(i64)
//= i32 GetWindowThreadProcessId(i64, ptr)
//= i32 GetGUIThreadInfo(i32, ptr) => 0
//= i32 GetGuiResources(i64, i32) => 0
//= i64 BeginDeferWindowPos(i32) => 1
//= i64 DeferWindowPos(i64, i64, i64, i32, i32, i32, i32, i32)
//= i32 EndDeferWindowPos(i64) => 1
//= i32 SetWindowRgn(i64, i64, i32) => 1
//= i32 EnableNonClientDpiScaling(i64) => 1
//= i64 GetDCEx(i64, i64, i32) = w_GetDC
//= i32 GetUpdateRect(i64, ptr, i32)
//= i32 InvalidateRgn(i64, i64, i32)
//= i32 ScrollWindow(i64, i32, i32, ptr, ptr)
//= i32 ScrollWindowEx(i64, i32, i32, ptr, ptr, i64, ptr, i32)
//= i32 SetScrollInfo(i64, i32, ptr, i32)
//= i32 GetScrollInfo(i64, i32, ptr)
//= i32 SetScrollPos(i64, i32, i32, i32)
//= i32 GetScrollPos(i64, i32)
//= i32 SetScrollRange(i64, i32, i32, i32, i32)
//= i32 ShowScrollBar(i64, i32, i32) => 1
//= i32 CreateCaret(i64, i64, i32, i32) => 1
//= i32 DestroyCaret() => 1
//= i32 ShowCaret|HideCaret(i64) => 1
//= i32 SetCaretPos(i32, i32) => 1
//= i32 SetCursorPos(i32, i32)
//= i32 ShowCursor(i32)
//= i32 GetCursorInfo(ptr)
//= i32 GetKeyboardState(ptr)
//= i64 GetKeyboardLayout(i32) => 67699721
//= i64 ActivateKeyboardLayout(i64, i32) => 67699721
//= i32 MapVirtualKeyW(i32, i32)
//= i32 ToUnicode(i32, i32, ptr, ptr, i32, i32) => 0
//= i32 SendInput(i32, ptr, i32) => 0
//= i64 GetMessageExtraInfo() => 0
//= i32 RegisterClipboardFormatW(ptr) = w_RegisterWindowMessageW
//= i32 IsCharAlphaNumericW(i16)
//= i32 SetProcessDefaultLayout(i32) => 1
//= i32 WinHelpW(i64, ptr, i32, i64) => 0
//= i32 InvertRect(i64, ptr)
//= i32 DrawFocusRect(i64, ptr) => 1
//= i32 DrawEdge(i64, ptr, i32, i32) => 1
//= i64 GetMenu(i64)
//= i32 SetMenu(i64, i64)
//= i32 DrawMenuBar(i64)
//= i64 GetSystemMenu(i64, i32) => 0
//= i32 GetMenuState(i64, i32, i32)
//= i32 InsertMenuW(i64, i32, i32, i64, ptr)
//= i32 InsertMenuItemW(i64, i32, i32, ptr)
//= i32 RemoveMenu|DeleteMenu(i64, i32, i32) = w_RemoveMenu
//= i32 SetMenuDefaultItem(i64, i32, i32) => 1
//= i32 TrackPopupMenu(i64, i32, i32, i32, i32, i64, ptr)
//= i32 GetThemeBool|GetThemeColor|GetThemeInt(ptr, i32, i32, i32, ptr) => -2147467259
//= i32 AdjustWindowRect(ptr, i32, i32)
//= i32 AppendMenuA(i64, i32, i64, ptr)
//= i32 InsertMenuA(i64, i32, i32, i64, ptr)
//= i64 CallWindowProcA(i64, i64, i32, i64, i64) = w_CallWindowProcW
//= i32 ChangeDisplaySettingsA(ptr, i32)
//= i32 ChangeDisplaySettingsW(ptr, i32)
//= i32 ChangeDisplaySettingsExA(ptr, ptr, i64, i32, ptr)
//= i32 ChangeDisplaySettingsExW(ptr, ptr, i64, i32, ptr)
//= i32 EnumDisplaySettingsA(ptr, i32, ptr)
//= i32 ClipCursor(ptr)
//= i32 GetClipCursor(ptr)
//= i32 CloseWindow(i64)
//= i64 GetTopWindow(i64)
//= i32 RegisterHotKey(i64, i32, i32, i32)
//= i32 UnregisterHotKey(i64, i32)
//= i32 PostThreadMessageA|PostThreadMessageW(i32, i32, i64, i64) = w_PostThreadMessageW
//= i32 DrawFrameControl(i64, ptr, i32, i32) => 1
//= i32 FlashWindow(i64, i32) => 0
//= i32 GetCaretBlinkTime() => 530
//= i32 GetDoubleClickTime() => 500
//= i32 LockWindowUpdate(i64) => 1
//= i32 WaitForInputIdle(i64, i32) => 0
//= i32 WinHelpA(i64, ptr, i32, i64) => 0
//= i64 ExtractIconA(ptr, ptr, i32) => 0
//= i64 SetWindowsHookExA(i32, i64, ptr, i32) => 1
//= i64 WindowFromPoint(i64) => 0
//= i32 GetClassNameA(i64, ptr, i32)
//= i32 GetWindowTextA(i64, ptr, i32)
//= i32 GetWindowTextLengthA(i64) = w_GetWindowTextLengthW
//= i32 SetWindowTextA(i64, ptr)
//= i32 GetWindowLongA(i64, i32) = w_GetWindowLongW
//= i32 SetWindowLongA(i64, i32, i32) = w_SetWindowLongW
//= i64 FindWindowA(ptr, ptr)
//= i64 FindWindowExA(i64, i64, ptr, ptr)
//= i32 SetPropA(i64, ptr, i64)
//= i64 GetPropA(i64, ptr)
//= i64 RemovePropA(i64, ptr)
//= i32 GetKeyNameTextA(i32, ptr, i32)
//= i64 LoadBitmapA(ptr, ptr)
//= i64 LoadBitmapW(ptr, ptr)
//= i32 ValidateRgn(i64, i64)
//= i32 SetSysColors(i32, ptr, ptr) => 1
//= i32 SubtractRect(ptr, ptr, ptr)
//= i32 MapVirtualKeyA(i32, i32) = w_MapVirtualKeyW
//= i32 RegisterWindowMessageA|RegisterClipboardFormatA(ptr) = w_RegisterWindowMessageA
//= i32 ShellAboutA(i64, ptr, ptr, i64)


#include "windows_api.h"
#include <unistd.h>

enum {
    WM_CREATE = 1, WM_DESTROY, WM_MOVE, WM_SIZE = 5, WM_ACTIVATE, WM_SETFOCUS, WM_KILLFOCUS, WM_ENABLE = 10,
    WM_SETTEXT = 12, WM_GETTEXT, WM_GETTEXTLENGTH, WM_PAINT, WM_CLOSE, WM_QUIT = 0x12, WM_ERASEBKGND = 0x14,
    WM_SETTINGCHANGE = 0x1a, WM_SHOWWINDOW = 0x18, WM_ACTIVATEAPP = 0x1c, WM_SETCURSOR = 0x20, WM_GETMINMAXINFO = 0x24,
    WM_WINDOWPOSCHANGING = 0x46, WM_WINDOWPOSCHANGED, WM_CONTEXTMENU = 0x7b, WM_GETICON = 0x7f, WM_SETICON,
    WM_NCCREATE, WM_NCDESTROY, WM_NCCALCSIZE, WM_NCHITTEST, WM_NCPAINT, WM_NCACTIVATE, WM_NCMOUSEMOVE = 0xa0,
    WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCLBUTTONDBLCLK, WM_KEYDOWN = 0x100, WM_KEYUP, WM_CHAR, WM_SYSKEYDOWN = 0x104,
    WM_SYSKEYUP, WM_SYSCHAR, WM_COMMAND = 0x111, WM_SYSCOMMAND, WM_TIMER, WM_INITMENU = 0x116, WM_INITMENUPOPUP,
    WM_MOUSEMOVE = 0x200, WM_MOUSEWHEEL = 0x20a, WM_MOUSEHWHEEL = 0x20e, WM_CAPTURECHANGED = 0x215,
    WM_ENTERSIZEMOVE = 0x231, WM_EXITSIZEMOVE, WM_NCMOUSELEAVE = 0x2a2, WM_MOUSELEAVE,
};

struct class { utf16 name[64]; uint16_t atom; uint32_t style; uint64_t proc, icon, small_icon, cursor, background; int extra; struct class *next; };
struct message { uint64_t window; uint32_t message; uint64_t w, l; uint32_t time; point at; };
struct property { char *name; uint64_t value; struct property *next; };

@class LiftedView;

struct window {
    uint64_t self, parent, menu, user, proc, instance;
    struct class *class;
    uint32_t style, extended;
    utf16 *text;
    // On the screen, or in the parent; the client area is relative to it.
    rect frame, client, normal;
    bool visible, disabled, erase, dying, zoomed;
    // The frame reaches into the client area, where black shows it.
    bool glass;
    // What has to be painted, relative to the client area.
    rect dirty;
    struct property *properties;
    struct window *children, *next;
    uint8_t *extra;
    uint64_t icon;
    // What OpenGL draws to, over the picture.
    NSView *surface;
    // A control's view of macOS, over the picture too.
    NSView *control;
    struct scroll { int min, max, page, pos; } scroll[2];
    // Only of windows without a parent.
    NSWindow *host;
    LiftedView *view;
    struct bitmap *bitmap;
};

static struct class *classes;
static struct window *windows;
static uint64_t focus, capture, tracked, active, under_mouse;
static struct message *queue;
static int queued, queue_room;
static bool quit, setting;
static int quit_code;
static struct timer { uint64_t window, id, proc; double period, due; } *timers;
static int timer_count;

int64_t w_SendMessageW(uint64_t h, uint32_t m, uint64_t w, int64_t l);
static void present(struct window *);
uint64_t w_GetPropW(uint64_t h, const utf16 *name);

static struct window *get(uint64_t h) { return object_of(h, WINDOW); }

// Procedures of this program, not of the lifted one, are numbers that no
// function of the lifted program has.
typedef int64_t (*host_proc)(uint64_t, uint32_t, uint64_t, int64_t);
static host_proc host_procs[64];
static int host_count;
#define HOST 0xfeed0000u
#ifdef BL32
// A 32-bit procedure gets the structure of a message in its own layout, in
// memory that it can reach, and what it changes there is taken back.
static uint64_t call_narrow(uint64_t proc, uint64_t h, uint32_t m, uint64_t a, uint64_t b) {
    if (b < 0x10000 || b >> 32 != GUEST_BASE >> 32) {
        bool ours = b >= 0x10000 && (m == 1 || m == 0x81 || m == 0x24 || m == 0x46 || m == 0x47 || m == 0x83 || m == 0x214 || m == 0x216);
        if (!ours) return call(proc, h, m, a, b);
    }
    if (m != 1 && m != 0x81 && m != 0x24 && m != 0x46 && m != 0x47 && m != 0x83 && m != 0x214 && m != 0x216) return call(proc, h, m, a, b);
    uint32_t *g = guest_calloc(1, 64);
    uint64_t *wide = (uint64_t *)b;
    size_t same = m == 0x24 ? 40 : m == 0x214 || m == 0x216 ? 16 : m == 0x83 ? (a ? 48 : 16) : 0;
    if (same) {
        memcpy(g, wide, same);
    } else if (m == 0x46 || m == 0x47) {
        const int *rest = (const int *)(wide + 2);
        g[0] = wide[0], g[1] = wide[1];
        memcpy(g + 2, rest, 20);
    } else {
        // parameter, instance, menu, parent; then five numbers; two names, style
        for (int i = 0; i < 4; i++) g[i] = wide[i];
        memcpy(g + 4, wide + 4, 20);
        const uint8_t *tail = (const uint8_t *)wide + 56;
        uint64_t name, class;
        memcpy(&name, tail, 8), memcpy(&class, tail + 8, 8);
        g[9] = bl_guest((void *)name), g[10] = bl_guest((void *)class);
        memcpy(g + 11, tail + 16, 4);
    }
    uint64_t r = call(proc, h, m, a, bl_guest(g));
    if (same) memcpy(wide, g, same);
    else if (m == 0x46) {
        wide[0] = g[0], wide[1] = (int32_t)g[1];
        memcpy(wide + 2, g + 2, 20);
    }
    guest_free(g);
    return r;
}
#define call_procedure call_narrow
#else
#define call_procedure call
#endif
static uint64_t invoke(uint64_t proc, uint64_t h, uint32_t m, uint64_t a, uint64_t b) {
    if (proc - HOST < (uint64_t)host_count) return host_procs[proc - HOST](h, m, a, (int64_t)b);
    return call_procedure(proc, h, m, a, b);
}
static struct window *top_of(struct window *w) {
    while (w && w->parent && w->style & 0x40000000) w = get(w->parent);
    return w;
}
static double now(void) { return NSProcessInfo.processInfo.systemUptime; }
static int64_t two(int x, int y) { return (uint32_t)((x & 0xffff) | (uint32_t)y << 16); }

// ---- Rectangles ------------------------------------------------------------

static bool empty(const rect *r) { return r->left >= r->right || r->top >= r->bottom; }
int w_SetRect(rect *r, int a, int b, int c, int d) { return *r = (rect){a, b, c, d}, 1; }
int w_SetRectEmpty(rect *r) { return *r = (rect){0}, 1; }
int w_IsRectEmpty(const rect *r) { return empty(r); }
int w_PtInRect(const rect *r, uint64_t p) {
    int x = (int)p, y = (int)(p >> 32);
    return x >= r->left && x < r->right && y >= r->top && y < r->bottom;
}
int w_OffsetRect(rect *r, int x, int y) { return *r = (rect){r->left + x, r->top + y, r->right + x, r->bottom + y}, 1; }
int w_InflateRect(rect *r, int x, int y) { return *r = (rect){r->left - x, r->top - y, r->right + x, r->bottom + y}, 1; }
int w_CopyRect(rect *to, const rect *r) { return *to = *r, 1; }
int w_EqualRect(const rect *a, const rect *b) { return !memcmp(a, b, sizeof *a); }
int w_IntersectRect(rect *to, const rect *a, const rect *b) {
    rect r = {MAX(a->left, b->left), MAX(a->top, b->top), MIN(a->right, b->right), MIN(a->bottom, b->bottom)};
    if (empty(&r)) r = (rect){0};
    *to = r;
    return !empty(&r);
}
int w_UnionRect(rect *to, const rect *a, const rect *b) {
    if (empty(a)) *to = *b;
    else if (empty(b)) *to = *a;
    else *to = (rect){MIN(a->left, b->left), MIN(a->top, b->top), MAX(a->right, b->right), MAX(a->bottom, b->bottom)};
    return !empty(to);
}

// ---- The system ------------------------------------------------------------

static bool dark(void) {
    NSAppearance *a = NSApp.effectiveAppearance ?: NSAppearance.currentDrawingAppearance;
    return [[a bestMatchFromAppearancesWithNames:@[NSAppearanceNameAqua, NSAppearanceNameDarkAqua]] isEqual:NSAppearanceNameDarkAqua];
}
int w_GetDpi(void) { return 96 * screen_scale(); }
int w_GetDpiForWindow(uint64_t h) { return w_GetDpi(); }
uint32_t w_GetSysColor(int n) {
    static const uint32_t light[] = {0xc8c8c8, 0, 0xd1b499, 0xdbcdbf, 0xf0f0f0, 0xffffff, 0x646464, 0, 0, 0, 0xb4b4b4, 0xfcf7f4, 0xababab,
        0xd77800, 0xffffff, 0xf0f0f0, 0xa0a0a0, 0x6d6d6d, 0, 0, 0xffffff, 0x696969, 0xe3e3e3, 0, 0xe1ffff, 0, 0xcc6600, 0xead1b9, 0xf2e4d7, 0xff9933, 0xf0f0f0};
    return n >= 0 && n < 31 ? light[n] : 0;
}
extern uint64_t w_CreateSolidBrush(uint32_t);
uint64_t w_GetSysColorBrush(int n) {
    static uint64_t all[31];
    if (n < 0 || n > 30) return 0;
    return all[n] ?: (all[n] = w_CreateSolidBrush(w_GetSysColor(n)));
}

static int caption(void) {
    static int height;
    if (!height) {
        NSRect r = [NSWindow frameRectForContentRect:NSMakeRect(0, 0, 100, 100) styleMask:NSWindowStyleMaskTitled];
        height = (r.size.height - 100) * screen_scale();
    }
    return height;
}
int w_GetSystemMetrics(int n) {
    double k = screen_scale();
    CGSize s = NSScreen.mainScreen.frame.size;
    if (bl_mode_width && (n == 0 || n == 16 || n == 78)) return bl_mode_width;
    if (bl_mode_height && (n == 1 || n == 17 || n == 79)) return bl_mode_height;
    switch (n) {
    case 0: case 78: return s.width * k;
    case 1: case 79: return s.height * k;
    case 2: case 3: return 16 * k;
    case 4: return caption();
    case 5: case 6: case 7: case 8: return 1;
    case 11: case 12: return 32 * k;
    case 13: case 14: return 32 * k;
    case 15: return 20 * k;
    case 16: return NSScreen.mainScreen.visibleFrame.size.width * k;
    case 17: return NSScreen.mainScreen.visibleFrame.size.height * k - caption();
    case 19: return 1;
    case 30: case 31: return caption();
    case 34: return 136 * k;
    case 35: return caption();
    case 36: case 37: case 68: case 69: return 4 * k;
    case 43: return 3;
    case 49: case 50: return 16 * k;
    case 75: return 1;
    case 80: return 1;
    default: return 0;
    }
}
int w_GetSystemMetricsForDpi(int n, uint32_t dpi) { return w_GetSystemMetrics(n) * dpi / w_GetDpi(); }

// Where a display mode begins on the screen, in its own pixels.
static point mode_origin(void) {
    if (!bl_mode_width) return (point){0, 0};
    double k = screen_scale();
    CGSize s = NSScreen.screens.firstObject.frame.size;
    return (point){lround((s.width * k - bl_mode_width) / 2), lround((s.height * k - bl_mode_height) / 2)};
}
// Points from the bottom of the main screen, to pixels from its top.
static rect from_screen(NSRect r) {
    double k = screen_scale(), h = NSScreen.screens.firstObject.frame.size.height;
    point o = mode_origin();
    return (rect){lround(r.origin.x * k) - o.x, lround((h - NSMaxY(r)) * k) - o.y, lround(NSMaxX(r) * k) - o.x,
                  lround((h - r.origin.y) * k) - o.y};
}
static NSRect to_screen(rect r) {
    double k = screen_scale(), h = NSScreen.screens.firstObject.frame.size.height;
    point o = mode_origin();
    return NSMakeRect((r.left + o.x) / k, h - (r.bottom + o.y) / k, (r.right - r.left) / k, (r.bottom - r.top) / k);
}
int w_GetMonitorInfoW(uint64_t h, uint32_t *to) {
    rect *r = (rect *)(to + 1);
    r[0] = from_screen(NSScreen.mainScreen.frame);
    r[1] = from_screen(NSScreen.mainScreen.visibleFrame);
    if (bl_mode_width) r[0] = r[1] = (rect){0, 0, bl_mode_width, bl_mode_height};
    to[9] = 1;
    if (to[0] >= 104) {
        static const char name[] = "\\\\.\\DISPLAY1";
        for (size_t i = 0; i < sizeof name; i++) ((utf16 *)(to + 10))[i] = name[i];
    }
    return 1;
}
int w_SystemParametersInfoW(uint32_t what, uint32_t n, void *to, uint32_t flags) {
    static const char face[] = "Segoe UI";
    int k = w_GetDpi();
    switch (what) {
    case 0x30: *(rect *)to = from_screen(NSScreen.mainScreen.visibleFrame); return 1;
    case 0x29: {
        // Sizes, with fonts for the title, small titles, menus, status and messages.
        int32_t *p = to;
        const int fonts[] = {24, 24 + 92 + 8, 24 + 184 + 16, 24 + 276 + 16, 24 + 368 + 16};
        memset(p + 1, 0, 496);
        p[1] = 1, p[2] = p[3] = w_GetSystemMetrics(2), p[4] = p[5] = caption();
        p[29] = p[30] = caption(), p[54] = p[55] = caption();
        for (int i = 0; i < 5; i++) {
            uint8_t *f = (uint8_t *)to + fonts[i];
            *(int32_t *)f = -12 * k / 96;
            *(int32_t *)(f + 16) = 400;
            for (size_t c = 0; c < sizeof face; c++) ((utf16 *)(f + 28))[c] = face[c];
        }
        return 1;
    }
    case 0x42: *(uint32_t *)((char *)to + 4) = 0; return 1;
    case 0x68: *(uint32_t *)to = 3; return 1;
    // Smooth fonts, and animations.
    case 0x4a: case 0x1002: case 0x1042: case 0x1026: if (to) *(uint32_t *)to = 1; return 1;
    default: bl_error(87); return 0;
    }
}

// ---- Classes ---------------------------------------------------------------

static bool same(const utf16 *a, const utf16 *b) {
    for (; *a && text_lower(*a) == text_lower(*b); a++, b++) {}
    return !*a && !*b;
}
static struct class *find_class(const utf16 *name) {
    for (struct class *c = classes; c; c = c->next)
        if ((uintptr_t)name >> 16 ? same(c->name, name) : c->atom == (uintptr_t)name) return c;
    return NULL;
}
struct wndclass { uint32_t size, style; uint64_t proc; int32_t class_extra, extra; uint64_t instance, icon, cursor, background; const utf16 *menu, *name; uint64_t small_icon; };
uint16_t w_RegisterClassExW(const struct wndclass *w) {
    static uint16_t atoms = 0xc000;
    if (find_class(w->name)) {
        bl_error(1410);
        return 0;
    }
    struct class *c = calloc(1, sizeof *c);
    for (int i = 0; i < 63 && w->name[i]; i++) c->name[i] = w->name[i];
    c->atom = atoms++, c->style = w->style, c->proc = w->proc, c->icon = w->icon, c->small_icon = w->small_icon;
    c->cursor = w->cursor, c->background = w->background, c->extra = w->extra;
    c->next = classes;
    classes = c;
    return c->atom;
}
uint16_t w_RegisterClassW(const uint8_t *old) {
    // The older one lacks the size in front and the small icon at the end.
    struct wndclass w = {.style = *(uint32_t *)old};
    memcpy(&w.proc, old + 8, 64);
    return w_RegisterClassExW(&w);
}
int w_GetClassInfoExW(void *module, const utf16 *name, struct wndclass *to) {
    struct class *c = find_class(name);
    if (!c) {
        bl_error(1411);
        return 0;
    }
    *to = (struct wndclass){80, c->style, c->proc, 0, c->extra, bl_image[0], c->icon, c->cursor, c->background, NULL, name, c->small_icon};
    return c->atom;
}
int w_GetClassNameW(uint64_t h, utf16 *to, int room) {
    struct window *w = get(h);
    int n = 0;
    if (!w || room < 1) return 0;
    for (; n < room - 1 && w->class->name[n]; n++) to[n] = w->class->name[n];
    to[n] = 0;
    return n;
}

// ---- Messages --------------------------------------------------------------

static int64_t tell(struct window *w, uint32_t m, uint64_t a, int64_t b) {
    return w ? (int64_t)invoke(w->proc, w->self, m, a, b) : 0;
}
int64_t w_SendMessageW(uint64_t h, uint32_t m, uint64_t w, int64_t l) { return tell(get(h), m, w, l); }
int64_t w_CallWindowProcW(uint64_t proc, uint64_t h, uint32_t m, uint64_t w, int64_t l) { return invoke(proc, h, m, w, l); }

// The part of the screen that the program keeps the cursor in.
static rect clipping;
static bool clipped;
static void warp(int x, int y) {
    double k = screen_scale();
    point o = mode_origin();
    CGWarpMouseCursorPosition(CGPointMake((x + o.x) / k, (y + o.y) / k));
    // Or the mouse stands still for a moment after each time.
    CGAssociateMouseAndMouseCursorPosition(true);
}
// Back into that part, while the program is in front.
static void confine(point *p) {
    if (!clipped) return;
    int x = MAX(clipping.left, MIN(p->x, clipping.right - 1)), y = MAX(clipping.top, MIN(p->y, clipping.bottom - 1));
    if (x == p->x && y == p->y) return;
    p->x = x, p->y = y;
    if (NSApp.isActive && !getenv("BINLIFT_HIDDEN")) warp(x, y);
}
// A program that hides the cursor and keeps putting it back is reading how far
// the mouse moves. Then the cursor is left where it is, and the position it is
// told is where it put it plus what the mouse has done since: warping the
// cursor and asking for it again gives movements that never were.
static bool steered;
static point put;
static double put_at[2];
static double motion[3];
static int shown;
static void hold_mouse(bool);
int w_GetCursorPos(point *to) {
    if (steered) {
        *to = (point){put.x + (int)(motion[0] - put_at[0]), put.y + (int)(motion[1] - put_at[1])};
        return 1;
    }
    rect r = from_screen((NSRect){NSEvent.mouseLocation, {0, 0}});
    *to = (point){r.left, r.top};
    confine(to);
    return 1;
}
int w_ClipCursor(const rect *to) {
    clipped = to != NULL;
    if (to) clipping = *to;
    return 1;
}
int w_GetClipCursor(rect *to) {
    *to = clipped ? clipping : (rect){0, 0, w_GetSystemMetrics(0), w_GetSystemMetrics(1)};
    return 1;
}
int w_SetCursorPos(int x, int y) {
    if (getenv("BINLIFT_HIDDEN")) return 1;
    // Once is only a placing, as games do when their menu opens: the cursor is
    // left free, and messages say where it is. Again straight after is steering.
    static double last;
    double at = now();
    bool steer = shown < 0 && NSApp.isActive && (steered || at - last < 0.25);
    last = at;
    if (!steer || !steered) warp(x, y);
    put = (point){x, y}, put_at[0] = motion[0], put_at[1] = motion[1];
    if (steer && !steered) {
        steered = true;
        hold_mouse(true);
    }
    return 1;
}
int w_ShowCursor(int show) {
    if (show ? ++shown == 0 : --shown == -1) {
        if (show) {
            if (steered) {
                steered = false;
                hold_mouse(false);
                if (NSApp.isActive) warp(put.x, put.y);
            }
            [NSCursor unhide];
        } else
            [NSCursor hide];
    }
    return shown;
}
static void wake(void) {
    [NSApp postEvent:[NSEvent otherEventWithType:NSEventTypeApplicationDefined location:NSZeroPoint modifierFlags:0 timestamp:0
                                    windowNumber:0 context:nil subtype:0 data1:0 data2:0] atStart:NO];
}
int w_PostMessageW(uint64_t h, uint32_t m, uint64_t w, int64_t l) {
    if (queued == queue_room) queue = realloc(queue, (queue_room = queue_room * 2 + 64) * sizeof *queue);
    struct message *q = &queue[queued++];
    *q = (struct message){h, m, w, l, now() * 1000};
    w_GetCursorPos(&q->at);
    if (!NSThread.isMainThread) wake();
    return 1;
}
void w_PostQuitMessage(int code) {
    quit = true;
    quit_code = code;
}
uint32_t w_RegisterWindowMessageW(const utf16 *name) {
    static char *names[256];
    static int count;
    char *s = bl_narrow(name);
    for (int i = 0; i < count; i++)
        if (!strcasecmp(names[i], s)) return free(s), 0xc000 + i;
    if (count == 256) return free(s), 0;
    names[count] = s;
    return 0xc000 + count++;
}

uint64_t w_SetTimer(uint64_t h, uint64_t id, uint32_t ms, uint64_t proc) {
    static uint64_t next = 0x7000;
    if (!h) id = next++;
    int i = 0;
    while (i < timer_count && (timers[i].window != h || timers[i].id != id)) i++;
    if (i == timer_count) timers = realloc(timers, ++timer_count * sizeof *timers);
    double period = MAX(ms, 10) / 1000.0;
    timers[i] = (struct timer){h, id, proc, period, now() + period};
    return id ?: 1;
}
int w_KillTimer(uint64_t h, uint64_t id) {
    for (int i = 0; i < timer_count; i++) {
        if (timers[i].window == h && timers[i].id == id) {
            timers[i] = timers[--timer_count];
            return 1;
        }
    }
    return 0;
}

static struct window *needs_paint(struct window *w) {
    for (; w; w = w->next) {
        if (!w->visible) continue;
        if (!empty(&w->dirty)) return w;
        struct window *c = needs_paint(w->children);
        if (c) return c;
    }
    return NULL;
}

// What Windows would hand out next: posted messages, the end, painting, timers.
static bool take(struct message *m, uint64_t h, uint32_t low, uint32_t high, bool remove) {
    for (int i = 0; i < queued; i++) {
        if ((h && queue[i].window != h) || (high && (queue[i].message < low || queue[i].message > high))) continue;
        *m = queue[i];
        if (remove) memmove(queue + i, queue + i + 1, (--queued - i) * sizeof *queue);
        return true;
    }
    if (quit) {
        *m = (struct message){0, WM_QUIT, quit_code, 0, now() * 1000};
        if (remove) quit = false;
        return true;
    }
    struct window *w = high && (WM_PAINT < low || WM_PAINT > high) ? NULL : needs_paint(windows);
    if (w && (!h || w->self == h)) {
        *m = (struct message){w->self, WM_PAINT, 0, 0, now() * 1000};
        return true;
    }
    if (high && (WM_TIMER < low || WM_TIMER > high)) return false;
    for (int i = 0; i < timer_count; i++) {
        struct timer *t = &timers[i];
        if (t->due > now() || (h && t->window != h)) continue;
        *m = (struct message){t->window, WM_TIMER, t->id, t->proc, now() * 1000};
        if (remove) t->due = now() + t->period;
        return true;
    }
    return false;
}

// Let AppKit have its events, waiting for one if asked to.
static void pump(bool wait) {
    @autoreleasepool {
        NSDate *until = NSDate.distantPast;
        if (wait) {
            double due = 1e9;
            for (int i = 0; i < timer_count; i++) due = MIN(due, timers[i].due - now());
            until = [NSDate dateWithTimeIntervalSinceNow:MAX(due, 0)];
        }
        bl_leave();
        NSEvent *e = [NSApp nextEventMatchingMask:NSEventMaskAny untilDate:until inMode:NSDefaultRunLoopMode dequeue:YES];
        bl_enter();
        if (e) [NSApp sendEvent:e];
        [NSApp updateWindows];
    }
}
static void start(void);
// For a program that draws for long without asking for messages, as while it
// loads: without this its window never reaches the screen.
void w_pump_events(void) {
    static double last;
    if (!NSThread.isMainThread || now() - last < 0.05) return;
    last = now();
    pump(false);
}
int w_GetMessageW(struct message *m, uint64_t h, uint32_t low, uint32_t high) {
    start();
    pump(false);
    while (!take(m, h, low, high, true)) pump(true);
    return m->message != WM_QUIT;
}
int w_PeekMessageW(struct message *m, uint64_t h, uint32_t low, uint32_t high, uint32_t flags) {
    start();
    pump(false);
    return take(m, h, low, high, flags & 1);
}
int64_t w_DispatchMessageW(const struct message *m) {
    if (m->message == WM_TIMER && m->l) return call(m->l, m->window, WM_TIMER, m->w, m->time);
    return w_SendMessageW(m->window, m->message, m->w, m->l);
}

// ---- Painting --------------------------------------------------------------

// Where the client area begins in the picture of the window on top.
static point origin_of(struct window *w) {
    point p = {w->client.left, w->client.top};
    while (w->style & 0x40000000 && w->parent) {
        p.x += w->frame.left, p.y += w->frame.top;
        w = get(w->parent);
        p.x += w->client.left, p.y += w->client.top;
    }
    return p;
}
static bool own_frame(struct window *w);
static int caption(void);
@interface LiftedSurface : NSView
@end
@implementation LiftedSurface
// Clicks are for the window underneath.
- (NSView *)hitTest:(NSPoint)p { return nil; }
@end

NSView *w_window_surface(uint64_t h) {
    struct window *w = get(h), *t = top_of(w);
    if (!t || !t->view) return nil;
    double k = screen_scale();
    point o = origin_of(w);
    int above = own_frame(t) ? 0 : caption();
    NSRect r = NSMakeRect(o.x / k, (o.y - above) / k, (w->client.right - w->client.left) / k, (w->client.bottom - w->client.top) / k);
    if (!w->surface) {
        w->surface = [[LiftedSurface alloc] initWithFrame:r];
        w->surface.wantsBestResolutionOpenGLSurface = YES;
        [(NSView *)t->view addSubview:w->surface];
    } else if (!NSEqualRects(w->surface.frame, r)) {
        w->surface.frame = r;
    }
    return w->surface;
}

static uint64_t client_dc(struct window *w) {
    struct window *t = top_of(w);
    if (!t || !t->bitmap) return 0;
    point o = origin_of(w);
    rect limits = {o.x, o.y, o.x + w->client.right - w->client.left, o.y + w->client.bottom - w->client.top};
    for (struct window *p = w; p->style & 0x40000000 && p->parent;) {
        p = get(p->parent);
        point q = origin_of(p);
        rect r = {q.x, q.y, q.x + p->client.right - p->client.left, q.y + p->client.bottom - p->client.top};
        w_IntersectRect(&limits, &limits, &r);
    }
    return new_dc(t->bitmap, o, limits, w->self);
}
uint64_t w_GetDC(uint64_t h) {
    struct window *w = get(h);
    if (w) return client_dc(w);
    static struct bitmap *screen;
    if (!screen) screen = new_bitmap(1, 1, NULL, 0, false);
    return new_dc(screen, (point){0, 0}, (rect){0, 0, 1, 1}, 0);
}
int w_ReleaseDC(uint64_t h, uint64_t dc) {
    delete_dc(dc);
    present(top_of(get(h)));
    return 1;
}
uint64_t w_WindowFromDC(uint64_t h) {
    struct dc *d = object_of(h, DC);
    return d ? d->window : 0;
}
static rect whole(struct window *w) { return (rect){0, 0, w->client.right - w->client.left, w->client.bottom - w->client.top}; }
int w_InvalidateRect(uint64_t h, const rect *r, int erase) {
    struct window *w = get(h);
    if (!w) return 0;
    rect all = whole(w), part;
    if (w_IntersectRect(&part, r ?: &all, &all)) w_UnionRect(&w->dirty, &w->dirty, &part);
    w->erase |= erase;
    return 1;
}
int w_ValidateRect(uint64_t h, const rect *r) {
    struct window *w = get(h);
    if (w) w->dirty = (rect){0};
    return w != NULL;
}
static void invalidate_all(struct window *w) {
    w_InvalidateRect(w->self, NULL, true);
    for (struct window *c = w->children; c; c = c->next) invalidate_all(c);
}
static void paint_now(struct window *w) {
    for (int i = 0; i < 100; i++) {
        struct window *next = w->visible ? !empty(&w->dirty) ? w : needs_paint(w->children) : NULL;
        if (!next) break;
        tell(next, WM_PAINT, 0, 0);
        // One that does not paint would come back forever.
        next->dirty = (rect){0};
    }
}
int w_UpdateWindow(uint64_t h) {
    struct window *w = get(h);
    if (w) paint_now(w);
    return w != NULL;
}
int w_RedrawWindow(uint64_t h, const rect *r, uint64_t region, uint32_t flags) {
    struct window *w = get(h);
    if (!w) return 0;
    if (flags & 1) {
        w_InvalidateRect(h, r, flags & 4);
        if (flags & 0x80) for (struct window *c = w->children; c; c = c->next) invalidate_all(c);
    }
    if (flags & 8) w->dirty = (rect){0};
    if (flags & 0x100) paint_now(w);
    return 1;
}
struct paint { uint64_t dc; int32_t erase; rect area; int32_t unused[10]; };
extern int w_IntersectClipRect(uint64_t, int, int, int, int);
extern int w_FillRect(uint64_t, const rect *, uint64_t);
uint64_t w_BeginPaint(uint64_t h, struct paint *p) {
    struct window *w = get(h);
    memset(p, 0, sizeof *p);
    if (!w) return 0;
    p->dc = client_dc(w);
    p->area = w->dirty;
    w->dirty = (rect){0};
    w_IntersectClipRect(p->dc, p->area.left, p->area.top, p->area.right, p->area.bottom);
    if (w->erase) {
        w->erase = false;
        p->erase = !tell(w, WM_ERASEBKGND, p->dc, 0);
    }
    return p->dc;
}
int w_EndPaint(uint64_t h, const struct paint *p) {
    delete_dc(p->dc);
    present(top_of(get(h)));
    return 1;
}

// ---- The host --------------------------------------------------------------

@interface LiftedView : NSView <NSWindowDelegate> {
@public
    struct window *window;
    NSTrackingArea *area;
    bool resizing;
}
@end
@interface LiftedWindow : NSWindow
@end
@interface LiftedApplication : NSObject <NSApplicationDelegate>
@end

// What is behind the picture. LiberNT's programs say which colour they want.
static CGColorRef backdrop(struct window *w) {
    static utf16 *name;
    if (!name) name = bl_widen("LiberNT.Dwm.BackdropColor");
    if (!w->glass) return CGColorGetConstantColor(kCGColorBlack);
    uint64_t c = w_GetPropW(w->self, name);
    if (!c) return NSColor.windowBackgroundColor.CGColor;
    return [NSColor colorWithSRGBRed:(c & 255) / 255.0 green:(c >> 8 & 255) / 255.0 blue:(c >> 16 & 255) / 255.0 alpha:1].CGColor;
}
static void place_controls(struct window *);
// For looking at a program from a script: what it drew, and the views on it.
// Set once something else writes the snapshot, as Direct3D does.
int bl_snapshot_taken;
static void snapshot(const char *file) {
    if (bl_snapshot_taken) return;
    struct window *w = windows;
    while (w && !(w->view && w->bitmap && w->visible)) w = w->next;
    if (!w) return;
    @autoreleasepool {
        CGContextRef cg = bitmap_context(w->bitmap);
        CGImageRef drawn = CGBitmapContextCreateImage(cg);
        CGContextRelease(cg);
        int width = w->bitmap->width, height = w->bitmap->height;
        NSBitmapImageRep *out = [[[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL pixelsWide:width pixelsHigh:height bitsPerSample:8
            samplesPerPixel:4 hasAlpha:YES isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace bytesPerRow:0 bitsPerPixel:0] autorelease];
        [NSGraphicsContext saveGraphicsState];
        NSGraphicsContext.currentContext = [NSGraphicsContext graphicsContextWithBitmapImageRep:out];
        CGContextDrawImage(NSGraphicsContext.currentContext.CGContext, CGRectMake(0, 0, width, height), drawn);
        double k = screen_scale();
        NSView *top = w->view;
        for (NSView *v in top.subviews) {
            if (v.hidden || NSIsEmptyRect(v.bounds)) continue;
            NSBitmapImageRep *part = [v bitmapImageRepForCachingDisplayInRect:v.bounds];
            [v cacheDisplayInRect:v.bounds toBitmapImageRep:part];
            NSRect f = v.frame;
            double y = top.isFlipped ? height - NSMaxY(f) * k : f.origin.y * k;
            [part drawInRect:NSMakeRect(f.origin.x * k, y, f.size.width * k, f.size.height * k) fromRect:NSZeroRect
                   operation:NSCompositingOperationSourceOver fraction:1 respectFlipped:NO hints:nil];
        }
        [NSGraphicsContext restoreGraphicsState];
        [[out representationUsingType:NSBitmapImageFileTypePNG properties:@{}] writeToFile:@(file) atomically:YES];
        CGImageRelease(drawn);
    }
}
static void show_picture(struct window *w) {
    if (!w || !w->view || !w->bitmap) return;
    place_controls(w);
    CGContextRef cg = bitmap_context(w->bitmap);
    CGImageRef all = CGBitmapContextCreateImage(cg);
    CGContextRelease(cg);
    [CATransaction begin];
    [CATransaction setDisableActions:YES];
    ((NSView *)w->view).layer.contentsScale = screen_scale();
    ((NSView *)w->view).layer.contents = (id)all;
    ((NSView *)w->view).layer.backgroundColor = backdrop(w);
    [CATransaction commit];
    CGImageRelease(all);
}
static void present(struct window *w) {
    // Several paints in a row show up once.
    if (w && w->view) ((NSView *)w->view).needsDisplay = YES;
}

// The non-client area: none if the program draws it, else the title.
static bool own_frame(struct window *w) { return w->client.top < caption(); }

static NSWindowStyleMask mask_of(struct window *w) {
    if ((w->style & 0xc00000) != 0xc00000) return NSWindowStyleMaskBorderless;
    NSWindowStyleMask m = NSWindowStyleMaskTitled;
    if (w->style & 0x80000) m |= NSWindowStyleMaskClosable;
    if (w->style & 0x20000) m |= NSWindowStyleMaskMiniaturizable;
    if (w->style & 0x40000) m |= NSWindowStyleMaskResizable;
    return m | (own_frame(w) ? NSWindowStyleMaskFullSizeContentView : 0);
}

// Find out what is left for the client area.
static void calculate(struct window *w) {
    struct { rect r[3]; void *position; } p = {{w->frame, w->frame, w->client}, NULL};
    tell(w, WM_NCCALCSIZE, 1, (int64_t)&p);
    w->client = (rect){p.r[0].left - w->frame.left, p.r[0].top - w->frame.top, p.r[0].right - w->frame.left, p.r[0].bottom - w->frame.top};
    if (w->client.right < w->client.left) w->client.right = w->client.left;
    if (w->client.bottom < w->client.top) w->client.bottom = w->client.top;
}
// Programs that draw their title leave room for the buttons on the right.
enum { BUTTON_STEP = 20, BUTTON_ROOM = 72 };
static void place_buttons(struct window *w) {
    static const NSWindowButton order[] = {NSWindowCloseButton, NSWindowZoomButton, NSWindowMiniaturizeButton};
    if (!w->host || !own_frame(w)) return;
    for (int i = 0; i < 3; i++) {
        NSButton *b = [w->host standardWindowButton:order[i]];
        NSRect r = b.frame;
        r.origin.x = b.superview.bounds.size.width - BUTTON_STEP * (i + 1) - 6;
        b.autoresizingMask = NSViewMinXMargin | NSViewMinYMargin;
        b.frame = r;
    }
}
static void host_style(struct window *w) {
    if (!w->host) return;
    setting = true;
    w->host.styleMask = mask_of(w);
    w->host.titlebarAppearsTransparent = own_frame(w);
    w->host.titleVisibility = own_frame(w) ? NSWindowTitleHidden : NSWindowTitleVisible;
    [w->host setFrame:to_screen(w->frame) display:NO];
    place_buttons(w);
    setting = false;
}
// A mode of 0 by 0 is the screen's own.
int w_SetDisplayMode(int width, int height) {
    static NSWindow *backdrop;
    if (width == bl_mode_width && height == bl_mode_height) return 0;
    start();
    @autoreleasepool {
        bl_mode_width = width, bl_mode_height = height;
        bool shown = !getenv("BINLIFT_HIDDEN");
        if (shown) {
            // What is behind a picture of other proportions is black.
            if (width && !backdrop) {
                backdrop = [[NSWindow alloc] initWithContentRect:NSScreen.screens.firstObject.frame styleMask:NSWindowStyleMaskBorderless
                                                         backing:NSBackingStoreBuffered defer:NO];
                backdrop.backgroundColor = NSColor.blackColor;
                backdrop.ignoresMouseEvents = YES;
                backdrop.releasedWhenClosed = NO;
            }
            NSApp.presentationOptions = width ? NSApplicationPresentationHideDock | NSApplicationPresentationHideMenuBar
                                              : NSApplicationPresentationDefault;
            if (width) [backdrop orderFront:nil];
            else [backdrop orderOut:nil];
        }
        for (struct window *w = windows; w; w = w->next) {
            if (!w->host) continue;
            setting = true;
            [w->host setFrame:to_screen(w->frame) display:YES];
            setting = false;
            if (width && w->visible && shown) [w->host orderFront:nil];
        }
    }
    return 0;
}
// Give the picture the size of the window, keeping what it shows.
static void fit_picture(struct window *w) {
    int width = MAX(1, w->frame.right - w->frame.left), height = MAX(1, w->frame.bottom - w->frame.top);
    if (w->bitmap && w->bitmap->width == width && w->bitmap->height == height) return;
    struct bitmap *b = new_bitmap(width, height, NULL, 0, false);
    if (w->bitmap) {
        for (int y = 0; y < MIN(height, w->bitmap->height); y++)
            memcpy(b->bits + y * b->stride, w->bitmap->bits + y * w->bitmap->stride, MIN(b->stride, w->bitmap->stride));
        free_bitmap(w->bitmap);
    }
    w->bitmap = b;
}

struct position { uint64_t window, after; int x, y, w, h; uint32_t flags; };
static void moved(struct window *w, rect old, uint32_t flags) {
    bool size = old.right - old.left != w->frame.right - w->frame.left || old.bottom - old.top != w->frame.bottom - w->frame.top;
    if (size || flags & 0x20) {
        rect was = w->client;
        calculate(w);
        if (!w->parent || !(w->style & 0x40000000)) fit_picture(w);
        if (size || memcmp(&was, &w->client, sizeof was)) invalidate_all(w);
    }
    struct position p = {w->self, 0, w->frame.left, w->frame.top, w->frame.right - w->frame.left, w->frame.bottom - w->frame.top, flags | (size ? 0 : 1)};
    tell(w, WM_WINDOWPOSCHANGED, 0, (int64_t)&p);
}

// Called after a key or the mouse has done something.
void (*bl_input_hook)(void);
// The keys and buttons as of the last event that the program got.
static NSEventModifierFlags held;
static NSUInteger pressed;
static void note(NSEvent *e) {
    held = e.modifierFlags;
    if (bl_input_hook) dispatch_async(dispatch_get_main_queue(), ^{ if (bl_input_hook) bl_input_hook(); });
    switch (e.type) {
    case NSEventTypeLeftMouseDown: pressed |= 1; break;
    case NSEventTypeLeftMouseUp: pressed &= ~1ul; break;
    case NSEventTypeRightMouseDown: pressed |= 2; break;
    case NSEventTypeRightMouseUp: pressed &= ~2ul; break;
    case NSEventTypeOtherMouseDown: pressed |= 4; break;
    case NSEventTypeOtherMouseUp: pressed &= ~4ul; break;
    default: break;
    }
}
// How far the mouse itself has moved, in pixels, and its wheels have turned,
// since the program began: what reads the mouse directly goes by these, which
// go on when the cursor is at the edge of the screen.
void w_mouse_motion(int32_t to[3]) {
    for (int i = 0; i < 3; i++) to[i] = (int32_t)motion[i];
}
// One that has the mouse for itself sees no cursor, which stays where it is.
static bool exclusive;
static void hold_mouse(bool held_) {
    static bool is;
    if (is == held_ || getenv("BINLIFT_HIDDEN")) return;
    NSWindow *front = NSApp.keyWindow;
    if (held_ && front) {
        NSPoint at = NSEvent.mouseLocation;
        NSRect inside = [front contentRectForFrameRect:front.frame];
        // On the title bar the mouse is left alone, to move or close the
        // window with: it is taken on a click in the picture.
        if (NSPointInRect(at, front.frame) && !NSPointInRect(at, inside)) return;
        // Elsewhere it is brought over the window, or a click would leave it.
        if (!NSPointInRect(at, inside))
            CGWarpMouseCursorPosition(CGPointMake(NSMidX(inside), NSScreen.screens.firstObject.frame.size.height - NSMidY(inside)));
    }
    is = held_;
    CGAssociateMouseAndMouseCursorPosition(!held_);
    if (held_) [NSCursor hide];
    else [NSCursor unhide];
}
void w_mouse_exclusive(int on) {
    exclusive = on;
    hold_mouse(on && NSApp.isActive);
}
static void moved_by(NSEvent *e) {
    double k = screen_scale();
    motion[0] += e.deltaX * k, motion[1] += e.deltaY * k;
}
static int modifiers(void) {
    NSEventModifierFlags f = held;
    NSUInteger b = pressed;
    // The keys that do what Ctrl does.
    bool control = f & (NSEventModifierFlagControl | NSEventModifierFlagCommand);
    return (b & 1) | (b & 2) | (b & 4 ? 16 : 0) | (f & NSEventModifierFlagShift ? 4 : 0) | (control ? 8 : 0);
}

@implementation LiftedWindow
- (BOOL)canBecomeKeyWindow { return YES; }
- (BOOL)canBecomeMainWindow { return YES; }
@end

@implementation LiftedView
- (BOOL)isFlipped { return YES; }
- (BOOL)acceptsFirstResponder { return YES; }
- (BOOL)acceptsFirstMouse:(NSEvent *)e { return YES; }
- (BOOL)mouseDownCanMoveWindow { return NO; }
- (BOOL)wantsUpdateLayer { return YES; }
- (void)updateLayer { show_picture(window); }
- (void)updateTrackingAreas {
    if (area) [self removeTrackingArea:area];
    [area release];
    area = [[NSTrackingArea alloc] initWithRect:self.bounds
                                        options:NSTrackingMouseMoved | NSTrackingMouseEnteredAndExited | NSTrackingActiveInActiveApp | NSTrackingInVisibleRect
                                          owner:self userInfo:nil];
    [self addTrackingArea:area];
    [super updateTrackingAreas];
}

// The window that the mouse is over, and what is there.
static struct window *child_at(struct window *w, int x, int y) {
    for (struct window *c = w->children; c; c = c->next) {
        point o = origin_of(c);
        rect r = {o.x, o.y, o.x + c->client.right - c->client.left, o.y + c->client.bottom - c->client.top};
        if (c->visible && x >= r.left && x < r.right && y >= r.top && y < r.bottom) return child_at(c, x, y);
    }
    return w;
}
- (void)mouse:(NSEvent *)e message:(uint32_t)m extra:(int)extra {
    note(e);
    // AppKit still has events for the view of a window that is gone.
    if (!window) return;
    double k = screen_scale();
    NSPoint p = [self convertPoint:e.locationInWindow fromView:nil];
    int x = floor(p.x * k), y = floor(p.y * k) + (own_frame(window) ? 0 : caption());
    int sx = x + window->frame.left, sy = y + window->frame.top;
    struct window *w = get(capture) ?: child_at(window, x, y);
    if (w->disabled) return;
    int64_t hit = 1;
    if (!capture) hit = (int)tell(w, WM_NCHITTEST, 0, two(sx, sy));
    if (under_mouse && under_mouse != w->self && under_mouse == tracked) {
        w_PostMessageW(tracked, WM_MOUSELEAVE, 0, 0);
        tracked = 0;
    }
    under_mouse = w->self;
    if (m == WM_MOUSEMOVE || m == WM_MOUSEMOVE + 1) tell(w, WM_SETCURSOR, w->self, two((int)hit, m));
    if (hit == 1 || m >= WM_MOUSEWHEEL) {
        point o = origin_of(w);
        bool wheel = m >= WM_MOUSEWHEEL;
        if (e.type == NSEventTypeLeftMouseDown || e.type == NSEventTypeRightMouseDown)
            if (e.clickCount == 2 && w->class->style & 8) m += 2;
        w_PostMessageW(w->self, m, modifiers() | (uint32_t)extra << 16, wheel ? two(sx, sy) : two(x - o.x, y - o.y));
        return;
    }
    if (tracked == w->self) {
        w_PostMessageW(tracked, WM_MOUSELEAVE, 0, 0);
        tracked = 0;
    }
    if (m == WM_MOUSEMOVE + 1 && hit == 2) {
        if (e.clickCount == 2) [window->host performZoom:nil];
        else [window->host performWindowDragWithEvent:e];
        return;
    }
    w_PostMessageW(w->self, m - WM_MOUSEMOVE + WM_NCMOUSEMOVE, hit, two(sx, sy));
}
- (void)mouseMoved:(NSEvent *)e { moved_by(e); [self mouse:e message:WM_MOUSEMOVE extra:0]; }
- (void)mouseDragged:(NSEvent *)e { moved_by(e); [self mouse:e message:WM_MOUSEMOVE extra:0]; }
- (void)rightMouseDragged:(NSEvent *)e { moved_by(e); [self mouse:e message:WM_MOUSEMOVE extra:0]; }
- (void)otherMouseDragged:(NSEvent *)e { moved_by(e); [self mouse:e message:WM_MOUSEMOVE extra:0]; }
- (void)mouseDown:(NSEvent *)e { hold_mouse(exclusive || steered); [self mouse:e message:0x201 extra:0]; }
- (void)mouseUp:(NSEvent *)e { [self mouse:e message:0x202 extra:0]; }
- (void)rightMouseDown:(NSEvent *)e { hold_mouse(exclusive || steered); [self mouse:e message:0x204 extra:0]; }
- (void)rightMouseUp:(NSEvent *)e { [self mouse:e message:0x205 extra:0]; }
- (void)otherMouseDown:(NSEvent *)e { hold_mouse(exclusive || steered); [self mouse:e message:0x207 extra:0]; }
- (void)otherMouseUp:(NSEvent *)e { [self mouse:e message:0x208 extra:0]; }
- (void)mouseExited:(NSEvent *)e {
    if (tracked) w_PostMessageW(tracked, WM_MOUSELEAVE, 0, 0);
    tracked = under_mouse = 0;
}
- (void)scrollWheel:(NSEvent *)e {
    // 120 is a step of a wheel, which is about 40 points.
    static double x, y;
    double k = e.hasPreciseScrollingDeltas ? 3 : 120;
    x += e.scrollingDeltaX * k, y += e.scrollingDeltaY * k;
    motion[2] += trunc(y);
    if (bl_input_hook) bl_input_hook();
    if (fabs(y) >= 1) [self mouse:e message:WM_MOUSEWHEEL extra:(int)y];
    if (fabs(x) >= 1) [self mouse:e message:WM_MOUSEHWHEEL extra:-(int)x];
    x -= trunc(x), y -= trunc(y);
}

// ---- Keys

// Numbers of keys: by what they type, and by where they are.
static int key_of(NSEvent *e) {
    switch (e.keyCode) {
    case 36: case 76: return 13;
    case 48: return 9;
    case 49: return 32;
    case 51: return 8;
    case 53: return 27;
    case 71: return 0x0c;
    case 65: return 0x6e;
    case 67: return 0x6a;
    case 69: return 0x6b;
    case 75: return 0x6f;
    case 78: return 0x6d;
    case 81: return 13;
    case 82: case 83: case 84: case 85: case 86: case 87: case 88: case 89: return 0x60 + e.keyCode - 82;
    case 91: return 0x68;
    case 92: return 0x69;
    case 96: return 0x74; case 97: return 0x75; case 98: return 0x76; case 99: return 0x72; case 100: return 0x77;
    case 101: return 0x78; case 103: return 0x7a; case 109: return 0x79; case 111: return 0x7b; case 118: return 0x73;
    case 120: return 0x71; case 122: return 0x70;
    case 114: return 0x2d;
    case 115: return 0x24; case 116: return 0x21; case 117: return 0x2e; case 119: return 0x23; case 121: return 0x22;
    case 123: return 0x25; case 124: return 0x27; case 125: return 0x28; case 126: return 0x26;
    }
    // The character without Shift, on a US keyboard.
    NSString *s = [e charactersByApplyingModifiers:0];
    int c = s.length ? [s characterAtIndex:0] : 0;
    if (c >= 'a' && c <= 'z') return c - 32;
    if (c >= '0' && c <= '9') return c;
    static const char marks[] = ";=,-./`[\\]'";
    static const uint8_t keys[] = {0xba, 0xbb, 0xbc, 0xbd, 0xbe, 0xbf, 0xc0, 0xdb, 0xdc, 0xdd, 0xde};
    const char *m = c && c < 128 ? strchr(marks, c) : NULL;
    return m ? keys[m - marks] : 0;
}
static utf16 typed[256];
static bool down[256];
// Keys that are asked for whichever window has the keyboard. Those of other
// programs' windows are not seen.
static struct hot_key { uint64_t window; int id; uint32_t modifiers, key; bool used; } hot_keys[64];
int w_RegisterHotKey(uint64_t window, int id, uint32_t modifiers, uint32_t key) {
    struct hot_key *empty = NULL;
    for (int i = 0; i < 64; i++) {
        struct hot_key *k = &hot_keys[i];
        if (!k->used) empty = empty ?: k;
        else if (k->window == window && k->id == id) empty = k;
        else if (k->key == key && k->modifiers == (modifiers & 15)) return 0;
    }
    if (!empty) return 0;
    *empty = (struct hot_key){window, id, modifiers & 15, key, true};
    return 1;
}
int w_UnregisterHotKey(uint64_t window, int id) {
    for (int i = 0; i < 64; i++)
        if (hot_keys[i].used && hot_keys[i].window == window && hot_keys[i].id == id) return hot_keys[i].used = false, 1;
    return 0;
}
- (void)key:(NSEvent *)e up:(bool)up {
    if (!window) return;
    note(e);
    int v = key_of(e);
    if (!v) return;
    down[v] = !up;
    bool alt = e.modifierFlags & NSEventModifierFlagOption;
    NSString *s = e.characters;
    // Ctrl with a letter types its number.
    bool control = e.modifierFlags & (NSEventModifierFlagControl | NSEventModifierFlagCommand);
    typed[v] = control ? (v >= 'A' && v <= 'Z' ? v - 64 : 0) : s.length ? [s characterAtIndex:0] : 0;
    if (v == 8) typed[v] = control ? 127 : 8;
    if (v == 13) typed[v] = 13;
    if (typed[v] >= 0xf700 && typed[v] <= 0xf8ff) typed[v] = 0;
    if (v == 0x2e || v == 0x0c) typed[v] = 0;
    int64_t l = 1 | (int64_t)e.keyCode << 16 | (up ? 0xc0000000 : 0) | (!up && e.isARepeat ? 0x40000000 : 0);
    uint64_t to = focus ?: window->self;
    uint32_t held = (alt ? 1 : 0) | (e.modifierFlags & (NSEventModifierFlagControl | NSEventModifierFlagCommand) ? 2 : 0)
                  | (e.modifierFlags & NSEventModifierFlagShift ? 4 : 0);
    for (int i = 0; i < 64 && !up; i++)
        if (hot_keys[i].used && hot_keys[i].key == v && (hot_keys[i].modifiers & 7) == held) {
            w_PostMessageW(hot_keys[i].window, 0x312, hot_keys[i].id, hot_keys[i].modifiers | (int64_t)v << 16);
            return;
        }
    w_PostMessageW(to, (up ? WM_KEYUP : WM_KEYDOWN) + (alt && !typed[v] ? 4 : 0), v, l);
}
- (void)keyDown:(NSEvent *)e { [self key:e up:false]; }
- (void)keyUp:(NSEvent *)e { [self key:e up:true]; }
- (BOOL)performKeyEquivalent:(NSEvent *)e {
    // The menu of the application goes first; Cmd is Ctrl for the program.
    if (!(e.modifierFlags & NSEventModifierFlagCommand) || [NSApp.mainMenu performKeyEquivalent:e]) return e.modifierFlags & NSEventModifierFlagCommand;
    [self key:e up:false];
    [self key:e up:true];
    return YES;
}
- (void)flagsChanged:(NSEvent *)e {
    if (!window) return;
    note(e);
    static const struct { NSEventModifierFlags flag; int key; } all[] = {
        {NSEventModifierFlagShift, 16}, {NSEventModifierFlagControl, 17}, {NSEventModifierFlagOption, 18}};
    for (int i = 0; i < 3; i++) {
        bool is = e.modifierFlags & all[i].flag;
        if (is == down[all[i].key]) continue;
        down[all[i].key] = is;
        w_PostMessageW(focus ?: window->self, is ? WM_KEYDOWN : WM_KEYUP, all[i].key, is ? 1 : 0xc0000001);
    }
}

// ---- The window

- (BOOL)windowShouldClose:(NSWindow *)host {
    w_PostMessageW(window->self, WM_SYSCOMMAND, 0xf060, 0);
    return NO;
}
- (void)frameChanged {
    if (setting || !window) return;
    rect old = window->frame;
    window->frame = from_screen(window->host.frame);
    if (!window->zoomed && !window->host.isZoomed) window->normal = window->frame;
    if (!memcmp(&old, &window->frame, sizeof old)) return;
    moved(window, old, 4);
    paint_now(window);
    show_picture(window);
    place_buttons(window);
}
- (void)windowDidResize:(NSNotification *)n { [self frameChanged]; }
- (void)windowDidMove:(NSNotification *)n { [self frameChanged]; }
- (void)windowWillStartLiveResize:(NSNotification *)n { tell(window, WM_ENTERSIZEMOVE, 0, 0); }
- (void)windowDidEndLiveResize:(NSNotification *)n { tell(window, WM_EXITSIZEMOVE, 0, 0); }
- (NSSize)windowWillResize:(NSWindow *)host toSize:(NSSize)size {
    // Reserved, the largest size and place, and the smallest and largest size
    // when it is dragged.
    double k = screen_scale();
    point p[5] = {{0, 0}, {1 << 20, 1 << 20}, {0, 0}, {120 * k, caption()}, {1 << 20, 1 << 20}};
    tell(window, WM_GETMINMAXINFO, 0, (int64_t)p);
    return NSMakeSize(MIN(MAX(size.width, p[3].x / k), p[4].x / k), MIN(MAX(size.height, p[3].y / k), p[4].y / k));
}
- (void)windowDidBecomeKey:(NSNotification *)n {
    hold_mouse(exclusive || steered);
    if (active == window->self) return;
    active = window->self;
    tell(window, WM_ACTIVATEAPP, 1, 0);
    tell(window, WM_NCACTIVATE, 1, 0);
    tell(window, WM_ACTIVATE, 1, 0);
}
- (void)windowDidResignKey:(NSNotification *)n {
    hold_mouse(false);
    if (!window || active != window->self) return;
    active = 0;
    memset(down, 0, sizeof down);
    held = pressed = 0;
    tell(window, WM_ACTIVATEAPP, 0, 0);
    tell(window, WM_NCACTIVATE, 0, 0);
    tell(window, WM_ACTIVATE, 0, 0);
    if (focus) {
        uint64_t old = focus;
        focus = 0;
        w_SendMessageW(old, WM_KILLFOCUS, 0, 0);
    }
}
- (void)viewDidChangeEffectiveAppearance {
    static utf16 *what;
    if (!what) what = bl_widen("ImmersiveColorSet");
    if (window) w_PostMessageW(window->self, WM_SETTINGCHANGE, 0, (int64_t)what);
}
@end

@implementation LiftedApplication
- (NSApplicationTerminateReply)applicationShouldTerminate:(NSApplication *)a {
    // The program decides, as when its window is closed.
    for (struct window *w = windows; w; w = w->next)
        if (w->host && w->visible) w_PostMessageW(w->self, WM_CLOSE, 0, 0);
    if (!windows) exit(0);
    return NSTerminateCancel;
}
@end

static void start(void) {
    static bool started;
    if (started) return;
    started = true;
    @autoreleasepool {
        [NSApplication sharedApplication];
        // `accessory` keeps scripts and tests from taking the focus.
        bool quiet = getenv("BINLIFT_ACCESSORY") || getenv("BINLIFT_HIDDEN");
        [NSApp setActivationPolicy:quiet ? NSApplicationActivationPolicyAccessory : NSApplicationActivationPolicyRegular];
        const char *file = getenv("BINLIFT_SNAPSHOT");
        if (file) {
            NSTimer *t = [NSTimer timerWithTimeInterval:1 repeats:YES block:^(NSTimer *timer) { snapshot(file); }];
            [NSRunLoop.mainRunLoop addTimer:t forMode:NSRunLoopCommonModes];
        }
        NSApp.delegate = [LiftedApplication new];
        NSMenu *bar = [NSMenu new], *menu = [NSMenu new];
        NSMenuItem *item = [bar addItemWithTitle:@"" action:nil keyEquivalent:@""];
        NSString *name = NSProcessInfo.processInfo.processName;
        [menu addItemWithTitle:[@"Hide " stringByAppendingString:name] action:@selector(hide:) keyEquivalent:@"h"];
        [menu addItem:NSMenuItem.separatorItem];
        [menu addItemWithTitle:[@"Quit " stringByAppendingString:name] action:@selector(terminate:) keyEquivalent:@"q"];
        item.submenu = menu;
        NSApp.mainMenu = bar;
        [NSApp finishLaunching];
    }
}

// ---- Windows ---------------------------------------------------------------

struct create { uint64_t parameter, instance, menu, parent; int h, w, y, x; int32_t style; const utf16 *name, *class; uint32_t extended; };

static void set_text(struct window *w, const utf16 *text) {
    free(w->text);
    size_t n = text ? bl_wcslen(text) : 0;
    w->text = calloc(n + 1, 2);
    if (n) memcpy(w->text, text, n * 2);
    if (w->host) w->host.title = [NSString stringWithCharacters:w->text length:n];
}
static void link_window(struct window *w) {
    struct window *p = w->style & 0x40000000 ? get(w->parent) : NULL;
    struct window **list = p ? &p->children : &windows;
    w->next = *list;
    *list = w;
}
static void unlink_window(struct window *w) {
    struct window *p = w->style & 0x40000000 ? get(w->parent) : NULL;
    for (struct window **l = p ? &p->children : &windows; *l; l = &(*l)->next) {
        if (*l == w) {
            *l = w->next;
            return;
        }
    }
}

int w_DestroyWindow(uint64_t h) {
    struct window *w = get(h);
    if (!w || w->dying) return 0;
    w->dying = true;
    tell(w, WM_DESTROY, 0, 0);
    while (w->children) if (!w_DestroyWindow(w->children->self)) break;
    tell(w, WM_NCDESTROY, 0, 0);
    if (focus == h) focus = 0;
    if (capture == h) capture = 0;
    if (active == h) active = 0;
    if (tracked == h) tracked = 0;
    if (under_mouse == h) under_mouse = 0;
    for (int i = timer_count; i--;) if (timers[i].window == h) timers[i] = timers[--timer_count];
    int kept = 0;
    for (int i = 0; i < queued; i++) if (queue[i].window != h) queue[kept++] = queue[i];
    queued = kept;
    [w->surface removeFromSuperview];
    [w->surface release];
    [w->control removeFromSuperview];
    [w->control release];
    unlink_window(w);
    if (w->host) {
        w->view->window = NULL;
        w->host.delegate = nil;
        [w->host orderOut:nil];
        [w->host close];
        [w->host release];
        [(NSView *)w->view release];
    }
    free_bitmap(w->bitmap);
    drop_handle(h);
    free(w->text);
    free(w->extra);
    free(w);
    return 1;
}

void w_standard_classes(void);
static void install_menu(struct window *);
static void place_controls(struct window *);

uint64_t w_CreateWindowExW(uint32_t extended, const utf16 *class, const utf16 *name, uint32_t style, int x, int y, int width, int height,
                           uint64_t parent, uint64_t menu, void *instance, uint64_t parameter) {
    start();
    struct class *c = find_class(class);
    if (!c) w_standard_classes(), c = find_class(class);
    if (!c) {
        bl_error(1407);
        return 0;
    }
    bool child = style & 0x40000000;
    double k = screen_scale();
    rect work = from_screen(NSScreen.mainScreen.visibleFrame);
    // CW_USEDEFAULT.
    if (x == INT32_MIN) {
        static int step;
        x = child ? 0 : work.left + 120 * k + step % 8 * 24 * k;
        y = child ? 0 : work.top + 60 * k + step++ % 8 * 24 * k;
    }
    if (width == INT32_MIN) width = child ? 0 : 800 * k, height = child ? 0 : 600 * k;
    struct window *w = calloc(1, sizeof *w);
    w->self = new_handle(WINDOW, w);
    w->parent = parent, w->menu = menu, w->proc = c->proc, w->class = c, w->instance = (uint64_t)instance;
    // Windows with a title that are not popups always have all of it.
    if (!child && !(style & 0x80000000)) style |= 0xc00000;
    w->style = style & ~0x10000000, w->extended = extended;
    w->extra = calloc(1, c->extra + 8);
    w->frame = w->normal = (rect){x, y, x + width, y + height};
    w->client = (rect){0, 0, width, height};
    link_window(w);
    uint64_t h = w->self;
    struct create p = {parameter, (uint64_t)instance, menu, parent, height, width, y, x, style, name, class, extended};
    point sizes[5] = {{0, 0}, {1 << 20, 1 << 20}, {0, 0}, {0, 0}, {1 << 20, 1 << 20}};
    if (!child) tell(w, WM_GETMINMAXINFO, 0, (int64_t)sizes);
    if (!tell(w, WM_NCCREATE, 0, (int64_t)&p)) {
        if (get(h)) w_DestroyWindow(h);
        return 0;
    }
    if (!w->text) set_text(w, (uintptr_t)name >> 16 ? name : NULL);
    calculate(w);
    if (!child) {
        fit_picture(w);
        NSRect r = to_screen(w->frame);
        w->host = [[LiftedWindow alloc] initWithContentRect:r styleMask:mask_of(w) backing:NSBackingStoreBuffered defer:YES];
        w->host.releasedWhenClosed = NO;
        w->host.title = [NSString stringWithCharacters:w->text length:bl_wcslen(w->text)];
        w->host.tabbingMode = NSWindowTabbingModeDisallowed;
        w->view = [[LiftedView alloc] initWithFrame:NSMakeRect(0, 0, r.size.width, r.size.height)];
        NSView *v = w->view;
        w->view->window = w;
        v.wantsLayer = YES;
        v.layerContentsRedrawPolicy = NSViewLayerContentsRedrawOnSetNeedsDisplay;
        v.layer.contentsGravity = kCAGravityBottomLeft;
        v.layer.masksToBounds = YES;
        w->host.contentView = v;
        [w->host makeFirstResponder:v];
        w->host.acceptsMouseMovedEvents = YES;
        host_style(w);
        w->host.delegate = w->view;
    }
    if ((int)tell(w, WM_CREATE, 0, (int64_t)&p) == -1) {
        if (get(h)) w_DestroyWindow(h);
        return 0;
    }
    if (!get(h)) return 0;
    tell(w, WM_SIZE, 0, two(w->client.right - w->client.left, w->client.bottom - w->client.top));
    tell(w, WM_MOVE, 0, two(w->frame.left + w->client.left, w->frame.top + w->client.top));
    extern int w_ShowWindow(uint64_t, int);
    if (style & 0x10000000) w_ShowWindow(h, 5);
    return h;
}

static void set_focus(uint64_t h) {
    uint64_t old = focus;
    if (old == h) return;
    focus = h;
    if (old) w_SendMessageW(old, WM_KILLFOCUS, h, 0);
    if (h) w_SendMessageW(h, WM_SETFOCUS, old, 0);
}
uint64_t w_SetFocus(uint64_t h) {
    uint64_t old = focus;
    set_focus(h);
    return old;
}
uint64_t w_GetFocus(void) { return focus; }
uint64_t w_GetForegroundWindow(void) { return active; }
int w_SetForegroundWindow(uint64_t h) {
    struct window *w = top_of(get(h));
    if (!w) return 0;
    [w->host makeKeyAndOrderFront:nil];
    [NSApp activateIgnoringOtherApps:YES];
    return 1;
}

// 0 hides, 3 fills the screen, 6 and others minimize, 9 and 1 undo that.
int w_ShowWindow(uint64_t h, int how) {
    struct window *w = get(h);
    if (!w) return 0;
    bool was = w->visible, show = how != 0;
    if (show != was) {
        tell(w, WM_SHOWWINDOW, show, 0);
        w->visible = show;
        w->style = show ? w->style | 0x10000000 : w->style & ~0x10000000;
        if (show) invalidate_all(w);
        else if (w->style & 0x40000000 && get(w->parent)) w_InvalidateRect(w->parent, NULL, true);
    }
    if (!w->host) return was;
    if (!show) {
        [w->host orderOut:nil];
        return was;
    }
    if (how == 2 || how == 6 || how == 7 || how == 11) {
        [w->host miniaturize:nil];
        return was;
    }
    if (w->host.isMiniaturized) [w->host deminiaturize:nil];
    if ((how == 3) != w->zoomed && (how == 3 || how == 1 || how == 9)) {
        w->zoomed = how == 3;
        rect old = w->frame;
        if (w->zoomed) w->normal = old;
        w->style = w->zoomed ? w->style | 0x1000000 : w->style & ~0x1000000;
        w->frame = w->zoomed ? from_screen(NSScreen.mainScreen.visibleFrame) : w->normal;
        setting = true;
        [w->host setFrame:to_screen(w->frame) display:NO];
        setting = false;
        moved(w, old, 0);
    }
    if (w->host && show) install_menu(w);
    paint_now(w);
    show_picture(w);
    // For trying a program from a script, without putting it on the screen.
    if (getenv("BINLIFT_HIDDEN")) {
    } else if (how == 4 || how == 8 || getenv("BINLIFT_ACCESSORY")) {
        [w->host orderFront:nil];
    } else {
        [NSApp activateIgnoringOtherApps:YES];
        [w->host makeKeyAndOrderFront:nil];
    }
    if (!was && !active) {
        active = h;
        tell(w, WM_ACTIVATEAPP, 1, 0);
        tell(w, WM_NCACTIVATE, 1, 0);
        tell(w, WM_ACTIVATE, 1, 0);
    }
    return was;
}

int w_SetWindowPos(uint64_t h, uint64_t after, int x, int y, int width, int height, uint32_t flags) {
    struct window *w = get(h);
    if (!w) return 0;
    struct position p = {h, after, x, y, width, height, flags};
    tell(w, WM_WINDOWPOSCHANGING, 0, (int64_t)&p);
    rect old = w->frame, r = old;
    if (!(p.flags & 2)) w_OffsetRect(&r, p.x - r.left, p.y - r.top);
    if (!(p.flags & 1)) r.right = r.left + MAX(p.w, 0), r.bottom = r.top + MAX(p.h, 0);
    w->frame = r;
    if (!w->zoomed) w->normal = r;
    bool changed = memcmp(&old, &r, sizeof r);
    if (changed && w->style & 0x40000000 && get(w->parent)) invalidate_all(get(w->parent));
    if (w->host && changed) {
        setting = true;
        [w->host setFrame:to_screen(r) display:NO];
        setting = false;
    }
    if (changed || p.flags & 0x20) moved(w, old, p.flags);
    if (p.flags & 0x20) host_style(w);
    if (p.flags & 0x40) w_ShowWindow(h, p.flags & 0x10 ? 8 : 5);
    if (p.flags & 0x80) w_ShowWindow(h, 0);
    if (w->host && !(p.flags & 4) && (after == (uint64_t)-1 || after == (uint64_t)-2)) {
        w->host.level = after == (uint64_t)-1 ? NSFloatingWindowLevel : NSNormalWindowLevel;
        w->extended = after == (uint64_t)-1 ? w->extended | 8 : w->extended & ~8;
    }
    return 1;
}
int w_MoveWindow(uint64_t h, int x, int y, int width, int height, int repaint) { return w_SetWindowPos(h, 0, x, y, width, height, 0x14); }

struct placement { uint32_t size, flags, show; point smallest, largest; rect normal; };
int w_GetWindowPlacement(uint64_t h, struct placement *p) {
    struct window *w = get(h);
    if (!w) return 0;
    *p = (struct placement){44, 0, w->zoomed ? 3 : w->host.isMiniaturized ? 2 : 1, {-1, -1}, {-1, -1}, w->normal};
    return 1;
}
int w_SetWindowPlacement(uint64_t h, const struct placement *p) {
    struct window *w = get(h);
    if (!w) return 0;
    rect r = p->normal;
    w_SetWindowPos(h, 0, r.left, r.top, r.right - r.left, r.bottom - r.top, 0x14);
    w_ShowWindow(h, p->show);
    return 1;
}

int w_IsWindow(uint64_t h) { return get(h) != NULL; }
int w_IsWindowVisible(uint64_t h) {
    struct window *w = get(h);
    while (w && w->visible && w->style & 0x40000000) w = get(w->parent);
    return w && w->visible;
}
int w_IsWindowEnabled(uint64_t h) { return get(h) && !get(h)->disabled; }
int w_EnableWindow(uint64_t h, int enable) {
    struct window *w = get(h);
    if (!w) return 0;
    bool was = w->disabled;
    w->disabled = !enable;
    if (was == !!enable) tell(w, WM_ENABLE, enable, 0);
    return was;
}
int w_IsZoomed(uint64_t h) { return get(h) && get(h)->zoomed; }
int w_IsIconic(uint64_t h) { return get(h) && get(h)->host.isMiniaturized; }

static point corner(struct window *w) {
    struct window *t = top_of(w);
    point o = origin_of(w);
    return (point){t->frame.left + o.x, t->frame.top + o.y};
}
int w_GetWindowRect(uint64_t h, rect *to) {
    struct window *w = get(h);
    if (!w) return 0;
    *to = w->frame;
    if (w->style & 0x40000000 && get(w->parent)) {
        point p = corner(get(w->parent));
        w_OffsetRect(to, p.x, p.y);
    }
    return 1;
}
int w_GetClientRect(uint64_t h, rect *to) {
    struct window *w = get(h);
    if (w) *to = whole(w);
    return w != NULL;
}
int w_AdjustWindowRectEx(rect *r, uint32_t style, int menu, uint32_t extended) {
    if ((style & 0xc00000) == 0xc00000) r->top -= caption();
    return 1;
}
int w_AdjustWindowRectEx5(rect *r, uint32_t style, int menu, uint32_t extended, uint32_t dpi) { return w_AdjustWindowRectEx(r, style, menu, extended); }
int w_MapWindowPoints(uint64_t from, uint64_t to, point *p, uint32_t n) {
    point a = get(from) ? corner(get(from)) : (point){0, 0}, b = get(to) ? corner(get(to)) : (point){0, 0};
    for (uint32_t i = 0; i < n; i++) p[i] = (point){p[i].x + a.x - b.x, p[i].y + a.y - b.y};
    return (int)two(a.x - b.x, a.y - b.y);
}
int w_ClientToScreen(uint64_t h, point *p) { return get(h) ? w_MapWindowPoints(h, 0, p, 1), 1 : 0; }
int w_ScreenToClient(uint64_t h, point *p) { return get(h) ? w_MapWindowPoints(0, h, p, 1), 1 : 0; }
uint64_t w_GetParent(uint64_t h) { return get(h) ? get(h)->parent : 0; }
uint64_t w_GetAncestor(uint64_t h, uint32_t which) {
    struct window *w = get(h);
    if (!w) return 0;
    if (which == 1) return w->style & 0x40000000 ? w->parent : 0;
    w = top_of(w);
    while (which == 3 && get(w->parent)) w = top_of(get(w->parent));
    return w->self;
}

static uint64_t *slot(struct window *w, int n) {
    switch (n) {
    case -4: return &w->proc;
    case -6: return &w->instance;
    case -8: return &w->parent;
    case -12: return &w->menu;
    case -21: return &w->user;
    default: return n >= 0 && n + 8 <= w->class->extra + 8 ? (uint64_t *)(w->extra + n) : NULL;
    }
}
int64_t w_GetWindowLongPtrW(uint64_t h, int n) {
    struct window *w = get(h);
    if (!w) return 0;
    if (n == -16) return w->style;
    if (n == -20) return w->extended;
    uint64_t *p = slot(w, n), v = 0;
    if (p) memcpy(&v, p, 8);
    return v;
}
int64_t w_SetWindowLongPtrW(uint64_t h, int n, int64_t v) {
    struct window *w = get(h);
    if (!w) return 0;
    int64_t old = w_GetWindowLongPtrW(h, n);
    if (n == -16) {
        w->style = (uint32_t)v;
        host_style(w);
    } else if (n == -20) {
        w->extended = (uint32_t)v;
    } else if (slot(w, n)) {
        memcpy(slot(w, n), &v, 8);
    }
    return old;
}
int w_GetWindowLongW(uint64_t h, int n) { return (int)w_GetWindowLongPtrW(h, n); }
// For a program that takes the whole screen with a picture of this size. One
// that is smaller than the screen is put in a window of its own, in the middle,
// which can be moved, closed and put away. The size is that of what is drawn on,
// to which the frame is added: programs refuse to draw on less than they asked
// for.
void w_fill_screen(uint64_t h, int width, int height) {
    struct window *w = get(h);
    if (!w) return;
    int across = w_GetSystemMetrics(0), down_ = w_GetSystemMetrics(1);
    bool smaller = width < across || height < down_, framed = (w->style & 0xc00000) == 0xc00000;
    if (smaller && !framed) w_SetWindowLongPtrW(h, -16, w->style | 0x00ca0000);   // a title, its menu and minimizing
    rect outer, inner;
    w_GetWindowRect(h, &outer);
    w_GetClientRect(h, &inner);
    int wide = width + (outer.right - outer.left) - inner.right;
    int tall = height + (outer.bottom - outer.top) - inner.bottom;
    // It is placed when it gets its frame; after that it stays where it was moved.
    w_SetWindowPos(h, 0, smaller ? MAX(0, (across - wide) / 2) : 0, smaller ? MAX(0, (down_ - tall) / 2) : 0, wide, tall,
                   smaller && framed ? 0x16 : 0x14);
    w_ShowWindow(h, 5);
}
int w_SetWindowLongW(uint64_t h, int n, int v) {
    struct window *w = get(h);
    if (w && n >= 0 && n + 4 <= w->class->extra) {
        int old;
        memcpy(&old, w->extra + n, 4);
        memcpy(w->extra + n, &v, 4);
        return old;
    }
    return (int)w_SetWindowLongPtrW(h, n, v);
}
int w_SetWindowTextW(uint64_t h, const utf16 *s) { return (int)w_SendMessageW(h, WM_SETTEXT, 0, (int64_t)s); }
int w_GetWindowTextW(uint64_t h, utf16 *to, int room) { return (int)w_SendMessageW(h, WM_GETTEXT, room, (int64_t)to); }
int w_GetWindowTextLengthW(uint64_t h) { return (int)w_SendMessageW(h, WM_GETTEXTLENGTH, 0, 0); }

// Names are text or a number.
static char *property_name(const utf16 *name) {
    if ((uintptr_t)name >> 16) return bl_narrow(name);
    char s[20];
    snprintf(s, sizeof s, "#%u", (unsigned)(uintptr_t)name);
    return strdup(s);
}
static struct property **property(struct window *w, const utf16 *name) {
    char *s = property_name(name);
    struct property **p = &w->properties;
    while (*p && strcasecmp((*p)->name, s)) p = &(*p)->next;
    free(s);
    return p;
}
int w_SetPropW(uint64_t h, const utf16 *name, uint64_t v) {
    struct window *w = get(h);
    if (!w) return 0;
    struct property **p = property(w, name);
    if (!*p) {
        *p = calloc(1, sizeof **p);
        (*p)->name = property_name(name);
    }
    (*p)->value = v;
    return 1;
}
uint64_t w_GetPropW(uint64_t h, const utf16 *name) {
    struct window *w = get(h);
    struct property *p = w ? *property(w, name) : NULL;
    return p ? p->value : 0;
}
uint64_t w_RemovePropW(uint64_t h, const utf16 *name) {
    struct window *w = get(h);
    struct property **p = w ? property(w, name) : NULL;
    if (!p || !*p) return 0;
    struct property *gone = *p;
    uint64_t v = gone->value;
    *p = gone->next;
    free(gone->name);
    free(gone);
    return v;
}

// ---- What windows do unless they do something else -------------------------

uint64_t w_SetCursor(uint64_t h);
int64_t w_DefWindowProcW(uint64_t h, uint32_t m, uint64_t a, int64_t b) {
    struct window *w = get(h);
    if (!w) return 0;
    bool framed = !(w->style & 0x40000000) && (w->style & 0xc00000) == 0xc00000;
    switch (m) {
    case WM_NCCREATE: {
        const struct create *c = (const struct create *)b;
        set_text(w, (uintptr_t)c->name >> 16 ? c->name : NULL);
        return 1;
    }
    case WM_NCCALCSIZE:
        if (framed) ((rect *)b)->top += caption();
        return 0;
    case WM_NCACTIVATE: return 1;
    case WM_NCHITTEST: {
        int x = (int16_t)b, y = (int16_t)(b >> 16);
        point o = corner(w);
        rect r = whole(w);
        return x >= o.x && y >= o.y && x < o.x + r.right && y < o.y + r.bottom ? 1 : framed ? 2 : 0;
    }
    case WM_WINDOWPOSCHANGED: {
        const struct position *p = (const struct position *)b;
        rect r = whole(w);
        if (!(p->flags & 2)) tell(w, WM_MOVE, 0, two(w->frame.left + w->client.left, w->frame.top + w->client.top));
        if (!(p->flags & 1)) tell(w, WM_SIZE, w->zoomed ? 2 : 0, two(r.right, r.bottom));
        return 0;
    }
    case WM_ACTIVATE:
        if (a & 0xffff && !(focus && top_of(get(focus)) == w)) set_focus(h);
        return 0;
    case WM_PAINT: {
        struct paint p;
        w_BeginPaint(h, &p);
        w_EndPaint(h, &p);
        return 0;
    }
    case WM_ERASEBKGND: {
        rect r = whole(w);
        if (!w->class->background) return 0;
        w_FillRect(a, &r, w->class->background);
        return 1;
    }
    case WM_SETTEXT: set_text(w, (const utf16 *)b); return 1;
    case WM_GETTEXTLENGTH: return w->text ? bl_wcslen(w->text) : 0;
    case WM_GETTEXT: {
        utf16 *to = (utf16 *)b;
        size_t n = w->text ? bl_wcslen(w->text) : 0;
        if (!a) return 0;
        n = MIN(n, a - 1);
        if (n) memcpy(to, w->text, n * 2);
        to[n] = 0;
        return n;
    }
    case WM_SETICON: {
        uint64_t old = w->icon;
        w->icon = b;
        NSImage *image = object_of(b, ICON);
        if (image && a) NSApp.applicationIconImage = image;
        return old;
    }
    case WM_GETICON: return w->icon;
    case WM_SETCURSOR:
        if ((b & 0xffff) != 1) {
            [NSCursor.arrowCursor set];
        } else if (w->class->cursor) {
            w_SetCursor(w->class->cursor);
        }
        return 0;
    case WM_CLOSE: w_DestroyWindow(h); return 0;
    case WM_SYSCOMMAND:
        switch (a & 0xfff0) {
        case 0xf060: tell(w, WM_CLOSE, 0, 0); break;
        case 0xf020: w_ShowWindow(h, 6); break;
        case 0xf030: w_ShowWindow(h, 3); break;
        case 0xf120: w_ShowWindow(h, 9); break;
        }
        return 0;
    // The buttons that a program draws into its own title.
    case WM_NCLBUTTONUP:
        if (a == 20) tell(w, WM_SYSCOMMAND, 0xf060, b);
        if (a == 8) tell(w, WM_SYSCOMMAND, 0xf020, b);
        if (a == 9) tell(w, WM_SYSCOMMAND, w->zoomed ? 0xf120 : 0xf030, b);
        return 0;
    case WM_SYSKEYDOWN:
        if (a == 0x73) tell(w, WM_SYSCOMMAND, 0xf060, 0);
        return 0;
    case 0x205:
        w_ClientToScreen(h, &(point){0, 0});
        point p = {(int16_t)b, (int16_t)(b >> 16)};
        w_ClientToScreen(h, &p);
        return tell(w, WM_CONTEXTMENU, h, two(p.x, p.y));
    default: return 0;
    }
}

// ---- The mouse and the keyboard --------------------------------------------

uint64_t w_SetCapture(uint64_t h) {
    uint64_t old = capture;
    capture = h;
    if (old && old != h) w_SendMessageW(old, WM_CAPTURECHANGED, 0, h);
    return old;
}
int w_ReleaseCapture(void) {
    uint64_t old = capture;
    capture = 0;
    if (old) w_SendMessageW(old, WM_CAPTURECHANGED, 0, 0);
    return 1;
}
uint64_t w_GetCapture(void) { return capture; }
struct track { uint32_t size, flags; uint64_t window; uint32_t time; };
int w_TrackMouseEvent(const struct track *t) {
    // 2 is leaving the window; the first bit of the last byte cancels.
    if (t->flags & 2) tracked = t->flags >> 31 ? 0 : t->window;
    return 1;
}
int16_t w_GetKeyState(int v) {
    NSEventModifierFlags f = held;
    NSUInteger b = pressed;
    bool is;
    switch (v) {
    case 1: is = b & 1; break;
    case 2: is = b & 2; break;
    case 4: is = b & 4; break;
    case 16: case 0xa0: is = f & NSEventModifierFlagShift; break;
    case 17: case 0xa2: is = f & (NSEventModifierFlagControl | NSEventModifierFlagCommand); break;
    case 18: case 0xa4: is = f & NSEventModifierFlagOption; break;
    case 20: return f & NSEventModifierFlagCapsLock ? 1 : 0;
    case 0x90: return 1;
    default: is = v >= 0 && v < 256 && down[v];
    }
    return is ? INT16_MIN : 0;
}
int w_TranslateMessage(const struct message *m) {
    if (m->message != WM_KEYDOWN && m->message != WM_SYSKEYDOWN) return 0;
    utf16 c = typed[m->w & 255];
    if (!c) return 0;
    // Before anything else that is waiting.
    w_PostMessageW(m->window, m->message + 2, c, m->l);
    struct message last = queue[queued - 1];
    memmove(queue + 1, queue, (queued - 1) * sizeof *queue);
    queue[0] = last;
    return 1;
}

// ---- Cursors and icons -----------------------------------------------------

uint64_t w_LoadCursorW(void *module, const utf16 *name) {
    static uint64_t all[8];
    int n = 0;
    NSCursor *c = NSCursor.arrowCursor;
    if (!((uintptr_t)name >> 16)) {
        switch ((uintptr_t)name) {
        case 32513: n = 1, c = NSCursor.IBeamCursor; break;
        case 32515: n = 2, c = NSCursor.crosshairCursor; break;
        case 32644: n = 3, c = NSCursor.resizeLeftRightCursor; break;
        case 32645: n = 4, c = NSCursor.resizeUpDownCursor; break;
        case 32646: n = 5, c = NSCursor.openHandCursor; break;
        case 32648: n = 6, c = NSCursor.operationNotAllowedCursor; break;
        case 32649: n = 7, c = NSCursor.pointingHandCursor; break;
        }
    }
    return all[n] ?: (all[n] = new_handle(CURSOR, [c retain]));
}
uint64_t w_SetCursor(uint64_t h) {
    static uint64_t now;
    uint64_t old = now;
    NSCursor *c = object_of(h, CURSOR);
    if (c) [c set];
    now = h;
    return old;
}

// Make a file of the pictures in a group, which AppKit can read.
static NSImage *icon_of(const utf16 *name) {
    const void *found = w_FindResourceExW(NULL, (const utf16 *)14, name, 0);
    if (!found) return nil;
    const uint8_t *group = w_LoadResource(NULL, found);
    int count = group[4] | group[5] << 8;
    NSMutableData *file = [NSMutableData dataWithBytes:group length:6];
    uint32_t at = 6 + 16 * count;
    for (int i = 0; i < count; i++) {
        uint32_t size;
        memcpy(&size, group + 14 + 14 * i, 4);
        [file appendBytes:group + 6 + 14 * i length:12];
        [file appendBytes:&at length:4];
        at += size;
    }
    for (int i = 0; i < count; i++) {
        uint32_t size;
        uint16_t id;
        memcpy(&size, group + 14 + 14 * i, 4);
        memcpy(&id, group + 18 + 14 * i, 2);
        const void *part = w_FindResourceExW(NULL, (const utf16 *)3, (const utf16 *)(uintptr_t)id, 0);
        if (part) [file appendBytes:w_LoadResource(NULL, part) length:size];
        else [file increaseLengthBy:size];
    }
    return [[NSImage alloc] initWithData:file];
}
uint64_t w_LoadIconW(void *module, const utf16 *name) {
    start();
    NSImage *i = module ? icon_of(name) : [NSApp.applicationIconImage retain];
    if (!i) return 0;
    if (module) NSApp.applicationIconImage = i;
    return new_handle(ICON, i);
}
uint64_t w_LoadImageW(void *module, const utf16 *name, uint32_t type, int w, int h, uint32_t flags) {
    return type == 1 ? w_LoadIconW(module, name) : type == 2 ? w_LoadCursorW(module, name) : 0;
}
struct icon { int32_t is_icon; uint32_t x, y; uint64_t mask, color; };
uint64_t w_CreateIconIndirect(const struct icon *i) {
    struct bitmap *b = object_of(i->color, BITMAP);
    if (!b || b->depth != 32) return 0;
    CGContextRef cg = bitmap_context(b);
    CGImageRef all = CGBitmapContextCreateImage(cg);
    CGContextRelease(cg);
    double k = screen_scale();
    NSImage *image = [[NSImage alloc] initWithCGImage:all size:NSMakeSize(b->width / k, b->height / k)];
    CGImageRelease(all);
    if (i->is_icon) return new_handle(ICON, image);
    NSCursor *c = [[NSCursor alloc] initWithImage:image hotSpot:NSMakePoint(i->x / k, i->y / k)];
    [image release];
    return new_handle(CURSOR, c);
}
int w_DestroyIcon(uint64_t h) {
    if (kind_of(h) != ICON) return 0;
    [(NSImage *)drop_handle(h) release];
    return 1;
}

// ---- Menus -----------------------------------------------------------------

struct item { uint32_t type, state, id; uint64_t menu, data; utf16 *text; };
struct menu { struct item *items; int count; };

uint64_t w_CreatePopupMenu(void) { return new_handle(MENU, calloc(1, sizeof(struct menu))); }
int w_DestroyMenu(uint64_t h) {
    struct menu *m = kind_of(h) == MENU ? drop_handle(h) : NULL;
    if (!m) return 0;
    for (int i = 0; i < m->count; i++) {
        w_DestroyMenu(m->items[i].menu);
        free(m->items[i].text);
    }
    free(m->items);
    free(m);
    return 1;
}
static utf16 *copy_text(const utf16 *s) {
    if (!((uintptr_t)s >> 16)) return NULL;
    size_t n = (bl_wcslen(s) + 1) * 2;
    return memcpy(malloc(n), s, n);
}
int w_AppendMenuW(uint64_t h, uint32_t flags, uint64_t id, const utf16 *text) {
    struct menu *m = object_of(h, MENU);
    if (!m) return 0;
    m->items = realloc(m->items, ++m->count * sizeof *m->items);
    // Pictures and items that are drawn by the program have no text.
    bool popup = flags & 0x10, plain = !(flags & 0x904);
    m->items[m->count - 1] = (struct item){flags & 0xb64, flags & 0x100b, popup ? (uint32_t)-1 : (uint32_t)id, popup ? id : 0,
                                           plain ? 0 : (uint64_t)text, plain ? copy_text(text) : NULL};
    return 1;
}
// By number, or by place.
static struct item *item_of(uint64_t h, uint32_t which, bool place) {
    struct menu *m = object_of(h, MENU);
    if (!m) return NULL;
    if (place) return which < (uint32_t)m->count ? &m->items[which] : NULL;
    for (int i = 0; i < m->count; i++) {
        if (m->items[i].id == which && !m->items[i].menu) return &m->items[i];
        struct item *found = item_of(m->items[i].menu, which, false);
        if (found) return found;
    }
    return NULL;
}
int w_GetMenuItemCount(uint64_t h) { return object_of(h, MENU) ? ((struct menu *)object_of(h, MENU))->count : -1; }
uint32_t w_GetMenuItemID(uint64_t h, int n) { return item_of(h, n, true) ? item_of(h, n, true)->id : -1; }
uint64_t w_GetSubMenu(uint64_t h, int n) { return item_of(h, n, true) ? item_of(h, n, true)->menu : 0; }
struct item_info { uint32_t size, mask, type, state, id; uint64_t menu, checked, unchecked, data; utf16 *text; uint32_t count; uint64_t picture; };
int w_GetMenuItemInfoW(uint64_t h, uint32_t which, int place, struct item_info *to) {
    struct item *i = item_of(h, which, place);
    if (!i) return 0;
    if (to->mask & 0x110) to->type = i->type;
    if (to->mask & 1) to->state = i->state;
    if (to->mask & 2) to->id = i->id;
    if (to->mask & 4) to->menu = i->menu;
    if (to->mask & 8) to->checked = to->unchecked = 0;
    if (to->mask & 0x20) to->data = i->data;
    if (to->mask & 0x80) to->picture = 0;
    if (to->mask & 0x50) {
        uint32_t n = i->text ? (uint32_t)bl_wcslen(i->text) : 0;
        if (to->text && to->count) {
            n = MIN(n, to->count - 1);
            if (n) memcpy(to->text, i->text, n * 2);
            to->text[n] = 0;
        }
        to->count = n;
    }
    return 1;
}
int w_SetMenuItemInfoW(uint64_t h, uint32_t which, int place, const struct item_info *from) {
    struct item *i = item_of(h, which, place);
    if (!i) return 0;
    if (from->mask & 0x110) i->type = from->type;
    if (from->mask & 1) i->state = from->state;
    if (from->mask & 2) i->id = from->id;
    if (from->mask & 4) i->menu = from->menu;
    if (from->mask & 0x20) i->data = from->data;
    if (from->mask & 0x40 || (from->mask & 0x10 && !(from->type & 0x904))) {
        free(i->text);
        i->text = copy_text(from->text);
    }
    return 1;
}
int w_CheckMenuItem(uint64_t h, uint32_t which, uint32_t flags) {
    struct item *i = item_of(h, which, flags & 0x400);
    if (!i) return -1;
    int old = i->state & 8;
    i->state = (i->state & ~8) | (flags & 8);
    return old;
}
int w_EnableMenuItem(uint64_t h, uint32_t which, uint32_t flags) {
    struct item *i = item_of(h, which, flags & 0x400);
    if (!i) return -1;
    int old = i->state & 3;
    i->state = (i->state & ~3) | (flags & 3);
    return old;
}
int w_CheckMenuRadioItem(uint64_t h, uint32_t first, uint32_t last, uint32_t which, uint32_t flags) {
    for (uint32_t n = first; n <= last; n++) {
        struct item *i = item_of(h, n, flags & 0x400);
        if (!i) continue;
        i->state = (i->state & ~8) | (n == which ? 8 : 0);
        if (n == which) i->type |= 0x200;
    }
    return 1;
}

@interface LiftedMenu : NSObject {
@public
    uint32_t chosen;
}
- (void)choose:(NSMenuItem *)item;
@end
@implementation LiftedMenu
- (void)choose:(NSMenuItem *)item { chosen = (uint32_t)item.tag; }
@end

static NSMenu *native_menu(uint64_t h, LiftedMenu *target, struct window *owner, int position) {
    struct menu *m = object_of(h, MENU);
    if (owner) tell(owner, WM_INITMENUPOPUP, h, position);
    NSMenu *to = [[NSMenu new] autorelease];
    to.autoenablesItems = NO;
    for (int n = 0; m && n < m->count; n++) {
        struct item *i = &m->items[n];
        if (i->type & 0x800) {
            [to addItem:NSMenuItem.separatorItem];
            continue;
        }
        // `&` marks a letter; a shortcut follows a tab.
        NSMutableString *title = [NSMutableString string];
        for (const utf16 *s = i->text; s && *s; s++) {
            if (*s == '&' && s[1]) s++;
            else if (*s == '&') break;
            if (*s == '\t') [title appendString:@"    "];
            else [title appendString:[NSString stringWithCharacters:s length:1]];
        }
        NSMenuItem *item = [to addItemWithTitle:title action:@selector(choose:) keyEquivalent:@""];
        item.target = target;
        item.tag = i->id;
        item.enabled = !(i->state & 3);
        item.state = i->state & 8 ? NSControlStateValueOn : NSControlStateValueOff;
        if (i->menu) item.submenu = native_menu(i->menu, target, owner, n);
    }
    return to;
}
// Flags: 0x80 sends no message, and 0x100 makes the choice the result.
int w_TrackPopupMenuEx(uint64_t h, uint32_t flags, int x, int y, uint64_t window, const void *area) {
    struct window *w = get(window), *t = top_of(w);
    if (!object_of(h, MENU) || !t) return 0;
    @autoreleasepool {
        if (!(flags & 0x80)) tell(w, WM_INITMENU, h, 0);
        LiftedMenu *target = [[LiftedMenu new] autorelease];
        NSMenu *menu = native_menu(h, target, flags & 0x80 ? NULL : w, 0);
        double k = screen_scale();
        double left = x / k, top = y / k;
        NSSize size = menu.size;
        if (flags & 4) left -= size.width / 2;
        if (flags & 8) left -= size.width;
        if (flags & 0x20) top -= size.height;
        double height = NSScreen.screens.firstObject.frame.size.height;
        bl_leave();
        [menu popUpMenuPositioningItem:nil atLocation:NSMakePoint(left, height - top) inView:nil];
        bl_enter();
        // The choice arrives with the next events.
        memset(down, 0, sizeof down);
        held = pressed = 0;
        if (flags & 0x100) return target->chosen;
        if (target->chosen) w_PostMessageW(window, WM_COMMAND, target->chosen, 0);
        return 1;
    }
}

// ---- The clipboard ---------------------------------------------------------

int w_EmptyClipboard(void) {
    [NSPasteboard.generalPasteboard clearContents];
    return 1;
}
// 1 is text and 13 text in UTF-16. The memory belongs to the clipboard then.
uint64_t w_SetClipboardData(uint32_t format, uint64_t memory) {
    if (!memory || (format != 13 && format != 1)) return 0;
    @autoreleasepool {
        char *s = format == 13 ? bl_narrow((const utf16 *)memory) : strdup((const char *)memory);
        [NSPasteboard.generalPasteboard setString:@(s) ?: @"" forType:NSPasteboardTypeString];
        free(s);
    }
    return memory;
}
uint64_t w_GetClipboardData(uint32_t format) {
    static void *last;
    if (format != 13 && format != 1) return 0;
    @autoreleasepool {
        NSString *s = [NSPasteboard.generalPasteboard stringForType:NSPasteboardTypeString];
        if (!s) return 0;
        free(last);
        last = format == 13 ? (void *)bl_widen(s.UTF8String) : strdup(s.UTF8String);
        return (uint64_t)last;
    }
}
int w_IsClipboardFormatAvailable(uint32_t format) {
    @autoreleasepool {
        return (format == 13 || format == 1) && [NSPasteboard.generalPasteboard availableTypeFromArray:@[NSPasteboardTypeString]];
    }
}

// ---- The window manager ----------------------------------------------------

int w_DwmIsCompositionEnabled(int *to) {
    *to = 1;
    return 0;
}
int w_DwmExtendFrameIntoClientArea(uint64_t h, const int *margins) {
    struct window *w = get(h);
    if (!w) return 0x80070006;
    w->glass = margins[0] || margins[1] || margins[2] || margins[3];
    present(w);
    return 0;
}
int w_DwmGetWindowAttribute(uint64_t h, uint32_t what, void *to, uint32_t size) {
    struct window *w = get(h);
    if (!w) return 0x80070006;
    memset(to, 0, size);
    // 5 is where the buttons in the title are, 9 the frame without shadow.
    if (what == 5 && size >= 16) {
        int width = w->frame.right - w->frame.left;
        *(rect *)to = (rect){width - (int)(BUTTON_ROOM * screen_scale()), 0, width, caption()};
    }
    if (what == 9 && size >= 16) *(rect *)to = w->frame;
    return 0;
}
int w_DwmSetWindowAttribute(uint64_t h, uint32_t what, const void *from, uint32_t size) {
    struct window *w = get(h);
    if (w && w->host && (what == 20 || what == 19) && size >= 4) {
        bool on = *(const int32_t *)from;
        NSAppearance *a = [NSAppearance appearanceNamed:on ? NSAppearanceNameDarkAqua : NSAppearanceNameAqua];
        if (![w->host.appearance.name isEqual:a.name]) w->host.appearance = a;
    }
    return 0;
}
bool w_dark(void) { return dark(); }

int w_ShellAboutW(uint64_t h, const utf16 *name, const utf16 *more, uint64_t icon) {
    @autoreleasepool {
        char *a = bl_narrow(name), *b = bl_narrow(more);
        // What follows a # is the name of the system's part.
        if (a && strchr(a, '#')) *strchr(a, '#') = 0;
        NSAlert *alert = [[NSAlert new] autorelease];
        alert.messageText = [NSString stringWithFormat:@"About %s", a ?: ""];
        alert.informativeText = b ? @(b) : @"";
        NSImage *image = object_of(icon, ICON);
        if (image) alert.icon = image;
        free(a), free(b);
        [alert runModal];
    }
    return 1;
}

// ---- Classes of this program -----------------------------------------------

void w_host_class(const char *name, host_proc proc, int extra, uint64_t background) {
    utf16 *w = bl_widen(name);
    if (!find_class(w) && host_count < 64) {
        host_procs[host_count] = proc;
        struct wndclass c = {.proc = HOST + host_count++, .name = w, .extra = extra, .background = background};
        w_RegisterClassExW(&c);
    }
    free(w);
}

// Controls of macOS lie where their windows are.
static void place_controls_of(struct window *w, struct window *t) {
    double k = screen_scale();
    int above = own_frame(t) ? 0 : caption();
    for (struct window *c = w->children; c; c = c->next) {
        if (c->control) {
            point o = origin_of(c);
            NSRect r = NSMakeRect(o.x / k, (o.y - above) / k, (c->client.right - c->client.left) / k, (c->client.bottom - c->client.top) / k);
            bool shown = c->visible;
            for (struct window *p = get(c->parent); p && p != t; p = get(p->parent)) shown = shown && p->visible;
            if (c->control.superview != (NSView *)t->view) [(NSView *)t->view addSubview:c->control];
            if (!NSEqualRects(c->control.frame, r)) c->control.frame = r;
            c->control.hidden = !shown;
        }
        place_controls_of(c, t);
    }
}
static void place_controls(struct window *t) { place_controls_of(t, t); }
void *w_control_view(uint64_t h) { return get(h) ? get(h)->control : nil; }
void w_set_control_view(uint64_t h, NSView *v) {
    struct window *w = get(h), *t = top_of(w);
    if (!w) return;
    w->control = [v retain];
    // The windows are light, whatever the system is set to.
    w->control.appearance = [NSAppearance appearanceNamed:NSAppearanceNameAqua];
    if (t && t->view) place_controls(t);
}
void w_refresh(uint64_t h) {
    struct window *t = top_of(get(h));
    if (t && t->view) place_controls(t);
}
uint64_t w_child_of(uint64_t h, int id) {
    struct window *w = get(h);
    for (struct window *c = w ? w->children : NULL; c; c = c->next)
        if ((int)c->menu == id) return c->self;
    return 0;
}
// In the order they were made, which is the order of the Tab key.
int w_children_of(uint64_t h, uint64_t *to, int room) {
    struct window *w = get(h);
    int n = 0;
    for (struct window *c = w ? w->children : NULL; c && n < room; c = c->next) to[n++] = c->self;
    for (int i = 0; i < n / 2; i++) {
        uint64_t t = to[i];
        to[i] = to[n - 1 - i], to[n - 1 - i] = t;
    }
    return n;
}
uint32_t w_style_of(uint64_t h) { return get(h) ? get(h)->style : 0; }
int w_quitting(void) { return quit; }

// ---- The menu bar ----------------------------------------------------------

@interface LiftedBar : NSObject {
@public
    uint64_t owner;
}
- (void)choose:(NSMenuItem *)item;
@end
@implementation LiftedBar
- (void)choose:(NSMenuItem *)item { w_PostMessageW(owner, WM_COMMAND, item.tag, 0); }
@end

static void install_menu(struct window *w) {
    static LiftedBar *target;
    struct menu *m = w ? object_of(w->menu, MENU) : NULL;
    if (!m || w->style & 0x40000000) return;
    @autoreleasepool {
        if (!target) target = [LiftedBar new];
        target->owner = w->self;
        NSMenu *bar = [[NSMenu new] autorelease];
        // The first one is that of the program's name.
        NSMenuItem *first = [bar addItemWithTitle:@"" action:nil keyEquivalent:@""];
        NSMenu *program = [[NSMenu new] autorelease];
        [program addItemWithTitle:@"Quit" action:@selector(terminate:) keyEquivalent:@"q"];
        first.submenu = program;
        NSMenu *items = native_menu(w->menu, (LiftedMenu *)target, w, 0);
        while (items.numberOfItems) {
            NSMenuItem *i = [[items itemAtIndex:0] retain];
            [items removeItemAtIndex:0];
            i.submenu.title = i.title;
            [bar addItem:i];
            [i release];
        }
        NSApp.mainMenu = bar;
    }
}
uint64_t w_GetMenu(uint64_t h) { return get(h) && !(get(h)->style & 0x40000000) ? get(h)->menu : 0; }
int w_SetMenu(uint64_t h, uint64_t menu) {
    struct window *w = get(h);
    if (!w) return 0;
    w->menu = menu;
    install_menu(w);
    return 1;
}
int w_DrawMenuBar(uint64_t h) { return install_menu(get(h)), 1; }
uint32_t w_GetMenuState(uint64_t h, uint32_t which, uint32_t flags) {
    struct item *i = item_of(h, which, flags & 0x400);
    return i ? i->state | i->type : -1;
}
static struct item *insert_item(uint64_t h, uint32_t which, bool place) {
    struct menu *m = object_of(h, MENU);
    if (!m) return NULL;
    int at = m->count;
    for (int i = 0; i < m->count; i++)
        if (place ? i == (int)which : m->items[i].id == which) at = i;
    m->items = realloc(m->items, (m->count + 1) * sizeof *m->items);
    memmove(m->items + at + 1, m->items + at, (m->count++ - at) * sizeof *m->items);
    m->items[at] = (struct item){0};
    return &m->items[at];
}
int w_InsertMenuW(uint64_t h, uint32_t before, uint32_t flags, uint64_t id, const utf16 *text) {
    struct item *i = insert_item(h, before, flags & 0x400);
    if (!i) return 0;
    bool popup = flags & 0x10, plain = !(flags & 0x904);
    *i = (struct item){flags & 0xb64, flags & 0x100b, popup ? (uint32_t)-1 : (uint32_t)id, popup ? id : 0,
                       plain ? 0 : (uint64_t)text, plain ? copy_text(text) : NULL};
    return 1;
}
int w_InsertMenuItemW(uint64_t h, uint32_t before, int place, const struct item_info *from) {
    struct item *i = insert_item(h, before, place);
    if (!i) return 0;
    if (from->mask & 0x100) i->type = from->type;
    if (from->mask & 0x10) i->type = from->type;
    if (from->mask & 1) i->state = from->state;
    if (from->mask & 2) i->id = from->id;
    if (from->mask & 4) i->menu = from->menu;
    if (from->mask & 0x20) i->data = from->data;
    if (from->mask & 0x40 || (from->mask & 0x10 && !(from->type & 0x904))) i->text = copy_text(from->text);
    return 1;
}
int w_RemoveMenu(uint64_t h, uint32_t which, uint32_t flags) {
    struct menu *m = object_of(h, MENU);
    struct item *i = item_of(h, which, flags & 0x400);
    if (!m || !i || i < m->items || i >= m->items + m->count) return 0;
    free(i->text);
    memmove(i, i + 1, (m->items + --m->count - i) * sizeof *i);
    return 1;
}
int w_TrackPopupMenu(uint64_t h, uint32_t flags, int x, int y, int reserved, uint64_t window, const void *area) {
    return w_TrackPopupMenuEx(h, flags, x, y, window, area);
}

// ---- The older forms -------------------------------------------------------

static utf16 *wide_or_atom(const char *s) { return (uintptr_t)s >> 16 ? bl_widen(s) : (utf16 *)s; }
static void free_wide(utf16 *w) { if ((uintptr_t)w >> 16) free(w); }
uint64_t w_CreateWindowExA(uint32_t extended, const char *class, const char *name, uint32_t style, int x, int y, int width, int height,
                           uint64_t parent, uint64_t menu, void *instance, uint64_t parameter) {
    utf16 *c = wide_or_atom(class), *n = wide_or_atom(name);
    uint64_t h = w_CreateWindowExW(extended, c, n, style, x, y, width, height, parent, menu, instance, parameter);
    free_wide(c);
    free_wide(n);
    return h;
}
uint16_t w_RegisterClassExA(const struct wndclass *from) {
    struct wndclass w = *from;
    utf16 *name = bl_widen((const char *)from->name);
    w.name = name;
    uint16_t atom = w_RegisterClassExW(&w);
    free(name);
    return atom;
}
uint16_t w_RegisterClassA(const uint8_t *old) {
    struct wndclass w = {.style = *(uint32_t *)old};
    memcpy(&w.proc, old + 8, 64);
    return w_RegisterClassExA(&w);
}
uint64_t w_LoadCursorA(void *module, const char *name) {
    utf16 *n = wide_or_atom(name);
    uint64_t r = w_LoadCursorW(module, n);
    free_wide(n);
    return r;
}
uint64_t w_LoadIconA(void *module, const char *name) {
    utf16 *n = wide_or_atom(name);
    uint64_t r = w_LoadIconW(module, n);
    free_wide(n);
    return r;
}
uint64_t w_LoadImageA(void *module, const char *name, uint32_t type, int w, int h, uint32_t flags) {
    utf16 *n = wide_or_atom(name);
    uint64_t r = w_LoadImageW(module, n, type, w, h, flags);
    free_wide(n);
    return r;
}
// Icons are not changed once made, so a copy is the same one.
uint64_t w_CopyIcon(uint64_t h) { return h; }
uint64_t w_CopyImage(uint64_t h, uint32_t type, int w, int height, uint32_t flags) { return h; }
int w_DrawIconEx(uint64_t dc, int x, int y, uint64_t icon, int width, int height, int step, uint64_t brush, uint32_t flags) {
    struct dc *d = object_of(dc, DC);
    NSImage *image = object_of(icon, ICON);
    if (!d || !image) return 0;
    @autoreleasepool {
        double k = screen_scale();
        if (!width) width = 32 * k;
        if (!height) height = 32 * k;
        CGContextRef cg = independent_context(d);
        CGRect r = CGRectMake(x + d->viewport.x, y + d->viewport.y, width, height);
        CGContextTranslateCTM(cg, 0, 2 * r.origin.y + r.size.height);
        CGContextScaleCTM(cg, 1, -1);
        NSRect proposed = NSRectFromCGRect(r);
        CGImageRef i = [image CGImageForProposedRect:&proposed context:nil hints:nil];
        if (i) CGContextDrawImage(cg, r, i);
        CGContextRelease(cg);
    }
    return 1;
}
int w_DrawIcon(uint64_t dc, int x, int y, uint64_t icon) { return w_DrawIconEx(dc, x, y, icon, 0, 0, 0, 0, 3); }

// ---- Finding windows -------------------------------------------------------

static bool matches(struct window *w, const utf16 *class, const utf16 *title) {
    if (class) {
        struct class *c = find_class(class);
        if (c != w->class) return false;
    }
    return !title || (w->text && same(w->text, title));
}
uint64_t w_FindWindowExW(uint64_t parent, uint64_t after, const utf16 *class, const utf16 *title) {
    struct window *p = get(parent);
    struct window *w = after && get(after) ? get(after)->next : p ? p->children : windows;
    for (; w; w = w->next)
        if (matches(w, class, title)) return w->self;
    return 0;
}
uint64_t w_FindWindowW(const utf16 *class, const utf16 *title) { return w_FindWindowExW(0, 0, class, title); }
int w_EnumWindows(uint64_t f, int64_t parameter) {
    uint64_t all[128];
    int n = 0;
    for (struct window *w = windows; w && n < 128; w = w->next) all[n++] = w->self;
    for (int i = 0; i < n; i++)
        if (!(int)call(f, all[i], parameter, 0, 0)) return 0;
    return 1;
}
uint64_t w_GetWindow(uint64_t h, uint32_t which) {
    struct window *w = get(h);
    if (!w) return 0;
    if (which == 4) return w->style & 0x40000000 ? 0 : w->parent;
    uint64_t all[512];
    if (which == 5) return w_children_of(h, all, 512) ? all[0] : 0;
    struct window *p = w->style & 0x40000000 ? get(w->parent) : NULL;
    int n = p ? w_children_of(p->self, all, 512) : 0;
    for (int i = 0; i < n; i++) {
        if (all[i] != h) continue;
        if (which == 0) return all[0];
        if (which == 1) return all[n - 1];
        if (which == 2) return i + 1 < n ? all[i + 1] : 0;
        return i ? all[i - 1] : 0;
    }
    return 0;
}
int w_IsChild(uint64_t parent, uint64_t h) {
    for (struct window *w = get(h); w && w->style & 0x40000000; w = get(w->parent))
        if (w->parent == parent) return 1;
    return 0;
}
uint64_t w_SetActiveWindow(uint64_t h) {
    uint64_t old = active;
    w_SetForegroundWindow(h);
    return old;
}
int w_GetWindowThreadProcessId(uint64_t h, uint32_t *process) {
    if (process) *process = getpid();
    return get(h) ? 1 : 0;
}
uint64_t w_DeferWindowPos(uint64_t batch, uint64_t h, uint64_t after, int x, int y, int width, int height, uint32_t flags) {
    w_SetWindowPos(h, after, x, y, width, height, flags);
    return batch;
}

// ---- Painting, scrolling and input -----------------------------------------

int w_GetUpdateRect(uint64_t h, rect *to, int erase) {
    struct window *w = get(h);
    if (!w) return 0;
    if (to) *to = w->dirty;
    return !empty(&w->dirty);
}
int w_InvalidateRgn(uint64_t h, uint64_t region, int erase) { return w_InvalidateRect(h, NULL, erase); }
int w_ScrollWindow(uint64_t h, int x, int y, const rect *area, const rect *clip) { return w_InvalidateRect(h, NULL, 1); }
int w_ScrollWindowEx(uint64_t h, int x, int y, const rect *area, const rect *clip, uint64_t region, rect *updated, uint32_t flags) {
    w_InvalidateRect(h, NULL, 1);
    if (updated) w_GetClientRect(h, updated);
    return 2;
}
struct scroll_info { uint32_t size, mask; int min, max; uint32_t page; int pos, track; };
static struct scroll *scroll_of(uint64_t h, int bar) { return get(h) ? &get(h)->scroll[bar == 1] : NULL; }
int w_SetScrollInfo(uint64_t h, int bar, const struct scroll_info *i, int redraw) {
    struct scroll *s = scroll_of(h, bar);
    if (!s) return 0;
    if (i->mask & 1) s->min = i->min, s->max = i->max;
    if (i->mask & 2) s->page = i->page;
    if (i->mask & 4) s->pos = i->pos;
    int last = s->max - (s->page > 1 ? s->page - 1 : 0);
    s->pos = MAX(s->min, MIN(s->pos, last));
    return s->pos;
}
int w_GetScrollInfo(uint64_t h, int bar, struct scroll_info *i) {
    struct scroll *s = scroll_of(h, bar);
    if (!s) return 0;
    if (i->mask & 1) i->min = s->min, i->max = s->max;
    if (i->mask & 2) i->page = s->page;
    if (i->mask & 4) i->pos = s->pos;
    if (i->mask & 0x10) i->track = s->pos;
    return 1;
}
int w_SetScrollPos(uint64_t h, int bar, int pos, int redraw) {
    struct scroll *s = scroll_of(h, bar);
    if (!s) return 0;
    int old = s->pos;
    s->pos = pos;
    return old;
}
int w_GetScrollPos(uint64_t h, int bar) { return scroll_of(h, bar) ? scroll_of(h, bar)->pos : 0; }
int w_SetScrollRange(uint64_t h, int bar, int min, int max, int redraw) {
    struct scroll *s = scroll_of(h, bar);
    if (s) s->min = min, s->max = max;
    return s != NULL;
}
int w_InvertRect(uint64_t dc, const rect *r) {
    struct dc *d = object_of(dc, DC);
    if (!d) return 0;
    CGContextRef cg = independent_context(d);
    CGContextSetBlendMode(cg, kCGBlendModeDifference);
    CGContextSetRGBFillColor(cg, 1, 1, 1, 1);
    CGContextFillRect(cg, CGRectMake(r->left, r->top, r->right - r->left, r->bottom - r->top));
    CGContextRelease(cg);
    return 1;
}
int w_GetCursorInfo(uint8_t *to) {
    *(uint32_t *)(to + 4) = 1;
    *(uint64_t *)(to + 8) = 0;
    return w_GetCursorPos((point *)(to + 16));
}
int w_GetKeyboardState(uint8_t *to) {
    for (int v = 0; v < 256; v++) {
        int16_t s = w_GetKeyState(v);
        to[v] = (s < 0 ? 0x80 : 0) | (s & 1);
    }
    return 1;
}
// Scan codes and keys are taken to be the same, as the keys sent do.
uint32_t w_MapVirtualKeyW(uint32_t code, uint32_t kind) {
    if (kind == 2) return code >= 'A' && code <= 'Z' ? code : code >= '0' && code <= '9' ? code : code == 32 || code == 13 ? code : 0;
    return code;
}
int w_IsCharAlphaNumericW(uint16_t c) { return [NSCharacterSet.alphanumericCharacterSet characterIsMember:c]; }

// ---- As 32-bit programs have them too --------------------------------------

// A name, or a number that stands for one.
static const utf16 *named(const void *p) { return (uintptr_t)p < 0x10000 ? p : bl_widen(p); }
static void named_done(const utf16 *w) {
    if ((uintptr_t)w >= 0x10000) free((void *)w);
}
// Narrow text cut to fit the room; its length.
static int fit(const utf16 *from, char *to, int room) {
    if (room < 1) return 0;
    char *s = bl_narrow(from);
    int n = snprintf(to, room, "%s", s);
    free(s);
    return n < room ? n : room - 1;
}
int w_AdjustWindowRect(rect *r, uint32_t style, int menu) { return w_AdjustWindowRectEx(r, style, menu, 0); }
// Bitmaps and owner-drawn items have no text.
static utf16 *item_text(uint32_t flags, const char *text) {
    return !(flags & 0x904) && (uintptr_t)text >= 0x10000 ? bl_widen(text) : NULL;
}
int w_AppendMenuA(uint64_t menu, uint32_t flags, uint64_t id, const char *text) {
    utf16 *w = item_text(flags, text);
    int r = w_AppendMenuW(menu, flags, id, w);
    free(w);
    return r;
}
int w_InsertMenuA(uint64_t menu, uint32_t before, uint32_t flags, uint64_t id, const char *text) {
    utf16 *w = item_text(flags, text);
    int r = w_InsertMenuW(menu, before, flags, id, w);
    free(w);
    return r;
}
// The size of the screen is asked for in a DEVMODE, whose narrow form has the
// numbers 64 bytes before the wide one.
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
int w_ChangeDisplaySettingsA(const uint8_t *mode, uint32_t flags) { return change_mode(mode, flags, 108); }
int w_ChangeDisplaySettingsW(const uint8_t *mode, uint32_t flags) { return change_mode(mode, flags, 172); }
int w_ChangeDisplaySettingsExA(const char *device, const uint8_t *mode, uint64_t window, uint32_t flags, void *parameter) {
    return change_mode(mode, flags, 108);
}
int w_ChangeDisplaySettingsExW(const utf16 *device, const uint8_t *mode, uint64_t window, uint32_t flags, void *parameter) {
    return change_mode(mode, flags, 172);
}
int w_EnumDisplaySettingsA(const char *device, uint32_t n, uint8_t *to) {
    static const uint16_t sizes[][2] = {{640, 480}, {800, 600}, {1024, 768}, {1280, 720}, {1280, 1024}, {1600, 1200}, {1920, 1080}};
    uint32_t width = n == 0xffffffff ? w_GetSystemMetrics(0) : 1920, height = n == 0xffffffff ? w_GetSystemMetrics(1) : 1080, bits = 32;
    if (n < 0xfffffffe) {
        if (n >= 2 * sizeof sizes / sizeof *sizes) return 0;
        width = sizes[n / 2][0], height = sizes[n / 2][1], bits = n & 1 ? 32 : 16;
    }
    uint16_t size;
    memcpy(&size, to + 36, 2);
    if (size < 124) size = 124;
    memset(to + 40, 0, 84);
    memcpy(to, "display", 8);
    uint32_t fields = 0x005c0000, rate = 60;
    memcpy(to + 40, &fields, 4);
    memcpy(to + 104, &bits, 4);
    memcpy(to + 108, &width, 4);
    memcpy(to + 112, &height, 4);
    memcpy(to + 120, &rate, 4);
    return 1;
}
int w_CloseWindow(uint64_t h) { return w_ShowWindow(h, 6), 1; }
uint64_t w_GetTopWindow(uint64_t h) { return h ? w_GetWindow(h, 5) : w_GetForegroundWindow(); }
// There is one queue for messages.
int w_PostThreadMessageW(uint32_t thread, uint32_t message, uint64_t w, int64_t l) { return w_PostMessageW(0, message, w, l); }
int w_GetClassNameA(uint64_t h, char *to, int room) {
    utf16 w[256] = {0};
    w_GetClassNameW(h, w, 256);
    return fit(w, to, room);
}
int w_GetWindowTextA(uint64_t h, char *to, int room) {
    utf16 w[1024] = {0};
    w_GetWindowTextW(h, w, 1024);
    return fit(w, to, room);
}
int w_SetWindowTextA(uint64_t h, const char *text) {
    utf16 *w = text ? bl_widen(text) : NULL;
    int r = w_SetWindowTextW(h, w);
    free(w);
    return r;
}
uint64_t w_FindWindowExA(uint64_t parent, uint64_t after, const void *class, const void *title) {
    const utf16 *c = class ? named(class) : NULL, *t = title ? named(title) : NULL;
    uint64_t h = w_FindWindowExW(parent, after, c, t);
    named_done(c);
    named_done(t);
    return h;
}
uint64_t w_FindWindowA(const void *class, const void *title) { return w_FindWindowExA(0, 0, class, title); }
int w_SetPropA(uint64_t h, const void *name, uint64_t value) {
    const utf16 *w = named(name);
    int r = w_SetPropW(h, w, value);
    named_done(w);
    return r;
}
uint64_t w_GetPropA(uint64_t h, const void *name) {
    const utf16 *w = named(name);
    uint64_t r = w_GetPropW(h, w);
    named_done(w);
    return r;
}
uint64_t w_RemovePropA(uint64_t h, const void *name) {
    const utf16 *w = named(name);
    uint64_t r = w_RemovePropW(h, w);
    named_done(w);
    return r;
}
uint64_t w_LoadBitmapA(void *module, const char *name) { return w_LoadImageA(module, name, 0, 0, 0, 0); }
uint64_t w_LoadBitmapW(void *module, const utf16 *name) { return w_LoadImageW(module, name, 0, 0, 0, 0); }
int w_ValidateRgn(uint64_t h, uint64_t region) { return w_ValidateRect(h, NULL); }
// What is left of `a` is all of it unless `b` crosses one of its sides.
int w_SubtractRect(rect *to, const rect *a, const rect *b) {
    rect r = *a;
    bool wide = b->left <= r.left && b->right >= r.right, high = b->top <= r.top && b->bottom >= r.bottom;
    if (wide && high) r = (rect){0};
    else if (wide && b->top <= r.top && b->bottom > r.top) r.top = b->bottom;
    else if (wide && b->bottom >= r.bottom && b->top < r.bottom) r.bottom = b->top;
    else if (high && b->left <= r.left && b->right > r.left) r.left = b->right;
    else if (high && b->right >= r.right && b->left < r.right) r.right = b->left;
    *to = r;
    return r.left < r.right && r.top < r.bottom;
}
uint32_t w_RegisterWindowMessageA(const char *name) {
    utf16 *w = bl_widen(name);
    uint32_t r = w_RegisterWindowMessageW(w);
    free(w);
    return r;
}
int w_ShellAboutA(uint64_t window, const char *app, const char *other, uint64_t icon) {
    utf16 *a = app ? bl_widen(app) : NULL, *o = other ? bl_widen(other) : NULL;
    int r = w_ShellAboutW(window, a, o, icon);
    free(a), free(o);
    return r;
}

// ---- As 32-bit programs have them too --------------------------------------

int w_GetKeyNameTextA(uint32_t lparam, char *to, int room) {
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
