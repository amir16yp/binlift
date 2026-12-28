// Who runs the program. There is one user, whose identifiers say the number
// that macOS knows them by. Services and permissions of Windows do not exist.
//
//= i32 GetUserNameW(ptr, ptr)
//= i32 OpenProcessToken(i64, i32, ptr)
//= i32 GetTokenInformation(i64, i32, ptr, i32, ptr)
//= i32 LookupPrivilegeValueW(ptr, ptr, ptr)
//= i32 AdjustTokenPrivileges(i64, i32, ptr, i32, ptr, ptr)
//= i32 LookupAccountSidW(ptr, ptr, ptr, ptr, ptr, ptr, ptr)
//= i32 CreateWellKnownSid(i32, ptr, ptr, ptr)
//= i64 OpenSCManagerW(ptr, ptr, i32)
//= i64 OpenServiceW(i64, ptr, i32) = w_no_service
//= i32 CloseServiceHandle(i64) => 1
//= i32 ControlService(i64, i32, ptr) => 0
//= i32 StartServiceW(i64, i32, ptr) => 0
//= i32 QueryServiceStatus(i64, ptr) => 0
//= i32 QueryServiceConfigW(i64, ptr, i32, ptr) => 0
//= i32 QueryServiceConfig2W(i64, i32, ptr, i32, ptr) => 0
//= i32 EnumServicesStatusExW(i64, i32, i32, i32, ptr, i32, ptr, ptr, ptr, ptr) => 0
//= i32 GetNamedSecurityInfoW(ptr, i32, i32, ptr, ptr, ptr, ptr, ptr) => 50
//= i32 GetSecurityInfo(i64, i32, i32, ptr, ptr, ptr, ptr, ptr) => 50
//= i32 SetNamedSecurityInfoW(ptr, i32, i32, ptr, ptr, ptr, ptr) => 50
//= i32 GetEffectiveRightsFromAclW(ptr, ptr, ptr) => 50
//= i32 GetInheritanceSourceW(ptr, i32, i32, i32, ptr, i32, ptr, ptr, ptr, ptr) => 50
//= i32 FreeInheritedFromArray(ptr, i32, ptr) => 0
//= void BuildTrusteeWithSidW(ptr, ptr) => 0
//= void MapGenericMask(ptr, ptr) => 0
//= i32 GetSecurityDescriptorControl(ptr, ptr, ptr) => 0
//= i32 GetSecurityDescriptorDacl(ptr, ptr, ptr, ptr) => 0
//= i32 GetSecurityDescriptorSacl(ptr, ptr, ptr, ptr) => 0
//= i32 GetSecurityDescriptorOwner(ptr, ptr, ptr) => 0
//= i32 GetSecurityDescriptorGroup(ptr, ptr, ptr) => 0
//= i32 GetUserNameA(ptr, ptr)

#include "windows_api.h"
#include <fcntl.h>
#include <pwd.h>
#include <unistd.h>

static const char *user(void) {
    struct passwd *p = getpwuid(getuid());
    return p ? p->pw_name : "user";
}
int w_GetUserNameW(utf16 *to, uint32_t *room) {
    int n = bl_give(user(), to, *room, true);
    bool ok = n < (int)*room;
    *room = n + ok;
    return ok;
}
// A handle that can be closed like any other.
int w_OpenProcessToken(uint64_t process, int access, stored *to) {
    *to = (open("/dev/null", O_RDONLY) + 1) * 4;
    return 1;
}
// Revision, how many numbers, the authority in six bytes, and the numbers.
static int sid(uint8_t *to, uint8_t authority, int count, const uint32_t *parts) {
    if (to) {
        memset(to, 0, 8);
        to[0] = 1, to[1] = count, to[7] = authority;
        memcpy(to + 8, parts, count * 4);
    }
    return 8 + count * 4;
}
static int user_sid(uint8_t *to) {
    uint32_t parts[] = {21, 0, 0, 0, getuid()};
    return sid(to, 5, 5, parts);
}
int w_GetTokenInformation(uint64_t token, int what, uint8_t *to, uint32_t room, uint32_t *need) {
    // A pointer and a number, padded, come before the identifier.
    uint32_t head = 2 * sizeof(stored);
    uint32_t n = what == 1 || what == 25 ? head + 28 : what == 2 || what == 3 ? 4 : what == 18 || what == 20 || what == 12 ? 4 : 0;
    if (!n) {
        bl_error(87);
        return 0;
    }
    *need = n;
    if (!to || room < n) {
        bl_error(122);
        return 0;
    }
    memset(to, 0, n);
    // The user, and the level of trust, are each a pointer to an identifier.
    if (what == 1 || what == 25) {
        *(stored *)to = as_stored(to + head);
        if (what == 1) user_sid(to + head);
        else {
            uint32_t medium = 0x2000;
            sid(to + head, 16, 1, &medium);
        }
    }
    if (what == 18) *(uint32_t *)to = 1;
    if (what == 20) *(uint32_t *)to = geteuid() == 0;
    if (what == 12) *(uint32_t *)to = 1;
    return 1;
}
int w_LookupPrivilegeValueW(const utf16 *system, const utf16 *name, uint64_t *to) { return *to = 1, 1; }
int w_AdjustTokenPrivileges(uint64_t token, int all, void *wanted, int room, void *before, uint32_t *need) {
    bl_error(0);
    return 1;
}
int w_LookupAccountSidW(const utf16 *system, const void *id, utf16 *name, uint32_t *name_room, utf16 *domain,
                        uint32_t *domain_room, uint32_t *use) {
    uint32_t a = bl_give(user(), name, *name_room, true), b = bl_give("LOCAL", domain, *domain_room, true);
    bool ok = a < *name_room && b < *domain_room;
    *name_room = a, *domain_room = b;
    *use = 1;
    return ok;
}
int w_CreateWellKnownSid(int kind, const void *domain, uint8_t *to, uint32_t *size) {
    // Everyone, the system, and the administrators.
    uint32_t parts[2] = {kind == 1 ? 0 : kind == 22 ? 18 : 32, 544};
    int n = sid(0, 0, kind == 26 ? 2 : 1, parts);
    bool fits = to && *size >= (uint32_t)n;
    *size = n;
    if (!fits) {
        bl_error(122);
        return 0;
    }
    sid(to, kind == 1 ? 1 : 5, kind == 26 ? 2 : 1, parts);
    return 1;
}
int64_t w_OpenSCManagerW(const utf16 *machine, const utf16 *database, int access) {
    bl_error(5);
    return 0;
}
int64_t w_no_service(uint64_t manager, const utf16 *name, int access) {
    bl_error(1060);
    return 0;
}

// ---- As 32-bit programs have them too --------------------------------------

int w_GetUserNameA(char *to, uint32_t *room) {
    const char *name = getenv("USER") ? getenv("USER") : "user";
    uint32_t n = strlen(name) + 1;
    int fits = n <= *room;
    if (fits) memcpy(to, name, n);
    else bl_error(122);
    *room = n;
    return fits;
}
