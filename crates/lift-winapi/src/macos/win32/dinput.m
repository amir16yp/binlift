// DirectInput 1 to 8: the keyboard and the mouse. There are no
// game controllers.
//
// An interface is a table of functions in the program's memory, each entry one
// of the functions declared here.
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "guest.h"

extern _Thread_local void *bl_cpu __asm("_bl.cpu");
extern uint64_t bl_callback(void *, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t) __asm("_bl.callback");
extern int16_t w_GetKeyState(int);
extern void w_mouse_motion(int32_t *), w_mouse_exclusive(int);
extern void (*bl_input_hook)(void);
extern int x_SetEvent(int64_t);
extern uint32_t x_GetTickCount(void);
extern uint64_t bl_callback6(void *, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t);

// The first member is the table, as the program sees it.
struct input { guest table; uint32_t refs; int kind; int32_t last[3]; uint8_t keys[256], buttons[8]; uint32_t sequence, buffered; bool exclusive, mapped, old; guest event, app[256]; };
// The events to signal when something happens.
static struct input *watched[16];
static void happened(void) {
    for (int i = 0; i < 16; i++)
        if (watched[i] && watched[i]->event) x_SetEvent(watched[i]->event);
}

static guest table_of(const char *interface, const char *const *names, int count) {
    guest *t = guest_calloc(count, sizeof *t);
    for (int i = 0; i < count; i++) {
        char name[128];
        snprintf(name, sizeof name, "%s_%s", interface, names[i]);
        t[i] = bl_named(name);
        if (!t[i]) fprintf(stderr, "dinput: no entry for %s\n", name);
    }
    return bl_guest(t);
}
static struct input *input_new(guest table, int kind) {
    struct input *i = guest_calloc(1, sizeof *i);
    i->table = table, i->refs = 1, i->kind = kind;
    return i;
}
enum { FACTORY, KEYBOARD, MOUSE };

//= i32 DirectInput8Create(i32, i32, ptr, ptr, ptr)
int x_DirectInput8Create(uint32_t instance, uint32_t version, const void *iid, guest *to, void *outer) {
    static const char *const names[] = {"QueryInterface", "AddRef", "Release", "CreateDevice", "EnumDevices", "GetDeviceStatus",
        "RunControlPanel", "Initialize", "FindDevice", "EnumDevicesBySemantics", "ConfigureDevices"};
    static guest table;
    if (!table) table = table_of("IDirectInput8", names, 11);
    *to = bl_guest(input_new(table, FACTORY));
    return 0;
}
// The interfaces before version 8 have the methods of its first ones, so they
// are the same functions. Only version 7 has one of its own.
static int old_factory(guest *to) {
    static const char *const names[] = {"IDirectInput8_QueryInterface", "IDirectInput8_AddRef", "IDirectInput8_Release",
        "IDirectInput8_CreateDevice", "IDirectInput8_EnumDevices", "IDirectInput8_GetDeviceStatus", "IDirectInput8_RunControlPanel",
        "IDirectInput8_Initialize", "IDirectInput8_FindDevice", "IDirectInput7_CreateDeviceEx"};
    static guest table;
    if (!table) {
        guest *t = guest_calloc(10, sizeof *t);
        for (int i = 0; i < 10; i++)
            if (!(t[i] = bl_named(names[i]))) fprintf(stderr, "dinput: no entry for %s\n", names[i]);
        table = bl_guest(t);
    }
    struct input *f = input_new(table, FACTORY);
    f->old = true;
    *to = bl_guest(f);
    return 0;
}
//= i32 DirectInputCreateA|DirectInputCreateW(i32, i32, ptr, ptr)
int x_DirectInputCreateA(uint32_t instance, uint32_t version, guest *to, void *outer) { return old_factory(to); }
int x_DirectInputCreateW(uint32_t instance, uint32_t version, guest *to, void *outer) { return old_factory(to); }
//= i32 DirectInputCreateEx(i32, i32, ptr, ptr, ptr)
int x_DirectInputCreateEx(uint32_t instance, uint32_t version, const void *iid, guest *to, void *outer) { return old_factory(to); }

//= i32 IDirectInput8_QueryInterface|IDirectInputDevice8_QueryInterface(ptr, ptr, ptr)
int x_IDirectInput8_QueryInterface(struct input *o, const void *iid, guest *to) {
    o->refs++;
    *to = bl_guest(o);
    return 0;
}
int x_IDirectInputDevice8_QueryInterface(struct input *o, const void *iid, guest *to) { return x_IDirectInput8_QueryInterface(o, iid, to); }
//= i32 IDirectInput8_AddRef|IDirectInputDevice8_AddRef(ptr)
int x_IDirectInput8_AddRef(struct input *o) { return ++o->refs; }
int x_IDirectInputDevice8_AddRef(struct input *o) { return ++o->refs; }
//= i32 IDirectInput8_Release|IDirectInputDevice8_Release(ptr)
int x_IDirectInput8_Release(struct input *o) {
    int left = --o->refs;
    if (!left) {
        for (int i = 0; i < 16; i++)
            if (watched[i] == o) watched[i] = NULL;
        if (o->exclusive) w_mouse_exclusive(0);
        guest_free(o);
    }
    return left;
}
int x_IDirectInputDevice8_Release(struct input *o) { return x_IDirectInput8_Release(o); }

// GUID_SysMouse and GUID_SysKeyboard differ in their first word.
//= i32 IDirectInput8_CreateDevice(ptr, ptr, ptr, ptr)
int x_IDirectInput8_CreateDevice(struct input *o, const uint32_t *guid, guest *to, void *outer) {
    static const char *const names[] = {"QueryInterface", "AddRef", "Release", "GetCapabilities", "EnumObjects", "GetProperty",
        "SetProperty", "Acquire", "Unacquire", "GetDeviceState", "GetDeviceData", "SetDataFormat", "SetEventNotification",
        "SetCooperativeLevel", "GetObjectInfo", "GetDeviceInfo", "RunControlPanel", "Initialize", "CreateEffect", "EnumEffects",
        "GetEffectInfo", "GetForceFeedbackState", "SendForceFeedbackCommand", "EnumCreatedEffectObjects", "Escape", "Poll",
        "SendDeviceData", "EnumEffectsInFile", "WriteEffectToFile", "BuildActionMap", "SetActionMap", "GetImageInfo"};
    static guest table;
    if (!table) table = table_of("IDirectInputDevice8", names, 32);
    if (guid[0] != 0x6f1d2b60 && guid[0] != 0x6f1d2b61) return 0x80040154;
    struct input *d = input_new(table, guid[0] == 0x6f1d2b60 ? MOUSE : KEYBOARD);
    w_mouse_motion(d->last);
    d->old = o->old;
    *to = bl_guest(d);
    return 0;
}
//= i32 IDirectInput7_CreateDeviceEx(ptr, ptr, ptr, ptr, ptr)
int x_IDirectInput7_CreateDeviceEx(struct input *o, const uint32_t *guid, const void *iid, guest *to, void *outer) {
    return x_IDirectInput8_CreateDevice(o, guid, to, outer);
}
// The type of the mouse or the keyboard, as the version numbers it.
static uint32_t kind_of(int mouse, bool old) { return old ? (mouse ? 0x202 : 0x403) : (mouse ? 0x112 : 0x113); }

// DIDEVICEINSTANCEA
struct instance { uint32_t size, instance[4], product[4], type; char instance_name[260], product_name[260]; uint32_t ff[4]; uint16_t page, usage; };
//= i32 IDirectInput8_EnumDevices(ptr, i32, i64, i64, i32)
int x_IDirectInput8_EnumDevices(struct input *o, uint32_t class, guest callback, guest reference, uint32_t flags) {
    struct instance *i = guest_calloc(1, sizeof *i);
    for (int mouse = 1; mouse >= 0; mouse--) {
        // All devices, the class of pointers or keyboards, or the type itself.
        if (class && class != (mouse ? 2u : 3u) && class != (mouse ? 0x12u : 0x13u)) continue;
        memset(i, 0, sizeof *i);
        i->size = sizeof *i;
        uint32_t guid[4] = {mouse ? 0x6f1d2b60 : 0x6f1d2b61, 0x11cfd5a0, 0x4544c7bf, 0x00005453};
        memcpy(i->instance, guid, 16), memcpy(i->product, guid, 16);
        i->type = kind_of(mouse, o->old);
        strcpy(i->instance_name, mouse ? "Mouse" : "Keyboard"), strcpy(i->product_name, i->instance_name);
        if (!bl_callback(bl_cpu, callback, bl_guest(i), reference, 0, 0)) break;
    }
    guest_free(i);
    return 0;
}
//= i32 IDirectInput8_GetDeviceStatus(ptr, ptr)
int x_IDirectInput8_GetDeviceStatus(struct input *o, const void *guid) { return 0; }

//= i32 IDirectInputDevice8_SetProperty(ptr, ptr, ptr)
int x_IDirectInputDevice8_SetProperty(struct input *d, const void *what, const uint32_t *value) {
    // DIPROP_BUFFERSIZE is the number 1 in place of a GUID.
    if (bl_guest(what) == 1) d->buffered = value[4];
    return 0;
}
//= i32 IDirectInputDevice8_SetDataFormat(ptr, ptr)
int x_IDirectInputDevice8_SetDataFormat(struct input *d, const void *format) { return 0; }
//= i32 IDirectInputDevice8_Acquire|IDirectInputDevice8_Unacquire|IDirectInputDevice8_Poll(ptr)
int x_IDirectInputDevice8_Acquire(struct input *d) {
    w_mouse_motion(d->last);
    if (d->exclusive) w_mouse_exclusive(1);
    return 0;
}
int x_IDirectInputDevice8_Unacquire(struct input *d) {
    if (d->exclusive) w_mouse_exclusive(0);
    return 0;
}
int x_IDirectInputDevice8_Poll(struct input *d) { return 0; }
//= i32 IDirectInputDevice8_SetCooperativeLevel(ptr, i64, i32)
int x_IDirectInputDevice8_SetCooperativeLevel(struct input *d, guest window, uint32_t flags) {
    d->exclusive = d->kind == MOUSE && flags & 1;
    return 0;
}
//= i32 IDirectInputDevice8_SetEventNotification(ptr, i64)
int x_IDirectInputDevice8_SetEventNotification(struct input *d, guest event) {
    d->event = event;
    int at = -1;
    for (int i = 0; i < 16; i++)
        if (watched[i] == d || (at < 0 && !watched[i])) at = i;
    if (at >= 0) watched[at] = event ? d : NULL;
    bl_input_hook = happened;
    return 0;
}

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

// DIMOUSESTATE: how far it and its wheel moved, then its buttons.
static void mouse(struct input *d, int32_t moved[3], uint8_t buttons[8]) {
    int32_t at[3];
    w_mouse_motion(at);
    for (int i = 0; i < 3; i++) moved[i] = at[i] - d->last[i];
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
        int32_t moved[3];
        uint8_t buttons[8];
        mouse(d, moved, buttons);
        if (size >= 16) {
            memcpy(to, moved, 12);
            memcpy((uint8_t *)to + 12, buttons, size >= 20 ? 8 : 4);
        }
    }
    return 0;
}
// What changed since the last time: DIDEVICEOBJECTDATA.
struct change { uint32_t offset, value, time, sequence; guest data; };
//= i32 IDirectInputDevice8_GetDeviceData(ptr, i32, ptr, ptr, i32)
int x_IDirectInputDevice8_GetDeviceData(struct input *d, uint32_t size, struct change *to, uint32_t *count, uint32_t flags) {
    uint32_t room = *count, n = 0, now = x_GetTickCount();
#define CHANGE(at, v) do { if (to && n < room) to[n] = (struct change){at, v, now, ++d->sequence, d->mapped ? d->app[at] : 0}; n++; } while (0)
    if (d->kind == KEYBOARD) {
        for (int i = 0; i < 256 && (!to || n < room); i++) {
            uint8_t v = down(keys[i]) ? 0x80 : 0;
            if (v != d->keys[i]) {
                if (!(flags & 1)) d->keys[i] = v;
                CHANGE(i, v);
            }
        }
    } else {
        int32_t moved[3], was[3] = {d->last[0], d->last[1], d->last[2]};
        uint8_t buttons[8];
        mouse(d, moved, buttons);
        if (flags & 1) memcpy(d->last, was, sizeof was);
        if (moved[0]) CHANGE(0, moved[0]);
        if (moved[1]) CHANGE(4, moved[1]);
        if (moved[2]) CHANGE(8, moved[2]);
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
    c[1] = 1, c[2] = kind_of(d->kind == MOUSE, d->old);
    c[3] = d->kind == MOUSE ? 3 : 0, c[4] = d->kind == MOUSE ? 8 : 256;
    return 0;
}

// ---- What the devices are made of -------------------------------------------

// The keyboard's objects are its keys, at their scan codes; the mouse has
// three axes and eight buttons. The number of one is its kind and which of that
// kind it is.
struct object_instance {
    uint32_t size, kind[4], offset, type, flags;
    char name[260];
    uint32_t force, resolution;
    uint16_t collection, designator, page, usage;
    uint32_t dimension;
    uint16_t exponent, reserved;
};
static bool object_of_device(const struct input *d, uint32_t n, struct object_instance *o) {
    uint32_t data1, offset, type;
    char name[32];
    if (d->kind == KEYBOARD) {
        if (n > 255 || !keys[n]) return false;
        data1 = 0x55728220, offset = n, type = 4 | n << 8;
        uint8_t v = keys[n];
        if ((v >= 'A' && v <= 'Z') || (v >= '0' && v <= '9')) snprintf(name, sizeof name, "%c", v);
        else snprintf(name, sizeof name, "Key %u", n);
    } else {
        if (n >= 11) return false;
        if (n < 3) {
            data1 = 0xa36d02e0 + n, offset = 4 * n, type = 1 | n << 8;
            snprintf(name, sizeof name, "%s", n == 0 ? "X-axis" : n == 1 ? "Y-axis" : "Wheel");
        } else {
            data1 = 0xa36d02f0, offset = 12 + n - 3, type = 4 | n << 8;
            snprintf(name, sizeof name, "Button %u", n - 3);
        }
    }
    uint32_t size = o->size;
    struct object_instance made = {sizeof made, {data1, 0x11cfc9f3, 0x4544c7bf, 0x00005453}, offset, type};
    snprintf(made.name, sizeof made.name, "%s", name);
    memcpy(o, &made, size && size < sizeof made ? size : sizeof made);
    if (size && size < sizeof made) o->size = size;
    return true;
}
//= i32 IDirectInputDevice8_EnumObjects(ptr, i64, i64, i32)
int x_IDirectInputDevice8_EnumObjects(struct input *d, guest callback, guest reference, uint32_t flags) {
    struct object_instance *o = guest_calloc(1, sizeof *o);
    for (uint32_t n = 0; n < 256; n++) {
        o->size = sizeof *o;
        if (!object_of_device(d, n, o)) continue;
        // All of them, or those of the kinds asked for.
        if (flags & 0xff && !(flags & o->type & 0xff)) continue;
        if (!bl_callback(bl_cpu, callback, bl_guest(o), reference, 0, 0)) break;
    }
    guest_free(o);
    return 0;
}
// `how` 1 names an object by where it is in the data, 2 by its number.
static int find_object(const struct input *d, uint32_t what, uint32_t how, struct object_instance *o) {
    struct object_instance one = {sizeof one};
    for (uint32_t n = 0; n < 256; n++) {
        one.size = sizeof one;
        if (object_of_device(d, n, &one) && ((how == 1 && one.offset == what) || (how == 2 && (one.type & 0x00ffff0f) == (what & 0x00ffff0f)))) {
            if (o) memcpy(o, &one, o->size && o->size < sizeof one ? o->size : sizeof one);
            return 1;
        }
    }
    return 0;
}
//= i32 IDirectInputDevice8_GetObjectInfo(ptr, ptr, i32, i32)
int x_IDirectInputDevice8_GetObjectInfo(struct input *d, struct object_instance *to, uint32_t what, uint32_t how) {
    return find_object(d, what, how, to) ? 0 : 0x80070002;
}
static void describe(const struct input *d, struct instance *i) {
    bool is = d->kind == MOUSE;
    uint32_t size = i->size, guid[4] = {is ? 0x6f1d2b60 : 0x6f1d2b61, 0x11cfd5a0, 0x4544c7bf, 0x00005453};
    struct instance made = {sizeof made};
    memcpy(made.instance, guid, 16), memcpy(made.product, guid, 16);
    made.type = kind_of(is, d->old);
    strcpy(made.instance_name, is ? "Mouse" : "Keyboard"), strcpy(made.product_name, made.instance_name);
    memcpy(i, &made, size && size < sizeof made ? size : sizeof made);
}
//= i32 IDirectInputDevice8_GetDeviceInfo(ptr, ptr)
int x_IDirectInputDevice8_GetDeviceInfo(struct input *d, struct instance *to) {
    describe(d, to);
    return 0;
}
// A property is named by a small number: 1 the buffer's size, 2 whether axes
// report positions or movement, 3 how finely, 4 an axis' range, 8 whether it
// centers itself.
//= i32 IDirectInputDevice8_GetProperty(ptr, ptr, ptr)
int x_IDirectInputDevice8_GetProperty(struct input *d, const void *what, uint32_t *to) {
    switch (bl_guest(what)) {
    case 1: to[4] = d->buffered; return 0;
    case 2: to[4] = 1; return 0;
    case 3: to[4] = d->kind == MOUSE && to[2] == 8 ? 120 : 1; return 0;
    case 4: to[4] = 0x80000000, to[5] = 0x7fffffff; return 0;
    case 8: to[4] = 0; return 0;
    default: return 0x80004001;
    }
}

// ---- Actions mapped to keys and buttons -------------------------------------

// DIACTIONA, and the start of DIACTIONFORMATA.
struct action { guest app; uint32_t semantic, flags; guest name; uint32_t guid[4], object, how; };
struct action_format { uint32_t size, action_size, data_size, count; guest actions; uint32_t map[4], genre, buffer; };
// A semantic of the keyboard (0x81) has a scan code in it; of the mouse (0x82)
// an axis (3) or a button (4) and which one.
static int object_for(const struct input *d, uint32_t semantic) {
    uint32_t which = semantic >> 24, group = semantic >> 8 & 0xff, index = semantic & 0xff;
    if (d->kind == KEYBOARD && which == 0x81) return keys[index] ? 4 | index << 8 : 0;
    if (d->kind == MOUSE && which == 0x82 && group == 3 && index < 3) return 1 | index << 8;
    if (d->kind == MOUSE && which == 0x82 && group == 4 && index < 8) return 4 | (index + 3) << 8;
    return 0;
}
//= i32 IDirectInputDevice8_BuildActionMap(ptr, ptr, ptr, i32)
int x_IDirectInputDevice8_BuildActionMap(struct input *d, struct action_format *f, const char *user, uint32_t flags) {
    struct action *a = H(f->actions);
    int mapped = 0;
    for (uint32_t i = 0; i < f->count; i++) {
        int object = object_for(d, a[i].semantic);
        if (!object || a[i].how) continue;
        a[i].object = object, a[i].how = 0x20;   // by its semantic
        uint32_t guid[4] = {d->kind == MOUSE ? 0x6f1d2b60 : 0x6f1d2b61, 0x11cfd5a0, 0x4544c7bf, 0x00005453};
        memcpy(a[i].guid, guid, 16);
        mapped++;
    }
    return mapped ? 0 : 1;
}
//= i32 IDirectInputDevice8_SetActionMap(ptr, ptr, ptr, i32)
int x_IDirectInputDevice8_SetActionMap(struct input *d, struct action_format *f, const char *user, uint32_t flags) {
    const struct action *a = H(f->actions);
    memset(d->app, 0, sizeof d->app);
    d->mapped = false;
    for (uint32_t i = 0; i < f->count; i++) {
        struct object_instance o = {sizeof o};
        if (a[i].object && a[i].how && find_object(d, a[i].object, 2, &o) && o.offset < 256) d->app[o.offset] = a[i].app, d->mapped = true;
    }
    d->buffered = f->buffer;
    return d->mapped ? 0 : 1;
}
//= i32 IDirectInput8_EnumDevicesBySemantics(ptr, ptr, ptr, i64, i64, i32)
int x_IDirectInput8_EnumDevicesBySemantics(struct input *o, const char *user, struct action_format *f, guest callback,
                                           guest reference, uint32_t flags) {
    struct instance *i = guest_calloc(1, sizeof *i);
    for (int mouse = 1; mouse >= 0; mouse--) {
        uint32_t guid[4] = {mouse ? 0x6f1d2b60 : 0x6f1d2b61};
        guest device = 0;
        if (x_IDirectInput8_CreateDevice(o, guid, &device, NULL)) continue;
        i->size = sizeof *i;
        describe(H(device), i);
        // The callback is given the device, and may keep it.
        int more = (int)bl_callback6(bl_cpu, callback, bl_guest(i), device, 1, mouse, reference, 0);
        x_IDirectInput8_Release(H(device));
        if (!more) break;
    }
    guest_free(i);
    return 0;
}

// ---- What a mouse and a keyboard do not have --------------------------------

// Nothing pushes back.
//= i32 IDirectInputDevice8_CreateEffect(ptr, ptr, ptr, ptr, ptr) = x_d3di_unsupported5
int x_d3di_unsupported5(void *o, void *a, void *b, guest *to, void *c) {
    if (to) *to = 0;
    return 0x80004001;
}
//= i32 IDirectInputDevice8_EnumEffects(ptr, i32, i32, i32) = x_di_none4
int x_di_none4(void *o, uint32_t callback, uint32_t reference, uint32_t kind) { return 0; }
//= i32 IDirectInputDevice8_GetEffectInfo(ptr, ptr, ptr)
int x_IDirectInputDevice8_GetEffectInfo(void *o, void *to, const void *guid) { return 0x80040154; }
//= i32 IDirectInputDevice8_GetForceFeedbackState(ptr, ptr)
int x_IDirectInputDevice8_GetForceFeedbackState(void *o, uint32_t *to) { return *to = 0, 0x80004001; }
//= i32 IDirectInputDevice8_SendForceFeedbackCommand(ptr, i32)
int x_IDirectInputDevice8_SendForceFeedbackCommand(void *o, uint32_t command) { return 0x80004001; }
//= i32 IDirectInputDevice8_EnumCreatedEffectObjects(ptr, i32, i32, i32) = x_di_none4
//= i32 IDirectInputDevice8_Escape(ptr, ptr)
int x_IDirectInputDevice8_Escape(void *o, void *escape) { return 0x80004001; }
//= i32 IDirectInputDevice8_SendDeviceData(ptr, i32, ptr, ptr, i32)
int x_IDirectInputDevice8_SendDeviceData(void *o, uint32_t size, void *data, uint32_t *count, uint32_t flags) { return 0x80004001; }
//= i32 IDirectInputDevice8_EnumEffectsInFile(ptr, ptr, i32, i32, i32) = x_di_file5
//= i32 IDirectInputDevice8_WriteEffectToFile(ptr, ptr, i32, ptr, i32) = x_di_file5
int x_di_file5(void *o, const char *file, uint32_t a, uint32_t b, uint32_t c) { return 0x80004001; }
//= i32 IDirectInputDevice8_GetImageInfo(ptr, ptr)
int x_IDirectInputDevice8_GetImageInfo(void *o, void *to) { return 0x80004001; }
//= i32 IDirectInputDevice8_RunControlPanel(ptr, i32, i32) = x_di_fine3
//= i32 IDirectInput8_RunControlPanel(ptr, i32, i32) = x_di_fine3
//= i32 IDirectInputDevice8_Initialize(ptr, i32, i32, ptr) = x_di_fine4
//= i32 IDirectInput8_Initialize(ptr, i32, i32) = x_di_fine3
int x_di_fine3(void *o, uint32_t a, uint32_t b) { return 0; }
int x_di_fine4(void *o, uint32_t a, uint32_t b, void *c) { return 0; }
// No device goes by a name of its own, and there is no screen to set them up.
//= i32 IDirectInput8_FindDevice(ptr, ptr, ptr, ptr)
int x_IDirectInput8_FindDevice(void *o, const void *class, const char *name, void *to) { return 0x80040154; }
//= i32 IDirectInput8_ConfigureDevices(ptr, i32, ptr, i32, i32)
int x_IDirectInput8_ConfigureDevices(void *o, uint32_t callback, void *parameters, uint32_t flags, uint32_t reference) { return 0x80004001; }
