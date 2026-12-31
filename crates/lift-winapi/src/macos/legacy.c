// Calls of programs from before Windows had better ones: settings files, the
// file functions of 16 bits and some odds and ends. The same for both widths.
//
#include "windows_api.h"
#include <copyfile.h>
#include <arpa/inet.h>
#include <ctype.h>
#include <fcntl.h>
#include <sys/mount.h>
#include <sys/param.h>
#include <sys/stat.h>
#include <unistd.h>

// A new string of up to three put into a pattern.
static char *entry(const char *pattern, const char *a, const char *b, const char *c) {
    int n = snprintf(NULL, 0, pattern, a, b, c);
    char *s = malloc(n + 1);
    snprintf(s, n + 1, pattern, a, b, c);
    return s;
}

//= ptr lstrcpynA(ptr, ptr, i32)
char *w_lstrcpynA(char *to, const char *from, int room) {
    if (!to || !from) return NULL;
    if (room > 0) {
        size_t n = strnlen(from, room - 1);
        memmove(to, from, n);
        to[n] = 0;
    }
    return to;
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
int64_t w__lopen(const char *path, int how) { return old_open(path, access_of(how)); }
//= i64 _lcreat(path, i32)
int64_t w__lcreat(const char *path, int attributes) { return old_open(path, O_RDWR | O_CREAT | O_TRUNC); }
//= i32 _lclose(i64)
int w__lclose(int64_t h) { return old_file(h) > 2 && !close(old_file(h)) ? 0 : -1; }
//= i32 _lread|_hread(i64, ptr, i32)
int w__lread(int64_t h, void *to, uint32_t n) { return read(old_file(h), to, n); }
int w__hread(int64_t h, void *to, uint32_t n) { return w__lread(h, to, n); }
//= i32 _lwrite|_hwrite(i64, ptr, i32)
int w__lwrite(int64_t h, const void *from, uint32_t n) {
    // Writing nothing cuts the file here.
    if (!n) return ftruncate(old_file(h), lseek(old_file(h), 0, SEEK_CUR)) ? -1 : 0;
    return write(old_file(h), from, n);
}
int w__hwrite(int64_t h, const void *from, uint32_t n) { return w__lwrite(h, from, n); }
//= i32 _llseek(i64, i32, i32)
int w__llseek(int64_t h, int to, int how) { return lseek(old_file(h), to, how); }

struct open_information { uint8_t size, fixed; uint16_t error, reserved[2]; char path[128]; };
//= i64 OpenFile(ptr, ptr, i32)
int64_t w_OpenFile(const char *name, struct open_information *info, uint32_t how) {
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
    free(path);
    return r;
}


// ---- Settings files -----------------------------------------------------------

// A file as a whole, and where a name is in it.
static char *read_whole(const char *windows) {
    char *path = bl_path(windows ? windows : "win.ini");
    FILE *f = fopen(path, "rb");
    free(path);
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
int w_GetPrivateProfileStringA(const char *section, const char *key, const char *otherwise, char *to, int room, const char *file) {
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
int w_GetPrivateProfileIntA(const char *section, const char *key, int otherwise, const char *file) {
    char *text = read_whole(file);
    struct line at;
    const char *value, *end;
    int r = section && key && find_key(text, section, key, &at, &value, &end) ? (int)strtol(value, NULL, 10) : otherwise;
    free(text);
    return r;
}
//= i32 GetPrivateProfileSectionNamesA(ptr, i32, ptr)
int w_GetPrivateProfileSectionNamesA(char *to, int room, const char *file) {
    char *text = read_whole(file);
    int n = give_names(text, NULL, to, room);
    free(text);
    return n;
}
// Put the text in place of what is between two points of the file.
static int replace(const char *file, const char *text, const char *from, const char *to, const char *put) {
    char *path = bl_path(file ? file : "win.ini");
    FILE *f = fopen(path, "wb");
    free(path);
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
int w_WritePrivateProfileStringA(const char *section, const char *key, const char *value, const char *file) {
    if (!section) return 1;
    char *text = read_whole(file), *put = NULL;
    struct line at;
    const char *v, *end, *from = NULL, *to = NULL;
    if (key && find_key(text, section, key, &at, &v, &end)) {
        from = at.start, to = at.next;
        if (value) put = entry("%s=%s\r\n", key, value, NULL);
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
        else if (value && start) from = to = line_at(start).next, put = entry("%s=%s\r\n", key, value, NULL);
        else if (value) {
            from = to = text + strlen(text);
            char *head = entry("%s[%s]\r\n", *text && to[-1] != '\n' ? "\r\n" : "", section, NULL);
            char *line = entry("%s=%s\r\n", key, value, NULL);
            put = entry("%s%s", head, line, NULL);
            free(head), free(line);
        }
    }
    int r = from ? replace(file, text, from, to, put ? put : "") : 1;
    free(put);
    free(text);
    return r;
}
//= i32 GetProfileStringA(ptr, ptr, ptr, ptr, i32)
int w_GetProfileStringA(const char *section, const char *key, const char *otherwise, char *to, int room) {
    return w_GetPrivateProfileStringA(section, key, otherwise, to, room, NULL);
}
//= i32 GetProfileIntA(ptr, ptr, i32)
int w_GetProfileIntA(const char *section, const char *key, int otherwise) { return w_GetPrivateProfileIntA(section, key, otherwise, NULL); }
//= i32 WriteProfileStringA(ptr, ptr, ptr)
int w_WriteProfileStringA(const char *section, const char *key, const char *value) {
    return w_WritePrivateProfileStringA(section, key, value, NULL);
}


// ---- Files and drives ---------------------------------------------------------

//= i32 GetDiskFreeSpaceA(ptr, ptr, ptr, ptr, ptr)
int w_GetDiskFreeSpaceA(const char *root, uint32_t *sectors, uint32_t *bytes, uint32_t *free_clusters, uint32_t *clusters) {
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
int w_GetTempFileNameA(const char *directory, const char *prefix, uint32_t unique, char *to) {
    for (uint32_t n = unique ? unique : 1; n < 0x10000; n++) {
        snprintf(to, 260, "C:\\tmp\\%.3s%X.tmp", prefix ? prefix : "", n);
        if (unique) return n;
        char *path = bl_path(to);
        int f = open(path, O_WRONLY | O_CREAT | O_EXCL, 0666);
        free(path);
        if (f >= 0) return close(f), n;
    }
    return 0;
}

// Programs of Windows cannot be run.
//= i32 WinExec(ptr, i32)
int w_WinExec(const char *command, int show) {
    fprintf(stderr, "binlift: the program starts %s, which is a Windows program and cannot be run from here\n", command);
    return 2;
}

// ---- Sockets ------------------------------------------------------------------
//
// None can be made, so a program finds no network.

//= i64 socket#23(i32, i32, i32) => -1
//= i32 connect#4(i64, ptr, i32) => -1
//= i32 send#19|recv#16(i64, ptr, i32, i32) => -1
//= i32 closesocket#3(i64) => -1
#undef htons
//= i32 htons#9(i32) = w_htons
uint32_t w_htons(uint32_t v) { return __builtin_bswap16((uint16_t)v); }
//= i32 inet_addr#11(ptr) = w_inet_addr
uint32_t w_inet_addr(const char *text) {
    struct in_addr a;
    return text && inet_aton(text, &a) ? a.s_addr : 0xffffffff;
}

//= i64 accept#1(i64, ptr, ptr) => -1
//= i32 bind#2(i64, ptr, i32) => -1
//= i32 ioctlsocket#10(i64, i32, ptr) => -1
//= i32 listen#13(i64, i32) => -1
//= i32 recvfrom#17(i64, ptr, i32, i32, ptr, ptr) => -1
//= i32 select#18(i32, ptr, ptr, ptr, ptr) => -1
//= i32 sendto#20(i64, ptr, i32, i32, ptr, i32) => -1
//= i32 setsockopt#21(i64, i32, i32, ptr, i32) => -1
//= ptr gethostbyname#52(ptr) => 0
//= i32 WSASetBlockingHook#109(ptr) => 0
//= i32 WSAUnhookBlockingHook#110() => 0
//= i32 WSACancelBlockingCall#113() => 0
//= i32 ntohs#15(i32) = w_htons
#undef htonl
#undef ntohl
//= i32 htonl#8|ntohl#14(i32) = w_htonl
//= ptr inet_ntoa#12(i32) = w_inet_ntoa
char *w_inet_ntoa(uint32_t address) {
    static char *text;
    if (!text) text = malloc(16);
    const uint8_t *b = (const uint8_t *)&address;
    snprintf(text, 16, "%u.%u.%u.%u", b[0], b[1], b[2], b[3]);
    return text;
}
uint32_t w_htonl(uint32_t v) { return __builtin_bswap32(v); }
