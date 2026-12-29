// DirectShow, as far as playing a video: no picture or sound comes of it, and
// each one is over as soon as it is run. The program is told so as Windows
// would, by the message it asked for and an event of completion, so that it goes
// on to what follows its videos.
#include <stdio.h>
#include <string.h>
#include "guest.h"

extern int w_PostMessageW(uint64_t, uint32_t, uint64_t, int64_t);

enum { STOPPED, PAUSED, RUNNING };
enum { GRAPH, CONTROL, EVENTS, VIDEO, SEEKING, PARTS };
// What the program holds is one of the parts: its table of functions comes first.
struct part { guest table; struct graph *of; };
struct graph {
    struct part parts[PARTS];
    uint32_t refs, state, message;
    bool finished;              // an event of completion is waiting
    uint64_t window;
    int64_t data;
};

static void tell(const struct graph *g) {
    if (g->window) w_PostMessageW(g->window, g->message, 0, g->data);
}

//= i32 IGraphBuilder_AddFilter(ptr, ptr, ptr) => -2147467263
//= i32 IGraphBuilder_RemoveFilter(ptr, ptr) => -2147467263
//= i32 IGraphBuilder_EnumFilters(ptr, ptr) => -2147467263
//= i32 IGraphBuilder_FindFilterByName(ptr, ptr, ptr) => -2147467263
//= i32 IGraphBuilder_ConnectDirect(ptr, ptr, ptr, ptr) => -2147467263
//= i32 IGraphBuilder_Reconnect(ptr, ptr) => -2147467263
//= i32 IGraphBuilder_Disconnect(ptr, ptr) => -2147467263
//= i32 IGraphBuilder_SetDefaultSyncSource(ptr) => 0
//= i32 IGraphBuilder_Connect(ptr, ptr, ptr) => -2147467263
//= i32 IGraphBuilder_Render(ptr, ptr) => -2147467263
//= i32 IGraphBuilder_RenderFile(ptr, ptr, ptr) => 0
//= i32 IGraphBuilder_AddSourceFilter(ptr, ptr, ptr, ptr) => -2147467263
//= i32 IGraphBuilder_SetLogFile(ptr, ptr) => 0
//= i32 IGraphBuilder_Abort(ptr) => 0
//= i32 IGraphBuilder_ShouldOperationContinue(ptr) => 0
//= i32 IMediaControl_GetTypeInfoCount(ptr, ptr) => -2147467263
//= i32 IMediaControl_GetTypeInfo(ptr, ptr, ptr, ptr) => -2147467263
//= i32 IMediaControl_GetIDsOfNames(ptr, ptr, ptr, ptr, ptr, ptr) => -2147467263
//= i32 IMediaControl_Invoke(ptr, ptr, ptr, ptr, ptr, ptr, ptr, ptr, ptr) => -2147467263
//= i32 IMediaControl_RenderFile(ptr, ptr) => 0
//= i32 IMediaControl_AddSourceFilter(ptr, ptr, ptr) => -2147467263
//= i32 IMediaControl_get_FilterCollection(ptr, ptr) => -2147467263
//= i32 IMediaControl_get_RegFilterCollection(ptr, ptr) => -2147467263
//= i32 IMediaEventEx_GetTypeInfoCount(ptr, ptr) => -2147467263
//= i32 IMediaEventEx_GetTypeInfo(ptr, ptr, ptr, ptr) => -2147467263
//= i32 IMediaEventEx_GetIDsOfNames(ptr, ptr, ptr, ptr, ptr, ptr) => -2147467263
//= i32 IMediaEventEx_Invoke(ptr, ptr, ptr, ptr, ptr, ptr, ptr, ptr, ptr) => -2147467263
//= i32 IMediaEventEx_GetEventHandle(ptr, ptr) => -2147467263
//= i32 IMediaEventEx_CancelDefaultHandling(ptr, ptr) => 0
//= i32 IMediaEventEx_RestoreDefaultHandling(ptr, ptr) => 0
//= i32 IMediaEventEx_FreeEventParams(ptr, ptr, ptr, ptr) => 0
//= i32 IMediaEventEx_SetNotifyFlags(ptr, ptr) => 0
//= i32 IMediaEventEx_GetNotifyFlags(ptr, ptr) => -2147467263
//= i32 IVideoWindow_GetTypeInfoCount(ptr, ptr) => -2147467263
//= i32 IVideoWindow_GetTypeInfo(ptr, ptr, ptr, ptr) => -2147467263
//= i32 IVideoWindow_GetIDsOfNames(ptr, ptr, ptr, ptr, ptr, ptr) => -2147467263
//= i32 IVideoWindow_Invoke(ptr, ptr, ptr, ptr, ptr, ptr, ptr, ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_Caption(ptr, ptr) => 0
//= i32 IVideoWindow_get_Caption(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_WindowStyle(ptr, ptr) => 0
//= i32 IVideoWindow_get_WindowStyle(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_WindowStyleEx(ptr, ptr) => 0
//= i32 IVideoWindow_get_WindowStyleEx(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_AutoShow(ptr, ptr) => 0
//= i32 IVideoWindow_get_AutoShow(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_WindowState(ptr, ptr) => 0
//= i32 IVideoWindow_get_WindowState(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_BackgroundPalette(ptr, ptr) => 0
//= i32 IVideoWindow_get_BackgroundPalette(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_Visible(ptr, ptr) => 0
//= i32 IVideoWindow_get_Visible(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_Left(ptr, ptr) => 0
//= i32 IVideoWindow_get_Left(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_Width(ptr, ptr) => 0
//= i32 IVideoWindow_get_Width(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_Top(ptr, ptr) => 0
//= i32 IVideoWindow_get_Top(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_Height(ptr, ptr) => 0
//= i32 IVideoWindow_get_Height(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_Owner(ptr, ptr) => 0
//= i32 IVideoWindow_get_Owner(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_MessageDrain(ptr, ptr) => 0
//= i32 IVideoWindow_get_MessageDrain(ptr, ptr) => -2147467263
//= i32 IVideoWindow_get_BorderColor(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_BorderColor(ptr, ptr) => 0
//= i32 IVideoWindow_get_FullScreenMode(ptr, ptr) => -2147467263
//= i32 IVideoWindow_put_FullScreenMode(ptr, ptr) => 0
//= i32 IVideoWindow_SetWindowForeground(ptr, ptr) => 0
//= i32 IVideoWindow_NotifyOwnerMessage(ptr, ptr, ptr, ptr, ptr) => 0
//= i32 IVideoWindow_SetWindowPosition(ptr, ptr, ptr, ptr, ptr) => 0
//= i32 IVideoWindow_GetWindowPosition(ptr, ptr, ptr, ptr, ptr) => -2147467263
//= i32 IVideoWindow_GetMinIdealImageSize(ptr, ptr, ptr) => -2147467263
//= i32 IVideoWindow_GetMaxIdealImageSize(ptr, ptr, ptr) => -2147467263
//= i32 IVideoWindow_GetRestorePosition(ptr, ptr, ptr, ptr, ptr) => -2147467263
//= i32 IVideoWindow_HideCursor(ptr, ptr) => 0
//= i32 IVideoWindow_IsCursorHidden(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_GetCapabilities(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_CheckCapabilities(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_IsFormatSupported(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_QueryPreferredFormat(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_GetTimeFormat(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_IsUsingTimeFormat(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_SetTimeFormat(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_GetDuration(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_GetStopPosition(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_GetCurrentPosition(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_ConvertTimeFormat(ptr, ptr, ptr, ptr, ptr, ptr) => -2147467263
//= i32 IMediaSeeking_SetPositions(ptr, ptr, ptr, ptr, ptr) => -2147467263
//= i32 IMediaSeeking_GetPositions(ptr, ptr, ptr) => -2147467263
//= i32 IMediaSeeking_GetAvailable(ptr, ptr, ptr) => -2147467263
//= i32 IMediaSeeking_SetRate(ptr, ptr, ptr) => -2147467263
//= i32 IMediaSeeking_GetRate(ptr, ptr) => -2147467263
//= i32 IMediaSeeking_GetPreroll(ptr, ptr) => -2147467263

//= i32 IGraphBuilder_QueryInterface(ptr, ptr, ptr) = x_quartz_QueryInterface
//= i32 IGraphBuilder_AddRef(ptr) = x_quartz_AddRef
//= i32 IGraphBuilder_Release(ptr) = x_quartz_Release
//= i32 IMediaControl_QueryInterface(ptr, ptr, ptr) = x_quartz_QueryInterface
//= i32 IMediaControl_AddRef(ptr) = x_quartz_AddRef
//= i32 IMediaControl_Release(ptr) = x_quartz_Release
//= i32 IMediaEventEx_QueryInterface(ptr, ptr, ptr) = x_quartz_QueryInterface
//= i32 IMediaEventEx_AddRef(ptr) = x_quartz_AddRef
//= i32 IMediaEventEx_Release(ptr) = x_quartz_Release
//= i32 IVideoWindow_QueryInterface(ptr, ptr, ptr) = x_quartz_QueryInterface
//= i32 IVideoWindow_AddRef(ptr) = x_quartz_AddRef
//= i32 IVideoWindow_Release(ptr) = x_quartz_Release
//= i32 IMediaSeeking_QueryInterface(ptr, ptr, ptr) = x_quartz_QueryInterface
//= i32 IMediaSeeking_AddRef(ptr) = x_quartz_AddRef
//= i32 IMediaSeeking_Release(ptr) = x_quartz_Release
static int x_quartz_part(struct graph *, const uint32_t *, guest *);
int x_quartz_QueryInterface(struct part *p, const uint32_t *iid, guest *to) { return x_quartz_part(p->of, iid, to); }
int x_quartz_AddRef(struct part *p) { return ++p->of->refs; }
int x_quartz_Release(struct part *p) {
    uint32_t left = --p->of->refs;
    if (!left) guest_free(p->of);
    return left;
}

//= i32 IMediaControl_Run(ptr)
int x_IMediaControl_Run(struct part *p) {
    p->of->state = RUNNING, p->of->finished = true;
    tell(p->of);
    return 0;
}
//= i32 IMediaControl_Pause(ptr)
int x_IMediaControl_Pause(struct part *p) { return p->of->state = PAUSED, 0; }
//= i32 IMediaControl_Stop|IMediaControl_StopWhenReady(ptr) = x_IMediaControl_Stop
int x_IMediaControl_Stop(struct part *p) { return p->of->state = STOPPED, 0; }
//= i32 IMediaControl_GetState(ptr, i32, ptr)
int x_IMediaControl_GetState(struct part *p, int timeout, uint32_t *to) { return *to = p->of->state, 0; }
//= i32 IMediaEventEx_GetEvent(ptr, ptr, ptr, ptr, i32)
int x_IMediaEventEx_GetEvent(struct part *p, int *code, guest *first, guest *second, int timeout) {
    if (!p->of->finished) return (int)0x80004004;  // E_ABORT: nothing is waiting
    p->of->finished = false;
    *code = 1, *first = 0, *second = 0;           // EC_COMPLETE
    return 0;
}
//= i32 IMediaEventEx_WaitForCompletion(ptr, i32, ptr)
int x_IMediaEventEx_WaitForCompletion(struct part *p, int timeout, int *code) { return *code = 1, 0; }
//= i32 IMediaEventEx_SetNotifyWindow(ptr, i64, i32, i64)
int x_IMediaEventEx_SetNotifyWindow(struct part *p, uint64_t window, uint32_t message, int64_t data) {
    p->of->window = window, p->of->message = message, p->of->data = data;
    if (p->of->finished) tell(p->of);
    return 0;
}

// In the order of the parts, the methods of each in the order of their table.
static const char *const IGraphBuilder_names[] = {"QueryInterface", "AddRef", "Release", "AddFilter", "RemoveFilter", "EnumFilters", "FindFilterByName", "ConnectDirect", "Reconnect", "Disconnect", "SetDefaultSyncSource", "Connect", "Render", "RenderFile", "AddSourceFilter", "SetLogFile", "Abort", "ShouldOperationContinue"};
static const char *const IMediaControl_names[] = {"QueryInterface", "AddRef", "Release", "GetTypeInfoCount", "GetTypeInfo", "GetIDsOfNames", "Invoke", "Run", "Pause", "Stop", "GetState", "RenderFile", "AddSourceFilter", "get_FilterCollection", "get_RegFilterCollection", "StopWhenReady"};
static const char *const IMediaEventEx_names[] = {"QueryInterface", "AddRef", "Release", "GetTypeInfoCount", "GetTypeInfo", "GetIDsOfNames", "Invoke", "GetEventHandle", "GetEvent", "WaitForCompletion", "CancelDefaultHandling", "RestoreDefaultHandling", "FreeEventParams", "SetNotifyWindow", "SetNotifyFlags", "GetNotifyFlags"};
static const char *const IVideoWindow_names[] = {"QueryInterface", "AddRef", "Release", "GetTypeInfoCount", "GetTypeInfo", "GetIDsOfNames", "Invoke", "put_Caption", "get_Caption", "put_WindowStyle", "get_WindowStyle", "put_WindowStyleEx", "get_WindowStyleEx", "put_AutoShow", "get_AutoShow", "put_WindowState", "get_WindowState", "put_BackgroundPalette", "get_BackgroundPalette", "put_Visible", "get_Visible", "put_Left", "get_Left", "put_Width", "get_Width", "put_Top", "get_Top", "put_Height", "get_Height", "put_Owner", "get_Owner", "put_MessageDrain", "get_MessageDrain", "get_BorderColor", "put_BorderColor", "get_FullScreenMode", "put_FullScreenMode", "SetWindowForeground", "NotifyOwnerMessage", "SetWindowPosition", "GetWindowPosition", "GetMinIdealImageSize", "GetMaxIdealImageSize", "GetRestorePosition", "HideCursor", "IsCursorHidden"};
static const char *const IMediaSeeking_names[] = {"QueryInterface", "AddRef", "Release", "GetCapabilities", "CheckCapabilities", "IsFormatSupported", "QueryPreferredFormat", "GetTimeFormat", "IsUsingTimeFormat", "SetTimeFormat", "GetDuration", "GetStopPosition", "GetCurrentPosition", "ConvertTimeFormat", "SetPositions", "GetPositions", "GetAvailable", "SetRate", "GetRate", "GetPreroll"};
static const struct { const char *name; const char *const *methods; int count; } kinds[PARTS] = {
    {"IGraphBuilder", IGraphBuilder_names, 18},
    {"IMediaControl", IMediaControl_names, 16},
    {"IMediaEventEx", IMediaEventEx_names, 16},
    {"IVideoWindow", IVideoWindow_names, 46},
    {"IMediaSeeking", IMediaSeeking_names, 20},
};

static guest table_of(int kind) {
    static guest tables[PARTS];
    if (tables[kind]) return tables[kind];
    guest *t = guest_calloc(kinds[kind].count, sizeof *t);
    for (int i = 0; i < kinds[kind].count; i++) {
        char name[128];
        snprintf(name, sizeof name, "%s_%s", kinds[kind].name, kinds[kind].methods[i]);
        t[i] = bl_named(name);
        if (!t[i]) fprintf(stderr, "quartz: no entry for %s\n", name);
    }
    return tables[kind] = bl_guest(t);
}
static int x_quartz_part(struct graph *g, const uint32_t *iid, guest *to) {
    int kind;
    switch (iid[0]) {
    case 0x00000000: case 0x56a8689f: case 0x56a868a9: kind = GRAPH; break;     // IUnknown, IFilterGraph, IGraphBuilder
    case 0x56a868b1: kind = CONTROL; break;
    case 0x56a868b6: case 0x56a868c0: kind = EVENTS; break;                     // IMediaEvent, IMediaEventEx
    case 0x56a868b4: kind = VIDEO; break;
    case 0x36b73880: kind = SEEKING; break;
    default: return *to = 0, (int)0x80004002;                                   // E_NOINTERFACE
    }
    g->refs++;
    *to = bl_guest(&g->parts[kind]);
    return 0;
}

// For CoCreateInstance, by the first part of the class.
int bl_quartz_instance(uint32_t class, const uint32_t *interface, guest *to) {
    if (class != 0xe436ebb3 && class != 0xe436ebb8) return (int)0x80040154;     // FilterGraph, and without its thread
    struct graph *g = guest_calloc(1, sizeof *g);
    for (int i = 0; i < PARTS; i++) g->parts[i] = (struct part){table_of(i), g};
    int result = x_quartz_part(g, interface, to);
    if (result) guest_free(g);
    return result;
}
