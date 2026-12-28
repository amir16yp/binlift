// Direct3D 8 for 32-bit programs, on the renderer of Direct3D 9: the objects are
// its objects, with tables in the order of version 8. What has the same
// arguments goes straight to it.
#define BL32 1
#include "d3d9_core.h"
extern int w_SetWindowPos(uint64_t, uint64_t, int, int, int, int, uint32_t);

static void set_table(void *object, const char *interface, const char *const *names, int count, uint32_t *table) {
    if (!*table) {
        uint32_t *t = guest_calloc(count, 4);
        for (int i = 0; i < count; i++) {
            char name[128];
            snprintf(name, sizeof name, "%s_%s", interface, names[i]);
            t[i] = bl_named(name);
            if (!t[i]) fprintf(stderr, "d3d8: no entry for %s\n", name);
        }
        *table = bl_guest(t);
    }
    ((struct object *)object)->table = H(*table);
}
#define RESOURCE_NAMES "QueryInterface", "AddRef", "Release", "GetDevice", "SetPrivateData", "GetPrivateData", "FreePrivateData", \
    "SetPriority", "GetPriority", "PreLoad", "GetType"

static void *as_surface(struct surface *s) {
    static const char *const names[] = {"QueryInterface", "AddRef", "Release", "GetDevice", "SetPrivateData", "GetPrivateData",
        "FreePrivateData", "GetContainer", "GetDesc", "LockRect", "UnlockRect"};
    static uint32_t table;
    if (s) set_table(s, "IDirect3DSurface8", names, 11, &table);
    return s;
}
static void *as_texture(struct texture *t) {
    static const char *const names[] = {RESOURCE_NAMES, "SetLOD", "GetLOD", "GetLevelCount", "GetLevelDesc", "GetSurfaceLevel",
        "LockRect", "UnlockRect", "AddDirtyRect"};
    static uint32_t table;
    set_table(t, "IDirect3DTexture8", names, 19, &table);
    return t;
}
static void *as_buffer(struct buffer *b, bool index) {
    static const char *const names[] = {RESOURCE_NAMES, "Lock", "Unlock", "GetDesc"};
    static uint32_t tables[2];
    set_table(b, index ? "IDirect3DIndexBuffer8" : "IDirect3DVertexBuffer8", names, 14, &tables[index]);
    return b;
}
static void out(uint32_t *to, const void *p) { *to = bl_guest(p); }
// The handle of the vertex shader that was set.
static uint32_t current;

// ---- The factory ----------------------------------------------------------------

//= i32 Direct3DCreate8(i32)
int x_Direct3DCreate8(uint32_t version) {
    static const char *const names[] = {"QueryInterface", "AddRef", "Release", "RegisterSoftwareDevice", "GetAdapterCount",
        "GetAdapterIdentifier", "GetAdapterModeCount", "EnumAdapterModes", "GetAdapterDisplayMode", "CheckDeviceType",
        "CheckDeviceFormat", "CheckDeviceMultiSampleType", "CheckDepthStencilMatch", "GetDeviceCaps", "GetAdapterMonitor", "CreateDevice"};
    static uint32_t table;
    struct object *f = object_new(sizeof *f, FACTORY, NULL);
    set_table(f, "IDirect3D8", names, 16, &table);
    return bl_guest(f);
}
//= i32 IDirect3D8_AddRef|IDirect3DDevice8_AddRef|IDirect3DSurface8_AddRef|IDirect3DTexture8_AddRef|IDirect3DVertexBuffer8_AddRef|IDirect3DIndexBuffer8_AddRef(ptr) = w_d3d9_AddRef
//= i32 IDirect3D8_Release|IDirect3DDevice8_Release|IDirect3DSurface8_Release|IDirect3DTexture8_Release|IDirect3DVertexBuffer8_Release|IDirect3DIndexBuffer8_Release(ptr) = w_d3d9_Release
//= i32 IDirect3D8_QueryInterface|IDirect3DDevice8_QueryInterface|IDirect3DSurface8_QueryInterface|IDirect3DTexture8_QueryInterface|IDirect3DVertexBuffer8_QueryInterface|IDirect3DIndexBuffer8_QueryInterface(ptr, ptr, ptr) = x_d3d8_QueryInterface
int x_d3d8_QueryInterface(struct object *o, const void *iid, uint32_t *to) {
    o->refs++;
    out(to, o);
    return 0;
}

//= i32 IDirect3D8_GetAdapterCount(ptr) = w_IDirect3D9_GetAdapterCount
//= i32 IDirect3D8_GetAdapterDisplayMode(ptr, i32, ptr) = w_IDirect3D9_GetAdapterDisplayMode
//= i32 IDirect3D8_CheckDeviceType(ptr, i32, i32, i32, i32, i32) = w_IDirect3D9_CheckDeviceType
//= i32 IDirect3D8_CheckDeviceFormat(ptr, i32, i32, i32, i32, i32, i32) = w_IDirect3D9_CheckDeviceFormat
//= i32 IDirect3D8_CheckDepthStencilMatch(ptr, i32, i32, i32, i32, i32) = w_IDirect3D9_CheckDepthStencilMatch
//= i32 IDirect3D8_GetAdapterMonitor(ptr, i32) = w_IDirect3D9_GetAdapterMonitor
//= i32 IDirect3D8_CheckDeviceMultiSampleType(ptr, i32, i32, i32, i32, i32)
int x_IDirect3D8_CheckDeviceMultiSampleType(struct object *f, uint32_t a, uint32_t type, uint32_t format, int windowed, uint32_t samples) {
    return samples ? NOTAVAILABLE : 0;
}

// The resolutions of games of the time, and that of the screen.
static const uint32_t modes[][2] = {{640, 480}, {800, 600}, {1024, 768}, {1280, 720}, {1280, 1024}, {1600, 900}, {1920, 1080}};
#define MODES (sizeof modes / sizeof *modes)
//= i32 IDirect3D8_GetAdapterModeCount(ptr, i32)
int x_IDirect3D8_GetAdapterModeCount(struct object *f, uint32_t adapter) { return MODES * 2; }
//= i32 IDirect3D8_EnumAdapterModes(ptr, i32, i32, ptr)
int x_IDirect3D8_EnumAdapterModes(struct object *f, uint32_t adapter, uint32_t n, uint32_t *to) {
    if (n >= MODES * 2) return INVALIDCALL;
    to[0] = modes[n / 2][0], to[1] = modes[n / 2][1], to[2] = 60, to[3] = n & 1 ? R5G6B5 : X8R8G8B8;
    return 0;
}
// Version 8 ends its identifier and its capabilities earlier.
//= i32 IDirect3D8_GetAdapterIdentifier(ptr, i32, i32, ptr)
int x_IDirect3D8_GetAdapterIdentifier(struct object *f, uint32_t adapter, uint32_t flags, char *to) {
    char full[1100];
    w_IDirect3D9_GetAdapterIdentifier(f, adapter, flags, full);
    memset(to, 0, 1068);
    memcpy(to, full, 1024);
    return 0;
}
static void capabilities8(uint32_t *to) {
    uint32_t c[76];
    capabilities(c);
    c[49] = 0xfffe0101, c[50] = 96, c[51] = 0xffff0104;
    memcpy(to, c, 212);
}
//= i32 IDirect3D8_GetDeviceCaps(ptr, i32, i32, ptr)
int x_IDirect3D8_GetDeviceCaps(struct object *f, uint32_t adapter, uint32_t type, uint32_t *to) {
    capabilities8(to);
    return 0;
}

// D3DPRESENT_PARAMETERS of version 8.
static struct present present_of(const uint32_t *p) {
    return (struct present){p[0], p[1], p[2], p[3], p[4], 0, p[5], p[6], p[7], p[8], p[9], p[10], p[11], p[12]};
}
static void fill_screen(struct device *d, const struct present *p) {
    // A full screen shows the window too (SWP_SHOWWINDOW).
    if (!p->windowed) w_SetWindowPos(p->window ?: d->window, 0, 0, 0, d->present.width, d->present.height, 0x44);
}
//= i32 IDirect3D8_CreateDevice(ptr, i32, i32, i64, i32, ptr, ptr)
int x_IDirect3D8_CreateDevice(struct object *f, uint32_t adapter, uint32_t type, handle focus, uint32_t flags, uint32_t *p, uint32_t *to) {
    struct present wide = present_of(p);
    struct device *d;
    int r = w_IDirect3D9_CreateDevice(f, adapter, type, focus, flags, &wide, &d);
    if (r) return r;
    static const char *const names[] = {"QueryInterface", "AddRef", "Release", "TestCooperativeLevel", "GetAvailableTextureMem",
        "ResourceManagerDiscardBytes", "GetDirect3D", "GetDeviceCaps", "GetDisplayMode", "GetCreationParameters", "SetCursorProperties",
        "SetCursorPosition", "ShowCursor", "CreateAdditionalSwapChain", "Reset", "Present", "GetBackBuffer", "GetRasterStatus",
        "SetGammaRamp", "GetGammaRamp", "CreateTexture", "CreateVolumeTexture", "CreateCubeTexture", "CreateVertexBuffer",
        "CreateIndexBuffer", "CreateRenderTarget", "CreateDepthStencilSurface", "CreateImageSurface", "CopyRects", "UpdateTexture",
        "GetFrontBuffer", "SetRenderTarget", "GetRenderTarget", "GetDepthStencilSurface", "BeginScene", "EndScene", "Clear",
        "SetTransform", "GetTransform", "MultiplyTransform", "SetViewport", "GetViewport", "SetMaterial", "GetMaterial", "SetLight",
        "GetLight", "LightEnable", "GetLightEnable", "SetClipPlane", "GetClipPlane", "SetRenderState", "GetRenderState",
        "BeginStateBlock", "EndStateBlock", "ApplyStateBlock", "CaptureStateBlock", "DeleteStateBlock", "CreateStateBlock",
        "SetClipStatus", "GetClipStatus", "GetTexture", "SetTexture", "GetTextureStageState", "SetTextureStageState",
        "ValidateDevice", "GetInfo", "SetPaletteEntries", "GetPaletteEntries", "SetCurrentTexturePalette", "GetCurrentTexturePalette",
        "DrawPrimitive", "DrawIndexedPrimitive", "DrawPrimitiveUP", "DrawIndexedPrimitiveUP", "ProcessVertices", "CreateVertexShader",
        "SetVertexShader", "GetVertexShader", "DeleteVertexShader", "SetVertexShaderConstant", "GetVertexShaderConstant",
        "GetVertexShaderDeclaration", "GetVertexShaderFunction", "SetStreamSource", "GetStreamSource", "SetIndices", "GetIndices",
        "CreatePixelShader", "SetPixelShader", "GetPixelShader", "DeletePixelShader", "SetPixelShaderConstant",
        "GetPixelShaderConstant", "GetPixelShaderFunction", "DrawRectPatch", "DrawTriPatch", "DeletePatch"};
    _Static_assert(sizeof names / sizeof *names == 97, "the methods of a device");
    static uint32_t table;
    set_table(d, "IDirect3DDevice8", names, 97, &table);
    p[0] = d->present.width, p[1] = d->present.height;
    fill_screen(d, &wide);
    out(to, d);
    return 0;
}

// ---- The device -----------------------------------------------------------------

//= i32 IDirect3DDevice8_TestCooperativeLevel(ptr) = w_IDirect3DDevice9_TestCooperativeLevel
//= i32 IDirect3DDevice8_GetAvailableTextureMem(ptr) = w_IDirect3DDevice9_GetAvailableTextureMem
//= i32 IDirect3DDevice8_ResourceManagerDiscardBytes(ptr, i32) = x_d3d8_discard
int x_d3d8_discard(struct device *d, uint32_t bytes) { return 0; }
//= i32 IDirect3DDevice8_GetDisplayMode(ptr, ptr)
int x_IDirect3DDevice8_GetDisplayMode(struct device *d, uint32_t *to) { return w_IDirect3DDevice9_GetDisplayMode(d, 0, to); }
//= i32 IDirect3DDevice8_GetDirect3D(ptr, ptr)
int x_IDirect3DDevice8_GetDirect3D(struct device *d, uint32_t *to) {
    d->factory->refs++;
    out(to, d->factory);
    return 0;
}
//= i32 IDirect3DDevice8_GetDeviceCaps(ptr, ptr)
int x_IDirect3DDevice8_GetDeviceCaps(struct device *d, uint32_t *to) {
    capabilities8(to);
    return 0;
}
//= i32 IDirect3DDevice8_SetCursorProperties(ptr, i32, i32, ptr) = x_d3d8_cursor
int x_d3d8_cursor(struct device *d, uint32_t x, uint32_t y, void *surface) { return 0; }
//= void IDirect3DDevice8_SetCursorPosition(ptr, i32, i32, i32) = w_IDirect3DDevice9_SetCursorPosition
//= i32 IDirect3DDevice8_ShowCursor(ptr, i32) = w_IDirect3DDevice9_ShowCursor
//= void IDirect3DDevice8_SetGammaRamp(ptr, i32, ptr) = x_d3d8_gamma
void x_d3d8_gamma(struct device *d, uint32_t flags, const void *ramp) {}
//= void IDirect3DDevice8_GetGammaRamp(ptr, ptr)
void x_IDirect3DDevice8_GetGammaRamp(struct device *d, uint16_t *ramp) {
    for (int i = 0; i < 768; i++) ramp[i] = (i & 255) * 257;
}
//= i32 IDirect3DDevice8_Reset(ptr, ptr)
int x_IDirect3DDevice8_Reset(struct device *d, uint32_t *p) {
    struct present wide = present_of(p);
    int r = w_IDirect3DDevice9_Reset(d, &wide);
    as_surface(d->back), as_surface(d->depth_surface);
    p[0] = d->present.width, p[1] = d->present.height;
    fill_screen(d, &wide);
    return r;
}
//= i32 IDirect3DDevice8_Present(ptr, ptr, ptr, i64, ptr) = w_IDirect3DDevice9_Present
//= i32 IDirect3DDevice8_GetBackBuffer(ptr, i32, i32, ptr)
int x_IDirect3DDevice8_GetBackBuffer(struct device *d, uint32_t n, uint32_t type, uint32_t *to) {
    d->back->o.refs++;
    out(to, as_surface(d->back));
    return 0;
}
//= i32 IDirect3DDevice8_GetRenderTarget(ptr, ptr)
int x_IDirect3DDevice8_GetRenderTarget(struct device *d, uint32_t *to) {
    d->color[0]->o.refs++;
    out(to, as_surface(d->color[0]));
    return 0;
}
//= i32 IDirect3DDevice8_GetDepthStencilSurface(ptr, ptr)
int x_IDirect3DDevice8_GetDepthStencilSurface(struct device *d, uint32_t *to) {
    *to = 0;
    if (!d->depth) return 0x88760866;
    d->depth->o.refs++;
    out(to, as_surface(d->depth));
    return 0;
}
//= i32 IDirect3DDevice8_SetRenderTarget(ptr, ptr, ptr)
int x_IDirect3DDevice8_SetRenderTarget(struct device *d, struct surface *target, struct surface *depth) {
    int result = target ? w_IDirect3DDevice9_SetRenderTarget(d, 0, target) : 0;
    return result ?: w_IDirect3DDevice9_SetDepthStencilSurface(d, depth);
}

//= i32 IDirect3DDevice8_CreateTexture(ptr, i32, i32, i32, i32, i32, i32, ptr)
int x_IDirect3DDevice8_CreateTexture(struct device *d, uint32_t width, uint32_t height, uint32_t levels, uint32_t usage,
                                    uint32_t format, uint32_t pool, uint32_t *to) {
    struct texture *t;
    int r = w_IDirect3DDevice9_CreateTexture(d, width, height, levels, usage, format, pool, &t, NULL);
    *to = 0;
    if (!r) out(to, as_texture(t));
    return r;
}
//= i32 IDirect3DDevice8_CreateVolumeTexture(ptr, i32, i32, i32, i32, i32, i32, i32, ptr)
int x_IDirect3DDevice8_CreateVolumeTexture(struct device *d, int w, int h, int depth, int levels, int usage, int format, int pool, uint32_t *to) {
    ONCE("volume textures of version 8 are not implemented\n");
    *to = 0;
    return INVALIDCALL;
}
//= i32 IDirect3DDevice8_CreateCubeTexture(ptr, i32, i32, i32, i32, i32, ptr)
int x_IDirect3DDevice8_CreateCubeTexture(struct device *d, int edge, int levels, int usage, int format, int pool, uint32_t *to) {
    ONCE("cube textures of version 8 are not implemented\n");
    *to = 0;
    return INVALIDCALL;
}
//= i32 IDirect3DDevice8_CreateVertexBuffer(ptr, i32, i32, i32, i32, ptr)
int x_IDirect3DDevice8_CreateVertexBuffer(struct device *d, uint32_t length, uint32_t usage, uint32_t fvf, uint32_t pool, uint32_t *to) {
    struct buffer *b;
    w_IDirect3DDevice9_CreateVertexBuffer(d, length, usage, fvf, pool, &b, NULL);
    out(to, as_buffer(b, false));
    return 0;
}
//= i32 IDirect3DDevice8_CreateIndexBuffer(ptr, i32, i32, i32, i32, ptr)
int x_IDirect3DDevice8_CreateIndexBuffer(struct device *d, uint32_t length, uint32_t usage, uint32_t format, uint32_t pool, uint32_t *to) {
    struct buffer *b;
    w_IDirect3DDevice9_CreateIndexBuffer(d, length, usage, format, pool, &b, NULL);
    out(to, as_buffer(b, true));
    return 0;
}
//= i32 IDirect3DDevice8_CreateRenderTarget(ptr, i32, i32, i32, i32, i32, ptr)
int x_IDirect3DDevice8_CreateRenderTarget(struct device *d, int width, int height, int format, int samples, int lockable, uint32_t *to) {
    struct surface *s;
    int r = w_IDirect3DDevice9_CreateRenderTarget(d, width, height, format, samples, 0, lockable, &s, NULL);
    *to = 0;
    if (!r) out(to, as_surface(s));
    return r;
}
//= i32 IDirect3DDevice8_CreateDepthStencilSurface(ptr, i32, i32, i32, i32, ptr)
int x_IDirect3DDevice8_CreateDepthStencilSurface(struct device *d, int width, int height, int format, int samples, uint32_t *to) {
    struct surface *s = surface_new(width, height, format);
    s->usage = 2;
    out(to, as_surface(s));
    return 0;
}
//= i32 IDirect3DDevice8_CreateImageSurface(ptr, i32, i32, i32, ptr)
int x_IDirect3DDevice8_CreateImageSurface(struct device *d, int width, int height, uint32_t format, uint32_t *to) {
    struct surface *s;
    int r = w_IDirect3DDevice9_CreateOffscreenPlainSurface(d, width, height, format, 2, &s, NULL);
    *to = 0;
    if (!r) out(to, as_surface(s));
    return r;
}
//= i32 IDirect3DDevice8_CopyRects(ptr, ptr, ptr, i32, ptr, ptr)
int x_IDirect3DDevice8_CopyRects(struct device *d, struct surface *from, const rect *rects, uint32_t count, struct surface *to, const point *at) {
    uint8_t *source = bytes_of(from), *target = bytes_of(to);
    if (!source || !target || from->format != to->format) {
        ONCE("CopyRects of what is drawn to, or between formats, is not implemented\n");
        return INVALIDCALL;
    }
    rect all = {0, 0, from->width, from->height};
    if (!count) rects = &all, count = 1, at = NULL;
    int step = blocks(from->format) ? 4 : 1;
    for (uint32_t i = 0; i < count; i++) {
        rect r = rects[i];
        point p = at ? at[i] : (point){r.left, r.top};
        int width = pitch_of(from->format, r.right - r.left);
        for (int y = 0; y < r.bottom - r.top; y += step)
            memcpy(target + rows_of(to->format, p.y + y) * pitch_of(to->format, to->width) + (p.x ? pitch_of(to->format, p.x) : 0),
                   source + rows_of(from->format, r.top + y) * pitch_of(from->format, from->width) + (r.left ? pitch_of(from->format, r.left) : 0),
                   width);
    }
    if (to->texture) to->texture->changed = true;
    return 0;
}
//= i32 IDirect3DDevice8_UpdateTexture(ptr, ptr, ptr)
int x_IDirect3DDevice8_UpdateTexture(struct device *d, struct texture *from, struct texture *to) {
    if (!from || !to || from->format != to->format) return INVALIDCALL;
    for (int l = 0; l < from->levels && l < to->levels; l++)
        memcpy(to->bytes[l], from->bytes[l], (size_t)rows_of(from->format, level_size(from->height, l)) * pitch_of(from->format, level_size(from->width, l)));
    to->changed = true;
    return 0;
}

//= i32 IDirect3DDevice8_BeginScene(ptr) = w_IDirect3DDevice9_BeginScene
//= i32 IDirect3DDevice8_EndScene(ptr) = w_IDirect3DDevice9_EndScene
//= i32 IDirect3DDevice8_Clear(ptr, i32, ptr, i32, i32, float, i32) = w_IDirect3DDevice9_Clear
//= i32 IDirect3DDevice8_SetTransform(ptr, i32, ptr) = w_IDirect3DDevice9_SetTransform
//= i32 IDirect3DDevice8_GetTransform(ptr, i32, ptr) = w_IDirect3DDevice9_GetTransform
//= i32 IDirect3DDevice8_MultiplyTransform(ptr, i32, ptr) = w_IDirect3DDevice9_MultiplyTransform
//= i32 IDirect3DDevice8_SetViewport(ptr, ptr) = w_IDirect3DDevice9_SetViewport
//= i32 IDirect3DDevice8_GetViewport(ptr, ptr) = w_IDirect3DDevice9_GetViewport
//= i32 IDirect3DDevice8_SetMaterial(ptr, ptr) = w_IDirect3DDevice9_SetMaterial
//= i32 IDirect3DDevice8_SetLight(ptr, i32, ptr) = w_IDirect3DDevice9_SetLight
//= i32 IDirect3DDevice8_LightEnable(ptr, i32, i32) = w_IDirect3DDevice9_LightEnable
//= i32 IDirect3DDevice8_SetRenderState(ptr, i32, i32) = w_IDirect3DDevice9_SetRenderState
//= i32 IDirect3DDevice8_GetRenderState(ptr, i32, ptr) = w_IDirect3DDevice9_GetRenderState
//= i32 IDirect3DDevice8_SetClipPlane(ptr, i32, ptr) = x_d3d8_clip
int x_d3d8_clip(struct device *d, uint32_t n, const float *plane) {
    ONCE("clip planes are not implemented\n");
    return 0;
}
//= i32 IDirect3DDevice8_SetTexture(ptr, i32, ptr) = w_IDirect3DDevice9_SetTexture

// Version 8 keeps the sampler's settings with the stage.
static int setting_of(uint32_t what) { return what == 13 ? 1 : what == 14 ? 2 : what == 16 ? 5 : what == 17 ? 6 : what == 18 ? 7 : 0; }
//= i32 IDirect3DDevice8_SetTextureStageState(ptr, i32, i32, i32)
int x_IDirect3DDevice8_SetTextureStageState(struct device *d, uint32_t stage, uint32_t what, uint32_t value) {
    int s = setting_of(what);
    return s ? w_IDirect3DDevice9_SetSamplerState(d, stage, s, value) : w_IDirect3DDevice9_SetTextureStageState(d, stage, what, value);
}
//= i32 IDirect3DDevice8_GetTextureStageState(ptr, i32, i32, ptr)
int x_IDirect3DDevice8_GetTextureStageState(struct device *d, uint32_t stage, uint32_t what, uint32_t *value) {
    int s = setting_of(what);
    return s ? w_IDirect3DDevice9_GetSamplerState(d, stage, s, value) : w_IDirect3DDevice9_GetTextureStageState(d, stage, what, value);
}
//= i32 IDirect3DDevice8_ValidateDevice(ptr, ptr) = w_IDirect3DDevice9_ValidateDevice

//= i32 IDirect3DDevice8_DrawPrimitive(ptr, i32, i32, i32) = w_IDirect3DDevice9_DrawPrimitive
// The index of the first vertex goes with the indices.
static uint32_t base_vertex;
//= i32 IDirect3DDevice8_SetIndices(ptr, ptr, i32)
int x_IDirect3DDevice8_SetIndices(struct device *d, struct buffer *b, uint32_t base) {
    base_vertex = base;
    return w_IDirect3DDevice9_SetIndices(d, b);
}
//= i32 IDirect3DDevice8_DrawIndexedPrimitive(ptr, i32, i32, i32, i32, i32)
int x_IDirect3DDevice8_DrawIndexedPrimitive(struct device *d, uint32_t type, uint32_t min, uint32_t count, uint32_t start, uint32_t primitives) {
    return w_IDirect3DDevice9_DrawIndexedPrimitive(d, type, base_vertex, min, count, start, primitives);
}
//= i32 IDirect3DDevice8_DrawPrimitiveUP(ptr, i32, i32, ptr, i32) = w_IDirect3DDevice9_DrawPrimitiveUP
//= i32 IDirect3DDevice8_DrawIndexedPrimitiveUP(ptr, i32, i32, i32, i32, ptr, i32, ptr, i32) = w_IDirect3DDevice9_DrawIndexedPrimitiveUP
//= i32 IDirect3DDevice8_SetStreamSource(ptr, i32, ptr, i32)
int x_IDirect3DDevice8_SetStreamSource(struct device *d, uint32_t n, struct buffer *b, uint32_t stride) {
    return w_IDirect3DDevice9_SetStreamSource(d, n, b, 0, stride);
}
// A vertex shader of version 8 says where its registers come from in a list of
// tokens, and may have no code, to feed the fixed stages. Its handle has the
// top bit, which no format of vertices has.
static struct vertex_shader { struct declaration *layout; struct shader *code; float (*constants)[4]; int first, count; } shaders[256];
#define SHADER 0x80000001u
static struct vertex_shader *shader_of(uint32_t h) {
    uint32_t i = (h - SHADER) / 2;
    return h >= SHADER && i < 256 && shaders[i].layout ? &shaders[i] : NULL;
}
//= i32 IDirect3DDevice8_CreateVertexShader(ptr, ptr, ptr, ptr, i32)
int x_IDirect3DDevice8_CreateVertexShader(struct device *d, const uint32_t *tokens, const uint32_t *function, uint32_t *to, uint32_t usage) {
    // The usage of each register that the fixed stages know.
    static const uint8_t usages[17][2] = {{0, 0}, {1, 0}, {2, 0}, {3, 0}, {4, 0}, {10, 0}, {10, 1}, {5, 0}, {5, 1}, {5, 2}, {5, 3}, {5, 4},
        {5, 5}, {5, 6}, {5, 7}, {0, 1}, {3, 1}};
    int slot = 0;
    while (slot < 256 && shaders[slot].layout) slot++;
    if (slot == 256) return INVALIDCALL;
    struct vertex_shader v = {object_new(sizeof(struct declaration), DECLARATION, NULL)};
    uint8_t declared[17] = {0};
    uint32_t stream = 0, offset = 0;
    for (; tokens && *tokens != 0xffffffff; tokens++) {
        uint32_t t = *tokens, kind = t >> 29;
        if (kind == 1) stream = t & 15, offset = 0;
        else if (kind == 2 && t & 0x10000000) offset += 4 * (t >> 16 & 15);
        else if (kind == 2) {
            static const uint8_t sizes[] = {4, 8, 12, 16, 4, 4, 4, 8}, types[] = {0, 1, 2, 3, 4, 8, 9, 10};
            uint32_t reg = t & 31, type = t >> 16 & 7;
            if (reg < 17 && v.layout->count < 63) {
                v.layout->elements[v.layout->count++] = (struct element){stream, offset, types[type], 0, usages[reg][0], usages[reg][1]};
                int at = attribute_of(usages[reg][0], usages[reg][1]);
                if (at >= 0) declared[reg] = at + 1;
            }
            offset += sizes[type];
        } else if (kind == 4) {   // constants
            int count = t >> 25 & 15;
            if (!v.count) v.first = t & 127, v.count = count, v.constants = malloc(count * 16), memcpy(v.constants, tokens + 1, count * 16);
            else ONCE("a vertex shader declares constants twice\n");
            tokens += 4 * count;
        }
    }
    if (function) {
        int r = create_shader(d, function, &v.code, false, declared);
        if (r) return r;
    }
    shaders[slot] = v;
    *to = SHADER + 2 * slot;
    return 0;
}
//= i32 IDirect3DDevice8_SetVertexShader(ptr, i32)
int x_IDirect3DDevice8_SetVertexShader(struct device *d, uint32_t handle) {
    struct vertex_shader *v = shader_of(handle);
    if (!v) {
        w_IDirect3DDevice9_SetVertexShader(d, NULL);
        return w_IDirect3DDevice9_SetFVF(d, handle);
    }
    w_IDirect3DDevice9_SetFVF(d, 0);
    w_IDirect3DDevice9_SetVertexDeclaration(d, v->layout);
    w_IDirect3DDevice9_SetVertexShader(d, v->code);
    if (v->count) w_IDirect3DDevice9_SetVertexShaderConstantF(d, v->first, (const float *)v->constants, v->count);
    d->s.fvf = 0;
    current = handle;
    return 0;
}
//= i32 IDirect3DDevice8_GetVertexShader(ptr, ptr)
int x_IDirect3DDevice8_GetVertexShader(struct device *d, uint32_t *to) {
    *to = d->s.declaration ? current : d->s.fvf;
    return 0;
}
//= i32 IDirect3DDevice8_DeleteVertexShader(ptr, i32)
int x_IDirect3DDevice8_DeleteVertexShader(struct device *d, uint32_t handle) {
    struct vertex_shader *v = shader_of(handle);
    if (!v) return INVALIDCALL;
    w_d3d9_Release(&v->layout->o);
    if (v->code) w_d3d9_Release(&v->code->o);
    free(v->constants);
    *v = (struct vertex_shader){0};
    return 0;
}
//= i32 IDirect3DDevice8_SetVertexShaderConstant(ptr, i32, ptr, i32) = w_IDirect3DDevice9_SetVertexShaderConstantF
// The handle of a pixel shader of version 8 is the address of its object.
//= i32 IDirect3DDevice8_CreatePixelShader(ptr, ptr, ptr)
int x_IDirect3DDevice8_CreatePixelShader(struct device *d, const uint32_t *function, uint32_t *to) {
    struct shader *s = NULL;
    int r = w_IDirect3DDevice9_CreatePixelShader(d, function, &s);
    *to = r ? 0 : bl_guest(s);
    return r;
}
//= i32 IDirect3DDevice8_SetPixelShader(ptr, i32)
int x_IDirect3DDevice8_SetPixelShader(struct device *d, uint32_t handle) {
    return w_IDirect3DDevice9_SetPixelShader(d, handle ? H(handle) : NULL);
}
//= i32 IDirect3DDevice8_DeletePixelShader(ptr, i32)
int x_IDirect3DDevice8_DeletePixelShader(struct device *d, uint32_t handle) {
    if (handle) w_d3d9_Release(H(handle));
    return 0;
}
//= i32 IDirect3DDevice8_SetPixelShaderConstant(ptr, i32, ptr, i32) = w_IDirect3DDevice9_SetPixelShaderConstantF

// ---- Resources ------------------------------------------------------------------

struct locked32 { int pitch; uint32_t bits; };
static int narrow_lock(int result, const struct locked *from, struct locked32 *to) {
    if (!result) *to = (struct locked32){from->pitch, bl_guest(from->bits)};
    return result;
}
//= i32 IDirect3DVertexBuffer8_Lock|IDirect3DIndexBuffer8_Lock(ptr, i32, i32, ptr, i32) = x_d3d8_lock
int x_d3d8_lock(struct buffer *b, uint32_t offset, uint32_t size, uint32_t *to, uint32_t flags) {
    if (offset > b->length) return INVALIDCALL;
    out(to, b->bytes + offset);
    return 0;
}
//= i32 IDirect3DVertexBuffer8_Unlock|IDirect3DIndexBuffer8_Unlock(ptr) = w_IDirect3DVertexBuffer9_Unlock
//= i32 IDirect3DVertexBuffer8_GetDesc(ptr, ptr) = w_IDirect3DVertexBuffer9_GetDesc
//= i32 IDirect3DIndexBuffer8_GetDesc(ptr, ptr) = w_IDirect3DIndexBuffer9_GetDesc
//= i32 IDirect3DTexture8_GetLevelCount(ptr) = w_IDirect3DTexture9_GetLevelCount
//= i32 IDirect3DTexture8_UnlockRect(ptr, i32) = w_IDirect3DTexture9_UnlockRect
//= i32 IDirect3DSurface8_UnlockRect(ptr) = w_IDirect3DSurface9_UnlockRect
//= i32 IDirect3DTexture8_SetPriority|IDirect3DTexture8_SetLOD|IDirect3DVertexBuffer8_SetPriority|IDirect3DIndexBuffer8_SetPriority(ptr, i32) = x_d3d8_zero
//= i32 IDirect3DTexture8_GetPriority|IDirect3DTexture8_GetLOD|IDirect3DVertexBuffer8_GetPriority(ptr) = x_d3d8_nothing
//= void IDirect3DTexture8_PreLoad|IDirect3DVertexBuffer8_PreLoad|IDirect3DIndexBuffer8_PreLoad(ptr) = x_d3d8_preload
//= i32 IDirect3DTexture8_AddDirtyRect(ptr, ptr) = x_d3d8_dirty
int x_d3d8_zero(void *o, uint32_t v) { return 0; }
int x_d3d8_nothing(void *o) { return 0; }
void x_d3d8_preload(void *o) {}
int x_d3d8_dirty(struct texture *t, const rect *r) {
    t->changed = true;
    return 0;
}
//= i32 IDirect3DTexture8_GetType(ptr) = x_d3d8_texture_type
int x_d3d8_texture_type(void *o) { return 3; }
//= i32 IDirect3DVertexBuffer8_GetType(ptr) = x_d3d8_vertices_type
int x_d3d8_vertices_type(void *o) { return 6; }
//= i32 IDirect3DIndexBuffer8_GetType(ptr) = x_d3d8_indices_type
int x_d3d8_indices_type(void *o) { return 7; }
// Format, Type, Usage, Pool, Size, MultiSampleType, Width, Height
static void describe8(uint32_t *to, uint32_t format, int width, int height) {
    memcpy(to, (uint32_t[]){format, 1, 0, 1, pitch_of(format, width) * rows_of(format, height), 0, width, height}, 32);
}
//= i32 IDirect3DTexture8_GetLevelDesc(ptr, i32, ptr)
int x_IDirect3DTexture8_GetLevelDesc(struct texture *t, uint32_t level, uint32_t *to) {
    if (level >= t->levels) return INVALIDCALL;
    describe8(to, t->format, level_size(t->width, level), level_size(t->height, level));
    return 0;
}
//= i32 IDirect3DSurface8_GetDesc(ptr, ptr)
int x_IDirect3DSurface8_GetDesc(struct surface *s, uint32_t *to) {
    describe8(to, s->format, s->width, s->height);
    return 0;
}
//= i32 IDirect3DTexture8_GetSurfaceLevel(ptr, i32, ptr)
int x_IDirect3DTexture8_GetSurfaceLevel(struct texture *t, uint32_t level, uint32_t *to) {
    struct surface *s;
    int r = w_IDirect3DTexture9_GetSurfaceLevel(t, level, &s);
    if (!r) out(to, as_surface(s));
    return r;
}
//= i32 IDirect3DTexture8_LockRect(ptr, i32, ptr, ptr, i32)
int x_IDirect3DTexture8_LockRect(struct texture *t, uint32_t level, struct locked32 *to, const rect *part, uint32_t flags) {
    struct locked l;
    return narrow_lock(w_IDirect3DTexture9_LockRect(t, level, &l, part, flags), &l, to);
}
//= i32 IDirect3DSurface8_LockRect(ptr, ptr, ptr, i32)
int x_IDirect3DSurface8_LockRect(struct surface *s, struct locked32 *to, const rect *part, uint32_t flags) {
    struct locked l;
    return narrow_lock(w_IDirect3DSurface9_LockRect(s, &l, part, flags), &l, to);
}

// ---- Not written ------------------------------------------------------------

//= void IDirect3D8_RegisterSoftwareDevice(ptr)
void x_IDirect3D8_RegisterSoftwareDevice(void *o) { fprintf(stderr, "binlift: the program called IDirect3D8_RegisterSoftwareDevice, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_GetCreationParameters(ptr)
void x_IDirect3DDevice8_GetCreationParameters(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_GetCreationParameters, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_CreateAdditionalSwapChain(ptr)
void x_IDirect3DDevice8_CreateAdditionalSwapChain(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_CreateAdditionalSwapChain, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_GetRasterStatus(ptr)
void x_IDirect3DDevice8_GetRasterStatus(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_GetRasterStatus, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_GetFrontBuffer(ptr)
void x_IDirect3DDevice8_GetFrontBuffer(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_GetFrontBuffer, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_GetMaterial(ptr)
void x_IDirect3DDevice8_GetMaterial(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_GetMaterial, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_GetLight(ptr)
void x_IDirect3DDevice8_GetLight(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_GetLight, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_GetLightEnable(ptr)
void x_IDirect3DDevice8_GetLightEnable(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_GetLightEnable, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_GetClipPlane(ptr)
void x_IDirect3DDevice8_GetClipPlane(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_GetClipPlane, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_BeginStateBlock(ptr)
void x_IDirect3DDevice8_BeginStateBlock(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_BeginStateBlock, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_EndStateBlock(ptr)
void x_IDirect3DDevice8_EndStateBlock(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_EndStateBlock, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_ApplyStateBlock(ptr)
void x_IDirect3DDevice8_ApplyStateBlock(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_ApplyStateBlock, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_CaptureStateBlock(ptr)
void x_IDirect3DDevice8_CaptureStateBlock(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_CaptureStateBlock, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_DeleteStateBlock(ptr)
void x_IDirect3DDevice8_DeleteStateBlock(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_DeleteStateBlock, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_CreateStateBlock(ptr)
void x_IDirect3DDevice8_CreateStateBlock(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_CreateStateBlock, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_SetClipStatus(ptr)
void x_IDirect3DDevice8_SetClipStatus(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_SetClipStatus, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_GetClipStatus(ptr)
void x_IDirect3DDevice8_GetClipStatus(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_GetClipStatus, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_GetTexture(ptr)
void x_IDirect3DDevice8_GetTexture(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_GetTexture, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_GetInfo(ptr)
void x_IDirect3DDevice8_GetInfo(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_GetInfo, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_SetPaletteEntries(ptr)
void x_IDirect3DDevice8_SetPaletteEntries(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_SetPaletteEntries, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_GetPaletteEntries(ptr)
void x_IDirect3DDevice8_GetPaletteEntries(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_GetPaletteEntries, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_SetCurrentTexturePalette(ptr)
void x_IDirect3DDevice8_SetCurrentTexturePalette(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_SetCurrentTexturePalette, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_GetCurrentTexturePalette(ptr)
void x_IDirect3DDevice8_GetCurrentTexturePalette(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_GetCurrentTexturePalette, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_ProcessVertices(ptr)
void x_IDirect3DDevice8_ProcessVertices(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_ProcessVertices, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_GetVertexShaderConstant(ptr)
void x_IDirect3DDevice8_GetVertexShaderConstant(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_GetVertexShaderConstant, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_GetVertexShaderDeclaration(ptr)
void x_IDirect3DDevice8_GetVertexShaderDeclaration(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_GetVertexShaderDeclaration, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_GetVertexShaderFunction(ptr)
void x_IDirect3DDevice8_GetVertexShaderFunction(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_GetVertexShaderFunction, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_GetStreamSource(ptr)
void x_IDirect3DDevice8_GetStreamSource(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_GetStreamSource, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_GetIndices(ptr)
void x_IDirect3DDevice8_GetIndices(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_GetIndices, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_GetPixelShader(ptr)
void x_IDirect3DDevice8_GetPixelShader(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_GetPixelShader, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_GetPixelShaderConstant(ptr)
void x_IDirect3DDevice8_GetPixelShaderConstant(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_GetPixelShaderConstant, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_GetPixelShaderFunction(ptr)
void x_IDirect3DDevice8_GetPixelShaderFunction(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_GetPixelShaderFunction, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_DrawRectPatch(ptr)
void x_IDirect3DDevice8_DrawRectPatch(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_DrawRectPatch, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_DrawTriPatch(ptr)
void x_IDirect3DDevice8_DrawTriPatch(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_DrawTriPatch, which is not implemented\n"); exit(70); }
//= void IDirect3DDevice8_DeletePatch(ptr)
void x_IDirect3DDevice8_DeletePatch(void *o) { fprintf(stderr, "binlift: the program called IDirect3DDevice8_DeletePatch, which is not implemented\n"); exit(70); }
//= void IDirect3DSurface8_GetDevice(ptr)
void x_IDirect3DSurface8_GetDevice(void *o) { fprintf(stderr, "binlift: the program called IDirect3DSurface8_GetDevice, which is not implemented\n"); exit(70); }
//= void IDirect3DSurface8_SetPrivateData(ptr)
void x_IDirect3DSurface8_SetPrivateData(void *o) { fprintf(stderr, "binlift: the program called IDirect3DSurface8_SetPrivateData, which is not implemented\n"); exit(70); }
//= void IDirect3DSurface8_GetPrivateData(ptr)
void x_IDirect3DSurface8_GetPrivateData(void *o) { fprintf(stderr, "binlift: the program called IDirect3DSurface8_GetPrivateData, which is not implemented\n"); exit(70); }
//= void IDirect3DSurface8_FreePrivateData(ptr)
void x_IDirect3DSurface8_FreePrivateData(void *o) { fprintf(stderr, "binlift: the program called IDirect3DSurface8_FreePrivateData, which is not implemented\n"); exit(70); }
//= void IDirect3DSurface8_GetContainer(ptr)
void x_IDirect3DSurface8_GetContainer(void *o) { fprintf(stderr, "binlift: the program called IDirect3DSurface8_GetContainer, which is not implemented\n"); exit(70); }
//= void IDirect3DTexture8_GetDevice(ptr)
void x_IDirect3DTexture8_GetDevice(void *o) { fprintf(stderr, "binlift: the program called IDirect3DTexture8_GetDevice, which is not implemented\n"); exit(70); }
//= void IDirect3DTexture8_SetPrivateData(ptr)
void x_IDirect3DTexture8_SetPrivateData(void *o) { fprintf(stderr, "binlift: the program called IDirect3DTexture8_SetPrivateData, which is not implemented\n"); exit(70); }
//= void IDirect3DTexture8_GetPrivateData(ptr)
void x_IDirect3DTexture8_GetPrivateData(void *o) { fprintf(stderr, "binlift: the program called IDirect3DTexture8_GetPrivateData, which is not implemented\n"); exit(70); }
//= void IDirect3DTexture8_FreePrivateData(ptr)
void x_IDirect3DTexture8_FreePrivateData(void *o) { fprintf(stderr, "binlift: the program called IDirect3DTexture8_FreePrivateData, which is not implemented\n"); exit(70); }
//= void IDirect3DVertexBuffer8_GetDevice(ptr)
void x_IDirect3DVertexBuffer8_GetDevice(void *o) { fprintf(stderr, "binlift: the program called IDirect3DVertexBuffer8_GetDevice, which is not implemented\n"); exit(70); }
//= void IDirect3DVertexBuffer8_SetPrivateData(ptr)
void x_IDirect3DVertexBuffer8_SetPrivateData(void *o) { fprintf(stderr, "binlift: the program called IDirect3DVertexBuffer8_SetPrivateData, which is not implemented\n"); exit(70); }
//= void IDirect3DVertexBuffer8_GetPrivateData(ptr)
void x_IDirect3DVertexBuffer8_GetPrivateData(void *o) { fprintf(stderr, "binlift: the program called IDirect3DVertexBuffer8_GetPrivateData, which is not implemented\n"); exit(70); }
//= void IDirect3DVertexBuffer8_FreePrivateData(ptr)
void x_IDirect3DVertexBuffer8_FreePrivateData(void *o) { fprintf(stderr, "binlift: the program called IDirect3DVertexBuffer8_FreePrivateData, which is not implemented\n"); exit(70); }
//= void IDirect3DIndexBuffer8_GetDevice(ptr)
void x_IDirect3DIndexBuffer8_GetDevice(void *o) { fprintf(stderr, "binlift: the program called IDirect3DIndexBuffer8_GetDevice, which is not implemented\n"); exit(70); }
//= void IDirect3DIndexBuffer8_SetPrivateData(ptr)
void x_IDirect3DIndexBuffer8_SetPrivateData(void *o) { fprintf(stderr, "binlift: the program called IDirect3DIndexBuffer8_SetPrivateData, which is not implemented\n"); exit(70); }
//= void IDirect3DIndexBuffer8_GetPrivateData(ptr)
void x_IDirect3DIndexBuffer8_GetPrivateData(void *o) { fprintf(stderr, "binlift: the program called IDirect3DIndexBuffer8_GetPrivateData, which is not implemented\n"); exit(70); }
//= void IDirect3DIndexBuffer8_FreePrivateData(ptr)
void x_IDirect3DIndexBuffer8_FreePrivateData(void *o) { fprintf(stderr, "binlift: the program called IDirect3DIndexBuffer8_FreePrivateData, which is not implemented\n"); exit(70); }
//= void IDirect3DIndexBuffer8_GetPriority(ptr)
void x_IDirect3DIndexBuffer8_GetPriority(void *o) { fprintf(stderr, "binlift: the program called IDirect3DIndexBuffer8_GetPriority, which is not implemented\n"); exit(70); }
