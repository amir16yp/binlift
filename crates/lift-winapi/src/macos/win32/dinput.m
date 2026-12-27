// DirectInput 8 for 32-bit programs: the keyboard and the mouse. There are no
// game controllers.
//
// An interface is a table of functions in the program's memory, each entry one
// of the functions declared here.
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "guest.h"

extern void *bl_cpu __asm("_bl.cpu");
extern uint64_t bl_callback(void *, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t) __asm("_bl.callback");
extern int16_t w_GetKeyState(int);
extern int w_GetCursorPos(int *);
extern uint32_t x_GetTickCount(void);

// The first member is the table, as the program sees it.
struct input { uint32_t table, refs; int kind; int last[2]; uint8_t keys[256], buttons[8]; uint32_t sequence, buffered; };

static uint32_t table_of(const char *interface, const char *const *names, int count) {
    uint32_t *t = guest_calloc(count, 4);
    for (int i = 0; i < count; i++) {
        char name[128];
        snprintf(name, sizeof name, "%s_%s", interface, names[i]);
        t[i] = bl_named(name);
        if (!t[i]) fprintf(stderr, "dinput: no entry for %s\n", name);
    }
    return bl_guest(t);
}
static struct input *input_new(uint32_t table, int kind) {
    struct input *i = guest_calloc(1, sizeof *i);
    i->table = table, i->refs = 1, i->kind = kind;
    return i;
}
enum { FACTORY, KEYBOARD, MOUSE };

//= i32 DirectInput8Create(i32, i32, ptr, ptr, ptr)
int x_DirectInput8Create(uint32_t instance, uint32_t version, const void *iid, uint32_t *to, void *outer) {
    static const char *const names[] = {"QueryInterface", "AddRef", "Release", "CreateDevice", "EnumDevices", "GetDeviceStatus",
        "RunControlPanel", "Initialize", "FindDevice", "EnumDevicesBySemantics", "ConfigureDevices"};
    static uint32_t table;
    if (!table) table = table_of("IDirectInput8", names, 11);
    *to = bl_guest(input_new(table, FACTORY));
    return 0;
}
//= i32 IDirectInput8_QueryInterface|IDirectInputDevice8_QueryInterface(ptr, ptr, ptr)
int x_IDirectInput8_QueryInterface(struct input *o, const void *iid, uint32_t *to) {
    o->refs++;
    *to = bl_guest(o);
    return 0;
}
int x_IDirectInputDevice8_QueryInterface(struct input *o, const void *iid, uint32_t *to) { return x_IDirectInput8_QueryInterface(o, iid, to); }
//= i32 IDirectInput8_AddRef|IDirectInputDevice8_AddRef(ptr)
int x_IDirectInput8_AddRef(struct input *o) { return ++o->refs; }
int x_IDirectInputDevice8_AddRef(struct input *o) { return ++o->refs; }
//= i32 IDirectInput8_Release|IDirectInputDevice8_Release(ptr)
int x_IDirectInput8_Release(struct input *o) {
    int left = --o->refs;
    if (!left) guest_free(o);
    return left;
}
int x_IDirectInputDevice8_Release(struct input *o) { return x_IDirectInput8_Release(o); }

// GUID_SysMouse and GUID_SysKeyboard differ in their first word.
//= i32 IDirectInput8_CreateDevice(ptr, ptr, ptr, ptr)
int x_IDirectInput8_CreateDevice(struct input *o, const uint32_t *guid, uint32_t *to, void *outer) {
    static const char *const names[] = {"QueryInterface", "AddRef", "Release", "GetCapabilities", "EnumObjects", "GetProperty",
        "SetProperty", "Acquire", "Unacquire", "GetDeviceState", "GetDeviceData", "SetDataFormat", "SetEventNotification",
        "SetCooperativeLevel", "GetObjectInfo", "GetDeviceInfo", "RunControlPanel", "Initialize", "CreateEffect", "EnumEffects",
        "GetEffectInfo", "GetForceFeedbackState", "SendForceFeedbackCommand", "EnumCreatedEffectObjects", "Escape", "Poll",
        "SendDeviceData", "EnumEffectsInFile", "WriteEffectToFile", "BuildActionMap", "SetActionMap", "GetImageInfo"};
    static uint32_t table;
    if (!table) table = table_of("IDirectInputDevice8", names, 32);
    if (guid[0] != 0x6f1d2b60 && guid[0] != 0x6f1d2b61) return 0x80040154;
    struct input *d = input_new(table, guid[0] == 0x6f1d2b60 ? MOUSE : KEYBOARD);
    w_GetCursorPos(d->last);
    *to = bl_guest(d);
    return 0;
}

// DIDEVICEINSTANCEA
struct instance { uint32_t size, instance[4], product[4], type; char instance_name[260], product_name[260]; uint32_t ff[4]; uint16_t page, usage; };
//= i32 IDirectInput8_EnumDevices(ptr, i32, i32, i32, i32)
int x_IDirectInput8_EnumDevices(struct input *o, uint32_t class, uint32_t callback, uint32_t reference, uint32_t flags) {
    struct instance *i = guest_calloc(1, sizeof *i);
    for (int mouse = 1; mouse >= 0; mouse--) {
        // All devices, the class of pointers or keyboards, or the type itself.
        if (class && class != (mouse ? 2u : 3u) && class != (mouse ? 0x12u : 0x13u)) continue;
        memset(i, 0, sizeof *i);
        i->size = sizeof *i;
        uint32_t guid[4] = {mouse ? 0x6f1d2b60 : 0x6f1d2b61, 0x11cfd5a0, 0x4544c7bf, 0x00005453};
        memcpy(i->instance, guid, 16), memcpy(i->product, guid, 16);
        i->type = mouse ? 0x112 : 0x113;
        strcpy(i->instance_name, mouse ? "Mouse" : "Keyboard"), strcpy(i->product_name, i->instance_name);
        if (!bl_callback(bl_cpu, callback, bl_guest(i), reference, 0, 0)) break;
    }
    guest_free(i);
    return 0;
}
//= i32 IDirectInput8_GetDeviceStatus(ptr, ptr)
int x_IDirectInput8_GetDeviceStatus(struct input *o, const void *guid) { return 0; }

//= i32 IDirectInputDevice8_SetDataFormat|IDirectInputDevice8_SetProperty(ptr, ptr, ptr)
int x_IDirectInputDevice8_SetProperty(struct input *d, const void *what, const uint32_t *value) {
    // DIPROP_BUFFERSIZE is the number 1 in place of a GUID.
    if (bl_guest(what) == 1) d->buffered = value[4];
    return 0;
}
int x_IDirectInputDevice8_SetDataFormat(struct input *d, const void *format, const uint32_t *unused) { return 0; }
//= i32 IDirectInputDevice8_Acquire|IDirectInputDevice8_Unacquire|IDirectInputDevice8_Poll(ptr)
int x_IDirectInputDevice8_Acquire(struct input *d) {
    w_GetCursorPos(d->last);
    return 0;
}
int x_IDirectInputDevice8_Unacquire(struct input *d) { return 0; }
int x_IDirectInputDevice8_Poll(struct input *d) { return 0; }
//= i32 IDirectInputDevice8_SetCooperativeLevel(ptr, i32, i32)
int x_IDirectInputDevice8_SetCooperativeLevel(struct input *d, uint32_t window, uint32_t flags) { return 0; }
//= i32 IDirectInputDevice8_SetEventNotification(ptr, i32)
int x_IDirectInputDevice8_SetEventNotification(struct input *d, uint32_t event) { return 0; }

// The virtual key of each scan code that DirectInput numbers.
static const uint8_t keys[256] = {
    [0x01] = 0x1b, [0x02] = '1', '2', '3', '4', '5', '6', '7', '8', '9', '0', 0xbd, 0xbb, 0x08, 0x09,
    [0x10] = 'Q', 'W', 'E', 'R', 'T', 'Y', 'U', 'I', 'O', 'P', 0xdb, 0xdd, 0x0d, 0xa2,
    [0x1e] = 'A', 'S', 'D', 'F', 'G', 'H', 'J', 'K', 'L', 0xba, 0xde, 0xc0, 0xa0, 0xdc,
    [0x2c] = 'Z', 'X', 'C', 'V', 'B', 'N', 'M', 0xbc, 0xbe, 0xbf, 0xa1, 0x6a, 0xa4, 0x20, 0x14,
    [0x3b] = 0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x90, 0x91,
    [0x47] = 0x67, 0x68, 0x69, 0x6d, 0x64, 0x65, 0x66, 0x6b, 0x61, 0x62, 0x63, 0x60, 0x6e,
    [0x57] = 0x7a, 0x7b,
    [0x9c] = 0x0d, [0x9d] = 0xa3, [0xb5] = 0x6f, [0xb8] = 0xa5,
    [0xc7] = 0x24, 0x26, 0x21, [0xcb] = 0x25, [0xcd] = 0x27, [0xcf] = 0x23, 0x28, 0x22, 0x2d, 0x2e,
};
static bool down(int key) { return key && w_GetKeyState(key) < 0; }

// DIMOUSESTATE: how far it moved, then its buttons.
static void mouse(struct input *d, int32_t moved[2], uint8_t buttons[8]) {
    int at[2];
    w_GetCursorPos(at);
    moved[0] = at[0] - d->last[0], moved[1] = at[1] - d->last[1];
    memcpy(d->last, at, sizeof at);
    static const uint8_t which[] = {1, 2, 4, 5, 6};
    memset(buttons, 0, 8);
    for (int i = 0; i < 5; i++) buttons[i] = down(which[i]) ? 0x80 : 0;
}
//= i32 IDirectInputDevice8_GetDeviceState(ptr, i32, ptr)
int x_IDirectInputDevice8_GetDeviceState(struct input *d, uint32_t size, void *to) {
    memset(to, 0, size);
    if (d->kind == KEYBOARD) {
        for (int i = 0; i < 256 && i < (int)size; i++) ((uint8_t *)to)[i] = down(keys[i]) ? 0x80 : 0;
    } else {
        int32_t moved[2];
        uint8_t buttons[8];
        mouse(d, moved, buttons);
        if (size >= 16) {
            memcpy(to, moved, 8);
            memcpy((uint8_t *)to + 12, buttons, size >= 20 ? 8 : 4);
        }
    }
    return 0;
}
// What changed since the last time: DIDEVICEOBJECTDATA.
struct change { uint32_t offset, value, time, sequence, data; };
//= i32 IDirectInputDevice8_GetDeviceData(ptr, i32, ptr, ptr, i32)
int x_IDirectInputDevice8_GetDeviceData(struct input *d, uint32_t size, struct change *to, uint32_t *count, uint32_t flags) {
    uint32_t room = *count, n = 0, now = x_GetTickCount();
#define CHANGE(at, v) do { if (to && n < room) to[n] = (struct change){at, v, now, ++d->sequence}; n++; } while (0)
    if (d->kind == KEYBOARD) {
        for (int i = 0; i < 256 && (!to || n < room); i++) {
            uint8_t v = down(keys[i]) ? 0x80 : 0;
            if (v != d->keys[i]) {
                if (!(flags & 1)) d->keys[i] = v;
                CHANGE(i, v);
            }
        }
    } else {
        int32_t moved[2], was[2] = {d->last[0], d->last[1]};
        uint8_t buttons[8];
        mouse(d, moved, buttons);
        if (flags & 1) memcpy(d->last, was, sizeof was);
        if (moved[0]) CHANGE(0, moved[0]);
        if (moved[1]) CHANGE(4, moved[1]);
        for (int i = 0; i < 8; i++)
            if (buttons[i] != d->buttons[i]) {
                if (!(flags & 1)) d->buttons[i] = buttons[i];
                CHANGE(12 + i, buttons[i]);
            }
    }
    *count = n < room ? n : room;
    return 0;
}
//= i32 IDirectInputDevice8_GetCapabilities(ptr, ptr)
int x_IDirectInputDevice8_GetCapabilities(struct input *d, uint32_t *c) {
    memset(c + 1, 0, c[0] - 4);
    c[1] = 1, c[2] = d->kind == MOUSE ? 0x112 : 0x113;
    c[3] = d->kind == MOUSE ? 3 : 0, c[4] = d->kind == MOUSE ? 8 : 256;
    return 0;
}

// ---- Not written ------------------------------------------------------------

//= void IDirectInput8_RunControlPanel(ptr)
void x_IDirectInput8_RunControlPanel(void *o) { fprintf(stderr, "binlift: the program called IDirectInput8_RunControlPanel, which is not implemented\n"); exit(70); }
//= void IDirectInput8_Initialize(ptr)
void x_IDirectInput8_Initialize(void *o) { fprintf(stderr, "binlift: the program called IDirectInput8_Initialize, which is not implemented\n"); exit(70); }
//= void IDirectInput8_FindDevice(ptr)
void x_IDirectInput8_FindDevice(void *o) { fprintf(stderr, "binlift: the program called IDirectInput8_FindDevice, which is not implemented\n"); exit(70); }
//= void IDirectInput8_EnumDevicesBySemantics(ptr)
void x_IDirectInput8_EnumDevicesBySemantics(void *o) { fprintf(stderr, "binlift: the program called IDirectInput8_EnumDevicesBySemantics, which is not implemented\n"); exit(70); }
//= void IDirectInput8_ConfigureDevices(ptr)
void x_IDirectInput8_ConfigureDevices(void *o) { fprintf(stderr, "binlift: the program called IDirectInput8_ConfigureDevices, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_CreateDevice(ptr)
void x_IDirectInputDevice8_CreateDevice(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_CreateDevice, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_EnumDevices(ptr)
void x_IDirectInputDevice8_EnumDevices(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_EnumDevices, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_GetDeviceStatus(ptr)
void x_IDirectInputDevice8_GetDeviceStatus(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_GetDeviceStatus, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_RunControlPanel(ptr)
void x_IDirectInputDevice8_RunControlPanel(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_RunControlPanel, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_Initialize(ptr)
void x_IDirectInputDevice8_Initialize(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_Initialize, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_FindDevice(ptr)
void x_IDirectInputDevice8_FindDevice(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_FindDevice, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_EnumDevicesBySemantics(ptr)
void x_IDirectInputDevice8_EnumDevicesBySemantics(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_EnumDevicesBySemantics, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_ConfigureDevices(ptr)
void x_IDirectInputDevice8_ConfigureDevices(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_ConfigureDevices, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_IDirectInput8(ptr)
void x_IDirectInputDevice8_IDirectInput8(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_IDirectInput8, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_EnumObjects(ptr)
void x_IDirectInputDevice8_EnumObjects(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_EnumObjects, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_GetProperty(ptr)
void x_IDirectInputDevice8_GetProperty(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_GetProperty, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_GetObjectInfo(ptr)
void x_IDirectInputDevice8_GetObjectInfo(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_GetObjectInfo, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_GetDeviceInfo(ptr)
void x_IDirectInputDevice8_GetDeviceInfo(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_GetDeviceInfo, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_CreateEffect(ptr)
void x_IDirectInputDevice8_CreateEffect(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_CreateEffect, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_EnumEffects(ptr)
void x_IDirectInputDevice8_EnumEffects(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_EnumEffects, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_GetEffectInfo(ptr)
void x_IDirectInputDevice8_GetEffectInfo(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_GetEffectInfo, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_GetForceFeedbackState(ptr)
void x_IDirectInputDevice8_GetForceFeedbackState(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_GetForceFeedbackState, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_SendForceFeedbackCommand(ptr)
void x_IDirectInputDevice8_SendForceFeedbackCommand(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_SendForceFeedbackCommand, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_EnumCreatedEffectObjects(ptr)
void x_IDirectInputDevice8_EnumCreatedEffectObjects(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_EnumCreatedEffectObjects, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_Escape(ptr)
void x_IDirectInputDevice8_Escape(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_Escape, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_SendDeviceData(ptr)
void x_IDirectInputDevice8_SendDeviceData(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_SendDeviceData, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_EnumEffectsInFile(ptr)
void x_IDirectInputDevice8_EnumEffectsInFile(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_EnumEffectsInFile, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_WriteEffectToFile(ptr)
void x_IDirectInputDevice8_WriteEffectToFile(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_WriteEffectToFile, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_BuildActionMap(ptr)
void x_IDirectInputDevice8_BuildActionMap(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_BuildActionMap, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_SetActionMap(ptr)
void x_IDirectInputDevice8_SetActionMap(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_SetActionMap, which is not implemented\n"); exit(70); }
//= void IDirectInputDevice8_GetImageInfo(ptr)
void x_IDirectInputDevice8_GetImageInfo(void *o) { fprintf(stderr, "binlift: the program called IDirectInputDevice8_GetImageInfo, which is not implemented\n"); exit(70); }
