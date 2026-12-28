// More of kernel32 for 32-bit programs: global and local memory, the file
// functions of old, settings files, and the rest of what stands by itself.
#include <ctype.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <unistd.h>
#include <copyfile.h>
#include "guest.h"

typedef uint16_t utf16;
extern void bl_error(int) __asm("_bl.error");
extern void bl_fail(void) __asm("_bl.fail");
extern char *bl_path(const char *) __asm("_bl.path");
extern char *bl_narrow(const utf16 *) __asm("_bl.narrow");
extern utf16 *bl_widen(const char *) __asm("_bl.widen");
extern size_t bl_wcslen(const utf16 *) __asm("_bl.wcslen");

// ---- Global and local memory --------------------------------------------------
//
// A handle is the address of the memory itself, so locking does nothing.

//= ptr LocalAlloc(i32, i32)
void *x_LocalAlloc(uint32_t flags, uint32_t size) { return flags & 0x40 ? guest_calloc(1, size) : guest_malloc(size); }
//= ptr GlobalFree|LocalFree(ptr)
void *x_GlobalFree(void *p) {
    guest_free(p);
    return NULL;
}
void *x_LocalFree(void *p) { return x_GlobalFree(p); }
//= ptr GlobalLock|LocalLock|GlobalHandle|LocalHandle(ptr)
void *x_GlobalLock(void *p) { return p; }
void *x_LocalLock(void *p) { return p; }
void *x_GlobalHandle(void *p) { return p; }
void *x_LocalHandle(void *p) { return p; }
//= i32 GlobalUnlock|LocalUnlock(ptr)
int x_GlobalUnlock(void *p) { return 0; }
int x_LocalUnlock(void *p) { return 0; }
//= i32 GlobalSize|LocalSize(ptr)
int x_GlobalSize(void *p) { return p ? guest_size(p) : 0; }
int x_LocalSize(void *p) { return x_GlobalSize(p); }
//= i32 GlobalFlags|LocalFlags(ptr) => 0
//= ptr GlobalReAlloc|LocalReAlloc(ptr, i32, i32)
void *x_GlobalReAlloc(void *p, uint32_t size, uint32_t flags) {
    // Only the attributes of the block are to change.
    if (flags & 0x80) return p;
    size_t old = p ? guest_size(p) : 0;
    uint8_t *n = guest_realloc(p, size);
    if (n && flags & 0x40 && size > old) memset(n + old, 0, size - old);
    return n;
}
void *x_LocalReAlloc(void *p, uint32_t size, uint32_t flags) { return x_GlobalReAlloc(p, size, flags); }

// ---- Strings ------------------------------------------------------------------

//= ptr lstrcpyA|lstrcpy(ptr, ptr)
char *x_lstrcpyA(char *to, const char *from) { return to && from ? memmove(to, from, strlen(from) + 1) : NULL; }
char *x_lstrcpy(char *to, const char *from) { return x_lstrcpyA(to, from); }
//= ptr lstrcpynA(ptr, ptr, i32)
char *x_lstrcpynA(char *to, const char *from, int room) {
    if (!to || !from) return NULL;
    if (room > 0) {
        size_t n = strnlen(from, room - 1);
        memmove(to, from, n);
        to[n] = 0;
    }
    return to;
}
//= ptr lstrcatA(ptr, ptr)
char *x_lstrcatA(char *to, const char *from) { return to && from ? strcat(to, from) : NULL; }
//= i32 lstrcmpA(ptr, ptr)
int x_lstrcmpA(const char *a, const char *b) {
    int r = strcmp(a ? a : "", b ? b : "");
    return r < 0 ? -1 : r > 0;
}
//= i32 lstrlenW(ptr)
int x_lstrlenW(const utf16 *s) { return s ? bl_wcslen(s) : 0; }
//= ptr lstrcpyW(ptr, ptr)
utf16 *x_lstrcpyW(utf16 *to, const utf16 *from) { return memmove(to, from, 2 * bl_wcslen(from) + 2); }
//= ptr lstrcatW(ptr, ptr)
utf16 *x_lstrcatW(utf16 *to, const utf16 *from) {
    x_lstrcpyW(to + bl_wcslen(to), from);
    return to;
}
//= i32 MulDiv(i32, i32, i32)
int x_MulDiv(int a, int b, int c) {
    if (!c) return -1;
    int64_t n = (int64_t)a * b, half = (c < 0 ? -(int64_t)c : c) / 2;
    return (n + ((n < 0) == (c < 0) ? (c < 0 ? -half : half) : (c < 0 ? half : -half))) / c;
}

// ---- The file functions of 16 bits --------------------------------------------
//
// Their handles are the descriptors, plus this.

#define OLD 0x20000000
static int old_file(int64_t h) { return h - OLD; }
static int64_t old_open(const char *path, int flags) {
    int f = open(path, flags, 0666);
    if (f < 0) {
        bl_fail();
        return -1;
    }
    return OLD + f;
}
static int access_of(int how) { return (how & 3) == 1 ? O_WRONLY : (how & 3) == 2 ? O_RDWR : O_RDONLY; }
//= i64 _lopen(path, i32)
int64_t x__lopen(const char *path, int how) { return old_open(path, access_of(how)); }
//= i64 _lcreat(path, i32)
int64_t x__lcreat(const char *path, int attributes) { return old_open(path, O_RDWR | O_CREAT | O_TRUNC); }
//= i32 _lclose(i64)
int x__lclose(int64_t h) { return old_file(h) > 2 && !close(old_file(h)) ? 0 : -1; }
//= i32 _lread|_hread(i64, ptr, i32)
int x__lread(int64_t h, void *to, uint32_t n) { return read(old_file(h), to, n); }
int x__hread(int64_t h, void *to, uint32_t n) { return x__lread(h, to, n); }
//= i32 _lwrite|_hwrite(i64, ptr, i32)
int x__lwrite(int64_t h, const void *from, uint32_t n) {
    // Writing nothing cuts the file here.
    if (!n) return ftruncate(old_file(h), lseek(old_file(h), 0, SEEK_CUR)) ? -1 : 0;
    return write(old_file(h), from, n);
}
int x__hwrite(int64_t h, const void *from, uint32_t n) { return x__lwrite(h, from, n); }
//= i32 _llseek(i64, i32, i32)
int x__llseek(int64_t h, int to, int how) { return lseek(old_file(h), to, how); }

struct open_information { uint8_t size, fixed; uint16_t error, reserved[2]; char path[128]; };
//= i64 OpenFile(ptr, ptr, i32)
int64_t x_OpenFile(const char *name, struct open_information *info, uint32_t how) {
    char *path = bl_path(name);
    int64_t r = -1;
    if (info) {
        memset(info, 0, sizeof *info);
        info->size = sizeof *info, info->fixed = 1;
        snprintf(info->path, sizeof info->path, "%s", name);
    }
    if (how & 0x200) r = unlink(path) ? -1 : 1;         // delete
    else if (how & 0x4000) r = access(path, F_OK) ? -1 : 1; // whether it is there
    else r = old_open(path, access_of(how) | (how & 0x1000 ? O_CREAT | O_TRUNC : 0));
    if (r == -1 && info) info->error = 2;
    guest_free(path);
    return r;
}

// ---- Settings files -----------------------------------------------------------

// A file as a whole, and where a name is in it.
static char *read_whole(const char *windows) {
    char *path = bl_path(windows ? windows : "win.ini");
    FILE *f = fopen(path, "rb");
    guest_free(path);
    if (!f) return strdup("");
    fseek(f, 0, SEEK_END);
    long n = ftell(f);
    rewind(f);
    if (n < 0 || n > 1 << 24) n = 0;
    char *s = calloc(1, n + 1);
    s[fread(s, 1, n, f)] = 0;
    fclose(f);
    return s;
}
struct line { const char *start, *end, *next; };
static struct line line_at(const char *p) {
    size_t n = strcspn(p, "\r\n");
    const char *next = p + n;
    if (*next == '\r') next++;
    if (*next == '\n') next++;
    return (struct line){p, p + n, next};
}
static void trim(const char **from, const char **to) {
    while (*from < *to && isspace((uint8_t)**from)) (*from)++;
    while (*to > *from && isspace((uint8_t)(*to)[-1])) (*to)--;
}
static bool is_section(struct line l, const char *name) {
    const char *a = l.start, *b = l.end;
    trim(&a, &b);
    if (b - a < 2 || *a != '[' || b[-1] != ']') return false;
    return !name || ((size_t)(b - a - 2) == strlen(name) && !strncasecmp(a + 1, name, b - a - 2));
}
// The value of a key, which is between `*value` and `*end`; the line of it.
static bool find_key(const char *text, const char *section, const char *key, struct line *at, const char **value, const char **end) {
    bool inside = false;
    for (const char *p = text; *p;) {
        struct line l = line_at(p);
        p = l.next;
        if (is_section(l, NULL)) {
            inside = is_section(l, section);
            continue;
        }
        const char *equals = memchr(l.start, '=', l.end - l.start);
        if (!inside || !equals) continue;
        const char *a = l.start, *b = equals;
        trim(&a, &b);
        if (*a == ';' || (size_t)(b - a) != strlen(key) || strncasecmp(a, key, b - a)) continue;
        *at = l, *value = equals + 1, *end = l.end;
        trim(value, end);
        if (*end - *value >= 2 && (**value == '"' || **value == '\'') && (*end)[-1] == **value) (*value)++, (*end)--;
        return true;
    }
    return false;
}
// The names of the sections, or of the keys of one, each with a nought, and
// another at the end.
static int give_names(const char *text, const char *section, char *to, int room) {
    int n = 0;
    bool inside = false;
    for (const char *p = text; *p;) {
        struct line l = line_at(p);
        p = l.next;
        const char *a = l.start, *b = l.end;
        trim(&a, &b);
        if (is_section(l, NULL)) {
            inside = section && is_section(l, section);
            if (section) continue;
            a++, b--;
        } else {
            const char *equals = memchr(a, '=', b - a);
            if (!inside || !equals || *a == ';') continue;
            b = equals;
            trim(&a, &b);
        }
        if (n + (b - a) + 2 > room) break;
        memcpy(to + n, a, b - a);
        n += b - a;
        to[n++] = 0;
    }
    if (room > 0) to[n < room ? n : room - 1] = 0;
    if (!n && room > 1) to[1] = 0;
    return n;
}
//= i32 GetPrivateProfileStringA(ptr, ptr, ptr, ptr, i32, ptr)
int x_GetPrivateProfileStringA(const char *section, const char *key, const char *otherwise, char *to, int room, const char *file) {
    if (room < 1) return 0;
    char *text = read_whole(file);
    int n;
    if (!section || !key) {
        n = give_names(text, section, to, room);
    } else {
        struct line at;
        const char *value, *end;
        if (!find_key(text, section, key, &at, &value, &end)) value = otherwise ? otherwise : "", end = value + strlen(value);
        n = end - value < room - 1 ? end - value : room - 1;
        memmove(to, value, n);
        to[n] = 0;
    }
    free(text);
    return n;
}
//= i32 GetPrivateProfileIntA(ptr, ptr, i32, ptr)
int x_GetPrivateProfileIntA(const char *section, const char *key, int otherwise, const char *file) {
    char *text = read_whole(file);
    struct line at;
    const char *value, *end;
    int r = section && key && find_key(text, section, key, &at, &value, &end) ? (int)strtol(value, NULL, 10) : otherwise;
    free(text);
    return r;
}
//= i32 GetPrivateProfileSectionNamesA(ptr, i32, ptr)
int x_GetPrivateProfileSectionNamesA(char *to, int room, const char *file) {
    char *text = read_whole(file);
    int n = give_names(text, NULL, to, room);
    free(text);
    return n;
}
// Put the text in place of what is between two points of the file.
static int replace(const char *file, const char *text, const char *from, const char *to, const char *put) {
    char *path = bl_path(file ? file : "win.ini");
    FILE *f = fopen(path, "wb");
    guest_free(path);
    if (!f) {
        bl_fail();
        return 0;
    }
    fwrite(text, 1, from - text, f);
    fputs(put, f);
    fputs(to, f);
    fclose(f);
    return 1;
}
//= i32 WritePrivateProfileStringA(ptr, ptr, ptr, ptr)
int x_WritePrivateProfileStringA(const char *section, const char *key, const char *value, const char *file) {
    if (!section) return 1;
    char *text = read_whole(file), *put = NULL;
    struct line at;
    const char *v, *end, *from = NULL, *to = NULL;
    if (key && find_key(text, section, key, &at, &v, &end)) {
        from = at.start, to = at.next;
        if (value) asprintf(&put, "%s=%s\r\n", key, value);
    } else {
        // Where the section starts and ends.
        const char *start = NULL, *stop = NULL;
        for (const char *p = text; *p;) {
            struct line l = line_at(p);
            if (is_section(l, NULL)) {
                if (start && !stop) stop = l.start;
                if (!start && is_section(l, section)) start = l.start;
            }
            p = l.next;
        }
        if (start && !stop) stop = text + strlen(text);
        if (!key) from = start, to = stop;
        else if (value && start) from = to = line_at(start).next, asprintf(&put, "%s=%s\r\n", key, value);
        else if (value) from = to = text + strlen(text), asprintf(&put, "%s[%s]\r\n%s=%s\r\n", *text && to[-1] != '\n' ? "\r\n" : "", section, key, value);
    }
    int r = from ? replace(file, text, from, to, put ? put : "") : 1;
    free(put);
    free(text);
    return r;
}
//= i32 GetProfileStringA(ptr, ptr, ptr, ptr, i32)
int x_GetProfileStringA(const char *section, const char *key, const char *otherwise, char *to, int room) {
    return x_GetPrivateProfileStringA(section, key, otherwise, to, room, NULL);
}
//= i32 GetProfileIntA(ptr, ptr, i32)
int x_GetProfileIntA(const char *section, const char *key, int otherwise) { return x_GetPrivateProfileIntA(section, key, otherwise, NULL); }
//= i32 WriteProfileStringA(ptr, ptr, ptr)
int x_WriteProfileStringA(const char *section, const char *key, const char *value) {
    return x_WritePrivateProfileStringA(section, key, value, NULL);
}

// ---- Files and drives ---------------------------------------------------------

//= i32 RemoveDirectoryA(path)
int x_RemoveDirectoryA(const char *path) {
    if (!rmdir(path)) return 1;
    bl_fail();
    return 0;
}
//= i32 CopyFileA(path, path, i32)
int x_CopyFileA(const char *from, const char *to, int keep) {
    if (keep && !access(to, F_OK)) {
        bl_error(80);
        return 0;
    }
    if (!copyfile(from, to, NULL, COPYFILE_ALL)) return 1;
    bl_fail();
    return 0;
}
//= i32 GetDriveTypeA(ptr) => 3
//= i32 GetLogicalDrives() => 4
//= i32 GetDiskFreeSpaceA(ptr, ptr, ptr, ptr, ptr)
int x_GetDiskFreeSpaceA(const char *root, uint32_t *sectors, uint32_t *bytes, uint32_t *free_clusters, uint32_t *clusters) {
    struct statfs s;
    if (statfs(".", &s)) return 0;
    // No more than 2 GB, which programs of this age can count.
    uint64_t cluster = 32768, available = (uint64_t)s.f_bavail * s.f_bsize, most = 0x7fff0000 / cluster;
    if (sectors) *sectors = cluster / 512;
    if (bytes) *bytes = 512;
    if (free_clusters) *free_clusters = available / cluster < most ? available / cluster : most;
    if (clusters) *clusters = most;
    return 1;
}
//= i32 GetTempFileNameA(path, ptr, i32, ptr)
int x_GetTempFileNameA(const char *directory, const char *prefix, uint32_t unique, char *to) {
    for (uint32_t n = unique ? unique : 1; n < 0x10000; n++) {
        snprintf(to, 260, "C:\\tmp\\%.3s%X.tmp", prefix ? prefix : "", n);
        if (unique) return n;
        char *path = bl_path(to);
        int f = open(path, O_WRONLY | O_CREAT | O_EXCL, 0666);
        guest_free(path);
        if (f >= 0) return close(f), n;
    }
    return 0;
}

// ---- Odds and ends ------------------------------------------------------------

//= void OutputDebugStringA(ptr)
void x_OutputDebugStringA(const char *s) {
    if (getenv("BINLIFT_DEBUG_STRINGS")) fputs(s, stderr);
}
//= i32 IsDebuggerPresent() => 0
//= i64 GetCurrentThread() => -2
//= i32 SetProcessShutdownParameters(i32, i32) => 1
//= i32 SetErrorMode(i32) => 0
//= i32 SetProcessPriorityBoost(i64, i32) => 1
//= i32 SetPriorityClass(i64, i32) => 1
//= i32 GetPriorityClass(i64) => 32
//= i32 GetThreadPriority(i64) => 0
//= i32 DisableThreadLibraryCalls(i64) => 1
//= i32 SwitchToThread() => 0
// Programs of Windows cannot be run.
//= i32 WinExec(ptr, i32)
int x_WinExec(const char *command, int show) {
    fprintf(stderr, "binlift: the program starts %s, which is a Windows program and cannot be run from here\n", command);
    return 2;
}
