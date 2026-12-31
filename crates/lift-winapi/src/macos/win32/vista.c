// What programs of Windows Vista and 7 ask for: much that does nothing here,
// the members of msvcrt's exceptions, and the games' own checks.
//
//= i32 ModifyMenuW(i64, i32, i32, i64, ptr) => 1
//= i32 SetMenuInfo(i64, ptr) => 1
//= void NotifyWinEvent(i32, i64, i32, i32) => 0
//= i32 GetRawInputData(i64, i32, ptr, ptr, i32) => -1
//= i32 RegisterRawInputDevices(ptr, i32, i32) => 1
//= i32 EnumChildWindows(i64, ptr, i64) => 1
//= i32 SetClassLongW(i64, i32, i32) => 0
//= i32 DelayLoadFailureHook(ptr, ptr) => 0
//= void DebugBreak() => 0
//= i32 GlobalDeleteAtom(i32) => 0
//= i32 RegisterApplicationRestart(ptr, i32) => 0
//= i32 GetCharacterPlacementA(i64, ptr, i32, i32, ptr, i32) => 0
//= i32 WinSqmAddToStream(i32, i32, i32, ptr) => 0
//= i32 WinSqmIncrementDWORD(i32, i32, i32) => 0
//= i32 SHSetLocalizedName(ptr, ptr, i32) => 0
//= i32 AccessibleChildren(ptr, i32, i32, ptr, ptr) => 1
//= i32 CreateStdAccessibleProxyW(i64, ptr, i32, ptr, ptr) => -2147467259
//= i32 LresultFromObject(ptr, i64, ptr) => 0
//= i32 AccessibleObjectFromWindow(i64, i32, ptr, ptr) => -2147467259
//= i32 XInputGetState(i32, ptr) => 1167
//= i32 WTSRegisterSessionNotification(i64, i32) => 1
//= i32 WTSUnRegisterSessionNotification(i64) => 1
//= i32 GlobalAddAtomW(wstr) = x_RegisterWindowMessageA
//= i32 GetProcessDefaultLayout(ptr)
//= i32 EnumDisplayMonitors(i64, ptr, i32, i32)
//= i32 SHGetFolderPathEx(ptr, i32, i64, ptr, i32)
//= i32 GetUserNameExW(i32, ptr, ptr)
//= ptr ??0exception@@QAE@XZ(cpu) = x_exception_new
//= ptr ??0exception@@QAE@ABV0@@Z(cpu, ptr) = x_exception_copy
//= void ??1exception@@UAE@XZ|??1type_info@@UAE@XZ(cpu) = x_exception_drop
//= ptr ?what@exception@@UBEPBDXZ(cpu) = x_exception_what
//= i32 SLGetWindowsInformationDWORD(wstr, ptr)

#include "guest.h"
#include <stdint.h>
#include <string.h>

#define ECX(cpu) (*(uint32_t *)((char *)(cpu) + ${rcx}))

extern _Thread_local void *bl_cpu __asm("_bl.cpu");
extern uint64_t bl_callback(void *cpu, uint64_t f, uint64_t a, uint64_t b, uint64_t c, uint64_t d) __asm("_bl.callback");
extern int w_GetSystemMetrics(int);
extern int w_SHGetFolderPathW(uint64_t, int, uint64_t, int, uint16_t *);
extern int w_GetUserNameW(uint16_t *, uint32_t *);

int x_GetProcessDefaultLayout(uint32_t *to) {
    if (to) *to = 0;
    return 1;
}
// The one screen there is to a program.
int x_EnumDisplayMonitors(uint64_t dc, const void *clip, uint32_t callback, uint32_t data) {
    int32_t *at = guest_malloc(16);
    at[0] = at[1] = 0, at[2] = w_GetSystemMetrics(0), at[3] = w_GetSystemMetrics(1);
    bl_callback(bl_cpu, callback, 1, 0, bl_guest(at), data);
    guest_free(at);
    return 1;
}
// The user's own folder, whichever folder is asked for.
int x_SHGetFolderPathEx(const void *which, uint32_t flags, uint64_t token, uint16_t *to, uint32_t room) {
    uint16_t path[260] = {0};
    w_SHGetFolderPathW(0, 0x28, 0, 0, path);
    uint32_t n = 0;
    while (n + 1 < room && path[n]) to[n] = path[n], n++;
    if (room) to[n] = 0;
    return 0;
}
int x_GetUserNameExW(uint32_t format, uint16_t *to, uint32_t *size) {
    int r = w_GetUserNameW(to, size);
    // Without the zero that ends it.
    if (r && *size) --*size;
    return r;
}

// These take the object in ECX: its table, what it says, and whether it owns that.
void *x_exception_new(void *cpu) {
    uint32_t *at = H(ECX(cpu));
    at[1] = at[2] = 0;
    return at;
}
void *x_exception_copy(void *cpu, const uint32_t *from) {
    uint32_t *at = H(ECX(cpu));
    at[1] = from[1], at[2] = 0;
    return at;
}
void x_exception_drop(void *cpu) {}
void *x_exception_what(void *cpu) { return H(((const uint32_t *)H(ECX(cpu)))[1]); }

// What the edition of Windows has turned on, which the games of Windows 7 ask of
// before they start: here everything.
int x_SLGetWindowsInformationDWORD(const char *name, uint32_t *to) {
    if (to) *to = 1;
    return 0;
}

// ---- The Games Explorer -------------------------------------------------------

//= i32 IGameExplorer_QueryInterface(i32, ptr, ptr)
//= i32 IGameExplorer_AddRef|IGameExplorer_Release(i32) => 1
//= i32 IGameExplorer_AddGame(i32, ptr, ptr, i32, ptr) => 0
//= i32 IGameExplorer_RemoveGame(i32, i32, i32, i32, i32) => 0
//= i32 IGameExplorer_UpdateGame(i32, i32, i32, i32, i32) => 0
//= i32 IGameExplorer_VerifyAccess(i32, ptr, ptr)
extern uint32_t bl_named(const char *name) __asm("_bl32.named");

int x_IGameExplorer_QueryInterface(uint32_t object, const void *interface, uint32_t *to) {
    if (to) *to = object;
    return 0;
}
// No parental controls are set, so every game may be played.
int x_IGameExplorer_VerifyAccess(uint32_t object, const void *game, uint32_t *to) {
    if (to) *to = 1;
    return 0;
}
int bl_games_instance(uint32_t *to) {
    static uint32_t object;
    if (!object) {
        static const char *const methods[] = {"IGameExplorer_QueryInterface", "IGameExplorer_AddRef", "IGameExplorer_Release",
            "IGameExplorer_AddGame", "IGameExplorer_RemoveGame", "IGameExplorer_UpdateGame", "IGameExplorer_VerifyAccess"};
        uint32_t *table = guest_malloc(sizeof methods), *made = guest_malloc(4);
        for (int i = 0; i < 7; i++) table[i] = bl_named(methods[i]);
        *made = bl_guest(table);
        object = bl_guest(made);
    }
    *to = object;
    return 0;
}
