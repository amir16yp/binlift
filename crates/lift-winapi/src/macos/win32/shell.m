// ole32, oleaut32 and the rest of shell32 for 32-bit programs.
//
// No classes of COM are registered. The two objects that are here, the task
// allocator and a stream on memory, have their methods among the replaced
// functions, and their tables of them in the program's memory.
#import <Cocoa/Cocoa.h>
#include <copyfile.h>
#include <removefile.h>
#include <spawn.h>
#include <sys/stat.h>
#include "guest.h"

typedef uint16_t utf16;
extern void bl_error(int) __asm("_bl.error");
extern void bl_fail(void) __asm("_bl.fail");
extern char *bl_path(const char *) __asm("_bl.path");
extern char *bl_windows_path(const char *) __asm("_bl.windows_path");

#define S_OK 0
#define E_NOTIMPL ((int)0x80004001)
#define E_INVALIDARG ((int)0x80070057)
#define E_OUTOFMEMORY ((int)0x8007000e)

// ---- COM ----------------------------------------------------------------------

//= i32 OleInitialize(ptr) => 0
//= void OleUninitialize() => 0

extern int bl_ddraw_instance(const void *, const void *, uint32_t *);

//= i32 CoCreateInstance(ptr, ptr, i32, ptr, ptr)
int x_CoCreateInstance(const void *class, void *outer, uint32_t context, const void *interface, uint32_t *to) {
    if (to) *to = 0;
    // DirectDraw, DirectDraw7 and the clipper.
    uint32_t first = *(const uint32_t *)class;
    if (to && (first == 0xd7b70ee0 || first == 0x3c305196 || first == 0x593817a0)) return bl_ddraw_instance(class, interface, to);
    return (int)0x80040154;   // the class is not registered
}
//= i32 CLSIDFromString(ptr, ptr)
int x_CLSIDFromString(const utf16 *s, uint8_t *to) {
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
//= void VariantInit(ptr)
void x_VariantInit(void *v) { memset(v, 0, 16); }

// A table of methods, by their names among the replaced functions.
static guest methods(const char *const *names, int n) {
    guest *table = guest_malloc(n * sizeof *table);
    for (int i = 0; i < n; i++) table[i] = bl_named(names[i]);
    return bl_guest(table);
}

// ---- The task allocator

//= i32 IMalloc_QueryInterface(ptr, ptr, ptr)
int x_IMalloc_QueryInterface(void *self, const void *interface, uint32_t *to) {
    *to = bl_guest(self);
    return S_OK;
}
//= i32 IMalloc_AddRef|IMalloc_Release(ptr)
int x_IMalloc_AddRef(void *self) { return 1; }
int x_IMalloc_Release(void *self) { return 1; }
//= ptr IMalloc_Alloc(ptr, i32)
void *x_IMalloc_Alloc(void *self, uint32_t size) { return guest_malloc(size); }
//= ptr IMalloc_Realloc(ptr, ptr, i32)
void *x_IMalloc_Realloc(void *self, void *p, uint32_t size) {
    if (p && !size) {
        guest_free(p);
        return NULL;
    }
    return guest_realloc(p, size);
}
//= void IMalloc_Free(ptr, ptr)
void x_IMalloc_Free(void *self, void *p) { guest_free(p); }
//= i32 IMalloc_GetSize(ptr, ptr)
int x_IMalloc_GetSize(void *self, void *p) { return p ? guest_size(p) : -1; }
//= i32 IMalloc_DidAlloc(ptr, ptr)
int x_IMalloc_DidAlloc(void *self, void *p) { return -1; }
//= void IMalloc_HeapMinimize(ptr)
void x_IMalloc_HeapMinimize(void *self) {}

//= i32 SHGetMalloc(ptr)
int x_SHGetMalloc(uint32_t *to) {
    static const char *const names[] = {"IMalloc_QueryInterface", "IMalloc_AddRef", "IMalloc_Release", "IMalloc_Alloc",
        "IMalloc_Realloc", "IMalloc_Free", "IMalloc_GetSize", "IMalloc_DidAlloc", "IMalloc_HeapMinimize"};
    static guest *object;
    if (!object) {
        object = guest_malloc(sizeof *object);
        *object = methods(names, 9);
    }
    *to = bl_guest(object);
    return S_OK;
}

// ---- A stream on memory

struct stream { guest table; uint32_t references, data, size, position, owns; };

//= i32 IStream_QueryInterface(ptr, ptr, ptr)
int x_IStream_QueryInterface(struct stream *s, const void *interface, uint32_t *to) {
    s->references++;
    *to = bl_guest(s);
    return S_OK;
}
//= i32 IStream_AddRef(ptr)
int x_IStream_AddRef(struct stream *s) { return ++s->references; }
//= i32 IStream_Release(ptr)
int x_IStream_Release(struct stream *s) {
    uint32_t left = --s->references;
    if (!left) {
        if (s->owns && s->data) guest_free(H(s->data));
        guest_free(s);
    }
    return left;
}
//= i32 IStream_Read(ptr, ptr, i32, ptr)
int x_IStream_Read(struct stream *s, void *to, uint32_t n, uint32_t *done) {
    uint32_t left = s->position < s->size ? s->size - s->position : 0;
    uint32_t got = n < left ? n : left;
    if (got) memcpy(to, (uint8_t *)H(s->data) + s->position, got);
    s->position += got;
    if (done) *done = got;
    return got == n ? S_OK : 1;
}
static int resize(struct stream *s, uint32_t size) {
    uint8_t *old = s->data ? H(s->data) : NULL;
    uint8_t *p = guest_realloc(old, size ? size : 1);
    if (!p) return E_OUTOFMEMORY;
    if (size > s->size) memset(p + s->size, 0, size - s->size);
    s->data = bl_guest(p), s->size = size;
    return S_OK;
}
//= i32 IStream_Write(ptr, ptr, i32, ptr)
int x_IStream_Write(struct stream *s, const void *from, uint32_t n, uint32_t *done) {
    if (done) *done = 0;
    if ((uint64_t)s->position + n > 0x40000000) return E_OUTOFMEMORY;
    if (s->position + n > s->size && resize(s, s->position + n)) return E_OUTOFMEMORY;
    if (n) memcpy((uint8_t *)H(s->data) + s->position, from, n);
    s->position += n;
    if (done) *done = n;
    return S_OK;
}
//= i32 IStream_Seek(ptr, i32, i32, i32, ptr)
int x_IStream_Seek(struct stream *s, uint32_t low, uint32_t high, uint32_t origin, void *to) {
    int64_t by = (int64_t)((uint64_t)high << 32 | low);
    int64_t at = (origin == 0 ? 0 : origin == 1 ? s->position : s->size) + by;
    if (origin > 2 || at < 0 || at > 0x40000000) return E_INVALIDARG;
    s->position = at;
    if (to) memcpy(to, &(uint64_t){at}, 8);
    return S_OK;
}
//= i32 IStream_SetSize(ptr, i32, i32)
int x_IStream_SetSize(struct stream *s, uint32_t low, uint32_t high) {
    return high || low > 0x40000000 ? E_OUTOFMEMORY : resize(s, low);
}
//= i32 IStream_CopyTo(ptr, ptr, i32, i32, ptr, ptr)
int x_IStream_CopyTo(struct stream *s, void *other, uint32_t low, uint32_t high, void *read, void *written) { return E_NOTIMPL; }
//= i32 IStream_Commit(ptr, i32) => 0
//= i32 IStream_Revert(ptr) => 0
//= i32 IStream_LockRegion|IStream_UnlockRegion(ptr, i32, i32, i32, i32, i32)
int x_IStream_LockRegion(void *s, uint32_t a, uint32_t b, uint32_t c, uint32_t d, uint32_t e) { return E_NOTIMPL; }
int x_IStream_UnlockRegion(void *s, uint32_t a, uint32_t b, uint32_t c, uint32_t d, uint32_t e) { return E_NOTIMPL; }
// The type and the size; the rest is not known.
//= i32 IStream_Stat(ptr, ptr, i32)
int x_IStream_Stat(struct stream *s, uint8_t *to, uint32_t flags) {
    memset(to, 0, 72);
    memcpy(to + 4, &(uint32_t){2}, 4);
    memcpy(to + 8, &s->size, 4);
    return S_OK;
}
//= i32 IStream_Clone(ptr, ptr)
int x_IStream_Clone(struct stream *s, uint32_t *to) {
    *to = 0;
    return E_NOTIMPL;
}

//= i32 CreateStreamOnHGlobal(ptr, i32, ptr)
int x_CreateStreamOnHGlobal(void *memory, int owns, uint32_t *to) {
    static const char *const names[] = {"IStream_QueryInterface", "IStream_AddRef", "IStream_Release", "IStream_Read",
        "IStream_Write", "IStream_Seek", "IStream_SetSize", "IStream_CopyTo", "IStream_Commit", "IStream_Revert",
        "IStream_LockRegion", "IStream_UnlockRegion", "IStream_Stat", "IStream_Clone"};
    static guest table;
    if (!table) table = methods(names, 14);
    struct stream *s = guest_calloc(1, sizeof *s);
    if (!s) return E_OUTOFMEMORY;
    *s = (struct stream){table, 1, memory ? bl_guest(memory) : 0, memory ? guest_size(memory) : 0, 0, owns};
    *to = bl_guest(s);
    return S_OK;
}

// ---- The shell ----------------------------------------------------------------

//= void SHChangeNotify(i32, i32, i32, i32) => 0
//= i32 SHGetFileInfoA(ptr, i32, ptr, i32, i32) => 0

struct execute { uint32_t size, mask, window, verb, file, parameters, directory, show, instance, list, class, key, hot_key, icon, process; };
// Documents and addresses are opened as the Finder would. Programs of Windows
// cannot be run.
//= i32 ShellExecuteExA(ptr) blocks
int x_ShellExecuteExA(struct execute *e) {
    const char *file = e->file ? H(e->file) : "";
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
    guest_free(path);
    if (failed) {
        bl_error(2);
        return 0;
    }
    e->instance = 33;
    return 1;
}

struct operation { uint32_t window, what, from, to; uint16_t flags; };
// Never the whole disk or home folder, whatever the program makes of a path.
static bool too_much(const char *path) {
    char whole[PATH_MAX], home[PATH_MAX];
    if (!realpath(path, whole)) return false;
    const char *h = getenv("HOME");
    return !strcmp(whole, "/") || (h && realpath(h, home) && !strcmp(whole, home));
}
// Move, copy, delete and rename. The names end with an empty one.
//= i32 SHFileOperationA(ptr)
int x_SHFileOperationA(const struct operation *o) {
    if (!o->from || o->what < 1 || o->what > 4) return 87;
    const char *to_next = o->to ? H(o->to) : NULL;
    for (const char *from = H(o->from); *from; from += strlen(from) + 1) {
        char *source = bl_path(from), *target = NULL;
        struct stat s;
        int failed = 0;
        if (o->what != 3) {
            if (!to_next || !*to_next) {
                guest_free(source);
                return 87;
            }
            target = bl_path(to_next);
            // One folder for all of them, or one name for each.
            if (o->flags & 1) to_next += strlen(to_next) + 1;
            if (!(o->flags & 1) && !stat(target, &s) && S_ISDIR(s.st_mode)) {
                char inside[PATH_MAX];
                const char *slash = strrchr(source, '/');
                snprintf(inside, sizeof inside, "%s/%s", target, slash ? slash + 1 : source);
                guest_free(target);
                target = guest_strdup(inside);
            }
        }
        if (too_much(source)) failed = 1;
        else if (o->what == 3) failed = removefile(source, NULL, REMOVEFILE_RECURSIVE) != 0;
        else if (o->what == 2) failed = copyfile(source, target, NULL, COPYFILE_ALL | COPYFILE_RECURSIVE) != 0;
        else failed = rename(source, target) != 0;
        guest_free(source);
        guest_free(target);
        if (failed) return 2;
    }
    return 0;
}

struct browse { uint32_t owner, root, name, title, flags, callback, parameter; int32_t image; };
// A list of identifiers is the path of the folder, as in the rest of the shell.
//= i32 SHBrowseForFolderA(ptr) blocks
int x_SHBrowseForFolderA(const struct browse *b) {
    if (getenv("BINLIFT_HIDDEN")) return 0;
    @autoreleasepool {
        [NSApplication sharedApplication];
        NSOpenPanel *panel = [NSOpenPanel openPanel];
        panel.canChooseDirectories = YES;
        panel.canChooseFiles = NO;
        panel.canCreateDirectories = YES;
        if (b->title) panel.message = [NSString stringWithCString:H(b->title) encoding:NSWindowsCP1252StringEncoding] ?: @"";
        if ([panel runModal] != NSModalResponseOK) return 0;
        char *path = bl_windows_path(panel.URL.fileSystemRepresentation);
        if (b->name) snprintf(H(b->name), 260, "%s", panel.URL.lastPathComponent.UTF8String);
        guest result = bl_guest(path);
        return result;
    }
}
