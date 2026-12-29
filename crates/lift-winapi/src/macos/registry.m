// The registry, in a property list.
//
// It is ~/Library/Application Support/binlift/registry.plist, or the file that
// $BINLIFT_REGISTRY names, and all lifted programs share it.
//
//= i32 RegOpenKeyExW(i64, ptr, i32, i32, ptr)
//= i32 RegCreateKeyExW(i64, ptr, i32, ptr, i32, i32, ptr, ptr, ptr)
//= i32 RegCloseKey(i64)
//= i32 RegFlushKey(i64) => 0
//= i32 RegQueryValueExW(i64, ptr, ptr, ptr, ptr, ptr)
//= i32 RegGetValueW(i64, ptr, ptr, i32, ptr, ptr, ptr)
//= i32 RegSetValueExW(i64, ptr, i32, i32, ptr, i32)
//= i32 RegDeleteValueW(i64, ptr)
//= i32 RegDeleteKeyW(i64, ptr)
//= i32 RegEnumKeyExW(i64, i32, ptr, ptr, ptr, ptr, ptr, ptr)
//= i32 RegEnumValueW(i64, i32, ptr, ptr, ptr, ptr, ptr, ptr)
//= i32 RegOpenKeyW(i64, ptr, ptr)
//= i32 RegCreateKeyW(i64, ptr, ptr)
//= i32 RegOpenKeyExA(i64, ptr, i32, i32, ptr)
//= i32 RegEnumKeyExA(i64, i32, ptr, ptr, ptr, ptr, ptr, ptr)
//= i32 RegCreateKeyExA(i64, ptr, i32, ptr, i32, i32, ptr, ptr, ptr)
//= i32 RegQueryValueExA(i64, ptr, ptr, ptr, ptr, ptr)
//= i32 RegSetValueExA(i64, ptr, i32, i32, ptr, i32)
//= i32 RegQueryInfoKeyW(i64, ptr, ptr, ptr, ptr, ptr, ptr, ptr, ptr, ptr, ptr, ptr)
//= i32 SHDeleteKeyW(i64, ptr)
//= i32 RegLoadKeyW|RegUnLoadKeyW|RegSaveKeyW|RegRestoreKeyW(i64, ptr, ptr) => 5
//= i32 RegOpenKeyA(i64, ptr, ptr)
//= i32 RegCreateKeyA(i64, ptr, ptr)
//= i32 RegQueryValueA(i64, ptr, ptr, ptr)
//= i32 RegSetValueA(i64, ptr, i32, ptr, i32)
//= i32 RegDeleteValueA(i64, ptr)
//= i32 RegDeleteKeyA(i64, ptr)

#include "windows_api.h"
#import <Foundation/Foundation.h>
#include <fcntl.h>
#include <sys/file.h>
#include <sys/stat.h>
#include <unistd.h>

enum { MISSING = 2, BAD_HANDLE = 6, BAD_ARGUMENT = 87, MORE = 234, NO_MORE = 259 };

// Keys by their path in lower case: "name" as it was written, and "values" by
// name in lower case, each with its name, type and data.
static NSMutableDictionary *keys;

static NSString *place(void) {
    static NSString *path;
    if (!path) {
        const char *set = getenv("BINLIFT_REGISTRY");
        path = [set ? @(set) : [NSHomeDirectory() stringByAppendingPathComponent:@"Library/Application Support/binlift/registry.plist"] retain];
    }
    return path;
}
// Other programs may have written to it.
static void load(void) {
    static struct timespec seen;
    static ino_t file;
    struct stat s = {0};
    bool there = !stat(place().fileSystemRepresentation, &s);
    if (keys && s.st_ino == file && !memcmp(&seen, &s.st_mtimespec, sizeof seen)) return;
    seen = s.st_mtimespec;
    file = s.st_ino;
    NSData *d = there ? [NSData dataWithContentsOfFile:place()] : nil;
    id all = d ? [NSPropertyListSerialization propertyListWithData:d options:NSPropertyListMutableContainers format:NULL error:NULL] : nil;
    [keys release];
    keys = [([all isKindOfClass:NSMutableDictionary.class] ? all : [NSMutableDictionary dictionary]) retain];
}
// Change it while no other program does.
static int change(int (^how)(void)) {
    [NSFileManager.defaultManager createDirectoryAtPath:place().stringByDeletingLastPathComponent
                            withIntermediateDirectories:YES attributes:nil error:NULL];
    int lock = open([place() stringByAppendingString:@".lock"].fileSystemRepresentation, O_CREAT | O_RDWR | O_CLOEXEC, 0600);
    if (lock >= 0) flock(lock, LOCK_EX);
    load();
    int r = how();
    if (!r) {
        NSData *d = [NSPropertyListSerialization dataWithPropertyList:keys format:NSPropertyListXMLFormat_v1_0 options:0 error:NULL];
        if (![d writeToFile:place() atomically:YES]) r = 5;
    }
    if (lock >= 0) close(lock);
    return r;
}

// ---- Handles ---------------------------------------------------------------

// Open keys are paths; the handles look like no pointer of the program.
static NSMutableDictionary *opened;

static NSString *text(const utf16 *s) { return s ? [NSString stringWithCharacters:s length:bl_wcslen(s)] : @""; }
static NSString *path_of(uint64_t key, const utf16 *sub) {
    static NSString *const roots[] = {@"HKCR", @"HKCU", @"HKLM", @"HKU", @"HKPD", @"HKCC"};
    uint32_t n = (uint32_t)key - 0x80000000u;
    NSString *p = n < 6 ? roots[n] : opened[@(key)];
    if (!p) return nil;
    for (NSString *part in [text(sub) componentsSeparatedByString:@"\\"])
        if (part.length) p = [p stringByAppendingFormat:@"\\%@", part];
    return p;
}
static uint64_t new_key(NSString *path) {
    static uint64_t next = 0x5000;
    if (!opened) opened = [NSMutableDictionary new];
    opened[@(next += 4)] = path;
    return next;
}
int w_RegCloseKey(uint64_t key) {
    @autoreleasepool {
        [opened removeObjectForKey:@(key)];
        return 0;
    }
}

// What the system itself would have there.
static NSDictionary *built_in(NSString *path, NSString *name) {
    if ([path isEqual:@"hkcu\\software\\microsoft\\windows\\currentversion\\themes\\personalize"] &&
        ([name isEqual:@"appsuselighttheme"] || [name isEqual:@"systemuseslighttheme"])) {
        uint32_t light = ![[NSUserDefaults.standardUserDefaults stringForKey:@"AppleInterfaceStyle"] isEqual:@"Dark"];
        return @{@"name": name, @"type": @4, @"data": [NSData dataWithBytes:&light length:4]};
    }
    return nil;
}
static bool exists(NSString *path) {
    NSString *p = path.lowercaseString;
    return ![p containsString:@"\\"] || keys[p] || [p isEqual:@"hkcu\\software\\microsoft\\windows\\currentversion\\themes\\personalize"];
}
static NSDictionary *value_of(NSString *path, const utf16 *name) {
    NSString *p = path.lowercaseString, *n = text(name).lowercaseString;
    return keys[p][@"values"][n] ?: built_in(p, n);
}

// ---- Functions -------------------------------------------------------------

int w_RegOpenKeyExW(uint64_t key, const utf16 *sub, uint32_t options, uint32_t access, uint64_t *to) {
    @autoreleasepool {
        load();
        *to = 0;
        NSString *p = path_of(key, sub);
        if (!p) return BAD_HANDLE;
        if (!exists(p)) return MISSING;
        *to = new_key(p);
        return 0;
    }
}
int w_RegCreateKeyExW(uint64_t key, const utf16 *sub, uint32_t reserved, const utf16 *class, uint32_t options, uint32_t access,
                      const void *security, uint64_t *to, uint32_t *made) {
    @autoreleasepool {
        NSString *p = path_of(key, sub);
        if (!p) return BAD_HANDLE;
        load();
        bool there = exists(p);
        int r = there ? 0 : change(^{
            // With all keys above it.
            NSArray *parts = [p componentsSeparatedByString:@"\\"];
            for (NSUInteger n = 2; n <= parts.count; n++) {
                NSString *q = [[parts subarrayWithRange:NSMakeRange(0, n)] componentsJoinedByString:@"\\"];
                if (!keys[q.lowercaseString])
                    keys[q.lowercaseString] = [NSMutableDictionary dictionaryWithDictionary:@{@"name": parts[n - 1], @"values": [NSMutableDictionary dictionary]}];
            }
            return 0;
        });
        if (r) return r;
        *to = new_key(p);
        if (made) *made = there ? 2 : 1;
        return 0;
    }
}

static int give(NSData *d, void *to, uint32_t *size) {
    uint32_t have = to && size ? *size : 0;
    if (size) *size = (uint32_t)d.length;
    if (!to) return 0;
    if (have < d.length) return MORE;
    memcpy(to, d.bytes, d.length);
    return 0;
}
int w_RegQueryValueExW(uint64_t key, const utf16 *name, void *reserved, uint32_t *type, void *to, uint32_t *size) {
    @autoreleasepool {
        load();
        NSString *p = path_of(key, NULL);
        if (!p) return BAD_HANDLE;
        NSDictionary *v = value_of(p, name);
        if (!v) return MISSING;
        if (type) *type = [v[@"type"] unsignedIntValue];
        return give(v[@"data"], to, size);
    }
}
// The flags have a bit for each type that is wanted.
int w_RegGetValueW(uint64_t key, const utf16 *sub, const utf16 *name, uint32_t flags, uint32_t *type, void *to, uint32_t *size) {
    @autoreleasepool {
        load();
        NSString *p = path_of(key, sub);
        if (!p) return BAD_HANDLE;
        NSDictionary *v = value_of(p, name);
        if (!v) return MISSING;
        uint32_t t = [v[@"type"] unsignedIntValue], bytes = (uint32_t)[v[@"data"] length];
        static const uint8_t bits[] = {1, 2, 4, 8, 0x10, 0, 0, 0x20, 0, 0, 0, 0x40};
        // Text whose variables are to be replaced counts as text.
        uint32_t bit = t == 2 && !(flags & 0x10000000) ? 2 : t < 12 ? bits[t] : 0;
        bool sized = !(flags & 0xffff & ~0x18) ? bytes == 4 : !(flags & 0xffff & ~0x48) ? bytes == 8 : true;
        if (!(flags & bit) || !sized) return 1630;
        if (type) *type = t;
        return give(v[@"data"], to, size);
    }
}
int w_RegSetValueExW(uint64_t key, const utf16 *name, uint32_t reserved, uint32_t type, const void *from, uint32_t size) {
    @autoreleasepool {
        NSString *p = path_of(key, NULL).lowercaseString, *n = text(name);
        if (!p) return BAD_HANDLE;
        NSData *d = [NSData dataWithBytes:from length:size];
        return change(^{
            if (!keys[p]) keys[p] = [NSMutableDictionary dictionaryWithDictionary:@{@"name": p, @"values": [NSMutableDictionary dictionary]}];
            keys[p][@"values"][n.lowercaseString] = @{@"name": n, @"type": @(type), @"data": d};
            return 0;
        });
    }
}
int w_RegDeleteValueW(uint64_t key, const utf16 *name) {
    @autoreleasepool {
        NSString *p = path_of(key, NULL).lowercaseString, *n = text(name).lowercaseString;
        if (!p) return BAD_HANDLE;
        return change(^{
            if (!keys[p][@"values"][n]) return (int)MISSING;
            [keys[p][@"values"] removeObjectForKey:n];
            return 0;
        });
    }
}
int w_RegDeleteKeyW(uint64_t key, const utf16 *sub) {
    @autoreleasepool {
        NSString *p = path_of(key, sub).lowercaseString;
        if (!p) return BAD_HANDLE;
        return change(^{
            if (!keys[p]) return (int)MISSING;
            for (NSString *k in keys)
                if ([k hasPrefix:[p stringByAppendingString:@"\\"]]) return 5;
            [keys removeObjectForKey:p];
            return 0;
        });
    }
}

static int give_name(NSString *s, utf16 *to, uint32_t *room) {
    if (*room <= s.length) return MORE;
    [s getCharacters:to range:NSMakeRange(0, s.length)];
    to[s.length] = 0;
    *room = (uint32_t)s.length;
    return 0;
}
int w_RegEnumKeyExW(uint64_t key, uint32_t n, utf16 *name, uint32_t *room, void *reserved, utf16 *class, uint32_t *class_room, uint64_t *time) {
    @autoreleasepool {
        load();
        NSString *p = [path_of(key, NULL).lowercaseString stringByAppendingString:@"\\"];
        if (!p) return BAD_HANDLE;
        for (NSString *k in [keys.allKeys sortedArrayUsingSelector:@selector(compare:)]) {
            if (![k hasPrefix:p] || [[k substringFromIndex:p.length] containsString:@"\\"] || n--) continue;
            if (class && class_room) *class = 0, *class_room = 0;
            if (time) *time = 0;
            return give_name(keys[k][@"name"], name, room);
        }
        return NO_MORE;
    }
}
int w_RegEnumKeyExA(uint64_t key, uint32_t n, char *name, uint32_t *room, void *reserved, char *class, uint32_t *class_room, uint64_t *time) {
    utf16 wide[256];
    uint32_t length = 256;
    int r = w_RegEnumKeyExW(key, n, wide, &length, 0, 0, 0, time);
    if (r) return r;
    char *s = bl_narrow(wide);
    size_t bytes = strlen(s);
    if (bytes >= *room) r = MORE;
    else memcpy(name, s, bytes + 1), *room = (uint32_t)bytes;
    free(s);
    if (!r && class && class_room) *class = 0, *class_room = 0;
    return r;
}
int w_RegEnumValueW(uint64_t key, uint32_t n, utf16 *name, uint32_t *room, void *reserved, uint32_t *type, void *to, uint32_t *size) {
    @autoreleasepool {
        load();
        NSString *p = path_of(key, NULL).lowercaseString;
        if (!p) return BAD_HANDLE;
        NSDictionary *all = keys[p][@"values"];
        NSArray *names = [all.allKeys sortedArrayUsingSelector:@selector(compare:)];
        if (n >= names.count) return NO_MORE;
        NSDictionary *v = all[names[n]];
        int r = give_name(v[@"name"], name, room);
        if (r) return r;
        if (type) *type = [v[@"type"] unsignedIntValue];
        return to || size ? give(v[@"data"], to, size) : 0;
    }
}

int w_RegOpenKeyW(uint64_t key, const utf16 *sub, uint64_t *to) { return w_RegOpenKeyExW(key, sub, 0, 0, to); }
int w_RegCreateKeyW(uint64_t key, const utf16 *sub, uint64_t *to) { return w_RegCreateKeyExW(key, sub, 0, 0, 0, 0, 0, to, 0); }
static utf16 *wide_of(const char *s) { return s ? bl_widen(s) : 0; }
int w_RegOpenKeyExA(uint64_t key, const char *sub, uint32_t options, uint32_t access, uint64_t *to) {
    utf16 *w = wide_of(sub);
    int r = w_RegOpenKeyExW(key, w, options, access, to);
    free(w);
    return r;
}
int w_RegCreateKeyExA(uint64_t key, const char *sub, uint32_t reserved, const char *class, uint32_t options, uint32_t access,
                      const void *security, uint64_t *to, uint32_t *made) {
    utf16 *w = wide_of(sub);
    int r = w_RegCreateKeyExW(key, w, reserved, 0, options, access, security, to, made);
    free(w);
    return r;
}
static bool textual(uint32_t type) { return type == 1 || type == 2 || type == 7; }
int w_RegQueryValueExA(uint64_t key, const char *name, void *reserved, uint32_t *type, void *to, uint32_t *size) {
    utf16 *w = wide_of(name);
    uint32_t t = 0, bytes = 0;
    int r = w_RegQueryValueExW(key, w, 0, &t, 0, &bytes);
    if (!r) {
        uint8_t *data = malloc(bytes + 2);
        uint32_t have = bytes;
        r = w_RegQueryValueExW(key, w, 0, 0, data, &have);
        if (!r) {
            if (type) *type = t;
            size_t n = bytes;
            char *narrow = 0;
            if (textual(t)) {
                n = bl_to_utf8((const utf16 *)data, bytes / 2, 0, 0);
                narrow = malloc(n + 1);
                bl_to_utf8((const utf16 *)data, bytes / 2, narrow, n);
            }
            uint32_t room = to && size ? *size : 0;
            if (size) *size = (uint32_t)n;
            if (to && room >= n) memcpy(to, narrow ? (void *)narrow : data, n);
            else if (to) r = MORE;
            free(narrow);
        }
        free(data);
    }
    free(w);
    return r;
}
int w_RegSetValueExA(uint64_t key, const char *name, uint32_t reserved, uint32_t type, const void *from, uint32_t size) {
    utf16 *w = wide_of(name);
    int r;
    if (textual(type)) {
        @autoreleasepool {
            NSString *s = [[[NSString alloc] initWithBytes:from length:size encoding:NSUTF8StringEncoding] autorelease];
            NSData *d = [s dataUsingEncoding:NSUTF16LittleEndianStringEncoding];
            r = w_RegSetValueExW(key, w, 0, type, d.bytes, (uint32_t)d.length);
        }
    } else {
        r = w_RegSetValueExW(key, w, 0, type, from, size);
    }
    free(w);
    return r;
}
int w_RegQueryInfoKeyW(uint64_t key, utf16 *class, uint32_t *class_room, void *reserved, uint32_t *subkeys, uint32_t *longest_key,
                       uint32_t *longest_class, uint32_t *values, uint32_t *longest_name, uint32_t *longest_data, uint32_t *security, uint64_t *written) {
    @autoreleasepool {
        load();
        NSString *p = path_of(key, NULL).lowercaseString;
        if (!p) return BAD_HANDLE;
        uint32_t keys_below = 0, key_length = 0, name_length = 0, data_length = 0;
        NSString *prefix = [p stringByAppendingString:@"\\"];
        for (NSString *k in keys)
            if ([k hasPrefix:prefix] && ![[k substringFromIndex:prefix.length] containsString:@"\\"])
                keys_below++, key_length = MAX(key_length, (uint32_t)(k.length - prefix.length));
        NSDictionary *all = keys[p][@"values"];
        for (NSString *n in all)
            name_length = MAX(name_length, (uint32_t)n.length), data_length = MAX(data_length, (uint32_t)[all[n][@"data"] length]);
        if (class && class_room) *class = 0, *class_room = 0;
        if (subkeys) *subkeys = keys_below;
        if (longest_key) *longest_key = key_length;
        if (longest_class) *longest_class = 0;
        if (values) *values = (uint32_t)all.count;
        if (longest_name) *longest_name = name_length;
        if (longest_data) *longest_data = data_length;
        if (security) *security = 0;
        if (written) *written = 0;
        return 0;
    }
}
int w_SHDeleteKeyW(uint64_t key, const utf16 *sub) {
    @autoreleasepool {
        NSString *p = path_of(key, sub).lowercaseString;
        if (!p) return BAD_HANDLE;
        return change(^{
            if (!keys[p]) return (int)MISSING;
            NSString *prefix = [p stringByAppendingString:@"\\"];
            for (NSString *k in keys.allKeys)
                if ([k isEqual:p] || [k hasPrefix:prefix]) [keys removeObjectForKey:k];
            return 0;
        });
    }
}

// ---- As 32-bit programs have them too --------------------------------------

int w_RegOpenKeyA(uint64_t key, const char *sub, uint64_t *to) { return w_RegOpenKeyExA(key, sub, 0, 0, to); }
int w_RegCreateKeyA(uint64_t key, const char *sub, uint64_t *to) { return w_RegCreateKeyExA(key, sub, 0, 0, 0, 0, 0, to, 0); }
// The unnamed value of a key below this one.
int w_RegQueryValueA(uint64_t key, const char *sub, void *to, uint32_t *size) {
    uint64_t h = key;
    int r = sub && *sub ? w_RegOpenKeyExA(key, sub, 0, 0, &h) : 0;
    if (r) return r;
    r = w_RegQueryValueExA(h, NULL, NULL, NULL, to, size);
    if (sub && *sub) w_RegCloseKey(h);
    return r;
}
int w_RegSetValueA(uint64_t key, const char *sub, uint32_t type, const char *value, uint32_t size) {
    uint64_t h = key;
    int r = sub && *sub ? w_RegCreateKeyExA(key, sub, 0, NULL, 0, 0, NULL, &h, NULL) : 0;
    if (r) return r;
    r = w_RegSetValueExA(h, NULL, 0, 1, value, strlen(value) + 1);
    if (sub && *sub) w_RegCloseKey(h);
    return r;
}
static int narrow_name(uint64_t key, const char *name, int (*f)(uint64_t, const utf16 *)) {
    utf16 *w = name ? bl_widen(name) : NULL;
    int r = f(key, w);
    free(w);
    return r;
}
int w_RegDeleteValueA(uint64_t key, const char *name) { return narrow_name(key, name, w_RegDeleteValueW); }
int w_RegDeleteKeyA(uint64_t key, const char *name) { return narrow_name(key, name, w_RegDeleteKeyW); }
