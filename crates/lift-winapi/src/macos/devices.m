// Devices, remote sessions and networks, of which there are none to list, and
// sound.
//
//= i64 SetupDiGetClassDevsW(ptr, ptr, i64, i32) => -1
//= i32 SetupDiEnumDeviceInfo(i64, i32, ptr) => 0
//= i32 SetupDiEnumDeviceInterfaces(i64, ptr, ptr, i32, ptr) => 0
//= i32 SetupDiGetDeviceInterfaceDetailW(i64, ptr, ptr, i32, ptr, ptr) => 0
//= i32 SetupDiGetDeviceRegistryPropertyW(i64, ptr, i32, ptr, ptr, i32, ptr) => 0
//= i64 SetupDiOpenDevRegKey(i64, ptr, i32, i32, i32, i32) => -1
//= i32 SetupDiDestroyDeviceInfoList(i64) => 1
//= i32 WTSEnumerateSessionsW(ptr, i32, i32, ptr, ptr) => 0
//= i32 WTSQuerySessionInformationW(ptr, i32, i32, ptr, ptr) => 0
//= i32 WTSDisconnectSession(ptr, i32, i32) => 0
//= void WTSFreeMemory(ptr) => 0
//= i32 GetAdaptersAddresses(i32, i32, ptr, ptr, ptr) => 232
//= i32 GetIfTable(ptr, ptr, i32) => 232
//= i32 GetUName(i16, ptr) => 0
//= i32 NtPowerInformation(i32, ptr, i32, ptr, i32) => -1073741822
//= i32 NtQuerySystemInformation(i32, ptr, i32, ptr) => -1073741822
//= i32 NtSetInformationProcess(i64, i32, ptr, i32) => -1073741822
//= i32 DbgPrint(ptr) => 0
//= i32 timeGetDevCaps(ptr, i32)
//= i32 PlaySoundW(ptr, ptr, i32)
//= void _wperror(ptr)
//= ptr InetNtopW(i32, ptr, ptr, i64)

#include "windows_api.h"
#import <Cocoa/Cocoa.h>
#include <arpa/inet.h>
#include <errno.h>

int w_timeGetDevCaps(uint32_t *to, int size) { return to[0] = 1, to[1] = 1000000, 0; }
int w_PlaySoundW(const utf16 *name, void *module, uint32_t flags) {
    @autoreleasepool {
        static NSSound *playing;
        [playing stop];
        [playing release];
        playing = nil;
        // Sounds in resources and by the names of events are not there.
        if (!name || flags & 0x40004 || (uintptr_t)name < 0x10000) {
            NSBeep();
            return 1;
        }
        char *p = unix_path(name);
        playing = [[NSSound alloc] initWithContentsOfFile:@(p) byReference:NO];
        free(p);
        [playing play];
        return playing != nil;
    }
}
void w__wperror(const utf16 *what) {
    char *s = what ? bl_narrow(what) : 0;
    fprintf(stderr, "%s%s%s\n", s ? s : "", s ? ": " : "", strerror(errno));
    free(s);
}
utf16 *w_InetNtopW(int family, const void *address, utf16 *to, size_t room) {
    char s[64];
    if (!inet_ntop(family == 23 ? AF_INET6 : AF_INET, address, s, sizeof s)) return 0;
    bl_give(s, to, (int)room, true);
    return to;
}
