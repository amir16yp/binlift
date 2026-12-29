// COM's task allocator and a stream on memory, and the calls of the shell that
// take narrow text. The same for both widths.
//
//= void OleUninitialize() => 0
//= i32 CLSIDFromString(ptr, ptr)
//= void VariantInit(ptr)
//= i32 IMalloc_QueryInterface(ptr, ptr, ptr)
//= i32 IMalloc_AddRef|IMalloc_Release(ptr)
//= ptr IMalloc_Alloc(ptr, i64)
//= ptr IMalloc_Realloc(ptr, ptr, i64)
//= void IMalloc_Free(ptr, ptr)
//= i64 IMalloc_GetSize(ptr, ptr)
//= i32 IMalloc_DidAlloc(ptr, ptr)
//= void IMalloc_HeapMinimize(ptr)
//= i32 SHGetMalloc(ptr)
//= i32 IStream_QueryInterface(ptr, ptr, ptr)
//= i32 IStream_AddRef(ptr)
//= i32 IStream_Release(ptr)
//= i32 IStream_Read(ptr, ptr, i32, ptr)
//= i32 IStream_Write(ptr, ptr, i32, ptr)
//= i32 IStream_Seek(ptr, q64, i32, ptr)
//= i32 IStream_SetSize(ptr, q64)
//= i32 IStream_CopyTo(ptr, ptr, q64, ptr, ptr)
//= i32 IStream_Commit(ptr, i32) => 0
//= i32 IStream_Revert(ptr) => 0
//= i32 IStream_LockRegion|IStream_UnlockRegion(ptr, q64, q64, i32)
//= i32 IStream_Stat(ptr, ptr, i32)
//= i32 IStream_Clone(ptr, ptr)
//= i32 CreateStreamOnHGlobal(ptr, i32, ptr)
//= i32 SHGetFileInfoA(ptr, i32, ptr, i32, i32) => 0
//= i32 ShellExecuteExA(ptr) blocks
//= i32 SHFileOperationA(ptr)
//= i64 SHBrowseForFolderA(ptr) blocks

#include "windows_api.h"
#import <Cocoa/Cocoa.h>
#include <copyfile.h>
#include <ctype.h>
#include <limits.h>
#include <malloc/malloc.h>
#include <removefile.h>
#include <spawn.h>
#include <sys/stat.h>
#include <unistd.h>

#define S_OK 0
#define E_NOTIMPL ((int)0x80004001)
#define E_INVALIDARG ((int)0x80070057)
#define E_OUTOFMEMORY ((int)0x8007000e)

// A function of these by its name, as the program can call it.
#ifdef BL32
static stored function_named(const char *name) { return bl_named(name); }
static size_t size_of(const void *p) { return guest_size(p); }
#else
extern void *bl_function(const char *) __asm("_process.gl_function");
static stored function_named(const char *name) { return as_stored(bl_function(name)); }
static size_t size_of(const void *p) { return malloc_size(p); }
#endif

int w_CLSIDFromString(const utf16 *s, uint8_t *to) {
    memset(to, 0, 16);
    if (!s) return S_OK;
    const char *shape = "{xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx}";
    uint8_t digits[32];
    int n = 0;
    for (int i = 0; shape[i]; i++) {
        utf16 c = s[i];
        if (shape[i] != 'x') {
            if (c != shape[i]) return (int)0x800401f3;   // no such class
        } else if (c < 128 && isxdigit(c)) {
            digits[n++] = isdigit(c) ? c - '0' : (c | 32) - 'a' + 10;
        } else {
            return (int)0x800401f3;
        }
    }
    if (s[38]) return (int)0x800401f3;
    // The first three parts are numbers, the rest is bytes.
    static const uint8_t order[16] = {3, 2, 1, 0, 5, 4, 7, 6, 8, 9, 10, 11, 12, 13, 14, 15};
    for (int i = 0; i < 16; i++) to[order[i]] = digits[2 * i] << 4 | digits[2 * i + 1];
    return S_OK;
}
void w_VariantInit(void *v) { memset(v, 0, 8 + 2 * sizeof(stored)); }

// A table of methods, by their names among the replaced functions.
static stored methods(const char *const *names, int n) {
    stored *table = malloc(n * sizeof *table);
    for (int i = 0; i < n; i++) table[i] = function_named(names[i]);
    return as_stored(table);
}

// ---- The task allocator ------------------------------------------------------

int w_IMalloc_QueryInterface(void *self, const void *interface, stored *to) {
    *to = as_stored(self);
    return S_OK;
}
int w_IMalloc_AddRef(void *self) { return 1; }
int w_IMalloc_Release(void *self) { return 1; }
void *w_IMalloc_Alloc(void *self, size_t size) { return malloc(size); }
void *w_IMalloc_Realloc(void *self, void *p, size_t size) {
    if (p && !size) {
        free(p);
        return NULL;
    }
    return realloc(p, size);
}
void w_IMalloc_Free(void *self, void *p) { free(p); }
int64_t w_IMalloc_GetSize(void *self, void *p) { return p ? (int64_t)size_of(p) : -1; }
int w_IMalloc_DidAlloc(void *self, void *p) { return -1; }
void w_IMalloc_HeapMinimize(void *self) {}

int w_SHGetMalloc(stored *to) {
    static const char *const names[] = {"IMalloc_QueryInterface", "IMalloc_AddRef", "IMalloc_Release", "IMalloc_Alloc",
        "IMalloc_Realloc", "IMalloc_Free", "IMalloc_GetSize", "IMalloc_DidAlloc", "IMalloc_HeapMinimize"};
    static stored *object;
    if (!object) {
        object = malloc(sizeof *object);
        *object = methods(names, 9);
    }
    *to = as_stored(object);
    return S_OK;
}

// ---- A stream on memory ------------------------------------------------------

struct stream { stored table; uint32_t references; stored data; uint32_t size, position, owns; };

int w_IStream_QueryInterface(struct stream *s, const void *interface, stored *to) {
    s->references++;
    *to = as_stored(s);
    return S_OK;
}
int w_IStream_AddRef(struct stream *s) { return ++s->references; }
int w_IStream_Release(struct stream *s) {
    uint32_t left = --s->references;
    if (!left) {
        if (s->owns && s->data) free(unstored(s->data));
        free(s);
    }
    return left;
}
int w_IStream_Read(struct stream *s, void *to, uint32_t n, uint32_t *done) {
    uint32_t left = s->position < s->size ? s->size - s->position : 0;
    uint32_t got = n < left ? n : left;
    if (got) memcpy(to, (uint8_t *)unstored(s->data) + s->position, got);
    s->position += got;
    if (done) *done = got;
    return got == n ? S_OK : 1;
}
static int resize(struct stream *s, uint32_t size) {
    uint8_t *old = s->data ? unstored(s->data) : NULL;
    uint8_t *p = realloc(old, size ? size : 1);
    if (!p) return E_OUTOFMEMORY;
    if (size > s->size) memset(p + s->size, 0, size - s->size);
    s->data = as_stored(p), s->size = size;
    return S_OK;
}
int w_IStream_Write(struct stream *s, const void *from, uint32_t n, uint32_t *done) {
    if (done) *done = 0;
    if ((uint64_t)s->position + n > 0x40000000) return E_OUTOFMEMORY;
    if (s->position + n > s->size && resize(s, s->position + n)) return E_OUTOFMEMORY;
    if (n) memcpy((uint8_t *)unstored(s->data) + s->position, from, n);
    s->position += n;
    if (done) *done = n;
    return S_OK;
}
int w_IStream_Seek(struct stream *s, int64_t by, uint32_t origin, uint64_t *to) {
    int64_t at = (origin == 0 ? 0 : origin == 1 ? s->position : s->size) + by;
    if (origin > 2 || at < 0 || at > 0x40000000) return E_INVALIDARG;
    s->position = at;
    if (to) memcpy(to, &(uint64_t){at}, 8);
    return S_OK;
}
int w_IStream_SetSize(struct stream *s, uint64_t size) { return size > 0x40000000 ? E_OUTOFMEMORY : resize(s, size); }
int w_IStream_CopyTo(struct stream *s, void *other, uint64_t n, void *read, void *written) { return E_NOTIMPL; }
int w_IStream_LockRegion(void *s, uint64_t at, uint64_t n, uint32_t kind) { return E_NOTIMPL; }
int w_IStream_UnlockRegion(void *s, uint64_t at, uint64_t n, uint32_t kind) { return E_NOTIMPL; }
// The type and the size; the rest is not known. A name, a type and then the
// size, which is at a multiple of 8.
int w_IStream_Stat(struct stream *s, uint8_t *to, uint32_t flags) {
    memset(to, 0, sizeof(stored) == 4 ? 72 : 80);
    memcpy(to + sizeof(stored), &(uint32_t){2}, 4);
    memcpy(to + 2 * sizeof(stored), &s->size, 4);
    return S_OK;
}
int w_IStream_Clone(struct stream *s, stored *to) {
    *to = 0;
    return E_NOTIMPL;
}

int w_CreateStreamOnHGlobal(void *memory, int owns, stored *to) {
    static const char *const names[] = {"IStream_QueryInterface", "IStream_AddRef", "IStream_Release", "IStream_Read",
        "IStream_Write", "IStream_Seek", "IStream_SetSize", "IStream_CopyTo", "IStream_Commit", "IStream_Revert",
        "IStream_LockRegion", "IStream_UnlockRegion", "IStream_Stat", "IStream_Clone"};
    static stored table;
    if (!table) table = methods(names, 14);
    struct stream *s = calloc(1, sizeof *s);
    if (!s) return E_OUTOFMEMORY;
    *s = (struct stream){table, 1, memory ? as_stored(memory) : 0, memory ? size_of(memory) : 0, 0, owns};
    *to = as_stored(s);
    return S_OK;
}

// ---- The shell ----------------------------------------------------------------

struct execute {
    uint32_t size, mask;
    stored window, verb, file, parameters, directory;
    uint32_t show;
    stored instance, list, class, key;
    uint32_t hot_key;
    stored icon, process;
};
// Documents and addresses are opened as the Finder would. Programs of Windows
// cannot be run.
int w_ShellExecuteExA(struct execute *e) {
    const char *file = e->file ? unstored(e->file) : "";
    const char *dot = strrchr(file, '.');
    e->instance = 2;
    if (e->size >= sizeof *e) e->process = 0;
    if (dot && (!strcasecmp(dot, ".exe") || !strcasecmp(dot, ".bat") || !strcasecmp(dot, ".cmd") || !strcasecmp(dot, ".msi"))) {
        fprintf(stderr, "binlift: the program starts %s, which is a Windows program and cannot be run from here\n", file);
        bl_error(2);
        return 0;
    }
    bool address = strstr(file, "://") || !strncasecmp(file, "mailto:", 7);
    char *path = address ? NULL : bl_path(file);
    char *arguments[] = {"open", path ? path : (char *)file, NULL};
    pid_t child;
    int failed = (path && access(path, F_OK)) || posix_spawn(&child, "/usr/bin/open", NULL, NULL, arguments, NULL);
    free(path);
    if (failed) {
        bl_error(2);
        return 0;
    }
    e->instance = 33;
    return 1;
}

struct operation { stored window; uint32_t what; stored from, to; uint16_t flags; };
// Never the whole disk or home folder, whatever the program makes of a path.
static bool too_much(const char *path) {
    char whole[PATH_MAX], home[PATH_MAX];
    if (!realpath(path, whole)) return false;
    const char *h = getenv("HOME");
    return !strcmp(whole, "/") || (h && realpath(h, home) && !strcmp(whole, home));
}
// Move, copy, delete and rename. The names end with an empty one.
int w_SHFileOperationA(const struct operation *o) {
    if (!o->from || o->what < 1 || o->what > 4) return 87;
    const char *to_next = o->to ? unstored(o->to) : NULL;
    for (const char *from = unstored(o->from); *from; from += strlen(from) + 1) {
        char *source = bl_path(from), *target = NULL;
        struct stat s;
        int failed = 0;
        if (o->what != 3) {
            if (!to_next || !*to_next) {
                free(source);
                return 87;
            }
            target = bl_path(to_next);
            // One folder for all of them, or one name for each.
            if (o->flags & 1) to_next += strlen(to_next) + 1;
            if (!(o->flags & 1) && !stat(target, &s) && S_ISDIR(s.st_mode)) {
                char inside[PATH_MAX];
                const char *slash = strrchr(source, '/');
                snprintf(inside, sizeof inside, "%s/%s", target, slash ? slash + 1 : source);
                free(target);
                target = strdup(inside);
            }
        }
        if (too_much(source)) failed = 1;
        else if (o->what == 3) failed = removefile(source, NULL, REMOVEFILE_RECURSIVE) != 0;
        else if (o->what == 2) failed = copyfile(source, target, NULL, COPYFILE_ALL | COPYFILE_RECURSIVE) != 0;
        else failed = rename(source, target) != 0;
        free(source);
        free(target);
        if (failed) return 2;
    }
    return 0;
}

struct browse { stored owner, root, name, title; uint32_t flags; stored callback, parameter; int32_t image; };
// A list of identifiers is the path of the folder, as in the rest of the shell.
stored w_SHBrowseForFolderA(const struct browse *b) {
    if (getenv("BINLIFT_HIDDEN")) return 0;
    @autoreleasepool {
        [NSApplication sharedApplication];
        NSOpenPanel *panel = [NSOpenPanel openPanel];
        panel.canChooseDirectories = YES;
        panel.canChooseFiles = NO;
        panel.canCreateDirectories = YES;
        if (b->title) panel.message = [NSString stringWithCString:unstored(b->title) encoding:NSWindowsCP1252StringEncoding] ?: @"";
        if ([panel runModal] != NSModalResponseOK) return 0;
        char *path = bl_windows_path(panel.URL.fileSystemRepresentation);
        if (b->name) snprintf(unstored(b->name), 260, "%s", panel.URL.lastPathComponent.UTF8String);
        return as_stored(path);
    }
}

// The text of a GUID, in memory that CoTaskMemFree frees.
//= i32 StringFromCLSID|StringFromIID(ptr, ptr) = w_StringFromCLSID
int w_StringFromCLSID(const uint8_t *g, stored *to) {
    char text[40];
    snprintf(text, sizeof text, "{%08X-%04X-%04X-%02X%02X-%02X%02X%02X%02X%02X%02X}", *(const uint32_t *)g,
             *(const uint16_t *)(g + 4), *(const uint16_t *)(g + 6), g[8], g[9], g[10], g[11], g[12], g[13], g[14], g[15]);
    uint16_t *wide = malloc(39 * sizeof *wide);
    for (int i = 0; i < 39; i++) wide[i] = text[i];
    *to = as_stored(wide);
    return 0;
}
