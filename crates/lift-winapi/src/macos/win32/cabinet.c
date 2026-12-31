// `cabinet.dll`'s reading of cabinets, through the functions that the program
// gives it for files and memory. Only cabinets that are stored or packed with
// MSZIP, and whole in one file, are read.
//
//= ptr FDICreate(i32, i32, i32, i32, i32, i32, i32, i32, ptr)
//= i32 FDIDestroy(ptr)
//= i32 FDICopy(ptr, ptr, ptr, i32, i32, i32, i32)
//= i32 FDIIsCabinet(ptr, i32, ptr)

#include <stdbool.h>
#include <string.h>
#include <zlib.h>
#include "guest.h"

extern _Thread_local void *bl_cpu __asm("_bl.cpu");
extern uint64_t bl_callback(void *cpu, uint64_t f, uint64_t a, uint64_t b, uint64_t c, uint64_t d) __asm("_bl.callback");

// What a program's `FDICreate` was given.
struct functions { uint32_t open, read, write, close, seek; };

struct functions *x_FDICreate(uint32_t allocate, uint32_t release, uint32_t open, uint32_t read, uint32_t write, uint32_t close,
                              uint32_t seek, uint32_t processor, void *error) {
    struct functions *f = guest_malloc(sizeof *f);
    *f = (struct functions){open, read, write, close, seek};
    return f;
}
int x_FDIDestroy(struct functions *f) {
    guest_free(f);
    return f != NULL;
}

static uint32_t call(uint32_t f, uint32_t a, uint32_t b, uint32_t c) { return bl_callback(bl_cpu, f, a, b, c, 0); }
// All of an open file, to be freed.
static uint8_t *contents(const struct functions *f, uint32_t file, uint32_t *size) {
    int length = call(f->seek, file, 0, 2);
    call(f->seek, file, 0, 0);
    *size = 0;
    if (length <= 0) return NULL;
    uint8_t *all = guest_malloc(length);
    int got = call(f->read, file, bl_guest(all), length);
    if (got > 0 && got <= length) *size = got;
    return all;
}

static uint32_t u16(const uint8_t *p) { return p[0] | p[1] << 8; }
static uint32_t u32(const uint8_t *p) { return u16(p) | (uint32_t)u16(p + 2) << 16; }

// The unpacked bytes of a folder, to be freed, or NULL.
static uint8_t *unpack(const uint8_t *c, uint32_t size, const uint8_t *folder, uint32_t reserved, uint32_t *length) {
    uint32_t block = u32(folder), blocks = u16(folder + 4), kind = u16(folder + 6) & 15;
    if (kind > 1) return NULL;
    uint8_t *out = guest_malloc((size_t)blocks * 0x8000 + 1);
    uint32_t done = 0;
    for (uint32_t i = 0; i < blocks; i++) {
        if ((uint64_t)block + 8 + reserved > size) break;
        uint32_t packed = u16(c + block + 4), unpacked = u16(c + block + 6), from = block + 8 + reserved;
        if ((uint64_t)from + packed > size || unpacked > 0x8000) break;
        block = from + packed;
        if (kind == 0) {
            if (packed != unpacked) break;
            memcpy(out + done, c + from, packed);
        } else {
            // Each block of MSZIP is "CK" and deflate, which may look back into
            // the blocks before it.
            z_stream z = {.next_in = (Bytef *)c + from + 2, .avail_in = packed - 2, .next_out = out + done, .avail_out = unpacked};
            if (packed < 2 || memcmp(c + from, "CK", 2) || inflateInit2(&z, -15) != Z_OK) break;
            uint32_t back = done < 0x8000 ? done : 0x8000;
            if (back) inflateSetDictionary(&z, out + done - back, back);
            int r = inflate(&z, Z_FINISH);
            inflateEnd(&z);
            if (r != Z_STREAM_END || z.avail_out) break;
        }
        done += unpacked;
        if (i + 1 == blocks) return *length = done, out;
    }
    if (!blocks) return *length = 0, out;
    guest_free(out);
    return NULL;
}

// `FDINOTIFICATION`, and what the program's function says of it.
static int notify(uint32_t to, uint32_t kind, uint32_t size, const char *name, uint32_t user, uint32_t file, const uint8_t *stamp) {
    uint32_t *n = guest_calloc(1, 40 + 1);
    uint32_t empty = bl_guest((uint8_t *)n + 40);
    n[0] = size, n[1] = name ? bl_guest(name) : empty, n[2] = n[3] = empty, n[4] = user, n[5] = file;
    if (stamp) memcpy(n + 6, stamp, 6);
    int answer = bl_callback(bl_cpu, to, kind, bl_guest(n), 0, 0);
    guest_free(n);
    return answer;
}

// The files of a cabinet, unpacked through the program's functions.
static int copy(const struct functions *f, const uint8_t *c, uint32_t size, uint32_t tell, uint32_t user) {
    if (size < 40 || memcmp(c, "MSCF", 4)) return 0;
    uint32_t folders = u16(c + 26), files = u16(c + 28), flags = u16(c + 30);
    uint32_t at = 36, in_folder = 0, in_data = 0;
    if (flags & 4) in_folder = c[38], in_data = c[39], at = 40 + u16(c + 36);
    // Parts of a set are not followed.
    if (flags & 3 || folders > 0x400 || (uint64_t)at + (uint64_t)folders * (8 + in_folder) > size) return 0;
    uint32_t first = at, file = u32(c + 16), held = 0xffffffff, length = 0;
    uint8_t *data = NULL;
    // `fdintCABINET_INFO`.
    notify(tell, 0, 0, NULL, user, 0, NULL);
    for (uint32_t i = 0; i < files; i++) {
        if ((uint64_t)file + 17 > size) break;
        uint32_t wanted = u32(c + file), start = u32(c + file + 4), folder = u16(c + file + 8);
        const uint8_t *stamp = c + file + 10;
        const char *name = (const char *)c + file + 16;
        size_t n = strnlen(name, size - file - 16);
        if (n == size - file - 16) break;
        file += 17 + n;
        if (folder != held) {
            guest_free(data);
            data = folder < folders ? unpack(c, size, c + first + folder * (8 + in_folder), in_data, &length) : NULL;
            held = folder;
        }
        if (!data || (uint64_t)start + wanted > length) break;
        char *named = guest_strdup(name);
        // `fdintCOPY_FILE`, which answers with where to write it, or 0 to skip.
        int out = notify(tell, 2, wanted, named, user, 0, stamp);
        bool done = out != -1;
        if (out != 0 && out != -1) {
            if (wanted) done = call(f->write, out, bl_guest(data + start), wanted) == wanted;
            // `fdintCLOSE_FILE_INFO`: the program closes it.
            done &= notify(tell, 3, 0, named, user, out, stamp) != 0;
        }
        guest_free(named);
        if (!done) break;
        if (i + 1 == files) return guest_free(data), 1;
    }
    guest_free(data);
    return !files;
}
int x_FDICopy(const struct functions *f, const char *name, const char *folder, uint32_t how, uint32_t tell, uint32_t decrypt, uint32_t user) {
    char *path = guest_malloc(strlen(folder) + strlen(name) + 1);
    strcpy(stpcpy(path, folder), name);
    // `_O_BINARY | _O_RDONLY`.
    uint32_t file = call(f->open, bl_guest(path), 0x8000, 0), size;
    guest_free(path);
    if (file == 0xffffffff) return 0;
    uint8_t *all = contents(f, file, &size);
    call(f->close, file, 0, 0);
    int result = all && copy(f, all, size, tell, user);
    guest_free(all);
    return result;
}
int x_FDIIsCabinet(const struct functions *f, uint32_t file, uint8_t *to) {
    uint32_t size;
    uint8_t *all = contents(f, file, &size);
    int result = size >= 36 && !memcmp(all, "MSCF", 4);
    if (result && to) {
        // `FDICABINETINFO`.
        memset(to, 0, 28);
        memcpy(to, all + 8, 4);
        static const int from[] = {26, 28, 32, 34};
        for (int i = 0; i < 4; i++) memcpy(to + 4 + 2 * i, all + from[i], 2);
    }
    guest_free(all);
    return result;
}
