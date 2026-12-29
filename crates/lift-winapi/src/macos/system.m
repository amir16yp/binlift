// What the computer is and what is on it: folders, drives, variables, mapped
// files and other processes.
//
//= i32 GetSystemDirectoryW|GetSystemWow64DirectoryW(ptr, i32) = w_GetSystemDirectoryW
//= i32 GetSystemDirectoryA(ptr, i32)
//= i32 GetWindowsDirectoryA(ptr, i32)
//= i32 GetVolumeInformationA(ptr, ptr, i32, ptr, ptr, ptr, ptr, i32)
//= i32 GetLogicalDriveStringsA(i32, ptr)
//= i32 ExpandEnvironmentStringsA(ptr, ptr, i32)
//= i64 CreateFileMappingA(i64, ptr, i32, i32, i32, ptr)
//= i64 OpenFileMappingA(i32, i32, ptr)
//= i32 GetWindowsDirectoryW|GetSystemWindowsDirectoryW(ptr, i32) = w_GetWindowsDirectoryW
//= i32 ExpandEnvironmentStringsW(ptr, ptr, i32)
//= i32 GetComputerNameW(ptr, ptr)
//= i32 GetComputerNameExW(i32, ptr, ptr)
//= i32 GetDriveTypeW(ptr)
//= i32 GetLogicalDrives() => 4
//= i32 GetLogicalDriveStringsW(i32, ptr)
//= i32 GetDiskFreeSpaceExW(ptr, ptr, ptr, ptr)
//= i32 GetVolumeInformationW(ptr, ptr, i32, ptr, ptr, ptr, ptr, i32)
//= i32 QueryDosDeviceW(ptr, ptr, i32)
//= i32 SearchPathW(ptr, ptr, ptr, i32, ptr, ptr)
//= i32 GetTempFileNameW(ptr, ptr, i32, ptr)
//= ptr lstrcpynW(ptr, ptr, i32)
//= i32 GetSystemPowerStatus(ptr)
//= i32 GetPriorityClass(i64) => 32
//= i32 SetPriorityClass(i64, i32) => 1
//= i32 SetProcessAffinityMask(i64, i64) => 1
//= i32 GetProcessAffinityMask(i64, ptr, ptr)
//= i32 GetProcessTimes(i64, ptr, ptr, ptr, ptr)
//= i32 ProcessIdToSessionId(i32, ptr)
//= i64 OpenProcess(i32, i32, i32) => 0
//= i32 CreateProcessW(ptr, ptr, ptr, ptr, i32, i32, ptr, ptr, ptr, ptr)
//= i32 DeviceIoControl(i64, i32, ptr, i32, ptr, i32, ptr, ptr)
//= i32 K32GetProcessImageFileNameW(i64, ptr, i32) => 0
//= i32 FlushInstructionCache(i64, ptr, i64) => 1
//= i32 GetCPInfoExW(i32, i32, ptr)
//= i64 CreateFileMappingW(i64, ptr, i32, i32, i32, ptr)
//= ptr MapViewOfFile(i64, i32, i32, i32, i64)
//= i32 UnmapViewOfFile(ptr)

#include "windows_api.h"
#import <Foundation/Foundation.h>
#include <fcntl.h>
#include <mach/mach_time.h>
#include <sys/mman.h>
#include <sys/resource.h>
#include <sys/stat.h>
#include <sys/statvfs.h>
#include <sys/sysctl.h>
#include <unistd.h>

int w_GetSystemDirectoryW(utf16 *to, int room) { return bl_give("C:\\Windows\\System32", to, room, true); }
int w_GetSystemDirectoryA(char *to, int room) { return bl_give("C:\\Windows\\System32", to, room, false); }
int w_GetWindowsDirectoryW(utf16 *to, int room) { return bl_give("C:\\Windows", to, room, true); }

// Names between percent signs are replaced, if there are such variables.
int w_ExpandEnvironmentStringsW(const utf16 *from, utf16 *to, int room) {
    @autoreleasepool {
        NSString *s = [NSString stringWithCharacters:from length:bl_wcslen(from)];
        NSArray *parts = [s componentsSeparatedByString:@"%"];
        NSMutableString *out = [NSMutableString stringWithString:parts[0]];
        for (NSUInteger i = 1; i < parts.count; i++) {
            const char *value = i + 1 < parts.count ? getenv([parts[i] UTF8String]) : NULL;
            if (value) {
                [out appendString:@(value)];
                [out appendString:parts[++i]];
            } else {
                [out appendFormat:@"%%%@", parts[i]];
            }
        }
        int need = (int)out.length + 1;
        if (to && room >= need) {
            [out getCharacters:to range:NSMakeRange(0, out.length)];
            to[out.length] = 0;
        }
        return need;
    }
}
int w_GetComputerNameW(utf16 *to, uint32_t *room) {
    char name[256] = "";
    gethostname(name, sizeof name - 1);
    strtok(name, ".");
    int n = bl_give(name, to, *room, true);
    bool ok = n < (int)*room;
    *room = n;
    return ok;
}
int w_GetComputerNameExW(int kind, utf16 *to, uint32_t *room) { return w_GetComputerNameW(to, room); }

// There is one drive, and it is fixed.
int w_GetDriveTypeW(const utf16 *root) { return 3; }
int w_GetLogicalDriveStringsW(int room, utf16 *to) {
    static const utf16 drives[] = {'C', ':', '\\', 0, 0};
    if (room >= 5) memcpy(to, drives, sizeof drives);
    return 4;
}
int w_GetDiskFreeSpaceExW(const utf16 *name, uint64_t *available, uint64_t *total, uint64_t *free_) {
    char *p = name ? unix_path(name) : strdup(".");
    struct statvfs s;
    int r = statvfs(p, &s);
    free(p);
    if (r) {
        bl_fail();
        return 0;
    }
    if (available) *available = (uint64_t)s.f_bavail * s.f_frsize;
    if (total) *total = (uint64_t)s.f_blocks * s.f_frsize;
    if (free_) *free_ = (uint64_t)s.f_bfree * s.f_frsize;
    return 1;
}
int w_GetVolumeInformationW(const utf16 *root, utf16 *name, int name_room, uint32_t *serial, uint32_t *longest,
                            uint32_t *flags, utf16 *system, int system_room) {
    if (name && name_room) bl_give("Macintosh HD", name, name_room, true);
    if (serial) *serial = 0x1234abcd;
    if (longest) *longest = 255;
    if (flags) *flags = 6;
    if (system && system_room) bl_give("NTFS", system, system_room, true);
    return 1;
}
int w_QueryDosDeviceW(const utf16 *name, utf16 *to, int room) {
    bl_error(2);
    return 0;
}
int w_SearchPathW(const utf16 *path, const utf16 *file, const utf16 *extension, int room, utf16 *to, stored *part) {
    char *name = unix_path(file);
    bool found = !access(name, F_OK);
    char *w = found ? bl_windows_path(name) : 0;
    free(name);
    if (!found) {
        bl_error(2);
        return 0;
    }
    int n = bl_give(w, to, room, true);
    free(w);
    if (part && n < room) {
        utf16 *name_part = to;
        for (utf16 *s = to; *s; s++)
            if (*s == '\\') name_part = s + 1;
        *part = as_stored(name_part);
    }
    return n;
}
int w_GetTempFileNameW(const utf16 *directory, const utf16 *prefix, int unique, utf16 *to) {
    char *d = unix_path(directory), *pre = bl_narrow(prefix), name[1024];
    for (unsigned n = unique ? unique : (unsigned)arc4random(); ; n++) {
        snprintf(name, sizeof name, "%s/%.3s%X.TMP", d, pre, n & 0xffff);
        if (unique) break;
        int fd = open(name, O_CREAT | O_EXCL | O_WRONLY, 0600);
        if (fd >= 0) {
            close(fd);
            unique = n & 0xffff;
            break;
        }
    }
    free(d);
    free(pre);
    char *w = bl_windows_path(name);
    bl_give(w, to, 260, true);
    free(w);
    return unique;
}
utf16 *w_lstrcpynW(utf16 *to, const utf16 *from, int room) {
    int i = 0;
    for (; i < room - 1 && from[i]; i++) to[i] = from[i];
    if (room > 0) to[i] = 0;
    return to;
}
// On mains, with no battery.
int w_GetSystemPowerStatus(uint8_t *to) {
    memset(to, 0, 12);
    to[0] = 1, to[1] = 128, to[2] = 255;
    memset(to + 4, 0xff, 8);
    return 1;
}
int w_GetProcessAffinityMask(uint64_t process, stored *mine, stored *all) {
    long n = sysconf(_SC_NPROCESSORS_ONLN);
    *mine = *all = n >= 8 * (long)sizeof(stored) ? (stored)~0ull : (stored)((1ull << n) - 1);
    return 1;
}
static uint64_t hundreds(struct timeval t) { return (uint64_t)t.tv_sec * 10000000 + t.tv_usec * 10; }
int w_GetProcessTimes(uint64_t process, uint64_t *created, uint64_t *exited, uint64_t *kernel, uint64_t *user) {
    struct rusage u;
    getrusage(RUSAGE_SELF, &u);
    *created = *exited = 0;
    *kernel = hundreds(u.ru_stime);
    *user = hundreds(u.ru_utime);
    return 1;
}
int w_ProcessIdToSessionId(int process, uint32_t *session) { return *session = 1, 1; }
// Programs of Windows cannot be started; ones that were recompiled are
// started as any program of macOS.
int w_CreateProcessW(const utf16 *name, utf16 *line, void *a, void *b, int inherit, int flags, void *environment,
                     const utf16 *directory, void *startup, void *information) {
    bl_error(2);
    return 0;
}
int w_DeviceIoControl(uint64_t h, int code, void *in, int in_size, void *out, int out_size, uint32_t *returned, void *overlapped) {
    if (returned) *returned = 0;
    bl_error(1);
    return 0;
}
// Every code page is UTF-8.
int w_GetCPInfoExW(int page, int flags, uint8_t *to) {
    memset(to, 0, 544);
    *(uint32_t *)to = 4;
    to[4] = '?';
    *(uint16_t *)(to + 18) = '?';
    *(uint32_t *)(to + 20) = 65001;
    bl_give("65001 (UTF-8)", to + 24, 260, true);
    return 1;
}

// ---- Mapped files ----------------------------------------------------------

// A mapping is a file of its own to the system, so that closing its handle is
// closing any other. Handles of files are four times one more than the number.
int64_t w_CreateFileMappingW(uint64_t file, void *security, int protect, uint32_t high, uint32_t low, const utf16 *name) {
    uint64_t size = (uint64_t)high << 32 | low;
    int fd;
    if (file == ~0ull) {
        char temporary[] = "/tmp/binlift.XXXXXX";
        fd = mkstemp(temporary);
        if (fd >= 0) unlink(temporary);
    } else {
        fd = dup((int)file / 4 - 1);
    }
    struct stat s;
    if (fd < 0 || fstat(fd, &s) || ((uint64_t)s.st_size < size && ftruncate(fd, size))) {
        bl_fail();
        if (fd >= 0) close(fd);
        return 0;
    }
    return (fd + 1) * 4;
}
static struct view { void *at; size_t size; } views[256];
void *w_MapViewOfFile(uint64_t mapping, uint32_t access, uint32_t high, uint32_t low, uint64_t size) {
    int fd = (int)mapping / 4 - 1;
    uint64_t from = (uint64_t)high << 32 | low;
    struct stat s;
    if (!size && !fstat(fd, &s)) size = s.st_size - from;
    int how = access & 2 ? PROT_READ | PROT_WRITE : PROT_READ;
    void *at = mmap(NULL, size, how, access == 1 ? MAP_PRIVATE : MAP_SHARED, fd, from);
    if (at == MAP_FAILED) {
        bl_fail();
        return 0;
    }
    for (int i = 0; i < 256; i++)
        if (!views[i].at) {
            views[i] = (struct view){at, size};
            break;
        }
    return at;
}
int w_UnmapViewOfFile(void *at) {
    for (int i = 0; i < 256; i++)
        if (views[i].at == at) {
            munmap(at, views[i].size);
            views[i].at = 0;
            return 1;
        }
    bl_error(487);
    return 0;
}

// ---- With narrow text -------------------------------------------------------

int w_GetLogicalDriveStringsA(int room, char *to) {
    if (room >= 5) memcpy(to, "C:\\\0", 5);
    return 4;
}
int w_GetVolumeInformationA(const char *root, char *name, int name_room, uint32_t *serial, uint32_t *longest,
                            uint32_t *flags, char *system, int system_room) {
    if (name && name_room) bl_give("Macintosh HD", name, name_room, false);
    if (serial) *serial = 0x1234abcd;
    if (longest) *longest = 255;
    if (flags) *flags = 6;
    if (system && system_room) bl_give("NTFS", system, system_room, false);
    return 1;
}

int w_GetWindowsDirectoryA(char *to, int room) { return bl_give("C:\\Windows", to, room, false); }
int w_ExpandEnvironmentStringsA(const char *from, char *to, int room) {
    utf16 *w = bl_widen(from);
    int n = w_ExpandEnvironmentStringsW(w, NULL, 0);
    utf16 *out = malloc(n * sizeof *out);
    w_ExpandEnvironmentStringsW(w, out, n);
    char *s = bl_narrow(out);
    int need = (int)strlen(s) + 1;
    if (to && room >= need) memcpy(to, s, need);
    free(w), free(out), free(s);
    return need;
}
int64_t w_CreateFileMappingA(uint64_t file, void *security, int protect, uint32_t high, uint32_t low, const char *name) {
    utf16 *w = name ? bl_widen(name) : NULL;
    int64_t r = w_CreateFileMappingW(file, security, protect, high, low, w);
    free(w);
    return r;
}
// Mappings have no names, so there is none to find.
int64_t w_OpenFileMappingA(uint32_t access, int inherit, const char *name) {
    bl_error(2);
    return 0;
}
