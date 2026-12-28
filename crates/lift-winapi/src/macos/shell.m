// The shell: paths, folders, command lines, opening things, and the version
// of a program.
//
//= ptr CommandLineToArgvW(ptr, ptr)
//= i32 SHGetFolderPathW(i64, i32, i64, i32, ptr)
//= i32 SHGetSpecialFolderPathW(i64, ptr, i32, i32)
//= i32 SHGetKnownFolderPath(ptr, i32, i64, ptr)
//= i32 SHCreateDirectoryExW(i64, ptr, ptr)
//= i64 ShellExecuteW(i64, ptr, ptr, ptr, ptr, i32)
//= i64 ShellExecuteA(i64, ptr, ptr, ptr, ptr, i32)
//= i32 ShellExecuteExW(ptr)
//= i64 FindExecutableW(ptr, ptr, ptr)
//= i32 SHFileOperationW(ptr)
//= i32 IsUserAnAdmin()
//= void SHAddToRecentDocs(i32, ptr) => 0
//= void SHChangeNotify(i32, i32, i64, i64) => 0
//= i32 SHRestricted(i32) => 0
//= i32 Shell_NotifyIconW|Shell_NotifyIconA(i32, ptr) => 1
//= i64 SHAppBarMessage(i32, ptr) => 0
//= void DragAcceptFiles(i64, i32) => 0
//= void DragFinish(i64) => 0
//= i32 DragQueryFileW(i64, i32, ptr, i32) => 0
//= i32 PathFileExistsW(wstr)
//= i32 PathIsDirectoryW(wstr)
//= i32 PathIsRootW(wstr)
//= ptr PathFindFileNameW(ptr)
//= ptr PathFindExtensionW(ptr)
//= ptr PathFindNextComponentW(ptr)
//= ptr PathGetArgsW(ptr)
//= void PathRemoveArgsW(ptr)
//= void PathRemoveExtensionW(ptr)
//= i32 PathRemoveFileSpecW(ptr)
//= void PathStripPathW(ptr)
//= i32 PathStripToRootW(ptr)
//= ptr PathAddBackslashW(ptr)
//= ptr PathRemoveBackslashW(ptr)
//= void PathRemoveBlanksW(ptr)
//= i32 PathUnquoteSpacesW(ptr)
//= i32 PathAppendW(ptr, ptr)
//= ptr PathCombineW(ptr, ptr, ptr)
//= i32 PathGetDriveNumberW(ptr)
//= i32 PathIsPrefixW(ptr, ptr)
//= i32 PathCompactPathExW(ptr, ptr, i32, i32)
//= ptr StrStrIW(ptr, ptr)
//= ptr StrRChrW(ptr, ptr, i16)
//= ptr StrPBrkW(ptr, ptr)
//= i32 StrCmpNW(ptr, ptr, i32)
//= i32 StrCmpNIW(ptr, ptr, i32)
//= i32 StrCmpLogicalW(ptr, ptr)
//= ptr SHStrDupW(ptr, ptr) = w_duplicate
//= i32 StrTrimA(ptr, ptr)
//= ptr StrFormatByteSizeW(q64, ptr, i32)
//= i32 GetFileVersionInfoSizeW(ptr, ptr)
//= i32 GetFileVersionInfoW(ptr, i32, i32, ptr)
//= i32 VerQueryValueW(ptr, ptr, ptr, ptr)
//= i64 SHGetFileInfoW(ptr, i32, ptr, i32, i32) => 0
//= i32 SHCreateItemFromParsingName(ptr, ptr, ptr, ptr) => -2147467259
//= i32 SHGetSpecialFolderPathA(i64, ptr, i32, i32)
//= i32 SHGetFolderPathA(i64, i32, i64, i32, ptr)
//= i32 SHGetSpecialFolderLocation(i64, i32, ptr)
//= i32 SHGetPathFromIDListA(ptr, ptr)
//= i32 SHGetPathFromIDListW(ptr, ptr)

#include "windows_api.h"
#import <Cocoa/Cocoa.h>
#include <sys/stat.h>
#include <unistd.h>
#include <wchar.h>

static size_t wide_length(const utf16 *s) { return s ? bl_wcslen(s) : 0; }
static utf16 *end_of(utf16 *s) { return s + wide_length(s); }
static bool slash(utf16 c) { return c == '\\' || c == '/'; }
static NSString *string_of(const utf16 *s) {
    return s ? [NSString stringWithCharacters:s length:bl_wcslen(s)] : nil;
}

// ---- Command lines ---------------------------------------------------------

// The rules of the C runtime: backslashes count only before quotes.
stored *w_CommandLineToArgvW(const utf16 *line, int *count) {
    size_t n = wide_length(line);
    stored *argv = malloc((n + 2) * sizeof *argv + (n + 1) * 2 * sizeof(utf16));
    utf16 *to = (utf16 *)(argv + n + 2);
    int argc = 0;
    const utf16 *p = line;
    while (*p) {
        while (*p == ' ' || *p == '\t') p++;
        if (!*p) break;
        argv[argc++] = as_stored(to);
        bool quoted = false;
        while (*p && (quoted || (*p != ' ' && *p != '\t'))) {
            size_t slashes = 0;
            while (*p == '\\') slashes++, p++;
            if (*p == '"') {
                for (size_t i = 0; i < slashes / 2; i++) *to++ = '\\';
                if (slashes % 2) *to++ = '"';
                else quoted = !quoted;
                p++;
            } else {
                for (size_t i = 0; i < slashes; i++) *to++ = '\\';
                if (*p && (quoted || (*p != ' ' && *p != '\t'))) *to++ = *p++;
            }
        }
        *to++ = 0;
    }
    argv[argc] = 0;
    *count = argc;
    return argv;
}

// ---- Folders ---------------------------------------------------------------

static NSString *folder(int which) {
    NSString *home = NSHomeDirectory(), *support = [home stringByAppendingPathComponent:@"Library/Application Support"];
    switch (which & 0xff) {
    case 0x00: case 0x10: return [home stringByAppendingPathComponent:@"Desktop"];
    case 0x05: return [home stringByAppendingPathComponent:@"Documents"];
    case 0x0d: return [home stringByAppendingPathComponent:@"Music"];
    case 0x0e: return [home stringByAppendingPathComponent:@"Movies"];
    case 0x27: return [home stringByAppendingPathComponent:@"Pictures"];
    case 0x1a: case 0x1c: return support;
    case 0x23: return @"/Library/Application Support";
    case 0x26: case 0x2a: return @"/Applications";
    case 0x24: case 0x25: case 0x29: return @"/System/Library";
    case 0x14: return @"/Library/Fonts";
    default: return home;
    }
}
static int folder_path(int which, utf16 *to) {
    @autoreleasepool {
        NSString *f = folder(which);
        if (which & 0x8000) [NSFileManager.defaultManager createDirectoryAtPath:f withIntermediateDirectories:YES attributes:nil error:nil];
        char *w = bl_windows_path(f.fileSystemRepresentation);
        bl_give(w, to, 260, true);
        free(w);
        return 0;
    }
}
int w_SHGetFolderPathW(handle window, int which, handle token, int flags, utf16 *to) { return folder_path(which, to); }
int w_SHGetSpecialFolderPathW(handle window, utf16 *to, int which, int create) {
    return !folder_path(which | (create ? 0x8000 : 0), to);
}
int w_SHGetKnownFolderPath(const uint32_t *id, int flags, handle token, stored *to) {
    // The first part of each folder's identifier.
    static const struct { uint32_t id; int which; } known[] = {
        {0xB4BFCC3A, 0x00}, {0xFDD39AD0, 0x05}, {0x4BD8D571, 0x0d}, {0x18989B1D, 0x0e}, {0x33E28130, 0x27},
        {0x3EB685DB, 0x1a}, {0xF1B32785, 0x1c}, {0x62AB5D82, 0x23}, {0x905E63B6, 0x26}, {0x5E6C858F, 0x28},
        {0xF38BF404, 0x24}, {0x1AC14E77, 0x25},
    };
    int which = 0x28;
    for (size_t i = 0; i < sizeof known / sizeof *known; i++)
        if (known[i].id == id[0]) which = known[i].which;
    utf16 *path = malloc(260 * sizeof *path);
    *to = as_stored(path);
    return folder_path(which, path);
}
int w_SHCreateDirectoryExW(handle window, const utf16 *name, const void *security) {
    @autoreleasepool {
        char *p = unix_path(name);
        NSString *s = @(p);
        free(p);
        if ([NSFileManager.defaultManager fileExistsAtPath:s]) return 183;
        return [NSFileManager.defaultManager createDirectoryAtPath:s withIntermediateDirectories:YES attributes:nil error:nil] ? 0 : 5;
    }
}

// ---- Opening things --------------------------------------------------------

// Above 32 on success.
static int64_t open_item(const utf16 *file, const utf16 *arguments) {
    @autoreleasepool {
        if (!file) return 2;
        NSString *name = string_of(file);
        NSURL *url = [name containsString:@"://"] || [name hasPrefix:@"mailto:"] ? [NSURL URLWithString:name] : nil;
        if (!url) {
            char *p = unix_path(file);
            NSString *path = @(p);
            free(p);
            if (![NSFileManager.defaultManager fileExistsAtPath:path]) return 2;
            if (arguments && *arguments && [NSFileManager.defaultManager isExecutableFileAtPath:path]) {
                [NSTask launchedTaskWithLaunchPath:path arguments:[string_of(arguments) componentsSeparatedByString:@" "]];
                return 42;
            }
            url = [NSURL fileURLWithPath:path];
        }
        return [NSWorkspace.sharedWorkspace openURL:url] ? 42 : 31;
    }
}
int64_t w_ShellExecuteW(handle window, const utf16 *verb, const utf16 *file, const utf16 *arguments, const utf16 *directory, int show) {
    int64_t r = open_item(file, arguments);
    if (r <= 32) bl_error((int)r);
    return r;
}
int64_t w_ShellExecuteA(handle window, const char *verb, const char *file, const char *arguments, const char *directory, int show) {
    utf16 *f = file ? bl_widen(file) : 0, *a = arguments ? bl_widen(arguments) : 0;
    int64_t r = w_ShellExecuteW(window, 0, f, a, 0, show);
    free(f);
    free(a);
    return r;
}
struct execute { uint32_t size, mask; stored window, verb, file, parameters, directory; int show; stored instance; };
int w_ShellExecuteExW(struct execute *e) {
    int64_t r = w_ShellExecuteW(e->window, unstored(e->verb), unstored(e->file), unstored(e->parameters), unstored(e->directory), e->show);
    e->instance = r;
    return r > 32;
}
int64_t w_FindExecutableW(const utf16 *file, const utf16 *directory, utf16 *result) {
    *result = 0;
    return 31;
}

// For 32 bits the shell's structures have no padding.
#ifdef BL32
#pragma pack(push, 1)
#endif
struct operation { stored window; uint32_t function; stored from, to; uint16_t flags; int aborted; stored mappings, title; };
#ifdef BL32
#pragma pack(pop)
#endif
int w_SHFileOperationW(struct operation *o) {
    @autoreleasepool {
        NSFileManager *files = NSFileManager.defaultManager;
        const utf16 *given = o->to ? unstored(o->to) : 0;
        char *to = given && *given ? unix_path(given) : 0;
        int result = 0;
        // Names one after another, ended by an empty one.
        for (const utf16 *name = unstored(o->from); *name && !result; name += bl_wcslen(name) + 1) {
            char *p = unix_path(name);
            NSString *from = @(p), *into = to ? @(to) : nil;
            free(p);
            BOOL directory = NO;
            if (into && [files fileExistsAtPath:into isDirectory:&directory] && directory)
                into = [into stringByAppendingPathComponent:from.lastPathComponent];
            BOOL ok = NO;
            if (o->function == 1) ok = [files moveItemAtPath:from toPath:into error:nil];
            else if (o->function == 2) ok = [files copyItemAtPath:from toPath:into error:nil];
            else if (o->function == 3)
                ok = o->flags & 0x40 ? [files trashItemAtURL:[NSURL fileURLWithPath:from] resultingItemURL:nil error:nil]
                                     : [files removeItemAtPath:from error:nil];
            else if (o->function == 4) ok = [files moveItemAtPath:from toPath:into error:nil];
            if (!ok) result = 0x75;
        }
        free(to);
        o->aborted = 0;
        return result;
    }
}
int w_IsUserAnAdmin(void) { return geteuid() == 0; }

// ---- Paths -----------------------------------------------------------------

static bool status_of(const utf16 *name, struct stat *s) {
    char *p = unix_path(name);
    int r = stat(p, s);
    free(p);
    return !r;
}
int w_PathFileExistsW(const utf16 *p) { struct stat s; return status_of(p, &s); }
int w_PathIsDirectoryW(const utf16 *p) { struct stat s; return status_of(p, &s) && S_ISDIR(s.st_mode) ? 0x10 : 0; }
int w_PathIsRootW(const utf16 *p) {
    if (!p) return 0;
    if (slash(p[0])) return !p[1];
    return p[0] && p[1] == ':' && slash(p[2]) && !p[3];
}
utf16 *w_PathFindFileNameW(utf16 *p) {
    utf16 *name = p;
    for (utf16 *s = p; s && *s; s++)
        if ((slash(*s) || *s == ':') && s[1] && !slash(s[1])) name = s + 1;
    return name;
}
utf16 *w_PathFindExtensionW(utf16 *p) {
    utf16 *dot = 0, *s = p;
    for (; *s; s++) {
        if (*s == '.') dot = s;
        else if (slash(*s) || *s == ' ') dot = 0;
    }
    return dot ? dot : s;
}
utf16 *w_PathFindNextComponentW(utf16 *p) {
    if (!p || !*p) return 0;
    while (*p && !slash(*p)) p++;
    return *p ? p + 1 : p;
}
utf16 *w_PathGetArgsW(utf16 *p) {
    bool quoted = false;
    for (; *p; p++) {
        if (*p == '"') quoted = !quoted;
        else if (*p == ' ' && !quoted) return p + 1;
    }
    return p;
}
void w_PathRemoveArgsW(utf16 *p) {
    utf16 *a = w_PathGetArgsW(p);
    if (*a) a[-1] = 0;
    else if (a > p && a[-1] == ' ') a[-1] = 0;
}
void w_PathRemoveExtensionW(utf16 *p) { *w_PathFindExtensionW(p) = 0; }
int w_PathRemoveFileSpecW(utf16 *p) {
    utf16 *cut = p;
    for (utf16 *s = p; *s; s++)
        if (slash(*s)) cut = s == p || s[-1] == ':' ? s + 1 : s;
        else if (*s == ':') cut = s + 1;
    if (!*cut) return 0;
    *cut = 0;
    return 1;
}
void w_PathStripPathW(utf16 *p) {
    utf16 *name = w_PathFindFileNameW(p);
    if (name != p) memmove(p, name, (wide_length(name) + 1) * 2);
}
int w_PathStripToRootW(utf16 *p) {
    if (p[0] && p[1] == ':') p[slash(p[2]) ? 3 : 2] = 0;
    else if (slash(p[0])) p[1] = 0;
    else {
        *p = 0;
        return 0;
    }
    return 1;
}
utf16 *w_PathAddBackslashW(utf16 *p) {
    utf16 *e = end_of(p);
    if (e > p && !slash(e[-1])) *e++ = '\\', *e = 0;
    return e;
}
utf16 *w_PathRemoveBackslashW(utf16 *p) {
    utf16 *e = end_of(p);
    if (e > p) e--;
    if (slash(*e) && !w_PathIsRootW(p)) *e = 0;
    return e;
}
void w_PathRemoveBlanksW(utf16 *p) {
    utf16 *s = p;
    while (*s == ' ') s++;
    if (s != p) memmove(p, s, (wide_length(s) + 1) * 2);
    utf16 *e = end_of(p);
    while (e > p && e[-1] == ' ') *--e = 0;
}
int w_PathUnquoteSpacesW(utf16 *p) {
    size_t n = wide_length(p);
    if (n < 2 || p[0] != '"' || p[n - 1] != '"') return 0;
    memmove(p, p + 1, (n - 2) * 2);
    p[n - 2] = 0;
    return 1;
}
utf16 *w_PathCombineW(utf16 *to, const utf16 *directory, const utf16 *file) {
    utf16 out[520];
    size_t n = 0;
    bool absolute = file && (slash(file[0]) || (file[0] && file[1] == ':'));
    if (directory && !absolute) {
        for (size_t i = 0; directory[i] && n < 258; i++) out[n++] = directory[i];
        if (n && file && *file && !slash(out[n - 1])) out[n++] = '\\';
    }
    for (size_t i = 0; file && file[i] && n < 259; i++) out[n++] = file[i];
    out[n] = 0;
    memcpy(to, out, (n + 1) * 2);
    return to;
}
int w_PathAppendW(utf16 *path, const utf16 *more) {
    while (slash(*more)) more++;
    return w_PathCombineW(path, path, more) != 0;
}
int w_PathGetDriveNumberW(const utf16 *p) {
    return p && p[0] && p[1] == ':' ? (p[0] | 32) - 'a' : -1;
}
int w_PathIsPrefixW(const utf16 *prefix, const utf16 *p) {
    size_t n = 0;
    for (; prefix[n]; n++)
        if (text_lower(prefix[n]) != text_lower(p[n])) return 0;
    return !p[n] || slash(p[n]) || (n && slash(prefix[n - 1]));
}
int w_PathCompactPathExW(utf16 *to, const utf16 *from, int room, int flags) {
    int n = (int)wide_length(from);
    if (room <= 0) return 0;
    if (n < room) memcpy(to, from, (n + 1) * 2);
    else {
        // The end of the name matters most.
        int keep = room - 4 > 0 ? room - 4 : 0;
        for (int i = 0; i < 3 && i < room - 1; i++) to[i] = '.';
        memcpy(to + 3, from + n - keep, keep * 2);
        to[keep ? keep + 3 : room - 1] = 0;
    }
    return 1;
}

// ---- Strings ---------------------------------------------------------------

static int compare(const utf16 *a, const utf16 *b, int n, bool fold) {
    for (int i = 0; i < n; i++) {
        utf16 x = fold ? text_lower(a[i]) : a[i], y = fold ? text_lower(b[i]) : b[i];
        if (x != y) return x < y ? -1 : 1;
        if (!x) break;
    }
    return 0;
}
utf16 *w_StrStrIW(utf16 *in, const utf16 *what) {
    int n = (int)wide_length(what);
    for (; *in; in++)
        if (!compare(in, what, n, true)) return in;
    return 0;
}
utf16 *w_StrRChrW(utf16 *from, const utf16 *end, uint16_t c) {
    utf16 *found = 0;
    for (; *from && (!end || from < end); from++)
        if (*from == c) found = from;
    return found;
}
utf16 *w_StrPBrkW(utf16 *in, const utf16 *set) {
    for (; *in; in++)
        for (const utf16 *s = set; *s; s++)
            if (*in == *s) return in;
    return 0;
}
int w_StrCmpNW(const utf16 *a, const utf16 *b, int n) { return compare(a, b, n, false); }
int w_StrCmpNIW(const utf16 *a, const utf16 *b, int n) { return compare(a, b, n, true); }
int w_StrCmpLogicalW(const utf16 *a, const utf16 *b) {
    @autoreleasepool {
        return (int)[string_of(a) compare:string_of(b) options:NSCaseInsensitiveSearch | NSNumericSearch];
    }
}
int w_duplicate(const utf16 *s, stored *to) {
    size_t n = (wide_length(s) + 1) * 2;
    utf16 *made = malloc(n);
    memcpy(made, s, n);
    *to = as_stored(made);
    return 0;
}
int w_StrTrimA(char *s, const char *set) {
    size_t a = strspn(s, set), n = strlen(s + a);
    while (n && strchr(set, s[a + n - 1])) n--;
    bool changed = a || s[a + n];
    memmove(s, s + a, n);
    s[n] = 0;
    return changed;
}
utf16 *w_StrFormatByteSizeW(int64_t bytes, utf16 *to, int room) {
    static const char *const units[] = {"KB", "MB", "GB", "TB"};
    char out[32];
    if (bytes < 1024) snprintf(out, sizeof out, "%lld bytes", (long long)bytes);
    else {
        double v = bytes / 1024.0;
        int u = 0;
        while (v >= 1000 && u < 3) v /= 1024, u++;
        snprintf(out, sizeof out, "%.*f %s", v < 10 ? 2 : v < 100 ? 1 : 0, v, units[u]);
    }
    bl_give(out, to, room, true);
    return to;
}

// ---- Versions --------------------------------------------------------------

// Only the program's own version resource can be read; other files are
// those of macOS, which have none.
static const void *own_version(const utf16 *file, uint32_t *size) {
    const utf16 *name = w_PathFindFileNameW((utf16 *)file);
    @autoreleasepool {
        NSString *own = NSProcessInfo.processInfo.arguments[0].lastPathComponent;
        NSString *asked = string_of(name).stringByDeletingPathExtension;
        if ([asked caseInsensitiveCompare:own.stringByDeletingPathExtension]) return 0;
    }
    void *found = w_FindResourceExW(0, (const utf16 *)16, (const utf16 *)1, 0);
    if (!found) return 0;
    *size = w_SizeofResource(0, found);
    return w_LoadResource(0, found);
}
int w_GetFileVersionInfoSizeW(const utf16 *file, uint32_t *handle_) {
    uint32_t size = 0;
    if (handle_) *handle_ = 0;
    if (!own_version(file, &size)) bl_error(1813);
    return size;
}
int w_GetFileVersionInfoW(const utf16 *file, int handle_, uint32_t room, void *to) {
    uint32_t size = 0;
    const void *v = own_version(file, &size);
    if (!v) return 0;
    memcpy(to, v, size < room ? size : room);
    return 1;
}
// A block is its length, the length of its value, whether that is text, a
// name, the value, and more blocks, each at a multiple of four.
static const uint8_t *aligned(const uint8_t *base, const uint8_t *p) { return base + ((p - base + 3) & ~3); }
int w_VerQueryValueW(const void *block, const utf16 *path, stored *value, uint32_t *length) {
    const uint8_t *base = block, *b = block;
    while (*path == '\\') path++;
    for (;;) {
        const uint16_t *h = (const uint16_t *)b;
        const utf16 *key = h + 3;
        const uint8_t *data = aligned(base, (const uint8_t *)(key + bl_wcslen(key) + 1));
        uint32_t bytes = h[1] * (h[2] ? 2 : 1);
        if (!*path) {
            *value = as_stored(data);
            if (length) *length = h[1];
            return 1;
        }
        size_t n = 0;
        while (path[n] && path[n] != '\\') n++;
        const uint8_t *c = aligned(base, data + bytes), *end = b + h[0];
        for (b = 0; c + 6 <= end; c = aligned(base, c + *(const uint16_t *)c)) {
            const utf16 *k = (const utf16 *)c + 3;
            if (bl_wcslen(k) == n && !compare(k, path, (int)n, true)) {
                b = c;
                break;
            }
            if (!*(const uint16_t *)c) break;
        }
        if (!b) return 0;
        path += n;
        while (*path == '\\') path++;
    }
}

// ---- As 32-bit programs have them too --------------------------------------

int w_SHGetSpecialFolderPathA(handle window, char *to, int which, int create) {
    utf16 w[1024] = {0};
    if (!w_SHGetSpecialFolderPathW(window, w, which, create)) return 0;
    char *s = bl_narrow(w);
    snprintf(to, 260, "%s", s);
    free(s);
    return 1;
}
int w_SHGetFolderPathA(handle window, int which, handle token, int flags, char *to) {
    return w_SHGetSpecialFolderPathA(window, to, which & 0xff, 0) ? 0 : (int)0x80004005;
}
// A list of identifiers is here the path of the folder.
int w_SHGetSpecialFolderLocation(handle window, int which, stored *to) {
    char path[260];
    if (!w_SHGetSpecialFolderPathA(window, path, which & 0xff, 0)) return (int)0x80004005;
    *to = as_stored(strdup(path));
    return 0;
}
int w_SHGetPathFromIDListA(const char *list, char *to) {
    if (!list) return 0;
    snprintf(to, 260, "%s", list);
    return 1;
}
int w_SHGetPathFromIDListW(const char *list, utf16 *to) {
    if (!list) return 0;
    utf16 *w = bl_widen(list);
    size_t i = 0;
    for (; w[i] && i < 259; i++) to[i] = w[i];
    to[i] = 0;
    free(w);
    return 1;
}
