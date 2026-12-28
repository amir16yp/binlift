// Starting other programs and asking about processes and modules, and a few
// questions about the system.
#include <mach-o/dyld.h>
#include <spawn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <unistd.h>
#include "guest.h"

extern int x_GetLocaleInfoA(uint32_t, uint32_t, char *, int);
extern void bl_error(int) __asm("_bl.error");
extern char *bl_path(const char *) __asm("_bl.path");
extern char *bl_narrow(const uint16_t *) __asm("_bl.narrow");
extern uint64_t bl_callback(void *, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t) __asm("_bl.callback");
extern _Thread_local void *bl_cpu __asm("_bl.cpu");
extern int bl_process_handle(uint32_t), bl_process_of(uint32_t);
extern int x_GetCurrentProcessId(void);
extern char **environ;

// ---- Starting programs ---------------------------------------------------------

// A program of Windows runs here as what binlift builds of it, which is a
// program of macOS with its name less the extension. One that asks for itself
// gets this program again.
static bool native(const char *path) {
    uint32_t magic = 0;
    FILE *f = fopen(path, "rb");
    if (!f) return false;
    size_t n = fread(&magic, 4, 1, f);
    fclose(f);
    return n == 1 && (magic == 0xfeedfacf || magic == 0xbebafeca) && !access(path, X_OK);
}
static bool program_for(const char *windows, char *to, size_t room) {
    char *path = bl_path(windows);
    size_t n = strlen(path);
    snprintf(to, room, "%s", path);
    guest_free(path);
    if (n > 4 && !strcasecmp(to + n - 4, ".exe")) to[n - 4] = 0;
    if (native(to)) return true;
    // Itself: the program's own name, whatever the built one is called.
    extern char **bl_argv;
    const char *own = bl_argv[0] + strlen(bl_argv[0]), *asked = windows + strlen(windows);
    while (own > bl_argv[0] && own[-1] != '\\' && own[-1] != '/') own--;
    while (asked > windows && asked[-1] != '\\' && asked[-1] != '/') asked--;
    uint32_t size = room;
    return !strcasecmp(own, asked) && !_NSGetExecutablePath(to, &size);
}
// The next part of a command line, with the quotes taken off.
static const char *word_of(const char *p, char *to, size_t room) {
    size_t n = 0;
    bool quoted = false;
    while (*p == ' ' || *p == '\t') p++;
    for (; *p && (quoted || (*p != ' ' && *p != '\t')); p++) {
        if (*p == '"') quoted = !quoted;
        else if (n + 1 < room) to[n++] = *p;
    }
    to[n] = 0;
    return p;
}
// Returns the process's number, or 0 after saying why it cannot be started.
int bl_start_program(const char *application, const char *line, const char *directory) {
    char name[1024] = "", path[2048];
    const char *rest = line ? line : "";
    if (application) {
        snprintf(name, sizeof name, "%s", application);
        if (line) rest = word_of(line, path, sizeof path);   // its name once more
    } else {
        rest = word_of(rest, name, sizeof name);
        // A path with spaces and no quotes around it.
        const char *end = strcasestr(line ? line : "", ".exe");
        if (line && *line != '"' && end && end + 4 > rest) {
            snprintf(name, sizeof name, "%.*s", (int)(end + 4 - line), line);
            rest = end + 4;
        }
    }
    if (!program_for(name, path, sizeof path)) {
        fprintf(stderr, "binlift: the program starts %s, which has to be built with binlift beside it first\n", name);
        bl_error(193);
        return 0;
    }
    char *arguments[128], *copy = strdup(rest);
    int count = 0;
    arguments[count++] = path;
    for (const char *p = copy; count < 127;) {
        char one[2048];
        while (*p == ' ' || *p == '\t') p++;
        if (!*p) break;
        p = word_of(p, one, sizeof one);
        arguments[count++] = strdup(one);
    }
    arguments[count] = NULL;
    posix_spawn_file_actions_t actions;
    posix_spawn_file_actions_init(&actions);
    char *folder = directory && *directory ? bl_path(directory) : NULL;
    if (folder) posix_spawn_file_actions_addchdir_np(&actions, folder);
    fflush(NULL);
    pid_t child = 0;
    int failed = posix_spawn(&child, path, &actions, NULL, arguments, environ);
    posix_spawn_file_actions_destroy(&actions);
    guest_free(folder);
    for (int i = 1; i < count; i++) free(arguments[i]);
    free(copy);
    if (failed) {
        bl_error(2);
        return 0;
    }
    return child;
}
static int started(int child, uint32_t *information) {
    if (!child) return 0;
    if (information) {
        information[0] = bl_process_handle(child);
        information[1] = bl_process_handle(child);   // stands for its first thread
        information[2] = information[3] = child;
    }
    return 1;
}
//= i32 CreateProcessA(ptr, ptr, ptr, ptr, i32, i32, ptr, ptr, ptr, ptr)
int x_CreateProcessA(const char *application, const char *line, void *process, void *thread, int inherit, uint32_t flags, void *environment,
                     const char *directory, void *startup, uint32_t *information) {
    return started(bl_start_program(application, line, directory), information);
}
//= i32 CreateProcessW(ptr, ptr, ptr, ptr, i32, i32, ptr, ptr, ptr, ptr)
int x_CreateProcessW(const uint16_t *application, const uint16_t *line, void *process, void *thread, int inherit, uint32_t flags,
                     void *environment, const uint16_t *directory, void *startup, uint32_t *information) {
    char *a = application ? bl_narrow(application) : NULL, *l = line ? bl_narrow(line) : NULL,
         *d = directory ? bl_narrow(directory) : NULL;
    int r = started(bl_start_program(a, l, d), information);
    guest_free(a), guest_free(l), guest_free(d);
    return r;
}

// ---- Processes and modules -----------------------------------------------------

// Only this program and those it started can be seen.
//= i64 OpenProcess(i32, i32, i32)
int64_t x_OpenProcess(uint32_t access, int inherit, uint32_t id) {
    if (id == (uint32_t)x_GetCurrentProcessId()) return -1;
    int h = bl_process_of(id);
    if (!h) bl_error(87);
    return h;
}
struct module { const char *name; uint32_t base, size, entry, at_start; };
extern const struct module modules[] __asm("_bl.modules");
extern const uint64_t module_count __asm("_bl.module_count");
#define SNAPSHOTS 8
static struct { bool used; uint32_t module, process; } snapshots[SNAPSHOTS];
#define SNAPSHOT 0x5e000000
//= i64 CreateToolhelp32Snapshot(i32, i32)
int64_t x_CreateToolhelp32Snapshot(uint32_t what, uint32_t id) {
    for (int i = 0; i < SNAPSHOTS; i++)
        if (!snapshots[i].used) {
            snapshots[i].used = true, snapshots[i].module = snapshots[i].process = 0;
            return SNAPSHOT + i;
        }
    // Programs seldom close them: the oldest is given out again.
    snapshots[0].module = snapshots[0].process = 0;
    return SNAPSHOT;
}
static const char *own_name(void) {
    extern char **bl_argv;
    const char *p = bl_argv[0] + strlen(bl_argv[0]);
    while (p > bl_argv[0] && p[-1] != '\\') p--;
    return p;
}
// MODULEENTRY32: the program first, then the DLLs that came with it.
static int module_entry(int64_t h, uint8_t *to) {
    if ((uint32_t)(h - SNAPSHOT) >= SNAPSHOTS) return 0;
    uint32_t i = snapshots[h - SNAPSHOT].module;
    if (i > module_count) {
        bl_error(18);
        return 0;
    }
    snapshots[h - SNAPSHOT].module++;
    extern char **bl_argv;
    uint32_t base = i ? modules[i - 1].base : 0x400000, size = i ? modules[i - 1].size : 0x1000000;
    uint32_t fields[8] = {548, 1, (uint32_t)x_GetCurrentProcessId(), 1, 1, base, size, base};
    memcpy(to, fields, sizeof fields);
    snprintf((char *)to + 32, 256, "%s", i ? modules[i - 1].name : own_name());
    snprintf((char *)to + 288, 260, "%s", i ? modules[i - 1].name : bl_argv[0]);
    return 1;
}
//= i32 Module32First(i64, ptr)
int x_Module32First(int64_t h, uint8_t *to) {
    if ((uint32_t)(h - SNAPSHOT) < SNAPSHOTS) snapshots[h - SNAPSHOT].module = 0;
    return module_entry(h, to);
}
//= i32 Module32Next(i64, ptr)
int x_Module32Next(int64_t h, uint8_t *to) { return module_entry(h, to); }
// PROCESSENTRY32: this program alone.
//= i32 Process32First(i64, ptr)
int x_Process32First(int64_t h, uint32_t *to) {
    if ((uint32_t)(h - SNAPSHOT) >= SNAPSHOTS) return 0;
    memset(to + 1, 0, 32);
    to[2] = x_GetCurrentProcessId(), to[5] = 1, to[7] = 8;
    snprintf((char *)(to + 9), 260, "%s", own_name());
    return 1;
}
//= i32 Process32Next(i64, ptr)
int x_Process32Next(int64_t h, uint32_t *to) {
    bl_error(18);
    return 0;
}

// ---- The rest ------------------------------------------------------------------

//= i32 CoInitialize(ptr) => 0
//= void CoUninitialize() => 0
//= i32 IsValidCodePage(i32)
int x_IsValidCodePage(uint32_t page) { return page == 437 || page == 850 || page == 1252 || page == 65001 || page == 20127; }
//= i32 IsValidLocale(i32, i32)
int x_IsValidLocale(uint32_t locale, uint32_t flags) { return locale == 1033 || locale == 0x400 || locale == 0x800 || locale == 127; }
//= i32 EnumSystemLocalesA(i32, i32)
int x_EnumSystemLocalesA(uint32_t function, uint32_t flags) {
    char *name = guest_strdup("00000409");
    bl_callback(bl_cpu, function, bl_guest(name), 0, 0, 0);
    guest_free(name);
    return 1;
}
//= i32 GetUserDefaultLCID() => 1033
// A console's: there is none, so no function of the program's is ever called.
//= i32 SetConsoleCtrlHandler(i32, i32) => 1
//= i32 CloseWindow(i64)
extern int w_ShowWindow(uint64_t, int);
int x_CloseWindow(uint64_t h) { return w_ShowWindow(h, 6), 1; }
//= i32 RegisterHotKey(i64, i32, i32, i32) = w_RegisterHotKey
//= i32 UnregisterHotKey(i64, i32) = w_UnregisterHotKey
//= i64 GetTopWindow(i64)
extern uint64_t w_GetWindow(uint64_t, uint32_t), w_GetForegroundWindow(void);
uint64_t x_GetTopWindow(uint64_t h) { return h ? w_GetWindow(h, 5) : w_GetForegroundWindow(); }

//= void FatalAppExitA(i32, ptr)
void x_FatalAppExitA(uint32_t action, const char *message) {
    fprintf(stderr, "%s\n", message);
    exit(3);
}
//= i32 GetLocaleInfoW(i32, i32, ptr, i32)
int x_GetLocaleInfoW(uint32_t locale, uint32_t what, uint16_t *to, int room) {
    char s[64] = "";
    int n = x_GetLocaleInfoA(locale, what, s, sizeof s);
    if (!room) return n;
    if (n > room) return 0;
    for (int i = 0; i < n; i++) to[i] = (unsigned char)s[i];
    return n;
}
// Messages of the system are not there: the number says what went wrong.
//= i32 FormatMessageA(i32, ptr, i32, i32, ptr, i32, ptr)
int x_FormatMessageA(uint32_t flags, const void *source, uint32_t code, uint32_t language, char *to, uint32_t room, void *arguments) {
    char text[32];
    int n = snprintf(text, sizeof text, "Error %u.\r\n", code);
    if (flags & 0x100) {   // a new buffer, whose address goes to `to`
        uint32_t made = bl_guest(guest_strdup(text));
        memcpy(to, &made, 4);
    } else {
        if ((uint32_t)n >= room) return 0;
        memcpy(to, text, n + 1);
    }
    return n;
}
//= i32 StringFromGUID2(ptr, ptr, i32)
int x_StringFromGUID2(const uint8_t *g, uint16_t *to, int room) {
    if (room < 39) return 0;
    char text[40];
    snprintf(text, sizeof text, "{%08X-%04X-%04X-%02X%02X-%02X%02X%02X%02X%02X%02X}", *(const uint32_t *)g,
             *(const uint16_t *)(g + 4), *(const uint16_t *)(g + 6), g[8], g[9], g[10], g[11], g[12], g[13], g[14], g[15]);
    for (int i = 0; i < 39; i++) to[i] = text[i];
    return 39;
}
// DEVMODEA of the current mode (-1, -2) or of one of those listed.
//= i32 EnumDisplaySettingsA(ptr, i32, ptr)
int x_EnumDisplaySettingsA(const char *device, uint32_t n, uint8_t *to) {
    static const uint16_t sizes[][2] = {{640, 480}, {800, 600}, {1024, 768}, {1280, 720}, {1280, 1024}, {1600, 1200}, {1920, 1080}};
    extern int w_GetSystemMetrics(int);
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
extern uint16_t *bl_widen_text(const char *) __asm("_bl.widen");
//= i32 FormatMessageW(i32, ptr, i32, i32, ptr, i32, ptr)
int x_FormatMessageW(uint32_t flags, const void *source, uint32_t code, uint32_t language, uint16_t *to, uint32_t room, void *arguments) {
    char text[32];
    int n = snprintf(text, sizeof text, "Error %u.\r\n", code);
    uint16_t *wide = bl_widen_text(text);
    if (flags & 0x100) {
        uint32_t made = bl_guest(wide);
        memcpy(to, &made, 4);
        return n;
    }
    if ((uint32_t)n < room) memcpy(to, wide, (n + 1) * 2);
    else n = 0;
    guest_free(wide);
    return n;
}
