// SDL 2 for 32-bit programs, in place of the `SDL2.dll` that a program brings,
// over the Mac's own SDL 2 (`brew install sdl2`). What needs no more than its
// numbers and pointers passed on is in `sdl2_calls.c`. Here is what has
// structures of 32-bit layout, handles, callbacks, or memory that the program
// reads or frees. The functions of SDL are `cdecl`.
//
//= i32 SDL_PollEvent(ptr)
//= i32 SDL_WaitEvent(ptr)
//= i32 SDL_WaitEventTimeout(ptr, i32)
//= i32 SDL_PushEvent(ptr)
//= i32 SDL_PeepEvents(ptr, i32, i32, i32, i32)
//= void SDL_PumpEvents()
//= void SDL_SetEventFilter(i32, i32)
//= i32 SDL_GetEventFilter(ptr, ptr)
//= void SDL_FilterEvents(i32, i32)
//= void SDL_AddEventWatch(i32, i32)
//= void SDL_DelEventWatch(i32, i32)
//= i32 SDL_GetKeyboardState(ptr)
//= ptr SDL_GetTouchFinger(q64, i32) => 0
//= i32 SDL_LoadDollarTemplates(q64, i32) => -1
//= i32 SDL_SaveAllDollarTemplates(i32) => 0
//= i32 SDL_SaveDollarTemplate(q64, i32) => 0
//
//= i32 SDL_CreateThread(i32, ptr, i32)
//= i32 SDL_CreateThreadWithStackSize(i32, ptr, i32, i32)
//= i32 SDL_ThreadID()
//= i32 SDL_GetThreadID(i32)
//= i32 SDL_GetThreadName(i32)
//= void SDL_WaitThread(i32, ptr)
//= void SDL_DetachThread(i32)
//= i32 SDL_TLSCreate()
//= i32 SDL_TLSSet(i32, i32, i32)
//= i32 SDL_TLSGet(i32)
//= i32 SDL_CreateMutex()
//= void SDL_DestroyMutex(i32)
//= i32 SDL_LockMutex(i32)
//= i32 SDL_TryLockMutex(i32)
//= i32 SDL_UnlockMutex(i32)
//= i32 SDL_CreateSemaphore(i32)
//= void SDL_DestroySemaphore(i32)
//= i32 SDL_SemWait(i32)
//= i32 SDL_SemTryWait(i32)
//= i32 SDL_SemWaitTimeout(i32, i32)
//= i32 SDL_SemPost(i32)
//= i32 SDL_SemValue(i32)
//= i32 SDL_CreateCond()
//= void SDL_DestroyCond(i32)
//= i32 SDL_CondSignal(i32)
//= i32 SDL_CondBroadcast(i32)
//= i32 SDL_CondWait(i32, i32)
//= i32 SDL_CondWaitTimeout(i32, i32, i32)
//= i32 SDL_AtomicGetPtr(ptr)
//= i32 SDL_AtomicSetPtr(ptr, i32)
//= i32 SDL_AtomicCASPtr(ptr, i32, i32)
//= i32 SDL_AddTimer(i32, i32, i32)
//= i32 SDL_RemoveTimer(i32)
//
//= void SDL_Log(ptr, va)
//= void SDL_LogVerbose|SDL_LogDebug|SDL_LogInfo|SDL_LogWarn|SDL_LogError|SDL_LogCritical(i32, ptr, va)
//= void SDL_LogMessage(i32, i32, ptr, va)
//= void SDL_LogMessageV(i32, i32, ptr, ptr) = x_SDL_LogMessage
//= void SDL_LogSetOutputFunction(i32, i32)
//= void SDL_LogGetOutputFunction(ptr, ptr)
//= i32 SDL_SetError(ptr, va)
//= i32 SDL_snprintf(ptr, i32, ptr, va) = crt_snprintf_new
//= i32 SDL_vsnprintf(ptr, i32, ptr, ptr) = crt_snprintf_new
//= i32 SDL_sscanf(ptr, ptr, va) = crt_sscanf
//= i32 SDL_vsscanf(ptr, ptr, ptr) = crt_sscanf
//= i32 SDL_asprintf(ptr, ptr, va)
//= i32 SDL_vasprintf(ptr, ptr, ptr) = x_SDL_asprintf
//= void SDL_AddHintCallback(ptr, i32, i32)
//= void SDL_DelHintCallback(ptr, i32, i32)
//= i32 SDL_ReportAssertion(ptr, ptr, ptr, i32) => 4
//= void SDL_SetAssertionHandler(i32, i32) => 0
//= i32 SDL_GetAssertionHandler(ptr) => 0
//= i32 SDL_GetDefaultAssertionHandler() => 0
//= i32 SDL_GetAssertionReport() => 0
//= i32 SDL_LoadObject(ptr)
//= i32 SDL_LoadFunction(i32, ptr)
//= void SDL_UnloadObject(i32)
//
//= i32 SDL_malloc(i32)
//= i32 SDL_calloc(i32, i32)
//= i32 SDL_realloc(i32, i32)
//= void SDL_free(ptr)
//= i32 SDL_SIMDAlloc(i32) = x_SDL_malloc
//= i32 SDL_SIMDRealloc(i32, i32) = x_SDL_realloc
//= void SDL_SIMDFree(i32) => 0
//= i32 SDL_memcpy|SDL_memmove(ptr, ptr, i32)
//= i32 SDL_memset(ptr, i32, i32)
//= i32 SDL_strdup(ptr)
//= i32 SDL_strndup(ptr, i32)
//= i32 SDL_iconv_string(ptr, ptr, ptr, i32)
//= i32 SDL_iconv_open(ptr, ptr)
//= i32 SDL_iconv_close(i32)
//= i32 SDL_iconv(i32, ptr, ptr, ptr, ptr)
//= void SDL_qsort(ptr, i32, i32, i32) = crt_qsort
//= ptr SDL_bsearch(ptr, ptr, i32, i32, i32) = crt_bsearch
//= i32 SDL_strlcpy|SDL_utf8strlcpy(ptr, ptr, i32)
//= i32 SDL_strlcat(ptr, ptr, i32)
//= i32 SDL_strtol(ptr, ptr, i32)
//= i32 SDL_strtoul(ptr, ptr, i32)
//= q64 SDL_strtoll(ptr, ptr, i32)
//= q64 SDL_strtoull(ptr, ptr, i32)
//= double SDL_strtod(ptr, ptr)
//= i32 SDL_strtokr(ptr, ptr, ptr)
//= i32 SDL_wcslen(ptr)
//= i32 SDL_wcslcpy(ptr, ptr, i32)
//= i32 SDL_wcslcat(ptr, ptr, i32)
//= i32 SDL_wcscmp(ptr, ptr)
//= i32 SDL_wcsncmp(ptr, ptr, i32)
//= i32 SDL_wcscasecmp(ptr, ptr)
//= i32 SDL_wcsncasecmp(ptr, ptr, i32)
//= i32 SDL_wcsdup(ptr)
//= i32 SDL_wcsstr(ptr, ptr)
//= void SDL_GetMemoryFunctions|SDL_GetOriginalMemoryFunctions(ptr, ptr, ptr, ptr)
//= i32 SDL_SetMemoryFunctions(i32, i32, i32, i32) => -1
//
//= i32 SDL_GetPreferredLocales()
//= i32 SDL_GetBasePath()
//= i32 SDL_GetPrefPath(ptr, ptr)
//= i32 SDL_GetClipboardText()
//= i32 SDL_GetPrimarySelectionText()
//= i32 SDL_GameControllerMapping(i32)
//= i32 SDL_GameControllerMappingForDeviceIndex(i32)
//= i32 SDL_GameControllerMappingForIndex(i32)
//= i32 SDL_GameControllerMappingForGUID(i32, i32, i32, i32)
//= i32 SDL_GameControllerAddMappingsFromRW(i32, i32)
//= ptr SDL_JoystickGetGUID(ptr, i32)
//= ptr SDL_JoystickGetDeviceGUID(ptr, i32)
//= ptr SDL_JoystickGetGUIDFromString(ptr, ptr)
//= ptr SDL_GUIDFromString(ptr, ptr) = x_SDL_JoystickGetGUIDFromString
//= void SDL_JoystickGetGUIDString|SDL_GUIDToString(i32, i32, i32, i32, ptr, i32)
//= void SDL_GetJoystickGUIDInfo(i32, i32, i32, i32, ptr, ptr, ptr, ptr)
//= ptr SDL_GameControllerGetBindForAxis(ptr, i32, i32)
//= ptr SDL_GameControllerGetBindForButton(ptr, i32, i32)
//= i32 SDL_JoystickAttachVirtualEx(ptr) => -1
//
//= i32 SDL_GetDisplayMode(i32, i32, ptr)
//= i32 SDL_GetDesktopDisplayMode(i32, ptr)
//= i32 SDL_GetCurrentDisplayMode(i32, ptr)
//= ptr SDL_GetClosestDisplayMode(i32, ptr, ptr)
//= i32 SDL_SetWindowDisplayMode(i32, ptr)
//= i32 SDL_GetWindowDisplayMode(i32, ptr)
//= i32 SDL_CreateWindowAndRenderer(i32, i32, i32, ptr, ptr)
//= i32 SDL_GetWindowSurface(i32)
//= i32 SDL_UpdateWindowSurface(i32)
//= i32 SDL_UpdateWindowSurfaceRects(i32, ptr, i32)
//= void SDL_SetWindowIcon(i32, i32)
//= i32 SDL_CreateColorCursor(i32, i32, i32)
//= i32 SDL_SetWindowData(i32, ptr, i32)
//= i32 SDL_GetWindowData(i32, ptr)
//= ptr SDL_GetWindowMouseRect(i32)
//= i32 SDL_SetWindowHitTest(i32, i32, i32) => -1
//= i32 SDL_GetWindowWMInfo(i32, ptr) => 0
//= i32 SDL_SetWindowShape(i32, i32, ptr) => -1
//= i32 SDL_GetShapedWindowMode(i32, ptr) => -1
//= i32 SDL_GetWindowICCProfile(i32, ptr) => 0
//= i32 SDL_ShowMessageBox(ptr, ptr) blocks
//= i32 SDL_GL_CreateContext(i32)
//= i32 SDL_GL_MakeCurrent(i32, i32)
//= void SDL_GL_DeleteContext(i32)
//= i32 SDL_GL_GetCurrentContext()
//= i32 SDL_GL_GetProcAddress(ptr)
//= i32 SDL_Vulkan_GetVkGetInstanceProcAddr() => 0
//= i32 SDL_Vulkan_GetInstanceExtensions(i32, ptr, ptr) => 0
//= i32 SDL_Vulkan_CreateSurface(i32, i32, ptr) => 0
//= i32 SDL_Metal_CreateView(i32) => 0
//= void SDL_Metal_DestroyView(i32) => 0
//= i32 SDL_Metal_GetLayer(i32) => 0
//= void SDL_SetWindowsMessageHook(i32, i32) => 0
//= i32 SDL_RenderGetD3D9Device|SDL_RenderGetD3D11Device|SDL_RenderGetD3D12Device(i32) => 0
//= i32 SDL_RenderGetMetalLayer|SDL_RenderGetMetalCommandEncoder(i32) => 0
//
//= i32 SDL_GetRenderDriverInfo(i32, ptr)
//= i32 SDL_GetRendererInfo(i32, ptr)
//= i32 SDL_CreateSoftwareRenderer(i32)
//= i32 SDL_CreateTextureFromSurface(i32, i32)
//= i32 SDL_LockTexture(i32, ptr, ptr, ptr)
//= i32 SDL_LockTextureToSurface(i32, ptr, ptr)
//= void SDL_UnlockTexture(i32)
//= i32 SDL_GetTextureUserData(i32)
//= i32 SDL_SetTextureUserData(i32, i32)
//
//= i32 SDL_AllocPalette(i32)
//= void SDL_FreePalette(i32)
//= i32 SDL_SetPaletteColors(i32, ptr, i32, i32)
//= i32 SDL_AllocFormat(i32)
//= void SDL_FreeFormat(i32)
//= i32 SDL_SetPixelFormatPalette(i32, i32)
//= i32 SDL_MapRGB(i32, i8, i8, i8)
//= i32 SDL_MapRGBA(i32, i8, i8, i8, i8)
//= void SDL_GetRGB(i32, i32, ptr, ptr, ptr)
//= void SDL_GetRGBA(i32, i32, ptr, ptr, ptr, ptr)
//= i32 SDL_CreateRGBSurface(i32, i32, i32, i32, i32, i32, i32, i32)
//= i32 SDL_CreateRGBSurfaceFrom(ptr, i32, i32, i32, i32, i32, i32, i32, i32)
//= i32 SDL_CreateRGBSurfaceWithFormat(i32, i32, i32, i32, i32)
//= i32 SDL_CreateRGBSurfaceWithFormatFrom(ptr, i32, i32, i32, i32, i32)
//= void SDL_FreeSurface(i32)
//= i32 SDL_LockSurface(i32) => 0
//= void SDL_UnlockSurface(i32) => 0
//= i32 SDL_SetSurfaceRLE(i32, i32) => 0
//= i32 SDL_HasSurfaceRLE(i32) => 0
//= i32 SDL_SetSurfacePalette(i32, i32)
//= i32 SDL_SetColorKey(i32, i32, i32)
//= i32 SDL_GetColorKey(i32, ptr)
//= i32 SDL_HasColorKey(i32)
//= i32 SDL_SetSurfaceColorMod(i32, i8, i8, i8)
//= i32 SDL_GetSurfaceColorMod(i32, ptr, ptr, ptr)
//= i32 SDL_SetSurfaceAlphaMod(i32, i8)
//= i32 SDL_GetSurfaceAlphaMod(i32, ptr)
//= i32 SDL_SetSurfaceBlendMode(i32, i32)
//= i32 SDL_GetSurfaceBlendMode(i32, ptr)
//= i32 SDL_SetClipRect(i32, ptr)
//= void SDL_GetClipRect(i32, ptr)
//= i32 SDL_FillRect(i32, ptr, i32)
//= i32 SDL_FillRects(i32, ptr, i32, i32)
//= i32 SDL_UpperBlit(i32, ptr, i32, ptr)
//= i32 SDL_LowerBlit(i32, ptr, i32, ptr)
//= i32 SDL_UpperBlitScaled(i32, ptr, i32, ptr)
//= i32 SDL_LowerBlitScaled(i32, ptr, i32, ptr)
//= i32 SDL_SoftStretch(i32, ptr, i32, ptr)
//= i32 SDL_SoftStretchLinear(i32, ptr, i32, ptr)
//= i32 SDL_ConvertSurface(i32, i32, i32)
//= i32 SDL_ConvertSurfaceFormat(i32, i32, i32)
//= i32 SDL_DuplicateSurface(i32)
//= i32 SDL_LoadBMP_RW(i32, i32)
//= i32 SDL_SaveBMP_RW(i32, i32, i32)
//
//= i32 SDL_OpenAudio(ptr, ptr)
//= i32 SDL_OpenAudioDevice(ptr, i32, ptr, ptr, i32)
//= void SDL_CloseAudio() blocks
//= void SDL_CloseAudioDevice(i32) blocks
//= void SDL_PauseAudio(i32) blocks
//= void SDL_PauseAudioDevice(i32, i32) blocks
//= void SDL_LockAudio() blocks
//= void SDL_LockAudioDevice(i32) blocks
//= i32 SDL_GetAudioDeviceSpec(i32, i32, ptr)
//= i32 SDL_GetDefaultAudioInfo(ptr, ptr, i32)
//= i32 SDL_BuildAudioCVT(ptr, i16, i8, i32, i16, i8, i32)
//= i32 SDL_ConvertAudio(ptr)
//= i32 SDL_LoadWAV_RW(i32, i32, ptr, ptr, ptr)
//= void SDL_FreeWAV(ptr) = x_SDL_free
//
//= i32 SDL_AllocRW()
//= void SDL_FreeRW(ptr) = x_SDL_free
//= i32 SDL_RWFromMem(ptr, i32)
//= i32 SDL_RWFromConstMem(ptr, i32) = x_SDL_RWFromMem
//= i32 SDL_RWFromFile(path, ptr)
//= i32 SDL_RWFromFP(ptr, i32) => 0
//= q64 binlift_rw_size(ptr)
//= q64 binlift_rw_seek(ptr, q64, i32)
//= i32 binlift_rw_read(ptr, ptr, i32, i32)
//= i32 binlift_rw_write(ptr, ptr, i32, i32)
//= i32 binlift_rw_close(ptr)
//= q64 SDL_RWsize(i32)
//= q64 SDL_RWseek(i32, q64, i32)
//= q64 SDL_RWtell(i32)
//= i32 SDL_RWread(i32, i32, i32, i32)
//= i32 SDL_RWwrite(i32, i32, i32, i32)
//= i32 SDL_RWclose(i32)
//= i8 SDL_ReadU8(i32)
//= i16 SDL_ReadLE16(i32)
//= i16 SDL_ReadBE16(i32)
//= i32 SDL_ReadLE32(i32)
//= i32 SDL_ReadBE32(i32)
//= q64 SDL_ReadLE64(i32)
//= q64 SDL_ReadBE64(i32)
//= i32 SDL_WriteU8(i32, i8)
//= i32 SDL_WriteLE16(i32, i16)
//= i32 SDL_WriteBE16(i32, i16)
//= i32 SDL_WriteLE32(i32, i32)
//= i32 SDL_WriteBE32(i32, i32)
//= i32 SDL_WriteLE64(i32, q64)
//= i32 SDL_WriteBE64(i32, q64)
//= i32 SDL_LoadFile_RW(i32, ptr, i32)
//= i32 SDL_LoadFile(path, ptr)

#define SDL_MAIN_HANDLED 1
#if __has_include("/opt/homebrew/include/SDL2/SDL.h")
#include "/opt/homebrew/include/SDL2/SDL.h"
#elif __has_include("/usr/local/include/SDL2/SDL.h")
#include "/usr/local/include/SDL2/SDL.h"
#else
#error "SDL 2 is needed: brew install sdl2"
#endif
#include "guest.h"
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

extern _Thread_local void *bl_cpu __asm("_bl.cpu");
extern void bl_enter(void) __asm("_bl.enter");
extern void bl_leave(void) __asm("_bl.leave");
extern void bl_count_threads(int) __asm("_bl32.count_threads");
extern uint64_t bl_callback(void *, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t) __asm("_bl.callback");
extern int crt_snprintf_new(char *, uint32_t, const char *, const uint32_t *);
extern int64_t x_CreateThread(void *, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t *);
extern int x_GetExitCodeThread(int64_t, uint32_t *);
extern int x_CloseHandle(int64_t);
extern int x_WaitForSingleObject(int64_t, uint32_t);
extern int64_t x_CreateMutexA(void *, int, const char *);
extern int x_ReleaseMutex(int64_t);
extern int64_t x_CreateSemaphoreA(void *, int, int, const char *);
extern int x_ReleaseSemaphore(int64_t, int, int *);
extern int x_GetCurrentThreadId(void);
extern void x_Sleep(uint32_t);
extern int64_t x_LoadLibraryA(const char *);
extern int x_FreeLibrary(int64_t);
extern int x_GetProcAddress(int64_t, const char *);
extern int x_GetModuleFileNameA(int64_t, char *, int);
extern int x_wglGetProcAddress(const char *);

typedef uint32_t g32;

// The program's thread, or one of SDL's own, which becomes one of the program's
// the first time that it calls into it.
static _Thread_local bool foreign;
static uint64_t call(g32 f, g32 a, g32 b, g32 c, g32 d) {
    if (!bl_cpu) {
        foreign = true;
        bl_count_threads(1);
        bl_enter();
        bl_thread_start(bl_new_id(), 0);
        bl_leave();
    }
    if (foreign) bl_enter();
    uint64_t r = bl_callback(bl_cpu, f, a, b, c, d);
    if (foreign) bl_leave();
    return r;
}

static bool inside(const void *p) { return (uintptr_t)p >> 32 == GUEST_BASE >> 32; }
static g32 copy_in(const void *p, size_t n) {
    void *to = guest_malloc(n ? n : 1);
    if (to && n) memcpy(to, p, n);
    return bl_guest(to);
}
static g32 text_in(const char *s) { return s ? copy_in(s, strlen(s) + 1) : 0; }
// Text of SDL's, which the program may only read: each is copied once.
uint32_t bl_sdl_text(const void *p) {
    static struct kept { struct kept *next; g32 at; } *all[256];
    if (!p) return 0;
    if (inside(p)) return bl_guest(p);
    const char *s = p;
    unsigned h = 0;
    for (const char *c = s; *c; c++) h = h * 31 + (uint8_t)*c;
    for (struct kept *k = all[h % 256]; k; k = k->next)
        if (!strcmp(H(k->at), s)) return k->at;
    struct kept *k = malloc(sizeof *k);
    k->at = text_in(s), k->next = all[h % 256], all[h % 256] = k;
    return k->at;
}
// Text that SDL gives away, for the program to free.
static g32 given(char *s) {
    g32 r = text_in(s);
    SDL_free(s);
    return r;
}

// ---- Handles ----------------------------------------------------------------

// The program's handle is the address of 4 bytes of its memory, that say which.
static void **handles;
static g32 *handle_at;
static uint32_t handle_count, handle_room;
uint32_t bl_sdl_handle(const void *p) {
    if (!p) return 0;
    for (uint32_t i = 0; i < handle_count; i++)
        if (handles[i] == p) return handle_at[i];
    if (handle_count == handle_room) {
        handle_room = handle_room ? 2 * handle_room : 64;
        handles = realloc(handles, handle_room * sizeof *handles);
        handle_at = realloc(handle_at, handle_room * sizeof *handle_at);
    }
    uint32_t *block = guest_malloc(4);
    *block = handle_count;
    handles[handle_count] = (void *)p;
    return handle_at[handle_count++] = bl_guest(block);
}
void *bl_sdl_back(uint32_t h) {
    if (h < 0x10000) return NULL;
    uint32_t i = *(const uint32_t *)H(h);
    return i < handle_count && handle_at[i] == h ? handles[i] : NULL;
}
#define HANDLE(p) bl_sdl_handle(p)
#define BACK(h) bl_sdl_back(h)

// ---- Events -----------------------------------------------------------------

// Events are 56 bytes on both sides, and differ only where there are pointers.
static void event_out(const SDL_Event *e, uint8_t *to) {
    memcpy(to, e, 56);
    g32 *w = (g32 *)to;
    if (e->type >= SDL_DROPFILE && e->type <= SDL_DROPCOMPLETE) {
        w[2] = e->drop.file ? given(e->drop.file) : 0;
        w[3] = e->drop.windowID;
    } else if (e->type >= SDL_USEREVENT) {
        w[4] = (g32)(uintptr_t)e->user.data1, w[5] = (g32)(uintptr_t)e->user.data2;
    } else if (e->type == SDL_TEXTEDITING_EXT) {
        w[3] = e->editExt.text ? given(e->editExt.text) : 0;
        w[4] = e->editExt.start, w[5] = e->editExt.length;
    } else if (e->type == SDL_SYSWMEVENT) {
        w[2] = 0;
    }
}
static void event_in(const uint8_t *from, SDL_Event *e) {
    memcpy(e, from, 56);
    const g32 *w = (const g32 *)from;
    if (e->type >= SDL_DROPFILE && e->type <= SDL_DROPCOMPLETE) {
        e->drop.file = w[2] ? SDL_strdup(H(w[2])) : NULL;
        e->drop.windowID = w[3];
    } else if (e->type >= SDL_USEREVENT) {
        e->user.data1 = (void *)(uintptr_t)w[4], e->user.data2 = (void *)(uintptr_t)w[5];
    }
}

static uint8_t *keys;
static void keys_changed(void) {
    if (keys) memcpy(keys, SDL_GetKeyboardState(NULL), SDL_NUM_SCANCODES);
}
g32 x_SDL_GetKeyboardState(int *count) {
    if (!keys) keys = guest_calloc(1, SDL_NUM_SCANCODES);
    keys_changed();
    if (count) *count = SDL_NUM_SCANCODES;
    return bl_guest(keys);
}
void x_SDL_PumpEvents(void) { SDL_PumpEvents(), keys_changed(); }
static int take(uint8_t *to) {
    SDL_Event e;
    int r = SDL_PollEvent(to ? &e : NULL);
    keys_changed();
    if (r && to) event_out(&e, to);
    return r;
}
int x_SDL_PollEvent(uint8_t *to) { return take(to); }
int x_SDL_WaitEventTimeout(uint8_t *to, int timeout) {
    uint32_t start = SDL_GetTicks();
    for (;;) {
        if (take(to)) return 1;
        if (timeout >= 0 && SDL_GetTicks() - start >= (uint32_t)timeout) return 0;
        x_Sleep(1);
    }
}
int x_SDL_WaitEvent(uint8_t *to) { return x_SDL_WaitEventTimeout(to, -1); }
int x_SDL_PushEvent(const uint8_t *from) {
    SDL_Event e;
    event_in(from, &e);
    return SDL_PushEvent(&e);
}
int x_SDL_PeepEvents(uint8_t *events, int count, int action, uint32_t least, uint32_t most) {
    if (count <= 0 || !events) return SDL_PeepEvents(NULL, count, action, least, most);
    SDL_Event *all = calloc(count, sizeof *all);
    if (action == SDL_ADDEVENT)
        for (int i = 0; i < count; i++) event_in(events + 56 * i, &all[i]);
    int r = SDL_PeepEvents(all, count, action, least, most);
    if (action != SDL_ADDEVENT)
        for (int i = 0; i < r; i++) event_out(&all[i], events + 56 * i);
    free(all);
    return r;
}

// The program's filters and watchers, which see the event in its own layout.
struct watch { g32 f, data; bool used; };
static struct watch filter, watches[32];
static int see(void *user, SDL_Event *e) {
    struct watch *w = user;
    uint8_t *at = guest_malloc(56);
    event_out(e, at);
    int r = (int)call(w->f, w->data, bl_guest(at), 0, 0);
    guest_free(at);
    return r;
}
void x_SDL_SetEventFilter(g32 f, g32 data) {
    filter = (struct watch){f, data, f != 0};
    SDL_SetEventFilter(f ? see : NULL, &filter);
}
int x_SDL_GetEventFilter(g32 *f, g32 *data) {
    if (f) *f = filter.f;
    if (data) *data = filter.data;
    return filter.used;
}
void x_SDL_FilterEvents(g32 f, g32 data) {
    struct watch w = {f, data, true};
    SDL_FilterEvents(see, &w);
}
void x_SDL_AddEventWatch(g32 f, g32 data) {
    for (int i = 0; i < 32; i++)
        if (!watches[i].used) {
            watches[i] = (struct watch){f, data, true};
            SDL_AddEventWatch(see, &watches[i]);
            return;
        }
}
void x_SDL_DelEventWatch(g32 f, g32 data) {
    for (int i = 0; i < 32; i++)
        if (watches[i].used && watches[i].f == f && watches[i].data == data) {
            SDL_DelEventWatch(see, &watches[i]);
            watches[i].used = false;
            return;
        }
}

// ---- Threads, locks and timers ----------------------------------------------

// A thread's handle is Windows's; its number and name are kept beside it.
static struct thread { int64_t h; uint32_t id; g32 name; } threads[256];
static struct thread *thread_of(int h) {
    for (int i = 0; i < 256; i++)
        if (threads[i].h == h && h) return &threads[i];
    return NULL;
}
int x_SDL_CreateThreadWithStackSize(g32 f, const char *name, uint32_t stack, g32 data) {
    uint32_t id = 0;
    int64_t h = x_CreateThread(NULL, stack, f, data, 0, &id);
    for (int i = 0; i < 256 && h; i++)
        if (!threads[i].h) {
            threads[i] = (struct thread){h, id, text_in(name)};
            break;
        }
    return (int)h;
}
int x_SDL_CreateThread(g32 f, const char *name, g32 data) { return x_SDL_CreateThreadWithStackSize(f, name, 0, data); }
int x_SDL_ThreadID(void) { return x_GetCurrentThreadId(); }
int x_SDL_GetThreadID(int h) {
    struct thread *t = thread_of(h);
    return t ? (int)t->id : h ? 0 : x_GetCurrentThreadId();
}
g32 x_SDL_GetThreadName(int h) {
    struct thread *t = thread_of(h);
    return t ? t->name : 0;
}
void x_SDL_DetachThread(int h) {
    struct thread *t = thread_of(h);
    if (t) t->h = 0;
    if (h) x_CloseHandle(h);
}
void x_SDL_WaitThread(int h, uint32_t *status) {
    if (!h) return;
    x_WaitForSingleObject(h, 0xffffffff);
    if (status) x_GetExitCodeThread(h, status);
    x_SDL_DetachThread(h);
}
static _Thread_local g32 local[128];
int x_SDL_TLSCreate(void) {
    static int next;
    return ++next;
}
int x_SDL_TLSSet(int id, g32 value, g32 destructor) {
    if (id < 1 || id >= 128) return -1;
    local[id] = value;
    return 0;
}
g32 x_SDL_TLSGet(int id) { return id >= 1 && id < 128 ? local[id] : 0; }

int x_SDL_CreateMutex(void) { return (int)x_CreateMutexA(NULL, 0, NULL); }
void x_SDL_DestroyMutex(int h) { if (h) x_CloseHandle(h); }
int x_SDL_LockMutex(int h) { return !h || x_WaitForSingleObject(h, 0xffffffff) == 0 ? 0 : -1; }
int x_SDL_TryLockMutex(int h) { return !h || x_WaitForSingleObject(h, 0) == 0 ? 0 : SDL_MUTEX_TIMEDOUT; }
int x_SDL_UnlockMutex(int h) { return !h || x_ReleaseMutex(h) ? 0 : -1; }

// Semaphores and conditions are blocks of the program's: the handle of one of
// Windows, and the count or the number that wait.
struct counted { int handle, count; };
static g32 counted(int value) {
    struct counted *c = guest_malloc(sizeof *c);
    c->handle = (int)x_CreateSemaphoreA(NULL, value, 0x7fffffff, NULL), c->count = value;
    return bl_guest(c);
}
static void uncounted(g32 at) {
    if (!at) return;
    x_CloseHandle(((struct counted *)H(at))->handle);
    guest_free(H(at));
}
g32 x_SDL_CreateSemaphore(uint32_t value) { return counted(value); }
void x_SDL_DestroySemaphore(g32 s) { uncounted(s); }
int x_SDL_SemWaitTimeout(g32 s, uint32_t timeout) {
    if (!s) return -1;
    struct counted *c = H(s);
    if (x_WaitForSingleObject(c->handle, timeout)) return SDL_MUTEX_TIMEDOUT;
    c->count--;
    return 0;
}
int x_SDL_SemWait(g32 s) { return x_SDL_SemWaitTimeout(s, 0xffffffff); }
int x_SDL_SemTryWait(g32 s) { return x_SDL_SemWaitTimeout(s, 0); }
int x_SDL_SemPost(g32 s) {
    if (!s) return -1;
    struct counted *c = H(s);
    c->count++;
    return x_ReleaseSemaphore(c->handle, 1, NULL) ? 0 : -1;
}
int x_SDL_SemValue(g32 s) { return s ? ((struct counted *)H(s))->count : 0; }

g32 x_SDL_CreateCond(void) { return counted(0); }
void x_SDL_DestroyCond(g32 c) { uncounted(c); }
static int wake(g32 at, bool all) {
    if (!at) return -1;
    struct counted *c = H(at);
    int n = all ? c->count : c->count > 0;
    if (n) c->count -= n, x_ReleaseSemaphore(c->handle, n, NULL);
    return 0;
}
int x_SDL_CondSignal(g32 c) { return wake(c, false); }
int x_SDL_CondBroadcast(g32 c) { return wake(c, true); }
int x_SDL_CondWaitTimeout(g32 at, int mutex, uint32_t timeout) {
    if (!at) return -1;
    struct counted *c = H(at);
    c->count++;
    x_SDL_UnlockMutex(mutex);
    int late = x_WaitForSingleObject(c->handle, timeout) != 0;
    if (late && c->count > 0) c->count--;
    x_SDL_LockMutex(mutex);
    return late ? SDL_MUTEX_TIMEDOUT : 0;
}
int x_SDL_CondWait(g32 c, int mutex) { return x_SDL_CondWaitTimeout(c, mutex, 0xffffffff); }

g32 x_SDL_AtomicGetPtr(g32 *at) { return __atomic_load_n(at, __ATOMIC_SEQ_CST); }
g32 x_SDL_AtomicSetPtr(g32 *at, g32 value) { return __atomic_exchange_n(at, value, __ATOMIC_SEQ_CST); }
int x_SDL_AtomicCASPtr(g32 *at, g32 old, g32 value) {
    return __atomic_compare_exchange_n(at, &old, value, false, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST);
}

// One thread of the program's own calls all of its timers.
static struct timer { g32 f, data; uint32_t interval, due; int id; } timers[64];
static pthread_mutex_t timer_lock = PTHREAD_MUTEX_INITIALIZER;
static void *timing(void *unused) {
    for (;;) {
        uint32_t now = SDL_GetTicks();
        for (int i = 0; i < 64; i++) {
            pthread_mutex_lock(&timer_lock);
            struct timer t = timers[i];
            pthread_mutex_unlock(&timer_lock);
            if (!t.id || (int32_t)(now - t.due) < 0) continue;
            uint32_t next = (uint32_t)call(t.f, t.interval, t.data, 0, 0);
            pthread_mutex_lock(&timer_lock);
            if (timers[i].id == t.id) {
                if (next) timers[i].interval = next, timers[i].due = now + next;
                else timers[i].id = 0;
            }
            pthread_mutex_unlock(&timer_lock);
        }
        usleep(1000);
    }
    return NULL;
}
int x_SDL_AddTimer(uint32_t interval, g32 f, g32 data) {
    static int next;
    static bool started;
    int id = 0;
    pthread_mutex_lock(&timer_lock);
    for (int i = 0; i < 64; i++)
        if (!timers[i].id) {
            timers[i] = (struct timer){f, data, interval, SDL_GetTicks() + interval, id = ++next};
            break;
        }
    if (!started) {
        pthread_t t;
        started = !pthread_create(&t, NULL, timing, NULL);
    }
    pthread_mutex_unlock(&timer_lock);
    return id;
}
int x_SDL_RemoveTimer(int id) {
    int found = 0;
    pthread_mutex_lock(&timer_lock);
    for (int i = 0; i < 64; i++)
        if (timers[i].id == id && id) timers[i].id = 0, found = 1;
    pthread_mutex_unlock(&timer_lock);
    return found;
}

// ---- Messages, errors and hints ---------------------------------------------

static g32 log_function, log_data;
static void logged(int category, int priority, const char *format, const uint32_t *slots) {
    char text[4096] = "";
    crt_snprintf_new(text, sizeof text, format, slots);
    if (log_function) {
        g32 at = text_in(text);
        // Four of its five arguments fit a callback.
        call(log_function, log_data, category, priority, at);
        guest_free(H(at));
    } else if (priority >= (int)SDL_LogGetPriority(category)) {
        fprintf(stderr, "%s\n", text);
    }
}
void x_SDL_Log(const char *f, const uint32_t *s) { logged(SDL_LOG_CATEGORY_APPLICATION, SDL_LOG_PRIORITY_INFO, f, s); }
void x_SDL_LogVerbose(int c, const char *f, const uint32_t *s) { logged(c, SDL_LOG_PRIORITY_VERBOSE, f, s); }
void x_SDL_LogDebug(int c, const char *f, const uint32_t *s) { logged(c, SDL_LOG_PRIORITY_DEBUG, f, s); }
void x_SDL_LogInfo(int c, const char *f, const uint32_t *s) { logged(c, SDL_LOG_PRIORITY_INFO, f, s); }
void x_SDL_LogWarn(int c, const char *f, const uint32_t *s) { logged(c, SDL_LOG_PRIORITY_WARN, f, s); }
void x_SDL_LogError(int c, const char *f, const uint32_t *s) { logged(c, SDL_LOG_PRIORITY_ERROR, f, s); }
void x_SDL_LogCritical(int c, const char *f, const uint32_t *s) { logged(c, SDL_LOG_PRIORITY_CRITICAL, f, s); }
void x_SDL_LogMessage(int c, int p, const char *f, const uint32_t *s) { logged(c, p, f, s); }
void x_SDL_LogSetOutputFunction(g32 f, g32 data) { log_function = f, log_data = data; }
void x_SDL_LogGetOutputFunction(g32 *f, g32 *data) {
    if (f) *f = log_function;
    if (data) *data = log_data;
}
int x_SDL_SetError(const char *f, const uint32_t *slots) {
    char text[1024] = "";
    crt_snprintf_new(text, sizeof text, f, slots);
    return SDL_SetError("%s", text);
}
int x_SDL_asprintf(g32 *to, const char *f, const uint32_t *slots) {
    int n = crt_snprintf_new(NULL, 0, f, slots);
    if (n < 0) return -1;
    char *s = guest_malloc(n + 1);
    crt_snprintf_new(s, n + 1, f, slots);
    *to = bl_guest(s);
    return n;
}

static struct hint { g32 f, data; char name[64]; bool used; } hints[32];
static void SDLCALL hinted(void *user, const char *name, const char *old, const char *value) {
    struct hint *h = user;
    // The names and values, in the program's memory while it is told.
    g32 n = text_in(name), o = text_in(old), v = text_in(value);
    call(h->f, h->data, n, o, v);
    guest_free(H(n));
    if (o) guest_free(H(o));
    if (v) guest_free(H(v));
}
void x_SDL_AddHintCallback(const char *name, g32 f, g32 data) {
    for (int i = 0; i < 32; i++)
        if (!hints[i].used) {
            hints[i] = (struct hint){f, data, "", true};
            snprintf(hints[i].name, 64, "%s", name);
            SDL_AddHintCallback(name, hinted, &hints[i]);
            return;
        }
}
void x_SDL_DelHintCallback(const char *name, g32 f, g32 data) {
    for (int i = 0; i < 32; i++)
        if (hints[i].used && hints[i].f == f && hints[i].data == data && !strcmp(hints[i].name, name)) {
            SDL_DelHintCallback(name, hinted, &hints[i]);
            hints[i].used = false;
        }
}

// The program's own libraries, not the Mac's.
int x_SDL_LoadObject(const char *name) {
    int h = (int)x_LoadLibraryA(name);
    if (!h) SDL_SetError("no library %s", name ? name : "");
    return h;
}
int x_SDL_LoadFunction(int library, const char *name) { return x_GetProcAddress(library, name); }
void x_SDL_UnloadObject(int library) { if (library) x_FreeLibrary(library); }

// ---- The C library of SDL ---------------------------------------------------

g32 x_SDL_malloc(uint32_t n) { return bl_guest(guest_malloc(n ? n : 1)); }
g32 x_SDL_calloc(uint32_t n, uint32_t m) { return bl_guest(guest_calloc(n ? n : 1, m ? m : 1)); }
g32 x_SDL_realloc(g32 at, uint32_t n) { return bl_guest(guest_realloc(at ? H(at) : NULL, n ? n : 1)); }
void x_SDL_free(void *p) { if (p) guest_free(p); }
g32 x_SDL_memcpy(void *to, const void *from, uint32_t n) { return bl_guest(memmove(to, from, n)); }
g32 x_SDL_memmove(void *to, const void *from, uint32_t n) { return bl_guest(memmove(to, from, n)); }
g32 x_SDL_memset(void *to, int c, uint32_t n) { return bl_guest(memset(to, c, n)); }
g32 x_SDL_strdup(const char *s) { return text_in(s); }
g32 x_SDL_strndup(const char *s, uint32_t n) {
    if (!s) return 0;
    size_t len = strnlen(s, n);
    char *to = guest_calloc(1, len + 1);
    memcpy(to, s, len);
    return bl_guest(to);
}
g32 x_SDL_iconv_string(const char *to, const char *from, const char *text, uint32_t bytes) {
    char *r = SDL_iconv_string(to, from, text, bytes);
    if (!r) return 0;
    // With room for the widest zero that ends it.
    size_t n = SDL_strcasestr(to, "32") || SDL_strcasestr(to, "UCS-4") ? 4 * (SDL_wcslen((const wchar_t *)r) + 1)
             : SDL_strcasestr(to, "16") || SDL_strcasestr(to, "UCS-2") ? 0 : strlen(r) + 1;
    if (!n) {
        const uint16_t *w = (const uint16_t *)r;
        while (w[n / 2]) n += 2;
        n += 2;
    }
    g32 at = copy_in(r, n);
    SDL_free(r);
    return at;
}
g32 x_SDL_iconv_open(const char *to, const char *from) {
    SDL_iconv_t c = SDL_iconv_open(to, from);
    return c == (SDL_iconv_t)-1 ? (g32)-1 : HANDLE(c);
}
int x_SDL_iconv_close(g32 c) { return BACK(c) ? SDL_iconv_close(BACK(c)) : -1; }
int x_SDL_iconv(g32 c, g32 *in, uint32_t *in_left, g32 *out, uint32_t *out_left) {
    const char *from = in && *in ? H(*in) : NULL;
    char *to = out && *out ? H(*out) : NULL;
    size_t have = in_left ? *in_left : 0, room = out_left ? *out_left : 0;
    int r = (int)SDL_iconv(BACK(c), from ? &from : NULL, &have, to ? &to : NULL, &room);
    if (from) *in = bl_guest(from), *in_left = have;
    if (to) *out = bl_guest(to), *out_left = room;
    return r;
}
int x_SDL_strlcpy(char *to, const char *from, uint32_t n) { return (int)SDL_strlcpy(to, from, n); }
int x_SDL_utf8strlcpy(char *to, const char *from, uint32_t n) { return (int)SDL_utf8strlcpy(to, from, n); }
int x_SDL_strlcat(char *to, const char *from, uint32_t n) { return (int)SDL_strlcat(to, from, n); }
static void ended(g32 *to, const char *end) { if (to) *to = bl_guest(end); }
int x_SDL_strtol(const char *s, g32 *to, int base) {
    char *end;
    long r = strtol(s, &end, base);
    ended(to, end);
    return r > INT32_MAX ? INT32_MAX : r < INT32_MIN ? INT32_MIN : (int)r;
}
int x_SDL_strtoul(const char *s, g32 *to, int base) {
    char *end;
    long long r = strtoll(s, &end, base);
    ended(to, end);
    return r > UINT32_MAX || r < -(long long)UINT32_MAX ? -1 : (int)(uint32_t)r;
}
int64_t x_SDL_strtoll(const char *s, g32 *to, int base) {
    char *end;
    int64_t r = strtoll(s, &end, base);
    ended(to, end);
    return r;
}
int64_t x_SDL_strtoull(const char *s, g32 *to, int base) {
    char *end;
    int64_t r = (int64_t)strtoull(s, &end, base);
    ended(to, end);
    return r;
}
double x_SDL_strtod(const char *s, g32 *to) {
    char *end;
    double r = strtod(s, &end);
    ended(to, end);
    return r;
}
g32 x_SDL_strtokr(char *s, const char *between, g32 *keep) {
    char *at = *keep ? H(*keep) : NULL;
    char *r = strtok_r(s, between, &at);
    *keep = bl_guest(at);
    return bl_guest(r);
}
// The program's wide characters are 16 bits.
int x_SDL_wcslen(const uint16_t *s) {
    int n = 0;
    while (s[n]) n++;
    return n;
}
int x_SDL_wcslcpy(uint16_t *to, const uint16_t *from, uint32_t room) {
    uint32_t n = x_SDL_wcslen(from);
    if (room) {
        uint32_t m = n < room - 1 ? n : room - 1;
        memcpy(to, from, 2 * m), to[m] = 0;
    }
    return n;
}
int x_SDL_wcslcat(uint16_t *to, const uint16_t *from, uint32_t room) {
    uint32_t n = x_SDL_wcslen(to);
    return n < room ? n + x_SDL_wcslcpy(to + n, from, room - n) : room + x_SDL_wcslen(from);
}
static int compare(const uint16_t *a, const uint16_t *b, uint32_t n, bool fold) {
    for (; n; n--, a++, b++) {
        int x = fold && *a < 128 ? SDL_tolower(*a) : *a, y = fold && *b < 128 ? SDL_tolower(*b) : *b;
        if (x != y || !x) return x - y;
    }
    return 0;
}
int x_SDL_wcscmp(const uint16_t *a, const uint16_t *b) { return compare(a, b, ~0u, false); }
int x_SDL_wcsncmp(const uint16_t *a, const uint16_t *b, uint32_t n) { return compare(a, b, n, false); }
int x_SDL_wcscasecmp(const uint16_t *a, const uint16_t *b) { return compare(a, b, ~0u, true); }
int x_SDL_wcsncasecmp(const uint16_t *a, const uint16_t *b, uint32_t n) { return compare(a, b, n, true); }
g32 x_SDL_wcsdup(const uint16_t *s) { return copy_in(s, 2 * (x_SDL_wcslen(s) + 1)); }
g32 x_SDL_wcsstr(const uint16_t *s, const uint16_t *what) {
    uint32_t n = x_SDL_wcslen(what);
    for (;; s++) {
        if (!compare(s, what, n, false)) return bl_guest(s);
        if (!*s) return 0;
    }
}
void x_SDL_GetMemoryFunctions(g32 *m, g32 *c, g32 *r, g32 *f) {
    if (m) *m = bl_named("SDL_malloc");
    if (c) *c = bl_named("SDL_calloc");
    if (r) *r = bl_named("SDL_realloc");
    if (f) *f = bl_named("SDL_free");
}
void x_SDL_GetOriginalMemoryFunctions(g32 *m, g32 *c, g32 *r, g32 *f) { x_SDL_GetMemoryFunctions(m, c, r, f); }

// ---- Folders, clipboard and controllers -------------------------------------

// Pairs of a language and a country, ended by none, with their text after them.
g32 x_SDL_GetPreferredLocales(void) {
    SDL_Locale *all = SDL_GetPreferredLocales();
    if (!all) return 0;
    int n = 0;
    while (all[n].language) n++;
    uint8_t *block = guest_calloc(1, 8 * (n + 1) + 16 * n + 1);
    g32 *to = (g32 *)block;
    char *text = (char *)block + 8 * (n + 1);
    for (int i = 0; i < n; i++, text += 16) {
        snprintf(text, 8, "%s", all[i].language);
        to[2 * i] = bl_guest(text);
        if (all[i].country) snprintf(text + 8, 8, "%s", all[i].country), to[2 * i + 1] = bl_guest(text + 8);
    }
    SDL_free(all);
    return bl_guest(block);
}

g32 x_SDL_GetBasePath(void) {
    char path[1024];
    x_GetModuleFileNameA(0, path, sizeof path);
    char *slash = strrchr(path, '\\');
    if (slash) slash[1] = 0;
    return text_in(path);
}
// Beside the program, as `%APPDATA%` may be nowhere that a path leads to.
g32 x_SDL_GetPrefPath(const char *organisation, const char *program) {
    char *own = SDL_GetPrefPath(organisation, program);
    return own ? given(own) : 0;
}
g32 x_SDL_GetClipboardText(void) { return given(SDL_GetClipboardText()); }
g32 x_SDL_GetPrimarySelectionText(void) { return given(SDL_GetPrimarySelectionText()); }
g32 x_SDL_GameControllerMapping(g32 c) { return given(SDL_GameControllerMapping(BACK(c))); }
g32 x_SDL_GameControllerMappingForDeviceIndex(int i) { return given(SDL_GameControllerMappingForDeviceIndex(i)); }
g32 x_SDL_GameControllerMappingForIndex(int i) { return given(SDL_GameControllerMappingForIndex(i)); }
static SDL_JoystickGUID guid(uint32_t a, uint32_t b, uint32_t c, uint32_t d) {
    SDL_JoystickGUID g;
    uint32_t w[4] = {a, b, c, d};
    memcpy(&g, w, 16);
    return g;
}
g32 x_SDL_GameControllerMappingForGUID(uint32_t a, uint32_t b, uint32_t c, uint32_t d) {
    return given(SDL_GameControllerMappingForGUID(guid(a, b, c, d)));
}
// A structure returned is written where the first argument says, which is
// returned.
void *x_SDL_JoystickGetGUID(void *to, g32 joystick) {
    SDL_JoystickGUID g = SDL_JoystickGetGUID(BACK(joystick));
    return memcpy(to, &g, 16);
}
void *x_SDL_JoystickGetDeviceGUID(void *to, int index) {
    SDL_JoystickGUID g = SDL_JoystickGetDeviceGUID(index);
    return memcpy(to, &g, 16);
}
void *x_SDL_JoystickGetGUIDFromString(void *to, const char *s) {
    SDL_JoystickGUID g = SDL_JoystickGetGUIDFromString(s);
    return memcpy(to, &g, 16);
}
void x_SDL_JoystickGetGUIDString(uint32_t a, uint32_t b, uint32_t c, uint32_t d, char *to, int room) {
    SDL_JoystickGetGUIDString(guid(a, b, c, d), to, room);
}
void x_SDL_GUIDToString(uint32_t a, uint32_t b, uint32_t c, uint32_t d, char *to, int room) {
    x_SDL_JoystickGetGUIDString(a, b, c, d, to, room);
}
void x_SDL_GetJoystickGUIDInfo(uint32_t a, uint32_t b, uint32_t c, uint32_t d, uint16_t *vendor, uint16_t *product,
                               uint16_t *version, uint16_t *crc) {
    SDL_GetJoystickGUIDInfo(guid(a, b, c, d), vendor, product, version, crc);
}
void *x_SDL_GameControllerGetBindForAxis(void *to, g32 c, int axis) {
    SDL_GameControllerButtonBind b = SDL_GameControllerGetBindForAxis(BACK(c), axis);
    return memcpy(to, &b, 12);
}
void *x_SDL_GameControllerGetBindForButton(void *to, g32 c, int button) {
    SDL_GameControllerButtonBind b = SDL_GameControllerGetBindForButton(BACK(c), button);
    return memcpy(to, &b, 12);
}

// ---- Surfaces ---------------------------------------------------------------

// The program's `SDL_Surface`, followed by the Mac's, whose pixels are the same
// memory of the program's. Its format and palette are copies.
struct surface {
    uint32_t flags; g32 format; int w, h, pitch; g32 pixels, userdata; int locked; g32 list;
    SDL_Rect clip; g32 map; int refcount;
    SDL_Surface *native; bool own;
};
struct palette { int count; g32 colors; uint32_t version; int refcount; SDL_Palette *native; };
struct format {
    uint32_t format; g32 palette; uint8_t bits, bytes, pad[2];
    uint32_t red, green, blue, alpha; uint8_t loss[4], shift[4]; int refcount; g32 next;
    SDL_PixelFormat *native;
};

// One copy of each of SDL's palettes and formats.
static struct copy { const void *native; g32 at; struct copy *next; } *copies;
static g32 copy_of(const void *native) {
    for (struct copy *c = copies; c; c = c->next)
        if (c->native == native) return c->at;
    return 0;
}
static void keep(const void *native, g32 at) {
    struct copy *c = malloc(sizeof *c);
    *c = (struct copy){native, at, copies}, copies = c;
}
static void forget(const void *native) {
    for (struct copy **c = &copies; *c; c = &(*c)->next)
        if ((*c)->native == native) {
            struct copy *gone = *c;
            *c = gone->next, free(gone);
            return;
        }
}
static g32 palette_out(SDL_Palette *p) {
    if (!p) return 0;
    g32 at = copy_of(p);
    struct palette *g = at ? H(at) : guest_calloc(1, sizeof *g);
    if (!at) g->colors = bl_guest(guest_malloc(4 * (p->ncolors ? p->ncolors : 1))), keep(p, at = bl_guest(g));
    g->count = p->ncolors, g->version = p->version, g->refcount = 1, g->native = p;
    memcpy(H(g->colors), p->colors, 4 * p->ncolors);
    return at;
}
// The program may have written the colors itself.
static SDL_Palette *palette_back(g32 at) {
    if (!at) return NULL;
    struct palette *g = H(at);
    if (memcmp(H(g->colors), g->native->colors, 4 * g->count))
        SDL_SetPaletteColors(g->native, H(g->colors), 0, g->count), g->version = g->native->version;
    return g->native;
}
static g32 format_out(SDL_PixelFormat *f) {
    g32 at = copy_of(f);
    struct format *g = at ? H(at) : guest_calloc(1, sizeof *g);
    if (!at) keep(f, at = bl_guest(g));
    g->format = f->format, g->palette = palette_out(f->palette);
    g->bits = f->BitsPerPixel, g->bytes = f->BytesPerPixel;
    g->red = f->Rmask, g->green = f->Gmask, g->blue = f->Bmask, g->alpha = f->Amask;
    memcpy(g->loss, &f->Rloss, 4), memcpy(g->shift, &f->Rshift, 4);
    g->refcount = f->refcount, g->native = f;
    return at;
}
static SDL_PixelFormat *format_back(g32 at) {
    if (!at) return NULL;
    struct format *g = H(at);
    palette_back(g->palette);
    return g->native;
}
static void surface_changed(struct surface *g) {
    SDL_Surface *s = g->native;
    g->flags = s->flags, g->w = s->w, g->h = s->h, g->pitch = s->pitch, g->clip = s->clip_rect;
    g->format = format_out(s->format);
}
// Give the program a surface of SDL's, moving its pixels where it can reach.
static g32 surface_out(SDL_Surface *s) {
    if (!s) return 0;
    bool own = false;
    if (s->pixels && !inside(s->pixels)) {
        size_t n = (size_t)s->pitch * s->h;
        void *pixels = guest_malloc(n ? n : 1);
        memcpy(pixels, s->pixels, n);
        if (!(s->flags & SDL_PREALLOC)) {
            if (s->flags & SDL_SIMD_ALIGNED) SDL_SIMDFree(s->pixels);
            else SDL_free(s->pixels);
        }
        s->flags = (s->flags & ~SDL_SIMD_ALIGNED) | SDL_PREALLOC;
        s->pixels = pixels, own = true;
    }
    struct surface *g = guest_calloc(1, sizeof *g);
    g->native = s, g->own = own, g->refcount = 1, g->pixels = s->pixels ? bl_guest(s->pixels) : 0;
    s->userdata = (void *)(uintptr_t)bl_guest(g);
    surface_changed(g);
    return bl_guest(g);
}
static SDL_Surface *surface_back(g32 at) {
    if (!at) return NULL;
    struct surface *g = H(at);
    palette_back(((struct format *)H(g->format))->palette);
    return g->native;
}
#define S(at) surface_back(at)

g32 x_SDL_AllocPalette(int n) { return palette_out(SDL_AllocPalette(n)); }
void x_SDL_FreePalette(g32 at) {
    if (!at) return;
    struct palette *g = H(at);
    forget(g->native), SDL_FreePalette(g->native);
    guest_free(H(g->colors)), guest_free(g);
}
int x_SDL_SetPaletteColors(g32 at, const SDL_Color *colors, int first, int count) {
    if (!at) return -1;
    int r = SDL_SetPaletteColors(palette_back(at), colors, first, count);
    palette_out(((struct palette *)H(at))->native);
    return r;
}
g32 x_SDL_AllocFormat(uint32_t f) {
    SDL_PixelFormat *n = SDL_AllocFormat(f);
    return n ? format_out(n) : 0;
}
void x_SDL_FreeFormat(g32 at) {
    // It may be a surface's too, so the copy stays.
    if (at) SDL_FreeFormat(((struct format *)H(at))->native);
}
int x_SDL_SetPixelFormatPalette(g32 at, g32 palette) {
    if (!at) return -1;
    int r = SDL_SetPixelFormatPalette(((struct format *)H(at))->native, palette_back(palette));
    format_out(((struct format *)H(at))->native);
    return r;
}
int x_SDL_MapRGB(g32 f, uint8_t r, uint8_t g, uint8_t b) { return SDL_MapRGB(format_back(f), r, g, b); }
int x_SDL_MapRGBA(g32 f, uint8_t r, uint8_t g, uint8_t b, uint8_t a) { return SDL_MapRGBA(format_back(f), r, g, b, a); }
void x_SDL_GetRGB(uint32_t pixel, g32 f, uint8_t *r, uint8_t *g, uint8_t *b) { SDL_GetRGB(pixel, format_back(f), r, g, b); }
void x_SDL_GetRGBA(uint32_t pixel, g32 f, uint8_t *r, uint8_t *g, uint8_t *b, uint8_t *a) {
    SDL_GetRGBA(pixel, format_back(f), r, g, b, a);
}
g32 x_SDL_CreateRGBSurface(uint32_t flags, int w, int h, int depth, uint32_t r, uint32_t g, uint32_t b, uint32_t a) {
    return surface_out(SDL_CreateRGBSurface(flags, w, h, depth, r, g, b, a));
}
g32 x_SDL_CreateRGBSurfaceFrom(void *pixels, int w, int h, int depth, int pitch, uint32_t r, uint32_t g, uint32_t b, uint32_t a) {
    return surface_out(SDL_CreateRGBSurfaceFrom(pixels, w, h, depth, pitch, r, g, b, a));
}
g32 x_SDL_CreateRGBSurfaceWithFormat(uint32_t flags, int w, int h, int depth, uint32_t format) {
    return surface_out(SDL_CreateRGBSurfaceWithFormat(flags, w, h, depth, format));
}
g32 x_SDL_CreateRGBSurfaceWithFormatFrom(void *pixels, int w, int h, int depth, int pitch, uint32_t format) {
    return surface_out(SDL_CreateRGBSurfaceWithFormatFrom(pixels, w, h, depth, pitch, format));
}
void x_SDL_FreeSurface(g32 at) {
    if (!at) return;
    struct surface *g = H(at);
    // Those of windows stay theirs.
    if (g->refcount < 0 || --g->refcount > 0) return;
    void *pixels = g->own ? g->native->pixels : NULL;
    SDL_FreeSurface(g->native);
    if (pixels) guest_free(pixels);
    guest_free(g);
}
int x_SDL_SetSurfacePalette(g32 s, g32 p) {
    if (!s) return -1;
    int r = SDL_SetSurfacePalette(((struct surface *)H(s))->native, palette_back(p));
    surface_changed(H(s));
    return r;
}
static int after(g32 s, int r) {
    if (s) surface_changed(H(s));
    return r;
}
int x_SDL_SetColorKey(g32 s, int flag, uint32_t key) { return after(s, SDL_SetColorKey(S(s), flag, key)); }
int x_SDL_GetColorKey(g32 s, uint32_t *key) { return SDL_GetColorKey(S(s), key); }
int x_SDL_HasColorKey(g32 s) { return SDL_HasColorKey(S(s)); }
int x_SDL_SetSurfaceColorMod(g32 s, uint8_t r, uint8_t g, uint8_t b) { return after(s, SDL_SetSurfaceColorMod(S(s), r, g, b)); }
int x_SDL_GetSurfaceColorMod(g32 s, uint8_t *r, uint8_t *g, uint8_t *b) { return SDL_GetSurfaceColorMod(S(s), r, g, b); }
int x_SDL_SetSurfaceAlphaMod(g32 s, uint8_t a) { return after(s, SDL_SetSurfaceAlphaMod(S(s), a)); }
int x_SDL_GetSurfaceAlphaMod(g32 s, uint8_t *a) { return SDL_GetSurfaceAlphaMod(S(s), a); }
int x_SDL_SetSurfaceBlendMode(g32 s, int mode) { return after(s, SDL_SetSurfaceBlendMode(S(s), mode)); }
int x_SDL_GetSurfaceBlendMode(g32 s, SDL_BlendMode *mode) { return SDL_GetSurfaceBlendMode(S(s), mode); }
int x_SDL_SetClipRect(g32 s, const SDL_Rect *rect) { return after(s, SDL_SetClipRect(S(s), rect)); }
void x_SDL_GetClipRect(g32 s, SDL_Rect *rect) { SDL_GetClipRect(S(s), rect); }
int x_SDL_FillRect(g32 s, const SDL_Rect *rect, uint32_t color) { return SDL_FillRect(S(s), rect, color); }
int x_SDL_FillRects(g32 s, const SDL_Rect *rects, int n, uint32_t color) { return SDL_FillRects(S(s), rects, n, color); }
int x_SDL_UpperBlit(g32 s, const SDL_Rect *a, g32 d, SDL_Rect *b) { return SDL_UpperBlit(S(s), a, S(d), b); }
int x_SDL_LowerBlit(g32 s, SDL_Rect *a, g32 d, SDL_Rect *b) { return SDL_LowerBlit(S(s), a, S(d), b); }
int x_SDL_UpperBlitScaled(g32 s, const SDL_Rect *a, g32 d, SDL_Rect *b) { return SDL_UpperBlitScaled(S(s), a, S(d), b); }
int x_SDL_LowerBlitScaled(g32 s, SDL_Rect *a, g32 d, SDL_Rect *b) { return SDL_LowerBlitScaled(S(s), a, S(d), b); }
int x_SDL_SoftStretch(g32 s, const SDL_Rect *a, g32 d, const SDL_Rect *b) { return SDL_SoftStretch(S(s), a, S(d), b); }
int x_SDL_SoftStretchLinear(g32 s, const SDL_Rect *a, g32 d, const SDL_Rect *b) {
    return SDL_SoftStretchLinear(S(s), a, S(d), b);
}
g32 x_SDL_ConvertSurface(g32 s, g32 f, uint32_t flags) { return surface_out(SDL_ConvertSurface(S(s), format_back(f), flags)); }
g32 x_SDL_ConvertSurfaceFormat(g32 s, uint32_t f, uint32_t flags) {
    return surface_out(SDL_ConvertSurfaceFormat(S(s), f, flags));
}
g32 x_SDL_DuplicateSurface(g32 s) { return surface_out(SDL_DuplicateSurface(S(s))); }

// ---- Streams ----------------------------------------------------------------

// The program's `SDL_RWops`: five functions of its own or ours, and for ours the
// Mac's behind it. SDL reaches any of them through one that calls the program's.
struct stream { g32 size, seek, read, write, close; uint32_t type; uint32_t hidden[5]; SDL_RWops *native; };

static g32 stream_out(SDL_RWops *rw) {
    if (!rw) return 0;
    struct stream *g = guest_calloc(1, sizeof *g);
    g->size = bl_named("binlift_rw_size"), g->seek = bl_named("binlift_rw_seek");
    g->read = bl_named("binlift_rw_read"), g->write = bl_named("binlift_rw_write");
    g->close = bl_named("binlift_rw_close"), g->native = rw;
    return bl_guest(g);
}
int64_t x_binlift_rw_size(struct stream *g) { return SDL_RWsize(g->native); }
int64_t x_binlift_rw_seek(struct stream *g, int64_t offset, int whence) { return SDL_RWseek(g->native, offset, whence); }
int x_binlift_rw_read(struct stream *g, void *to, uint32_t size, uint32_t n) { return (int)SDL_RWread(g->native, to, size, n); }
int x_binlift_rw_write(struct stream *g, const void *from, uint32_t size, uint32_t n) {
    return (int)SDL_RWwrite(g->native, from, size, n);
}
int x_binlift_rw_close(struct stream *g) {
    int r = SDL_RWclose(g->native);
    guest_free(g);
    return r;
}
g32 x_SDL_AllocRW(void) { return bl_guest(guest_calloc(1, sizeof(struct stream))); }
g32 x_SDL_RWFromMem(void *at, int size) { return stream_out(SDL_RWFromMem(at, size)); }
g32 x_SDL_RWFromFile(const char *path, const char *mode) { return stream_out(SDL_RWFromFile(path, mode)); }

#define G(at) ((struct stream *)H(at))
int64_t x_SDL_RWsize(g32 at) { return at ? (int32_t)call(G(at)->size, at, 0, 0, 0) : -1; }
int64_t x_SDL_RWseek(g32 at, int64_t offset, int whence) {
    return at ? (int32_t)call(G(at)->seek, at, (uint32_t)offset, (uint32_t)(offset >> 32), whence) : -1;
}
int64_t x_SDL_RWtell(g32 at) { return x_SDL_RWseek(at, 0, RW_SEEK_CUR); }
int x_SDL_RWread(g32 at, g32 to, uint32_t size, uint32_t n) { return at ? (int)call(G(at)->read, at, to, size, n) : 0; }
int x_SDL_RWwrite(g32 at, g32 from, uint32_t size, uint32_t n) { return at ? (int)call(G(at)->write, at, from, size, n) : 0; }
int x_SDL_RWclose(g32 at) { return at ? (int)call(G(at)->close, at, 0, 0, 0) : 0; }

// Numbers, through memory of the program's.
static uint64_t read_number(g32 at, int n) {
    uint64_t *to = guest_calloc(1, 8);
    x_SDL_RWread(at, bl_guest(to), n, 1);
    uint64_t v = *to;
    guest_free(to);
    return v;
}
static int write_number(g32 at, uint64_t v, int n) {
    uint64_t *from = guest_malloc(8);
    *from = v;
    int r = x_SDL_RWwrite(at, bl_guest(from), n, 1);
    guest_free(from);
    return r;
}
uint8_t x_SDL_ReadU8(g32 at) { return read_number(at, 1); }
uint16_t x_SDL_ReadLE16(g32 at) { return read_number(at, 2); }
uint16_t x_SDL_ReadBE16(g32 at) { return __builtin_bswap16(read_number(at, 2)); }
int x_SDL_ReadLE32(g32 at) { return read_number(at, 4); }
int x_SDL_ReadBE32(g32 at) { return __builtin_bswap32(read_number(at, 4)); }
int64_t x_SDL_ReadLE64(g32 at) { return read_number(at, 8); }
int64_t x_SDL_ReadBE64(g32 at) { return __builtin_bswap64(read_number(at, 8)); }
int x_SDL_WriteU8(g32 at, uint8_t v) { return write_number(at, v, 1); }
int x_SDL_WriteLE16(g32 at, uint16_t v) { return write_number(at, v, 2); }
int x_SDL_WriteBE16(g32 at, uint16_t v) { return write_number(at, __builtin_bswap16(v), 2); }
int x_SDL_WriteLE32(g32 at, uint32_t v) { return write_number(at, v, 4); }
int x_SDL_WriteBE32(g32 at, uint32_t v) { return write_number(at, __builtin_bswap32(v), 4); }
int x_SDL_WriteLE64(g32 at, int64_t v) { return write_number(at, v, 8); }
int x_SDL_WriteBE64(g32 at, int64_t v) { return write_number(at, __builtin_bswap64(v), 8); }

// The Mac's view of a stream of the program's.
#define GUEST(rw) ((g32)(uintptr_t)(rw)->hidden.unknown.data1)
static Sint64 SDLCALL proxy_size(SDL_RWops *rw) { return x_SDL_RWsize(GUEST(rw)); }
static Sint64 SDLCALL proxy_seek(SDL_RWops *rw, Sint64 offset, int whence) { return x_SDL_RWseek(GUEST(rw), offset, whence); }
static size_t SDLCALL proxy_read(SDL_RWops *rw, void *to, size_t size, size_t n) {
    void *at = guest_malloc(size * n ? size * n : 1);
    size_t r = x_SDL_RWread(GUEST(rw), bl_guest(at), size, n);
    memcpy(to, at, size * r);
    guest_free(at);
    return r;
}
static size_t SDLCALL proxy_write(SDL_RWops *rw, const void *from, size_t size, size_t n) {
    g32 at = copy_in(from, size * n);
    size_t r = x_SDL_RWwrite(GUEST(rw), at, size, n);
    guest_free(H(at));
    return r;
}
static int SDLCALL proxy_close(SDL_RWops *rw) {
    int r = x_SDL_RWclose(GUEST(rw));
    SDL_FreeRW(rw);
    return r;
}
static int SDLCALL proxy_keep(SDL_RWops *rw) {
    SDL_FreeRW(rw);
    return 0;
}
static SDL_RWops *proxy(g32 at, int closes) {
    if (!at) return NULL;
    SDL_RWops *rw = SDL_AllocRW();
    rw->size = proxy_size, rw->seek = proxy_seek, rw->read = proxy_read, rw->write = proxy_write;
    rw->close = closes ? proxy_close : proxy_keep;
    rw->type = SDL_RWOPS_UNKNOWN, rw->hidden.unknown.data1 = (void *)(uintptr_t)at;
    return rw;
}
g32 x_SDL_LoadBMP_RW(g32 rw, int closes) {
    SDL_RWops *p = proxy(rw, closes);
    SDL_Surface *s = p ? SDL_LoadBMP_RW(p, 0) : NULL;
    if (p) SDL_RWclose(p);
    return surface_out(s);
}
int x_SDL_SaveBMP_RW(g32 s, g32 rw, int closes) {
    SDL_RWops *p = proxy(rw, closes);
    if (!p) return -1;
    int r = SDL_SaveBMP_RW(S(s), p, 0);
    SDL_RWclose(p);
    return r;
}
int x_SDL_GameControllerAddMappingsFromRW(g32 rw, int closes) {
    SDL_RWops *p = proxy(rw, closes);
    if (!p) return -1;
    int r = SDL_GameControllerAddMappingsFromRW(p, 0);
    SDL_RWclose(p);
    return r;
}
g32 x_SDL_LoadFile_RW(g32 rw, uint32_t *size, int closes) {
    SDL_RWops *p = proxy(rw, closes);
    if (!p) return 0;
    size_t n = 0;
    void *data = SDL_LoadFile_RW(p, &n, 0);
    SDL_RWclose(p);
    if (size) *size = n;
    if (!data) return 0;
    // With the zero that SDL puts after it.
    g32 at = copy_in(data, n + 1);
    SDL_free(data);
    return at;
}
g32 x_SDL_LoadFile(const char *path, uint32_t *size) {
    return x_SDL_LoadFile_RW(x_SDL_RWFromFile(path, "rb"), size, 1);
}

// ---- Windows, renderers and OpenGL ------------------------------------------

struct mode { uint32_t format; int w, h, refresh; g32 driverdata; };
static void mode_out(const SDL_DisplayMode *m, struct mode *to) { *to = (struct mode){m->format, m->w, m->h, m->refresh_rate, 0}; }
static SDL_DisplayMode mode_in(const struct mode *m) { return (SDL_DisplayMode){m->format, m->w, m->h, m->refresh, NULL}; }
static int moded(int r, const SDL_DisplayMode *m, struct mode *to) {
    if (!r && to) mode_out(m, to);
    return r;
}
int x_SDL_GetDisplayMode(int display, int i, struct mode *to) {
    SDL_DisplayMode m;
    return moded(SDL_GetDisplayMode(display, i, &m), &m, to);
}
int x_SDL_GetDesktopDisplayMode(int display, struct mode *to) {
    SDL_DisplayMode m;
    return moded(SDL_GetDesktopDisplayMode(display, &m), &m, to);
}
int x_SDL_GetCurrentDisplayMode(int display, struct mode *to) {
    SDL_DisplayMode m;
    return moded(SDL_GetCurrentDisplayMode(display, &m), &m, to);
}
void *x_SDL_GetClosestDisplayMode(int display, const struct mode *wanted, struct mode *to) {
    SDL_DisplayMode w = mode_in(wanted), m;
    if (!SDL_GetClosestDisplayMode(display, &w, &m)) return NULL;
    mode_out(&m, to);
    return to;
}
int x_SDL_SetWindowDisplayMode(g32 window, const struct mode *m) {
    SDL_DisplayMode n = m ? mode_in(m) : (SDL_DisplayMode){0};
    return SDL_SetWindowDisplayMode(BACK(window), m ? &n : NULL);
}
int x_SDL_GetWindowDisplayMode(g32 window, struct mode *to) {
    SDL_DisplayMode m;
    return moded(SDL_GetWindowDisplayMode(BACK(window), &m), &m, to);
}
int x_SDL_CreateWindowAndRenderer(int w, int h, uint32_t flags, g32 *window, g32 *renderer) {
    SDL_Window *wn = NULL;
    SDL_Renderer *rn = NULL;
    int r = SDL_CreateWindowAndRenderer(w, h, flags, &wn, &rn);
    *window = HANDLE(wn), *renderer = HANDLE(rn);
    return r;
}
// A window's surface is one of the program's, which is copied to the Mac's.
static struct shown { SDL_Window *window; g32 surface; } shown[8];
static struct shown *shown_of(SDL_Window *w) {
    for (int i = 0; i < 8; i++)
        if (shown[i].window == w) return &shown[i];
    for (int i = 0; i < 8; i++)
        if (!shown[i].window) return shown[i].window = w, &shown[i];
    return NULL;
}
g32 x_SDL_GetWindowSurface(g32 window) {
    SDL_Window *w = BACK(window);
    SDL_Surface *real = w ? SDL_GetWindowSurface(w) : NULL;
    struct shown *s = real ? shown_of(w) : NULL;
    if (!s) return 0;
    if (s->surface) {
        struct surface *g = H(s->surface);
        if (g->w == real->w && g->h == real->h) return s->surface;
        g->refcount = 1, x_SDL_FreeSurface(s->surface);
    }
    s->surface = surface_out(SDL_CreateRGBSurfaceWithFormat(0, real->w, real->h, 0, real->format->format));
    SDL_SetSurfaceBlendMode(S(s->surface), SDL_BLENDMODE_NONE);
    ((struct surface *)H(s->surface))->refcount = -1;
    return s->surface;
}
static int update(g32 window, const SDL_Rect *rects, int n) {
    SDL_Window *w = BACK(window);
    SDL_Surface *real = w ? SDL_GetWindowSurface(w) : NULL;
    struct shown *s = real ? shown_of(w) : NULL;
    if (s && s->surface) SDL_BlitSurface(S(s->surface), NULL, real, NULL);
    return rects ? SDL_UpdateWindowSurfaceRects(w, rects, n) : SDL_UpdateWindowSurface(w);
}
int x_SDL_UpdateWindowSurface(g32 window) { return update(window, NULL, 0); }
int x_SDL_UpdateWindowSurfaceRects(g32 window, const SDL_Rect *rects, int n) { return update(window, rects, n); }
void x_SDL_SetWindowIcon(g32 window, g32 s) { SDL_SetWindowIcon(BACK(window), S(s)); }
g32 x_SDL_CreateColorCursor(g32 s, int x, int y) { return HANDLE(SDL_CreateColorCursor(S(s), x, y)); }

static struct datum { g32 window, value; char name[64]; struct datum *next; } *data;
static struct datum *datum(g32 window, const char *name) {
    for (struct datum *d = data; d; d = d->next)
        if (d->window == window && !strncmp(d->name, name, 63)) return d;
    return NULL;
}
g32 x_SDL_SetWindowData(g32 window, const char *name, g32 value) {
    struct datum *d = datum(window, name);
    if (!d) {
        d = calloc(1, sizeof *d);
        d->window = window, snprintf(d->name, 64, "%s", name), d->next = data, data = d;
    }
    g32 old = d->value;
    d->value = value;
    return old;
}
g32 x_SDL_GetWindowData(g32 window, const char *name) {
    struct datum *d = datum(window, name);
    return d ? d->value : 0;
}
void *x_SDL_GetWindowMouseRect(g32 window) {
    static SDL_Rect *to;
    const SDL_Rect *r = SDL_GetWindowMouseRect(BACK(window));
    if (!r) return NULL;
    if (!to) to = guest_malloc(sizeof *to);
    *to = *r;
    return to;
}
struct button { uint32_t flags; int id; g32 text; };
struct box { uint32_t flags; g32 window, title, message; int count; g32 buttons, colors; };
int x_SDL_ShowMessageBox(const struct box *b, int *chosen) {
    SDL_MessageBoxButtonData buttons[16];
    const struct button *from = H(b->buttons);
    int n = b->count < 16 ? b->count : 16;
    for (int i = 0; i < n; i++) buttons[i] = (SDL_MessageBoxButtonData){from[i].flags, from[i].id, H(from[i].text)};
    SDL_MessageBoxData d = {b->flags, BACK(b->window), H(b->title), H(b->message), n, buttons, NULL};
    return SDL_ShowMessageBox(&d, chosen);
}
g32 x_SDL_GL_CreateContext(g32 window) { return HANDLE(SDL_GL_CreateContext(BACK(window))); }
int x_SDL_GL_MakeCurrent(g32 window, g32 context) { return SDL_GL_MakeCurrent(BACK(window), BACK(context)); }
void x_SDL_GL_DeleteContext(g32 context) { if (BACK(context)) SDL_GL_DeleteContext(BACK(context)); }
g32 x_SDL_GL_GetCurrentContext(void) { return HANDLE(SDL_GL_GetCurrentContext()); }
// The program's OpenGL functions are those that Windows's programs get.
g32 x_SDL_GL_GetProcAddress(const char *name) { return x_wglGetProcAddress(name); }

struct renderer_info { g32 name; uint32_t flags, count, formats[16]; int w, h; };
static int info_out(int r, const SDL_RendererInfo *i, struct renderer_info *to) {
    if (r) return r;
    to->name = bl_sdl_text(i->name), to->flags = i->flags, to->count = i->num_texture_formats;
    memcpy(to->formats, i->texture_formats, sizeof to->formats);
    to->w = i->max_texture_width, to->h = i->max_texture_height;
    return 0;
}
int x_SDL_GetRenderDriverInfo(int i, struct renderer_info *to) {
    SDL_RendererInfo info;
    return info_out(SDL_GetRenderDriverInfo(i, &info), &info, to);
}
int x_SDL_GetRendererInfo(g32 renderer, struct renderer_info *to) {
    SDL_RendererInfo info;
    return info_out(SDL_GetRendererInfo(BACK(renderer), &info), &info, to);
}
g32 x_SDL_CreateSoftwareRenderer(g32 s) { return HANDLE(SDL_CreateSoftwareRenderer(S(s))); }
g32 x_SDL_CreateTextureFromSurface(g32 renderer, g32 s) { return HANDLE(SDL_CreateTextureFromSurface(BACK(renderer), S(s))); }

// A locked texture is a copy in the program's memory, written back when it is
// unlocked.
static struct locked { SDL_Texture *texture; void *real, *copy; size_t size; g32 surface; } locked[16];
int x_SDL_LockTexture(g32 texture, const SDL_Rect *rect, g32 *pixels, int *pitch) {
    SDL_Texture *t = BACK(texture);
    uint32_t format = 0;
    int w = 0, h = 0, p = 0;
    void *real;
    if (SDL_QueryTexture(t, &format, NULL, &w, &h)) return -1;
    struct locked *l = NULL;
    for (int i = 0; i < 16 && !l; i++)
        if (!locked[i].texture) l = &locked[i];
    if (!l || SDL_LockTexture(t, rect, &real, &p)) return -1;
    if (rect) h = rect->h;
    // Planes of color follow the lightness.
    bool planar = format == SDL_PIXELFORMAT_YV12 || format == SDL_PIXELFORMAT_IYUV || format == SDL_PIXELFORMAT_NV12 ||
                  format == SDL_PIXELFORMAT_NV21;
    l->texture = t, l->real = real, l->surface = 0;
    l->size = (size_t)p * (planar ? h + (h + 1) / 2 : h);
    // The last row of a part may be shorter than the pitch.
    if (rect) l->size -= (size_t)p - (size_t)rect->w * SDL_BYTESPERPIXEL(format);
    l->copy = guest_calloc(1, (size_t)p * h * 2);
    *pixels = bl_guest(l->copy), *pitch = p;
    return 0;
}
void x_SDL_UnlockTexture(g32 texture) {
    SDL_Texture *t = BACK(texture);
    for (int i = 0; i < 16; i++)
        if (t && locked[i].texture == t) {
            if (locked[i].surface) x_SDL_FreeSurface(locked[i].surface);
            memcpy(locked[i].real, locked[i].copy, locked[i].size);
            guest_free(locked[i].copy);
            locked[i].texture = NULL;
        }
    SDL_UnlockTexture(t);
}
int x_SDL_LockTextureToSurface(g32 texture, const SDL_Rect *rect, g32 *surface) {
    g32 pixels;
    int pitch, w, h;
    uint32_t format;
    if (x_SDL_LockTexture(texture, rect, &pixels, &pitch)) return -1;
    SDL_QueryTexture(BACK(texture), &format, NULL, &w, &h);
    *surface = surface_out(SDL_CreateRGBSurfaceWithFormatFrom(H(pixels), rect ? rect->w : w, rect ? rect->h : h, 0, pitch, format));
    for (int i = 0; i < 16; i++)
        if (locked[i].texture == BACK(texture)) locked[i].surface = *surface;
    return 0;
}
int x_SDL_SetTextureUserData(g32 texture, g32 value) {
    return SDL_SetTextureUserData(BACK(texture), (void *)(uintptr_t)value);
}
g32 x_SDL_GetTextureUserData(g32 texture) { return (g32)(uintptr_t)SDL_GetTextureUserData(BACK(texture)); }

// ---- Sound ------------------------------------------------------------------

struct spec { int freq; uint16_t format; uint8_t channels, silence; uint16_t samples, padding; uint32_t size; g32 callback, userdata; };
struct source { g32 callback, userdata; uint8_t *copy; int size; SDL_AudioDeviceID device; };
static struct source sources[16];
static void spec_out(const SDL_AudioSpec *s, struct spec *to, g32 callback, g32 userdata) {
    *to = (struct spec){s->freq, s->format, s->channels, s->silence, s->samples, 0, s->size, callback, userdata};
}
static void SDLCALL play(void *user, Uint8 *stream, int length) {
    struct source *s = user;
    if (s->size < length) {
        if (s->copy) guest_free(s->copy);
        s->copy = guest_malloc(length), s->size = length;
    }
    memcpy(s->copy, stream, length);
    call(s->callback, s->userdata, bl_guest(s->copy), length, 0);
    memcpy(stream, s->copy, length);
}
// `old` is the form of `SDL_OpenAudio`, whose device is number 1.
static int open_audio(const char *name, int capture, const struct spec *wanted, struct spec *got, int changes, bool old) {
    SDL_AudioSpec w = {0}, have;
    w.freq = wanted->freq, w.format = wanted->format, w.channels = wanted->channels, w.samples = wanted->samples;
    struct source *s = NULL;
    for (int i = 0; i < 16 && !s; i++)
        if (!sources[i].device) s = &sources[i];
    if (wanted->callback) {
        if (!s) return old ? -1 : 0;
        s->callback = wanted->callback, s->userdata = wanted->userdata;
        w.callback = play, w.userdata = s;
    }
    int r = old ? SDL_OpenAudio(&w, got ? &have : NULL) : (int)SDL_OpenAudioDevice(name, capture, &w, &have, changes);
    if (old ? r : !r) return r;
    if (wanted->callback) s->device = old ? 1 : r;
    if (got) spec_out(&have, got, wanted->callback, wanted->userdata);
    return r;
}
int x_SDL_OpenAudio(struct spec *wanted, struct spec *got) {
    int r = open_audio(NULL, 0, wanted, got, 0, true);
    if (!r && !got) {
        // It fills these in where the program asked.
        int bytes = SDL_AUDIO_BITSIZE(wanted->format) / 8;
        wanted->size = wanted->samples * bytes * wanted->channels;
        wanted->silence = wanted->format == AUDIO_U8 ? 0x80 : 0;
    }
    return r;
}
int x_SDL_OpenAudioDevice(const char *name, int capture, const struct spec *wanted, struct spec *got, int changes) {
    return open_audio(name, capture, wanted, got, changes, false);
}
static void closed(SDL_AudioDeviceID device) {
    for (int i = 0; i < 16; i++)
        if (sources[i].device == device) sources[i].device = 0;
}
void x_SDL_CloseAudio(void) { SDL_CloseAudio(), closed(1); }
void x_SDL_CloseAudioDevice(int device) { SDL_CloseAudioDevice(device), closed(device); }
void x_SDL_PauseAudio(int pause) { SDL_PauseAudio(pause); }
void x_SDL_PauseAudioDevice(int device, int pause) { SDL_PauseAudioDevice(device, pause); }
// Given up while waiting for the sound's thread, which may want the program.
void x_SDL_LockAudio(void) { SDL_LockAudio(); }
void x_SDL_LockAudioDevice(int device) { SDL_LockAudioDevice(device); }
int x_SDL_GetAudioDeviceSpec(int i, int capture, struct spec *to) {
    SDL_AudioSpec s = {0};
    int r = SDL_GetAudioDeviceSpec(i, capture, &s);
    if (!r) spec_out(&s, to, 0, 0);
    return r;
}
int x_SDL_GetDefaultAudioInfo(g32 *name, struct spec *to, int capture) {
    SDL_AudioSpec s = {0};
    char *n = NULL;
    int r = SDL_GetDefaultAudioInfo(name ? &n : NULL, &s, capture);
    if (!r) {
        if (name) *name = given(n);
        spec_out(&s, to, 0, 0);
    }
    return r;
}

// The program's `SDL_AudioCVT` is packed; the filters are kept as the two forms
// of the sound, for `SDL_ConvertAudio` to build again.
struct __attribute__((packed)) convert {
    int needed; uint16_t from, to; double ratio; g32 buf; int len, len_cvt, len_mult; double len_ratio;
    g32 filters[10]; int filter_index;
};
int x_SDL_BuildAudioCVT(struct convert *c, uint16_t from, uint8_t from_channels, int from_rate, uint16_t to,
                        uint8_t to_channels, int to_rate) {
    SDL_AudioCVT n;
    int r = SDL_BuildAudioCVT(&n, from, from_channels, from_rate, to, to_channels, to_rate);
    if (r < 0) return r;
    memset(c, 0, sizeof *c);
    c->needed = n.needed, c->from = from, c->to = to, c->ratio = n.rate_incr;
    c->len_mult = n.len_mult, c->len_ratio = n.len_ratio;
    c->filters[0] = from_channels, c->filters[1] = from_rate, c->filters[2] = to_channels, c->filters[3] = to_rate;
    return r;
}
int x_SDL_ConvertAudio(struct convert *c) {
    SDL_AudioCVT n;
    if (SDL_BuildAudioCVT(&n, c->from, c->filters[0], c->filters[1], c->to, c->filters[2], c->filters[3]) < 0) return -1;
    n.len = c->len;
    n.buf = SDL_malloc((size_t)c->len * n.len_mult);
    memcpy(n.buf, H(c->buf), c->len);
    int r = SDL_ConvertAudio(&n);
    c->len_cvt = n.needed ? n.len_cvt : c->len;
    memcpy(H(c->buf), n.buf, c->len_cvt);
    SDL_free(n.buf);
    return r;
}
g32 x_SDL_LoadWAV_RW(g32 rw, int closes, struct spec *to, g32 *buffer, uint32_t *length) {
    SDL_RWops *p = proxy(rw, closes);
    if (!p) return 0;
    SDL_AudioSpec s;
    Uint8 *data = NULL;
    Uint32 n = 0;
    SDL_AudioSpec *r = SDL_LoadWAV_RW(p, 0, &s, &data, &n);
    SDL_RWclose(p);
    if (!r) return 0;
    spec_out(&s, to, 0, 0);
    *buffer = copy_in(data, n), *length = n;
    SDL_FreeWAV(data);
    return bl_guest(to);
}
