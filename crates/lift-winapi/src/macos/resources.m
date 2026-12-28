// Resources of the program: strings, messages and anything else in its file.
//
//= ptr FindResourceW(ptr, ptr, ptr)
//= ptr FindResourceExW(ptr, ptr, ptr, i16)
//= ptr FindResourceA(ptr, ptr, ptr)
//= ptr LoadResource(ptr, ptr)
//= ptr LockResource(ptr)
//= i32 SizeofResource(ptr, ptr)
//= i32 FreeResource(ptr) => 0
//= i32 LoadStringW(ptr, i32, ptr, i32)
//= i32 LoadStringA(ptr, i32, ptr, i32)
//= i32 FormatMessageW(i32, ptr, i32, i32, ptr, i32, ptr)
//= i32 FormatMessageA(i32, ptr, i32, i32, ptr, i32, ptr)

#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef uint16_t wide;

// For 32-bit programs, text is converted into, and messages are given from,
// memory that the program can reach.
#ifdef BL32
#include "guest.h"
#define malloc(n) guest_malloc(n)
#define calloc(n, m) guest_calloc(n, m)
#define realloc(p, n) guest_realloc(p, n)
#define free(p) guest_free(p)
#endif

extern const uint64_t bl_image[3] __asm("_bl.image");
extern void bl_error(int) __asm("_bl.error");
extern size_t bl_wcslen(const wide *) __asm("_bl.wcslen");
extern wide *bl_widen(const char *) __asm("_bl.widen");
extern size_t bl_to_utf8(const wide *, size_t, char *, size_t) __asm("_bl.to_utf8");
extern wide text_upper(wide) __asm("_text.upper_unit");
// These take the format in UTF-8, though its %s are wide.
extern int stdio_length(const char *, void *) __asm("_stdio.length_w");
extern int stdio_format(wide *, const char *, void *) __asm("_stdio.format_w");

// ---- The directory --------------------------------------------------------

// Three levels: type, name, language. An entry is a number or the offset of a
// name, and the offset of a directory or of the data.
struct entry { uint32_t name, offset; };
struct data { uint32_t rva, size, page, zero; };

static const uint8_t *directory(uint32_t *size) {
    const uint8_t *image = (const uint8_t *)bl_image[0];
    uint32_t header, rva;
    memcpy(&header, image + 60, 4);
    // The optional header of a 32-bit file is shorter.
    uint16_t magic;
    memcpy(&magic, image + header + 24, 2);
    uint32_t directories = magic == 0x20b ? 112 : 96;
    memcpy(&rva, image + header + 24 + directories + 16, 4);
    memcpy(size, image + header + 24 + directories + 20, 4);
    return rva ? image + rva : NULL;
}

static bool same_name(const uint8_t *root, uint32_t at, const wide *name) {
    const wide *s = (const wide *)(root + (at & 0x7fffffff));
    size_t n = *s++;
    if (bl_wcslen(name) != n) return false;
    for (size_t i = 0; i < n; i++)
        if (text_upper(s[i]) != text_upper(name[i])) return false;
    return true;
}

static uint32_t find(const uint8_t *root, uint32_t at, const wide *name) {
    uint16_t counts[2];
    memcpy(counts, root + at + 12, 4);
    const struct entry *e = (const struct entry *)(root + at + 16);
    // Names like #12 are numbers.
    if ((uintptr_t)name >> 16 && name[0] == '#') {
        uint32_t v = 0;
        for (const wide *p = name + 1; *p >= '0' && *p <= '9'; p++) v = v * 10 + *p - '0';
        name = (const wide *)(uintptr_t)v;
    }
    for (int i = 0; i < counts[0] + counts[1]; i++) {
        bool number = !(e[i].name >> 31);
        bool wanted = (uintptr_t)name >> 16 ? !number && same_name(root, e[i].name, name)
                                            : number && e[i].name == (uint32_t)(uintptr_t)name;
        if (wanted) return e[i].offset;
    }
    return 0;
}

void *w_FindResourceExW(void *module, const wide *type, const wide *name, uint16_t language) {
    uint32_t size;
    const uint8_t *root = directory(&size);
    uint32_t types = root ? find(root, 0, type) : 0;
    uint32_t names = types >> 31 ? find(root, types & 0x7fffffff, name) : 0;
    if (!(names >> 31)) {
        bl_error(types ? 1814 : 1813);
        return NULL;
    }
    // The language asked for, or English, or whatever is first.
    uint32_t at = names & 0x7fffffff;
    uint32_t found = language ? find(root, at, (const wide *)(uintptr_t)language) : 0;
    if (!found) found = find(root, at, (const wide *)1033);
    if (!found) found = ((const struct entry *)(root + at + 16))->offset;
    return (void *)(root + found);
}
void *w_FindResourceW(void *module, const wide *name, const wide *type) {
    return w_FindResourceExW(module, type, name, 0);
}
void *w_FindResourceA(void *module, const char *name, const char *type) {
    wide *n = (uintptr_t)name >> 16 ? bl_widen(name) : (wide *)name;
    wide *t = (uintptr_t)type >> 16 ? bl_widen(type) : (wide *)type;
    void *r = w_FindResourceExW(module, t, n, 0);
    if ((uintptr_t)name >> 16) free(n);
    if ((uintptr_t)type >> 16) free(t);
    return r;
}
void *w_LoadResource(void *module, const struct data *d) {
    return d ? (void *)(bl_image[0] + d->rva) : NULL;
}
void *w_LockResource(void *p) { return p; }
uint32_t w_SizeofResource(void *module, const struct data *d) { return d ? d->size : 0; }

// ---- Strings --------------------------------------------------------------

// Sixteen to a resource, each with its length in front.
static const wide *string(uint32_t id, uint32_t *length) {
    const struct data *d = w_FindResourceExW(NULL, (const wide *)6, (const wide *)(uintptr_t)((id >> 4 & 0xfff) + 1), 0);
    if (!d) return NULL;
    const wide *s = w_LoadResource(NULL, d), *end = s + d->size / 2;
    for (int i = id & 15; i && s < end; i--) s += *s + 1;
    if (s >= end || !*s) return NULL;
    *length = *s;
    return s + 1;
}
int w_LoadStringW(void *module, uint32_t id, wide *to, int room) {
    uint32_t n = 0;
    const wide *s = string(id, &n);
    if (!room) {
        // Then it is a pointer to the resource that is wanted.
        *(const wide **)to = s;
        return n;
    }
    if (!s) {
        *to = 0;
        return 0;
    }
    if (n >= (uint32_t)room) n = room - 1;
    memcpy(to, s, n * 2);
    to[n] = 0;
    return n;
}
int w_LoadStringA(void *module, uint32_t id, char *to, int room) {
    uint32_t n = 0;
    const wide *s = string(id, &n);
    if (room < 1) return 0;
    size_t used = s ? bl_to_utf8(s, n, to, room - 1) : 0;
    if (used >= (size_t)room) used = room - 1;
    to[used] = 0;
    return used;
}

// ---- Messages -------------------------------------------------------------

static const char *system_message(uint32_t code) {
    static const struct { uint32_t code; const char *text; } all[] = {
        {0, "The operation completed successfully."},
        {1, "Incorrect function."},
        {2, "The system cannot find the file specified."},
        {3, "The system cannot find the path specified."},
        {4, "The system cannot open the file."},
        {5, "Access is denied."},
        {6, "The handle is invalid."},
        {8, "Not enough memory resources are available to process this command."},
        {13, "The data is invalid."},
        {14, "Not enough storage is available to complete this operation."},
        {17, "The system cannot move the file to a different disk drive."},
        {18, "There are no more files."},
        {31, "A device attached to the system is not functioning."},
        {32, "The process cannot access the file because it is being used by another process."},
        {38, "Reached the end of the file."},
        {50, "The request is not supported."},
        {80, "The file exists."},
        {87, "The parameter is incorrect."},
        {109, "The pipe has been ended."},
        {112, "There is not enough space on the disk."},
        {122, "The data area passed to a system call is too small."},
        {123, "The filename, directory name, or volume label syntax is incorrect."},
        {145, "The directory is not empty."},
        {183, "Cannot create a file when that file already exists."},
        {206, "The filename or extension is too long."},
        {267, "The directory name is invalid."},
        {1813, "The specified resource type cannot be found in the image file."},
        {1814, "The specified resource name cannot be found in the image file."},
    };
    for (size_t i = 0; i < sizeof all / sizeof *all; i++)
        if (all[i].code == code) return all[i].text;
    return NULL;
}

// A new string with the text of a message in the program's table, if any.
static wide *own_message(uint32_t id) {
    const struct data *d = w_FindResourceExW(NULL, (const wide *)11, (const wide *)1, 0);
    if (!d) return NULL;
    const uint8_t *table = w_LoadResource(NULL, d);
    const uint32_t *block = (const uint32_t *)table;
    for (uint32_t n = *block++; n; n--, block += 3) {
        if (id < block[0] || id > block[1]) continue;
        const uint16_t *e = (const uint16_t *)(table + block[2]);
        for (uint32_t i = block[0]; i < id; i++) e = (const uint16_t *)((const uint8_t *)e + e[0]);
        size_t bytes = e[0] - 4;
        if (e[1] & 1) {
            wide *s = calloc(1, bytes + 2);
            memcpy(s, e + 2, bytes);
            return s;
        }
        char *a = calloc(1, bytes + 1);
        memcpy(a, e + 2, bytes);
        wide *s = bl_widen(a);
        free(a);
        return s;
    }
    return NULL;
}

struct text { wide *s; size_t n, room; };
static void add(struct text *t, const wide *s, size_t n) {
    if (t->n + n + 1 > t->room) t->s = realloc(t->s, 2 * (t->room = (t->n + n + 1) * 2));
    memcpy(t->s + t->n, s, n * 2);
    t->s[t->n += n] = 0;
}

// Put the inserts where %1 to %99 are, which may have a format: %1!08x!.
static struct text expand(const wide *from, bool keep, const uint64_t *slots) {
    struct text t = {0};
    add(&t, from, 0);
    for (const wide *p = from; *p;) {
        if (*p != '%' || !p[1]) {
            add(&t, p++, 1);
            continue;
        }
        p++;
        if (*p == '0') break;
        if (*p < '0' || *p > '9') {
            if (keep) add(&t, p - 1, 1);
            if (*p == 'n' && !keep) add(&t, (const wide[]){'\r', '\n'}, 2);
            else if (*p == 't' && !keep) add(&t, (const wide[]){'\t'}, 1);
            else if (*p == 'r' && !keep) add(&t, (const wide[]){'\r'}, 1);
            else add(&t, p, 1);
            p++;
            continue;
        }
        const wide *start = p - 1;
        int n = *p++ - '0';
        if (*p >= '0' && *p <= '9') n = n * 10 + *p++ - '0';
        char format[40] = "%s";
        if (*p == '!') {
            size_t used = 1;
            for (p++; *p && *p != '!'; p++)
                if (used < sizeof format - 1) format[used++] = (char)*p;
            format[used] = 0;
            if (*p) p++;
        }
        if (keep || !slots) {
            add(&t, start, p - start);
            continue;
        }
        // Three, as each * in the format takes one.
        uint64_t copy[3] = {slots[n - 1], slots[n], slots[n + 1]};
        int length = stdio_length(format, copy);
        if (length > 0) {
            wide *piece = malloc(2 * (length + 1));
            stdio_format(piece, format, copy);
            add(&t, piece, length);
            free(piece);
        }
    }
    return t;
}

// The flags: 0x100 allocates, 0x200 leaves inserts alone, 0x400 has the text
// itself, 0x800 looks in the program, 0x1000 in the system, and 0x2000 has an
// array of inserts instead of a pointer to one.
static struct text message(uint32_t flags, const void *source, uint32_t id, bool is_wide, void *inserts) {
    wide *text = NULL;
    if (flags & 0x400) {
        text = is_wide ? NULL : bl_widen(source);
        if (is_wide) {
            size_t n = bl_wcslen(source) * 2 + 2;
            text = memcpy(malloc(n), source, n);
        }
    }
    if (!text && flags & 0x800) text = own_message(id);
    if (!text && flags & 0x1000) {
        // Errors as COM reports them.
        uint32_t code = id >> 16 == 0x8007 ? id & 0xffff : id;
        const char *s = system_message(code);
        if (s) {
            char line[200];
            snprintf(line, sizeof line, "%s\r\n", s);
            text = bl_widen(line);
        }
    }
    struct text t = {0};
    if (!text) {
        bl_error(317);
        return t;
    }
    const uint64_t *slots = inserts && !(flags & 0x2000) ? *(const uint64_t **)inserts : inserts;
    t = expand(text, flags & 0x200, slots);
    free(text);
    return t;
}
uint32_t w_FormatMessageW(uint32_t flags, const void *source, uint32_t id, uint32_t language, wide *to, uint32_t room, void *inserts) {
    struct text t = message(flags, source, id, true, inserts);
    if (!t.s) return 0;
    if (flags & 0x100) {
        *(wide **)to = t.s;
        return t.n;
    }
    if (t.n >= room) {
        bl_error(122);
        free(t.s);
        return 0;
    }
    memcpy(to, t.s, 2 * (t.n + 1));
    free(t.s);
    return t.n;
}
uint32_t w_FormatMessageA(uint32_t flags, const void *source, uint32_t id, uint32_t language, char *to, uint32_t room, void *inserts) {
    struct text t = message(flags, source, id, false, inserts);
    if (!t.s) return 0;
    size_t n = bl_to_utf8(t.s, t.n, NULL, 0);
    char *s = malloc(n + 1);
    bl_to_utf8(t.s, t.n, s, n);
    s[n] = 0;
    free(t.s);
    if (flags & 0x100) {
        *(char **)to = s;
        return n;
    }
    if (n >= room) {
        bl_error(122);
        n = 0;
    } else {
        memcpy(to, s, n + 1);
    }
    free(s);
    return n;
}
