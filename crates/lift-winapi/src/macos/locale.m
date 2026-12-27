// How the user writes numbers and dates.
//
//= i32 GetLocaleInfoW(i32, i32, ptr, i32)
//= i32 GetLocaleInfoEx(ptr, i32, ptr, i32)
//= i32 GetDateFormatW(i32, i32, ptr, ptr, ptr, i32)
//= i32 GetTimeFormatW(i32, i32, ptr, ptr, ptr, i32)

#include "windows_api.h"
#include <CoreFoundation/CoreFoundation.h>
#include <time.h>

static int give(CFStringRef s, utf16 *to, int room) {
    int n = (int)CFStringGetLength(s) + 1;
    if (!room) return n;
    if (room < n) {
        bl_error(122);
        return 0;
    }
    CFStringGetCharacters(s, CFRangeMake(0, n - 1), to);
    to[n - 1] = 0;
    return n;
}
static CFLocaleRef user(void) {
    static CFLocaleRef l;
    if (!l) l = CFLocaleCopyCurrent();
    return l;
}
// The pattern for dates or times. CoreFoundation's letters are nearly those of
// Windows.
static CFStringRef pattern(bool date, bool longer) {
    CFDateFormatterRef f = CFDateFormatterCreate(NULL, user(), !date ? kCFDateFormatterNoStyle : longer ? kCFDateFormatterFullStyle : kCFDateFormatterShortStyle,
                                                 date ? kCFDateFormatterNoStyle : longer ? kCFDateFormatterMediumStyle : kCFDateFormatterShortStyle);
    CFMutableStringRef s = CFStringCreateMutableCopy(NULL, 0, CFDateFormatterGetFormat(f));
    CFRelease(f);
    if (date) {
        CFStringFindAndReplace(s, CFSTR("EEEE"), CFSTR("dddd"), CFRangeMake(0, CFStringGetLength(s)), 0);
    } else {
        CFStringFindAndReplace(s, CFSTR("a"), CFSTR("tt"), CFRangeMake(0, CFStringGetLength(s)), 0);
    }
    if (CFStringFind(s, CFSTR("yy"), 0).location == kCFNotFound) CFStringFindAndReplace(s, CFSTR("y"), CFSTR("yyyy"), CFRangeMake(0, CFStringGetLength(s)), 0);
    return s;
}

int w_GetLocaleInfoW(uint32_t locale, uint32_t what, utf16 *to, int room) {
    CFNumberFormatterRef f = CFNumberFormatterCreate(NULL, user(), kCFNumberFormatterDecimalStyle);
    bool number = what & 0x20000000;
    CFTypeRef v = NULL;
    uint32_t n = 0;
    switch (what & 0xffff) {
    case 0x0e: v = CFNumberFormatterCopyProperty(f, kCFNumberFormatterDecimalSeparator); break;
    case 0x0f: v = CFNumberFormatterCopyProperty(f, kCFNumberFormatterGroupingSeparator); break;
    case 0x10: {
        int size = 3, second = 0;
        CFNumberRef a = CFNumberFormatterCopyProperty(f, kCFNumberFormatterGroupingSize);
        CFNumberRef b = CFNumberFormatterCopyProperty(f, kCFNumberFormatterSecondaryGroupingSize);
        if (a) CFNumberGetValue(a, kCFNumberIntType, &size), CFRelease(a);
        if (b) CFNumberGetValue(b, kCFNumberIntType, &second), CFRelease(b);
        v = second && second != size ? CFStringCreateWithFormat(NULL, NULL, CFSTR("%d;%d;0"), size, second)
                                     : CFStringCreateWithFormat(NULL, NULL, CFSTR("%d;0"), size);
        break;
    }
    case 0x0c: {
        CFStringRef point = CFNumberFormatterCopyProperty(f, kCFNumberFormatterDecimalSeparator);
        v = CFRetain(point && CFEqual(point, CFSTR(",")) ? CFSTR(";") : CFSTR(","));
        if (point) CFRelease(point);
        break;
    }
    case 0x51: v = CFRetain(CFSTR("-")); break;
    case 0x11: n = 2, v = CFRetain(CFSTR("2")); break;
    case 0x12: n = 1, v = CFRetain(CFSTR("1")); break;
    case 0x0d: v = CFRetain(CFSTR("0")); break;
    case 0x13: v = CFRetain(CFSTR("0123456789")); break;
    case 0x1010: n = 1, v = CFRetain(CFSTR("1")); break;
    case 0x1f: v = pattern(true, false); break;
    case 0x20: v = pattern(true, true); break;
    case 0x79: v = pattern(false, false); break;
    case 0x1003: v = pattern(false, true); break;
    case 0x28: v = CFRetain(CFSTR("AM")); break;
    case 0x29: v = CFRetain(CFSTR("PM")); break;
    case 0x1004: n = 65001, v = CFRetain(CFSTR("65001")); break;
    case 0x0b: n = 65001, v = CFRetain(CFSTR("65001")); break;
    case 0x01: n = 0x409, v = CFRetain(CFSTR("0409")); break;
    case 0x59: v = CFRetain(CFLocaleGetValue(user(), kCFLocaleLanguageCode) ?: CFSTR("en")); break;
    case 0x5a: v = CFRetain(CFLocaleGetValue(user(), kCFLocaleCountryCode) ?: CFSTR("US")); break;
    case 0x5c: v = CFRetain(CFSTR("en-US")); break;
    }
    CFRelease(f);
    if (!v) {
        bl_error(1004);
        return 0;
    }
    int r = 2;
    if (!number) r = give(v, to, room);
    else if (room >= 2) memcpy(to, &n, 4);
    CFRelease(v);
    return r;
}
int w_GetLocaleInfoEx(const utf16 *name, uint32_t what, utf16 *to, int room) { return w_GetLocaleInfoW(0, what, to, room); }

struct system_time { uint16_t year, month, weekday, day, hour, minute, second, milliseconds; };

static int format(const struct system_time *t, const utf16 *given, CFStringRef own, utf16 *to, int room) {
    static const char *const days[] = {"Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"};
    static const char *const months[] = {"January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"};
    struct system_time now;
    if (!t) {
        time_t s = time(NULL);
        struct tm l;
        localtime_r(&s, &l);
        now = (struct system_time){l.tm_year + 1900, l.tm_mon + 1, l.tm_wday, l.tm_mday, l.tm_hour, l.tm_min, l.tm_sec, 0};
        t = &now;
    }
    CFIndex n = given ? (CFIndex)bl_wcslen(given) : CFStringGetLength(own);
    UniChar *p = calloc(n + 1, 2);
    if (given) memcpy(p, given, n * 2);
    else CFStringGetCharacters(own, CFRangeMake(0, n), p);
    CFMutableStringRef s = CFStringCreateMutable(NULL, 0);
    for (CFIndex i = 0; i < n;) {
        UniChar c = p[i];
        if (c == '\'') {
            // Quoted, with two for one.
            for (i++; i < n; i++) {
                if (p[i] == '\'' && p[i + 1] != '\'') break;
                if (p[i] == '\'') i++;
                CFStringAppendCharacters(s, &p[i], 1);
            }
            i++;
            continue;
        }
        int k = 0;
        while (i + k < n && p[i + k] == c) k++;
        const char *word = NULL;
        int v = -1, width = k > 1 ? 2 : 1;
        switch (c) {
        case 'd': if (k > 2) word = days[t->weekday % 7]; else v = t->day; break;
        case 'M': if (k > 2) word = months[(t->month + 11) % 12]; else v = t->month; break;
        case 'y': v = k > 2 ? t->year : t->year % 100; break;
        case 'h': v = (t->hour + 11) % 12 + 1; break;
        case 'H': v = t->hour; break;
        case 'm': v = t->minute; break;
        case 's': v = t->second; break;
        case 't': word = t->hour < 12 ? "AM" : "PM"; break;
        }
        if (word) CFStringAppendFormat(s, NULL, CFSTR("%.*s"), c == 't' ? MIN(k, 2) : k == 3 ? 3 : 20, word);
        else if (v >= 0) CFStringAppendFormat(s, NULL, CFSTR("%0*d"), width, v);
        else CFStringAppendCharacters(s, &p[i], k);
        i += k;
    }
    free(p);
    int r = give(s, to, room);
    CFRelease(s);
    return r;
}
int w_GetDateFormatW(uint32_t locale, uint32_t flags, const struct system_time *t, const utf16 *how, utf16 *to, int room) {
    CFStringRef own = pattern(true, flags & 2);
    int r = format(t, how, own, to, room);
    CFRelease(own);
    return r;
}
int w_GetTimeFormatW(uint32_t locale, uint32_t flags, const struct system_time *t, const utf16 *how, utf16 *to, int room) {
    CFStringRef own = pattern(false, !(flags & 3));
    int r = format(t, how, own, to, room);
    CFRelease(own);
    return r;
}
