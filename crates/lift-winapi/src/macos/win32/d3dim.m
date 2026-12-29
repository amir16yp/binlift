// Direct3D 1 to 7: immediate mode on DirectDraw surfaces, drawn by the renderer
// of Direct3D 9.
//
// A surface that is drawn to keeps its pixels in two places, the memory the
// program sees and a texture of the GPU. Whoever is about to use one side asks
// for it to be brought up to date (bl_d3d_sync).

#include <math.h>

extern _Thread_local void *bl_cpu __asm("_bl.cpu");
extern uint64_t bl_callback(void *cpu, uint64_t f, uint64_t a, uint64_t b, uint64_t c, uint64_t d) __asm("_bl.callback");

// ---- What a surface has for Direct3D -------------------------------------------

struct im_surface {
    struct surface *target;          // drawn to, or the depth of it
    struct device *owner;
    bool newer;                      // the GPU has what the memory does not
    bool uploaded;
    uint32_t seen;                   // which state of the memory the GPU has
    float fill;                      // a fill of a depth buffer, not yet done
    bool filled;
    struct texture *texture;         // the copy that is sampled
    uint32_t texture_seen;
    bool keyed;
    uint32_t handle;                 // of the texture, for versions 1 to 3
    uint32_t face[3];                // IDirect3DTexture and Texture2
};

static struct im_surface *im_of(void *surface) {
    void **slot = bl_dd_slot(surface);
    if (!*slot) *slot = calloc(1, sizeof(struct im_surface));
    return *slot;
}

// ---- Pixels ---------------------------------------------------------------------

static uint32_t im_part(uint32_t v, uint32_t mask, uint32_t none) {
    if (!mask) return none;
    int shift = __builtin_ctz(mask);
    return ((v & mask) >> shift) * 255 / (mask >> shift);
}
static uint32_t im_into(uint32_t part, uint32_t mask) {
    if (!mask) return 0;
    int shift = __builtin_ctz(mask);
    return ((part * (mask >> shift) + 127) / 255) << shift;
}
// Rows of a surface as A8R8G8B8. Those of its color key come out clear.
static void im_read(const struct dd_image *s, uint32_t *to, bool use_key, bool *keyed) {
    int bytes = (s->bits + 7) / 8;
    for (uint32_t y = 0; y < s->height; y++) {
        const uint8_t *row = s->bytes + (size_t)y * s->pitch;
        for (uint32_t x = 0; x < s->width; x++) {
            uint32_t v = 0, c;
            memcpy(&v, row + x * bytes, bytes);
            if (s->bits == 8) {
                uint32_t e = s->palette ? s->palette[v] : v * 0x010101u;
                c = 0xff000000 | (e & 255) << 16 | (e & 0xff00) | (e >> 16 & 255);
            } else {
                c = im_part(v, s->flags & 1 ? s->alpha : 0, 255) << 24 | im_part(v, s->red, 0) << 16 | im_part(v, s->green, 0) << 8
                    | im_part(v, s->blue, 0);
            }
            if (use_key && s->keyed && v >= s->key[0] && v <= s->key[1]) c &= 0xffffff, *keyed = true;
            to[y * s->width + x] = c;
        }
    }
}
static void im_write(const struct dd_image *s, const uint32_t *from) {
    int bytes = (s->bits + 7) / 8;
    if (s->bits == 8) return;
    for (uint32_t y = 0; y < s->height; y++) {
        uint8_t *row = s->bytes + (size_t)y * s->pitch;
        for (uint32_t x = 0; x < s->width; x++) {
            uint32_t c = from[y * s->width + x];
            uint32_t v = im_into(c >> 16 & 255, s->red) | im_into(c >> 8 & 255, s->green) | im_into(c & 255, s->blue)
                | (s->flags & 1 ? im_into(c >> 24, s->alpha) : 0);
            memcpy(row + x * bytes, &v, bytes);
        }
    }
}

// The pixels of a target, from the GPU to the memory of its surface.
void bl_d3d_sync(void *surface, int writes) {
    struct im_surface *m = *bl_dd_slot(surface);
    if (!m || !m->newer) return;
    struct device *d = m->owner;
    struct dd_image s;
    bl_dd_image(surface, &s);
    m->newer = false, m->seen = s.serial;
    @autoreleasepool {
        id<MTLTexture> t = target_of(d, m->target);
        NSUInteger pitch = (NSUInteger)s.width * 4;
        id<MTLBuffer> read = [d->gpu newBufferWithLength:pitch * s.height options:MTLResourceStorageModeShared];
        if (d->clear_color || d->clear_depth) pass(d);
        end_pass(d);
        if (!d->commands) d->commands = [[d->queue commandBuffer] retain];
        id<MTLBlitCommandEncoder> blit = [d->commands blitCommandEncoder];
        [blit copyFromTexture:t sourceSlice:0 sourceLevel:0 sourceOrigin:MTLOriginMake(0, 0, 0)
                   sourceSize:MTLSizeMake(s.width, s.height, 1) toBuffer:read destinationOffset:0
               destinationBytesPerRow:pitch destinationBytesPerImage:pitch * s.height];
        [blit endEncoding];
        submit(d, true);
        im_write(&s, read.contents);
        [read release];
    }
}
// What the program wrote since, to the GPU.
static void im_upload(struct device *d, void *surface) {
    struct im_surface *m = im_of(surface);
    struct dd_image s;
    bl_dd_image(surface, &s);
    if (m->newer || (m->uploaded && m->seen == s.serial) || s.bits < 8) return;
    m->uploaded = true, m->seen = s.serial;
    @autoreleasepool {
        NSUInteger pitch = (NSUInteger)s.width * 4;
        id<MTLBuffer> from = [[d->gpu newBufferWithLength:pitch * s.height options:MTLResourceStorageModeShared] autorelease];
        bool keyed = false;
        im_read(&s, from.contents, false, &keyed);
        if (d->clear_color || d->clear_depth) pass(d);
        end_pass(d);
        if (!d->commands) d->commands = [[d->queue commandBuffer] retain];
        id<MTLBlitCommandEncoder> blit = [d->commands blitCommandEncoder];
        [blit copyFromBuffer:from sourceOffset:0 sourceBytesPerRow:pitch sourceBytesPerImage:pitch * s.height
                  sourceSize:MTLSizeMake(s.width, s.height, 1) toTexture:target_of(d, m->target)
            destinationSlice:0 destinationLevel:0 destinationOrigin:MTLOriginMake(0, 0, 0)];
        [blit endEncoding];
    }
}
void bl_d3d_fill_depth(void *surface, uint32_t value) {
    struct dd_image s;
    bl_dd_image(surface, &s);
    if (!(s.caps & 0x20000)) return;
    struct im_surface *m = im_of(surface);
    uint32_t most = s.bits >= 32 ? 0xffffffff : s.green ?: (1u << (s.bits ? s.bits : 16)) - 1;
    m->fill = (float)((double)(value & most) / most), m->filled = true;
}

static void im_forget(void *surface);
void bl_d3d_gone(void *surface) {
    struct im_surface *m = *bl_dd_slot(surface);
    if (!m) return;
    im_forget(surface);
    if (m->target) w_d3d9_Release(&m->target->o);
    if (m->texture) w_d3d9_Release(&m->texture->o);
    for (int i = 0; i < 3; i++)
        if (m->face[i]) guest_free(H(m->face[i]));
    free(m);
    *bl_dd_slot(surface) = NULL;
}

// ---- Objects --------------------------------------------------------------------

enum { IM_D3D = 1, IM_DEVICE, IM_VIEWPORT, IM_MATERIAL, IM_LIGHT, IM_EXECUTE, IM_VERTICES };
// What the program holds: a table of functions and the object behind it.
struct im_face { uint32_t table, object; };
struct im_object { int refs, kind; uint32_t faces[4]; };

static uint32_t im_table(const char *interface, const char *methods) {
    static struct { const char *name; uint32_t table; } made[40];
    int i = 0;
    for (; i < 40 && made[i].name; i++)
        if (!strcmp(made[i].name, interface)) return made[i].table;
    char list[1400], name[128];
    snprintf(list, sizeof list, "%s", methods);
    uint32_t t[64];
    int n = 0;
    char *rest = list, *method;
    while ((method = strsep(&rest, " "))) {
        if (!*method) continue;
        snprintf(name, sizeof name, "%s_%s", interface, method);
        t[n] = bl_named(name);
        if (!t[n]) fprintf(stderr, "d3d: no entry for %s\n", name);
        n++;
    }
    uint32_t *copy = guest_malloc(n * 4);
    memcpy(copy, t, n * 4);
    made[i].name = interface, made[i].table = bl_guest(copy);
    return made[i].table;
}
static uint32_t im_face(uint32_t *at, void *object, const char *interface, const char *methods) {
    if (!*at) {
        struct im_face *f = guest_calloc(1, sizeof *f);
        f->table = im_table(interface, methods), f->object = bl_guest(object);
        *at = bl_guest(f);
    }
    return *at;
}
static void *im_behind(uint32_t face) { return face ? H(((struct im_face *)H(face))->object) : NULL; }
static void *im_this(const struct im_face *f) { return f ? H(f->object) : NULL; }
static void *im_new(size_t size, int kind) {
    struct im_object *o = guest_calloc(1, size);
    o->refs = 1, o->kind = kind;
    return o;
}
static void im_drop(struct im_object *o) {
    for (int i = 0; i < 4; i++)
        if (o->faces[i]) guest_free(H(o->faces[i]));
    guest_free(o);
}

#define METHODS_D3D1 "QueryInterface AddRef Release Initialize EnumDevices CreateLight CreateMaterial CreateViewport FindDevice"
#define METHODS_D3D2 "QueryInterface AddRef Release EnumDevices CreateLight CreateMaterial CreateViewport FindDevice CreateDevice"
#define METHODS_D3D3 METHODS_D3D2 " CreateVertexBuffer EnumZBufferFormats EvictManagedTextures"
#define METHODS_D3D7 "QueryInterface AddRef Release EnumDevices CreateDevice CreateVertexBuffer EnumZBufferFormats EvictManagedTextures"
#define METHODS_DEVICE1 "QueryInterface AddRef Release Initialize GetCaps SwapTextureHandles CreateExecuteBuffer GetStats Execute " \
    "AddViewport DeleteViewport NextViewport Pick GetPickRecords EnumTextureFormats CreateMatrix SetMatrix GetMatrix DeleteMatrix " \
    "BeginScene EndScene GetDirect3D"
#define METHODS_DEVICE_END "Begin BeginIndexed Vertex Index End GetRenderState SetRenderState GetLightState SetLightState " \
    "SetTransform GetTransform MultiplyTransform DrawPrimitive DrawIndexedPrimitive SetClipStatus GetClipStatus"
#define METHODS_DEVICE2 "QueryInterface AddRef Release GetCaps SwapTextureHandles GetStats AddViewport DeleteViewport NextViewport " \
    "EnumTextureFormats BeginScene EndScene GetDirect3D SetCurrentViewport GetCurrentViewport SetRenderTarget GetRenderTarget " \
    METHODS_DEVICE_END
#define METHODS_DEVICE3 "QueryInterface AddRef Release GetCaps GetStats AddViewport DeleteViewport NextViewport " \
    "EnumTextureFormats BeginScene EndScene GetDirect3D SetCurrentViewport GetCurrentViewport SetRenderTarget GetRenderTarget " \
    METHODS_DEVICE_END " DrawPrimitiveStrided DrawIndexedPrimitiveStrided DrawPrimitiveVB DrawIndexedPrimitiveVB " \
    "ComputeSphereVisibility GetTexture SetTexture GetTextureStageState SetTextureStageState ValidateDevice"
#define METHODS_DEVICE7 "QueryInterface AddRef Release GetCaps EnumTextureFormats BeginScene EndScene GetDirect3D SetRenderTarget " \
    "GetRenderTarget Clear SetTransform GetTransform SetViewport MultiplyTransform GetViewport SetMaterial GetMaterial SetLight " \
    "GetLight SetRenderState GetRenderState BeginStateBlock EndStateBlock PreLoad DrawPrimitive DrawIndexedPrimitive " \
    "SetClipStatus GetClipStatus DrawPrimitiveStrided DrawIndexedPrimitiveStrided DrawPrimitiveVB DrawIndexedPrimitiveVB " \
    "ComputeSphereVisibility GetTexture SetTexture GetTextureStageState SetTextureStageState ValidateDevice ApplyStateBlock " \
    "CaptureStateBlock DeleteStateBlock CreateStateBlock Load LightEnable GetLightEnable SetClipPlane GetClipPlane GetInfo"
#define METHODS_VIEWPORT "QueryInterface AddRef Release Initialize GetViewport SetViewport TransformVertices LightElements " \
    "SetBackground GetBackground SetBackgroundDepth GetBackgroundDepth Clear AddLight DeleteLight NextLight"
#define METHODS_VIEWPORT2 METHODS_VIEWPORT " GetViewport2 SetViewport2"
#define METHODS_VIEWPORT3 METHODS_VIEWPORT2 " SetBackgroundDepth2 GetBackgroundDepth2 Clear2"
#define METHODS_MATERIAL1 "QueryInterface AddRef Release Initialize SetMaterial GetMaterial GetHandle Reserve Unreserve"
#define METHODS_MATERIAL2 "QueryInterface AddRef Release SetMaterial GetMaterial GetHandle"
#define METHODS_LIGHT "QueryInterface AddRef Release Initialize SetLight GetLight"
#define METHODS_TEXTURE1 "QueryInterface AddRef Release Initialize GetHandle PaletteChanged Load Unload"
#define METHODS_TEXTURE2 "QueryInterface AddRef Release GetHandle PaletteChanged Load"
#define METHODS_EXECUTE "QueryInterface AddRef Release Initialize Lock Unlock SetExecuteData GetExecuteData Validate Optimize"
#define METHODS_VERTICES "QueryInterface AddRef Release Lock Unlock ProcessVertices GetVertexBufferDesc Optimize"

struct im_d3d { struct im_object o; void *draw; };
struct im_material { struct im_object o; float m[17]; uint32_t texture, handle; };
struct im_light { struct im_object o; struct light light; uint32_t flags; bool set; };
struct im_viewport {
    struct im_object o;
    uint32_t data[11];               // D3DVIEWPORT2
    bool clip;                       // whether the clip volume of it counts
    uint32_t background;             // material
    uint32_t lights[8];
    struct im_device *device;
    uint32_t next;                   // of those of a device
};
struct im_execute {
    struct im_object o;
    uint32_t bytes, size;            // the memory of the program, and its length
    uint32_t data[12];               // D3DEXECUTEDATA
    uint8_t *made;                   // the vertices after processing
    uint32_t count;
};
struct im_vertices { struct im_object o; uint32_t caps, fvf, count, bytes; };

struct im_device {
    struct im_object o;
    int version;
    struct device *core;
    void *target;                    // the DirectDraw surface
    void *draw;
    bool holds, scene;
    uint32_t viewport;               // the current one
    uint32_t viewports[8];
    uint32_t handles[32];            // state blocks of version 7
    uint32_t textures[8];            // the surfaces of the stages, as given
    void *bound[8];
    uint32_t material, texture_blend, color_key;
    // Begin, Vertex, Index and End gather what is drawn.
    uint32_t type, fvf;
    uint8_t *gathered;
    uint32_t gathered_count, gathered_room;
    uint16_t *indices;
    uint32_t index_count, index_room;
    uint32_t indexed_from, indexed_count;
    struct im_device *next;
};
static struct im_device *im_devices;

// Handles of textures and materials, which are numbers of the program.
static void *im_handles[4096];
static uint32_t im_handle(void *what) {
    for (uint32_t i = 1; i < 4096; i++)
        if (im_handles[i] == what) return i;
    for (uint32_t i = 1; i < 4096; i++)
        if (!im_handles[i]) {
            im_handles[i] = what;
            return i;
        }
    return 0;
}
static void *im_handled(uint32_t h) { return h && h < 4096 ? im_handles[h] : NULL; }
static void im_unhandle(uint32_t h) {
    if (h && h < 4096) im_handles[h] = NULL;
}

static void im_forget(void *surface) {
    struct im_surface *m = *bl_dd_slot(surface);
    im_unhandle(m->handle);
    for (struct im_device *d = im_devices; d; d = d->next) {
        for (int i = 0; i < 8; i++)
            if (d->bound[i] == surface) d->bound[i] = NULL, d->textures[i] = 0, w_IDirect3DDevice9_SetTexture(d->core, i, NULL);
        if (d->target == surface) d->target = NULL;
    }
}

// ---- Targets --------------------------------------------------------------------

static struct surface *im_target(struct device *d, void *surface, uint32_t format, uint32_t usage) {
    struct im_surface *m = im_of(surface);
    struct dd_image s;
    bl_dd_image(surface, &s);
    if (m->target && (m->owner != d || m->target->width != (int)s.width || m->target->height != (int)s.height)) {
        bl_d3d_sync(surface, 1);
        w_d3d9_Release(&m->target->o);
        m->target = NULL;
    }
    if (!m->target) {
        m->target = surface_new(s.width, s.height, format);
        m->target->usage = usage;
        m->owner = d, m->uploaded = false;
        target_of(d, m->target);
        if (usage == 2) m->fill = 1, m->filled = true;
    }
    return m->target;
}
// Make the core draw to the surface of the device.
static bool im_bind_target(struct im_device *d) {
    if (!d->target) return false;
    struct device *c = d->core;
    struct surface *color = im_target(c, d->target, X8R8G8B8, 1);
    void *z = bl_dd_attached(d->target, 0x20000);
    struct surface *depth = z ? im_target(c, z, D24S8, 2) : NULL;
    if (c->color[0] != color) end_pass(c), HOLD(c->color[0], color);
    if (c->depth != depth) end_pass(c), HOLD(c->depth, depth);
    return true;
}
// Before anything is drawn.
static bool im_ready(struct im_device *d) {
    if (!im_bind_target(d)) return false;
    im_upload(d->core, d->target);
    void *z = bl_dd_attached(d->target, 0x20000);
    if (z) {
        struct im_surface *m = im_of(z);
        if (m->filled) {
            struct device *c = d->core;
            m->filled = false;
            __typeof__(c->s.viewport) was = c->s.viewport;
            uint32_t scissor = c->s.states[174];
            c->s.viewport = (__typeof__(was)){0, 0, c->color[0]->width, c->color[0]->height, 0, 1};
            c->s.states[174] = 0;
            w_IDirect3DDevice9_Clear(c, 0, NULL, 2, 0, m->fill, 0);
            c->s.viewport = was, c->s.states[174] = scissor;
        }
    }
    return true;
}
static void im_drew(struct im_device *d) { im_of(d->target)->newer = true; }

// ---- Textures -------------------------------------------------------------------

static uint32_t im_palette_sum(const uint32_t *p) {
    uint32_t sum = 0;
    for (int i = 0; p && i < 256; i++) sum = sum * 31 + p[i];
    return sum;
}
// The texture of the renderer for a surface and the smaller ones that follow it.
static struct texture *im_texture(struct im_device *d, void *surface) {
    struct im_surface *m = im_of(surface);
    bl_d3d_sync(surface, 0);
    struct dd_image s;
    bl_dd_image(surface, &s);
    bool dxt = s.flags & 4 && (s.fourcc == DXT1 || s.fourcc == DXT2 || s.fourcc == DXT3 || s.fourcc == DXT4 || s.fourcc == DXT5);
    if (!dxt && s.bits < 8) return NULL;
    // Of a cube map there are six faces, of anything else one.
    bool cube = bl_dd_face(surface, 0) || bl_dd_face(surface, 1);
    int faces = cube ? 6 : 1;
    void *levels[6][16] = {{surface}};
    int count = 0;
    uint32_t seen = im_palette_sum(s.palette) + (s.keyed ? s.key[0] * 7 + s.key[1] + 1 : 0);
    for (int f = 0; f < faces; f++) {
        if (cube) levels[f][0] = bl_dd_face(surface, f);
        int n = 0;
        for (void *one = levels[f][0]; one && n < 16; one = bl_dd_attached(one, 0x400000)) {
            // What was drawn to is brought back first.
            bl_d3d_sync(one, 0);
            struct dd_image image;
            bl_dd_image(one, &image);
            seen = seen * 31 + image.serial;
            levels[f][n++] = one;
        }
        if (n > count) count = n;
    }
    if (m->texture && m->texture_seen == seen && m->texture->width == (int)s.width && m->texture->height == (int)s.height) return m->texture;
    if (m->texture && (m->texture->width != (int)s.width || m->texture->height != (int)s.height || m->texture->levels != count
                       || (m->texture->shape == CUBE) != cube))
        w_d3d9_Release(&m->texture->o), m->texture = NULL;
    if (!m->texture) {
        uint32_t format = dxt ? s.fourcc : A8R8G8B8;
        if (cube ? w_IDirect3DDevice9_CreateCubeTexture(d->core, s.width, count, 0, format, 1, &m->texture, NULL)
                 : w_IDirect3DDevice9_CreateTexture(d->core, s.width, s.height, count, 0, format, 1, &m->texture, NULL))
            return NULL;
    }
    m->keyed = false;
    for (int f = 0; f < faces; f++)
        for (int l = 0; l < count; l++) {
            if (!levels[f][l]) continue;
            struct dd_image n;
            bl_dd_image(levels[f][l], &n);
            uint8_t *bytes = m->texture->bytes[slot_of(f, l)];
            if (dxt) {
                size_t size = (size_t)rows_of(s.fourcc, level_size(s.height, l)) * pitch_of(s.fourcc, level_size(s.width, l));
                memcpy(bytes, n.bytes, size);
            } else {
                if (!n.palette) n.palette = s.palette;
                n.keyed = s.keyed, n.key[0] = s.key[0], n.key[1] = s.key[1];
                if (n.width == (uint32_t)level_size(s.width, l) && n.height == (uint32_t)level_size(s.height, l))
                    im_read(&n, (uint32_t *)bytes, true, &m->keyed);
            }
        }
    m->texture->changed = true;
    m->texture_seen = seen;
    return m->texture;
}
static void im_stage(struct im_device *d, int stage, uint32_t op, uint32_t a, uint32_t b, uint32_t alpha_op, uint32_t alpha_a, uint32_t alpha_b) {
    uint32_t *t = d->core->s.stage[stage];
    t[1] = op, t[2] = a, t[3] = b, t[4] = alpha_op, t[5] = alpha_a, t[6] = alpha_b;
}
// D3DTBLEND, which versions 2 and 3 say how a texture is put on with.
static void im_blend_mode(struct im_device *d) {
    struct texture *t = d->bound[0] ? im_of(d->bound[0])->texture : NULL;
    bool alpha = false;
    if (d->bound[0]) {
        struct dd_image s;
        bl_dd_image(d->bound[0], &s);
        alpha = s.flags & 1 || (s.flags & 4 && t);
    }
    enum { DIFFUSE = 0, CURRENT = 1, TEXTURE_ = 2, TAKE1 = 2, TAKE2 = 3, MODULATE = 4, ADD = 7, BY_ALPHA = 13 };
    switch (d->texture_blend) {
    case 1: case 7: im_stage(d, 0, TAKE1, TEXTURE_, CURRENT, TAKE1, TEXTURE_, CURRENT); break;          // decal, copy
    case 3: im_stage(d, 0, BY_ALPHA, TEXTURE_, DIFFUSE, TAKE2, TEXTURE_, DIFFUSE); break;              // decal by alpha
    case 4: case 6: im_stage(d, 0, MODULATE, TEXTURE_, CURRENT, MODULATE, TEXTURE_, CURRENT); break;    // modulate alpha
    case 8: im_stage(d, 0, ADD, TEXTURE_, CURRENT, TAKE2, TEXTURE_, DIFFUSE); break;
    default: im_stage(d, 0, MODULATE, TEXTURE_, CURRENT, alpha ? TAKE1 : TAKE2, TEXTURE_, DIFFUSE); break;
    }
}
// Bring the textures of the stages up to date; say whether the first has keyed pixels.
static bool im_textures(struct im_device *d) {
    bool keyed = false;
    for (int i = 0; i < 8; i++) {
        if (!d->bound[i]) continue;
        struct texture *t = im_texture(d, d->bound[i]);
        w_IDirect3DDevice9_SetTexture(d->core, i, t);
        if (t && im_of(d->bound[i])->keyed) keyed = true;
    }
    if (d->version < 7 && d->texture_blend) im_blend_mode(d);
    return keyed;
}
static void im_set_texture(struct im_device *d, int stage, void *surface) {
    d->bound[stage] = surface;
    if (!surface) w_IDirect3DDevice9_SetTexture(d->core, stage, NULL);
}

// ---- Drawing --------------------------------------------------------------------

static int im_stride(uint32_t fvf) {
    uint32_t position = fvf & 0x400e;
    int n = position == 4 ? 16 : position == 0x4002 ? 16 : position >= 6 ? 12 + 4 * ((position - 4) / 2) : position ? 12 : 0;
    if (fvf & 0x10) n += 12;
    if (fvf & 0x20) n += 4;
    if (fvf & 0x40) n += 4;
    if (fvf & 0x80) n += 4;
    static const int sizes[] = {8, 12, 16, 4};
    for (int i = 0; i < (int)(fvf >> 8 & 15) && i < 8; i++) n += sizes[fvf >> (16 + 2 * i) & 3];
    return n;
}
// D3DVERTEXTYPE of versions 2 and 3, or a format of vertices.
static uint32_t im_fvf(uint32_t type) { return type == 1 ? 0x112 : type == 2 ? 0x1e2 : type == 3 ? 0x1c4 : type; }
static uint32_t im_primitives(uint32_t type, uint32_t n) {
    return type == 1 ? n : type == 2 ? n / 2 : type == 3 ? (n ? n - 1 : 0) : type == 4 ? n / 3 : n > 2 ? n - 2 : 0;
}
static int im_draw(struct im_device *d, uint32_t type, uint32_t fvf, const void *vertices, uint32_t count,
                   const uint16_t *indices, uint32_t index_count) {
    uint32_t primitives = im_primitives(type, indices ? index_count : count);
    if (!vertices || !primitives) return 0;
    if (!im_ready(d)) return 0;
    struct device *c = d->core;
    bool keyed = im_textures(d);
    uint32_t states[4] = {c->s.states[15], c->s.states[24], c->s.states[25], c->s.states[137]};
    // Keyed pixels were made clear, and are left out by the alpha test.
    if (keyed && d->color_key && !c->s.states[15]) c->s.states[15] = 1, c->s.states[24] = 0, c->s.states[25] = 5;
    // Only vertices with a normal can be lit; before version 7 a material says
    // that they are to be.
    if (!(fvf & 0x10) || (d->version < 7 && !d->material)) c->s.states[137] = 0;
    w_IDirect3DDevice9_SetFVF(c, fvf);
    int stride = im_stride(fvf);
    if (indices) w_IDirect3DDevice9_DrawIndexedPrimitiveUP(c, type, 0, count, primitives, indices, INDEX16, vertices, stride);
    else w_IDirect3DDevice9_DrawPrimitiveUP(c, type, primitives, vertices, stride);
    c->s.states[15] = states[0], c->s.states[24] = states[1], c->s.states[25] = states[2], c->s.states[137] = states[3];
    im_drew(d);
    return 0;
}
// Outside a scene, what was drawn is in the memory at once.
static void im_scene_end(struct im_device *d) {
    d->scene = false;
    if (!d->target) return;
    struct dd_image s;
    bl_dd_image(d->target, &s);
    if (s.caps & 0x200) bl_dd_wrote(d->target);   // drawn straight to the screen
}

// ---- Transforming by the processor ----------------------------------------------

static void im_normalize(float *v) {
    float n = sqrtf(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
    if (n > 0) v[0] /= n, v[1] /= n, v[2] /= n;
}
static uint32_t im_argb(const float *c) {
    uint32_t out = 0;
    for (int i = 0; i < 4; i++) {
        float v = c[i] < 0 ? 0 : c[i] > 1 ? 1 : c[i];
        out |= (uint32_t)(v * 255 + 0.5f) << (i == 3 ? 24 : 16 - 8 * i);
    }
    return out;
}
// The color of a vertex with a normal, at a position of the world.
static uint32_t im_lit(struct device *c, const float *at, const float *normal, uint32_t *specular) {
    const struct state *s = &c->s;
    const float *m = s->material;   // diffuse, ambient, specular, emissive, power
    float global[4], sum[4], shine[4] = {0, 0, 0, 0};
    argb(s->states[139], global);
    for (int i = 0; i < 3; i++) sum[i] = m[12 + i] + m[4 + i] * global[i];
    sum[3] = m[3];
    for (int n = 0; n < 32; n++) {
        const struct light *l = &s->lights[n];
        if (!s->lit[n]) continue;
        float to[3], reach = 1;
        if (l->type == 3) {
            for (int i = 0; i < 3; i++) to[i] = -l->direction[i];
        } else {
            for (int i = 0; i < 3; i++) to[i] = l->position[i] - at[i];
            float far = sqrtf(to[0] * to[0] + to[1] * to[1] + to[2] * to[2]);
            if (l->range > 0 && far > l->range) continue;
            float by = l->attenuation[0] + l->attenuation[1] * far + l->attenuation[2] * far * far;
            reach = by > 0 ? 1 / by : 1;
        }
        im_normalize(to);
        if (l->type == 2) {
            float axis[3] = {l->direction[0], l->direction[1], l->direction[2]};
            im_normalize(axis);
            float cone = -(to[0] * axis[0] + to[1] * axis[1] + to[2] * axis[2]), inner = cosf(l->theta / 2), outer = cosf(l->phi / 2);
            if (cone <= outer) continue;
            if (cone < inner) reach *= powf((cone - outer) / (inner - outer), l->falloff ?: 1);
        }
        float facing = normal[0] * to[0] + normal[1] * to[1] + normal[2] * to[2];
        if (facing < 0) facing = 0;
        for (int i = 0; i < 3; i++) sum[i] += reach * (m[4 + i] * l->ambient[i] + facing * m[i] * l->diffuse[i]);
        if (s->states[29] && facing > 0 && m[16] > 0) {
            float half[3] = {to[0], to[1], to[2] - 1};
            im_normalize(half);
            float h = normal[0] * half[0] + normal[1] * half[1] + normal[2] * half[2];
            if (h > 0)
                for (int i = 0; i < 3; i++) shine[i] += reach * powf(h, m[16]) * m[8 + i] * l->specular[i];
        }
    }
    *specular = im_argb(shine);
    return im_argb(sum);
}
// Vertices of one format made into those of another with transformed positions,
// or copied. `flags` asks for transforming and lighting.
static void im_process(struct device *c, const uint8_t *from, uint32_t from_fvf, int from_stride, uint8_t *to, uint32_t to_fvf,
                       uint32_t count, bool transform, bool light) {
    int to_stride = im_stride(to_fvf);
    matrix wv = times(&c->s.world, &c->s.view), wvp = times(&wv, &c->s.projection);
    bool transformed = (from_fvf & 0x400e) == 4;
    for (uint32_t n = 0; n < count; n++, from += from_stride, to += to_stride) {
        const float *p = (const float *)from;
        int at = transformed ? 16 : 12;
        const float *normal = NULL;
        if (from_fvf & 0x10) normal = (const float *)(from + at), at += 12;
        if (from_fvf & 0x20) at += 4;
        uint32_t diffuse = 0xffffffff, specular = 0;
        if (from_fvf & 0x40) memcpy(&diffuse, from + at, 4), at += 4;
        if (from_fvf & 0x80) memcpy(&specular, from + at, 4), at += 4;
        float out[4] = {p[0], p[1], p[2], transformed ? p[3] : 1};
        if (transform && !transformed) {
            const float *m = wvp.m;
            float x = p[0] * m[0] + p[1] * m[4] + p[2] * m[8] + m[12], y = p[0] * m[1] + p[1] * m[5] + p[2] * m[9] + m[13];
            float z = p[0] * m[2] + p[1] * m[6] + p[2] * m[10] + m[14], w = p[0] * m[3] + p[1] * m[7] + p[2] * m[11] + m[15];
            float r = w != 0 ? 1 / w : 1;
            out[0] = c->s.viewport.x + (x * r + 1) * c->s.viewport.width / 2;
            out[1] = c->s.viewport.y + (1 - y * r) * c->s.viewport.height / 2;
            out[2] = c->s.viewport.near + z * r * (c->s.viewport.far - c->s.viewport.near);
            out[3] = r;
        }
        if (light && normal) {
            const float *w = c->s.world.m;
            float there[3], facing[3];
            for (int i = 0; i < 3; i++) {
                there[i] = p[0] * w[i] + p[1] * w[4 + i] + p[2] * w[8 + i] + w[12 + i];
                facing[i] = normal[0] * w[i] + normal[1] * w[4 + i] + normal[2] * w[8 + i];
            }
            im_normalize(facing);
            diffuse = im_lit(c, there, facing, &specular);
        }
        int size = (to_fvf & 0x400e) == 4 ? 16 : 12, put = size;
        memcpy(to, out, size);
        if (to_fvf & 0x10) {
            if (normal) memcpy(to + put, normal, 12);
            else memset(to + put, 0, 12);
            put += 12;
        }
        if (to_fvf & 0x20) memset(to + put, 0, 4), put += 4;
        if (to_fvf & 0x40) memcpy(to + put, &diffuse, 4), put += 4;
        if (to_fvf & 0x80) memcpy(to + put, &specular, 4), put += 4;
        int have = from_stride - at, want = to_stride - put;
        if (want > 0) {
            memset(to + put, 0, want);
            if (have > 0) memcpy(to + put, from + at, have < want ? have : want);
        }
    }
}

// ---- IDirect3D ------------------------------------------------------------------

// The GUIDs of the interfaces, by their first words.
#define IID_D3D1 0x3bba0080u
#define IID_D3D2 0x6aae1ec1u
#define IID_D3D3 0xbb223240u
#define IID_D3D7 0xf5049e77u
#define IID_TEXTURE1 0x2cdcd9e0u
#define IID_TEXTURE2 0x93281502u
static bool im_is_device(uint32_t first) {   // RGB, HAL, ramp, MMX, reference, with T&L
    return first == 0xa4665c60 || first == 0x84e63de0 || first == 0xf2086b20 || first == 0x881949a1 || first == 0x50936643
        || first == 0xf5049e78;
}
static struct im_d3d *im_factories[8];
static uint32_t im_factory(void *draw, int version) {
    struct im_d3d *f = NULL;
    int free_slot = -1;
    for (int i = 0; i < 8; i++) {
        if (im_factories[i] && im_factories[i]->draw == draw) f = im_factories[i];
        if (!im_factories[i] && free_slot < 0) free_slot = i;
    }
    if (!f) {
        f = im_new(sizeof *f, IM_D3D);
        f->draw = draw;
        if (free_slot >= 0) im_factories[free_slot] = f;
    }
    static const char *const names[] = {"IDirect3D", "IDirect3D2", "IDirect3D3", "IDirect3D7"};
    static const char *const methods[] = {METHODS_D3D1, METHODS_D3D2, METHODS_D3D3, METHODS_D3D7};
    // It lives as long as the DirectDraw that it is part of.
    bl_dd_reference(draw, 1);
    return im_face(&f->o.faces[version], f, names[version], methods[version]);
}
static struct im_device *im_device_new(void *target, void *draw, int version);
static uint32_t im_device_face(struct im_device *d, int version) {
    static const char *const names[] = {"IDirect3DDevice", "IDirect3DDevice2", "IDirect3DDevice3", "IDirect3DDevice7"};
    static const char *const methods[] = {METHODS_DEVICE1, METHODS_DEVICE2, METHODS_DEVICE3, METHODS_DEVICE7};
    int i = version == 7 ? 3 : version - 1;
    return im_face(&d->o.faces[i], d, names[i], methods[i]);
}

int bl_d3d_query(void *object, int is_surface, const uint32_t *iid, uint32_t *to) {
    if (!is_surface) {
        int version = iid[0] == IID_D3D1 ? 0 : iid[0] == IID_D3D2 ? 1 : iid[0] == IID_D3D3 ? 2 : iid[0] == IID_D3D7 ? 3 : -1;
        if (version < 0) return 1;
        *to = im_factory(object, version);
        return 0;
    }
    if (iid[0] == IID_TEXTURE1 || iid[0] == IID_TEXTURE2) {
        struct im_surface *m = im_of(object);
        int two = iid[0] == IID_TEXTURE2;
        bl_dd_hold(object);
        *to = im_face(&m->face[two], object, two ? "IDirect3DTexture2" : "IDirect3DTexture", two ? METHODS_TEXTURE2 : METHODS_TEXTURE1);
        return 0;
    }
    if (!im_is_device(iid[0])) return 1;
    // A device of version 1 is an interface of the surface that it draws to.
    struct im_device *d = im_devices;
    while (d && !(d->version == 1 && d->target == object)) d = d->next;
    if (!d) d = im_device_new(object, NULL, 1);
    else d->o.refs++;
    if (!d) return 0x80004002;
    bl_dd_hold(object);
    *to = im_device_face(d, 1);
    return 0;
}

//= i32 IDirect3D_QueryInterface|IDirect3D2_QueryInterface|IDirect3D3_QueryInterface|IDirect3D7_QueryInterface(ptr, ptr, ptr) = x_d3dim_QueryInterface
int x_d3dim_QueryInterface(struct im_face *f, const uint32_t *iid, uint32_t *to) {
    struct im_d3d *d = im_this(f);
    int r = bl_d3d_query(d->draw, 0, iid, to);
    return r == 1 ? bl_dd_query(d->draw, iid, to) : r;
}
//= i32 IDirect3D_AddRef|IDirect3D2_AddRef|IDirect3D3_AddRef|IDirect3D7_AddRef(ptr) = x_d3dim_AddRef
int x_d3dim_AddRef(struct im_face *f) {
    struct im_d3d *d = im_this(f);
    bl_dd_reference(d->draw, 1);
    return ++d->o.refs;
}
//= i32 IDirect3D_Release|IDirect3D2_Release|IDirect3D3_Release|IDirect3D7_Release(ptr) = x_d3dim_Release
int x_d3dim_Release(struct im_face *f) {
    struct im_d3d *d = im_this(f);
    bl_dd_reference(d->draw, -1);
    return d->o.refs > 0 ? --d->o.refs : 0;
}
//= i32 IDirect3D_Initialize(ptr, ptr) = x_d3dim_already
int x_d3dim_already(void *f, void *a) { return 0x88760005; }

// D3DDEVICEDESC, as long as the caller's says, up to that of version 6.
static void im_floats(uint32_t *to, float v) { memcpy(to, &v, 4); }
static void im_primitive_caps(uint32_t *c) {
    c[0] = 56;
    c[1] = 0x72;          // culling both ways and none, writing depth
    c[2] = 0x1ff1f1;      // dithering, fog, depth, mipmaps
    c[3] = 0xff;          // every comparison
    c[4] = c[5] = 0x1fff; // every factor of blending
    c[6] = 0xff;
    c[7] = 0x0fffff;      // shading
    c[8] = 0x83f;         // textures, cube maps among them;: perspective, powers of two not needed, alpha, transparency
    c[9] = 0x3f;          // filters
    c[10] = 0xff;         // ways of putting them on
    c[11] = 0x1f;         // addressing
}
static void im_describe_device(uint32_t *to) {
    uint32_t size = to[0] >= 172 && to[0] <= 252 ? to[0] : 252;
    uint32_t c[63] = {0};
    c[0] = size;
    c[1] = 0x7ff;                  // every member is filled
    c[2] = 2;                      // colors, not a ramp
    c[3] = 0x000fbff1;             // hardware, textures in video memory, DrawPrimitive
    c[4] = 8, c[5] = 1;
    c[6] = 1;
    c[7] = 16, c[8] = 0x1f, c[9] = 1, c[10] = 8;   // lights
    im_primitive_caps(c + 11);
    im_primitive_caps(c + 25);
    c[39] = 0x500, c[40] = 0x700;  // 16, 24 and 32 bits to draw to; depths of 16, 24 and 32
    c[41] = 0, c[42] = 65535;
    c[43] = c[44] = 1, c[45] = c[46] = 4096;
    c[47] = c[48] = 1, c[49] = c[50] = 32;
    c[51] = 8192, c[52] = 4096, c[53] = 16;
    im_floats(c + 54, -16384), im_floats(c + 55, -16384), im_floats(c + 56, 16384), im_floats(c + 57, 16384);
    c[59] = 0xff, c[60] = 8, c[61] = 0x03ffffff, c[62] = 8 | 8 << 16;
    memcpy(to, c, size);
}
static void im_describe_device7(uint32_t *c, uint32_t guid) {
    memset(c, 0, 236);
    c[0] = 0x000fbff1 | 0x00010000;
    im_primitive_caps(c + 1);
    im_primitive_caps(c + 15);
    c[29] = 0x500, c[30] = 0x700;
    c[31] = c[32] = 1, c[33] = c[34] = 4096;
    c[35] = 8192, c[36] = 4096, c[37] = 16;
    im_floats(c + 38, -16384), im_floats(c + 39, -16384), im_floats(c + 40, 16384), im_floats(c + 41, 16384);
    c[43] = 0xff, c[44] = 8, c[45] = 0x03ffffff, c[46] = 8 | 8 << 16;
    c[47] = 16;
    im_floats(c + 48, 1e10f);
    c[49] = guid;
    c[53] = 0, c[54] = 0x7b;
}

//= i32 IDirect3D_EnumDevices|IDirect3D2_EnumDevices|IDirect3D3_EnumDevices(ptr, i32, i32) = x_d3dim_EnumDevices
int x_d3dim_EnumDevices(struct im_face *f, uint32_t callback, uint32_t context) {
    static const uint32_t guids[2][4] = {{0xa4665c60, 0x11cf2673, 0xaa001aa3, 0x56335500}, {0x84e63de0, 0x11cf46aa, 0x00006f81, 0x6e1520c0}};
    static const char *const names[2][2] = {{"RGB Emulation", "RGB Emulation"}, {"Direct3D HAL", "Direct3D HAL"}};
    for (int i = 0; i < 2; i++) {
        uint32_t *guid = guest_calloc(4, 4), *hal = guest_calloc(1, 252), *hel = guest_calloc(1, 252);
        char *description = guest_strdup(names[i][0]), *name = guest_strdup(names[i][1]);
        memcpy(guid, guids[i], 16);
        hal[0] = hel[0] = 252;
        // The one in hardware fills the first description, the other the second.
        im_describe_device(i ? hal : hel);
        int more = (uint32_t)bl_callback6(bl_cpu, callback, bl_guest(guid), bl_guest(description), bl_guest(name), bl_guest(hal),
                                          bl_guest(hel), context);
        guest_free(guid), guest_free(hal), guest_free(hel), guest_free(description), guest_free(name);
        if (!more) break;
    }
    return 0;
}
//= i32 IDirect3D7_EnumDevices(ptr, i32, i32)
int x_IDirect3D7_EnumDevices(struct im_face *f, uint32_t callback, uint32_t context) {
    static const uint32_t guids[] = {0x84e63de0, 0xf5049e78};
    static const char *const names[] = {"Direct3D HAL", "Direct3D T&L HAL"};
    for (int i = 0; i < 2; i++) {
        uint32_t *c = guest_calloc(1, 236);
        char *description = guest_strdup(names[i]), *name = guest_strdup(names[i]);
        im_describe_device7(c, guids[i]);
        c[50] = i ? 0x11d24861 : 0x11cf46aa, c[51] = i ? 0xa00007a4 : 0x00006f81, c[52] = i ? 0xa82906c9 : 0x6e1520c0;
        int more = (uint32_t)bl_callback(bl_cpu, callback, bl_guest(description), bl_guest(name), bl_guest(c), context);
        guest_free(c), guest_free(description), guest_free(name);
        if (!more) break;
    }
    return 0;
}
// D3DFINDDEVICERESULT: size, GUID, and two descriptions.
//= i32 IDirect3D_FindDevice|IDirect3D2_FindDevice|IDirect3D3_FindDevice(ptr, ptr, ptr) = x_d3dim_FindDevice
int x_d3dim_FindDevice(struct im_face *f, const uint32_t *search, uint32_t *result) {
    if (!search || !result) return 0x80070057;
    static const uint32_t hal[4] = {0x84e63de0, 0x11cf46aa, 0x00006f81, 0x6e1520c0};
    uint32_t size = result[0], each = size >= 524 ? 252 : (size - 20) / 2;
    if (size < 364 || size > 524) return 0x80070057;
    memset(result + 1, 0, size - 4);
    memcpy(result + 1, hal, 16);
    result[5] = each;
    im_describe_device(result + 5);
    return 0;
}

static void im_pixel_format(uint32_t *to, uint32_t flags, uint32_t fourcc, uint32_t bits, uint32_t r, uint32_t g, uint32_t b, uint32_t a) {
    uint32_t f[8] = {32, flags, fourcc, bits, r, g, b, a};
    memcpy(to, f, 32);
}
// EnumZBufferFormats: depths of 16 and 24 bits, and 24 with a stencil.
//= i32 IDirect3D3_EnumZBufferFormats|IDirect3D7_EnumZBufferFormats(ptr, ptr, i32, i32) = x_d3dim_EnumZBufferFormats
int x_d3dim_EnumZBufferFormats(struct im_face *f, const void *guid, uint32_t callback, uint32_t context) {
    static const uint32_t formats[][6] = {
        {0x400, 16, 0, 0xffff, 0, 0}, {0x400, 32, 0, 0xffffff, 0, 0}, {0x4400, 32, 8, 0xffffff, 0xff000000, 0}, {0x400, 32, 0, 0xffffffff, 0, 0},
    };
    uint32_t *p = guest_calloc(1, 32);
    for (size_t i = 0; i < 4; i++) {
        im_pixel_format(p, formats[i][0], 0, formats[i][1], formats[i][2], formats[i][3], formats[i][4], formats[i][5]);
        if (!(uint32_t)bl_callback(bl_cpu, callback, bl_guest(p), context, 0, 0)) break;
    }
    guest_free(p);
    return 0;
}
//= i32 IDirect3D3_EvictManagedTextures|IDirect3D7_EvictManagedTextures(ptr) = x_d3dim_nothing
int x_d3dim_nothing(void *f) { return 0; }

static uint32_t im_new_light(void) {
    struct im_light *l = im_new(sizeof *l, IM_LIGHT);
    return im_face(&l->o.faces[0], l, "IDirect3DLight", METHODS_LIGHT);
}
static uint32_t im_new_material(int version) {
    struct im_material *m = im_new(sizeof *m, IM_MATERIAL);
    static const char *const names[] = {"IDirect3DMaterial", "IDirect3DMaterial2", "IDirect3DMaterial3"};
    return im_face(&m->o.faces[version], m, names[version], version ? METHODS_MATERIAL2 : METHODS_MATERIAL1);
}
static uint32_t im_new_viewport(int version) {
    struct im_viewport *v = im_new(sizeof *v, IM_VIEWPORT);
    static const char *const names[] = {"IDirect3DViewport", "IDirect3DViewport2", "IDirect3DViewport3"};
    static const char *const methods[] = {METHODS_VIEWPORT, METHODS_VIEWPORT2, METHODS_VIEWPORT3};
    return im_face(&v->o.faces[version], v, names[version], methods[version]);
}
//= i32 IDirect3D_CreateLight|IDirect3D2_CreateLight|IDirect3D3_CreateLight(ptr, ptr, ptr) = x_d3dim_CreateLight
int x_d3dim_CreateLight(void *f, uint32_t *to, void *outer) { *to = im_new_light(); return 0; }
//= i32 IDirect3D_CreateMaterial(ptr, ptr, ptr)
int x_IDirect3D_CreateMaterial(void *f, uint32_t *to, void *outer) { *to = im_new_material(0); return 0; }
//= i32 IDirect3D2_CreateMaterial(ptr, ptr, ptr)
int x_IDirect3D2_CreateMaterial(void *f, uint32_t *to, void *outer) { *to = im_new_material(1); return 0; }
//= i32 IDirect3D3_CreateMaterial(ptr, ptr, ptr)
int x_IDirect3D3_CreateMaterial(void *f, uint32_t *to, void *outer) { *to = im_new_material(2); return 0; }
//= i32 IDirect3D_CreateViewport(ptr, ptr, ptr)
int x_IDirect3D_CreateViewport(void *f, uint32_t *to, void *outer) { *to = im_new_viewport(0); return 0; }
//= i32 IDirect3D2_CreateViewport(ptr, ptr, ptr)
int x_IDirect3D2_CreateViewport(void *f, uint32_t *to, void *outer) { *to = im_new_viewport(1); return 0; }
//= i32 IDirect3D3_CreateViewport(ptr, ptr, ptr)
int x_IDirect3D3_CreateViewport(void *f, uint32_t *to, void *outer) { *to = im_new_viewport(2); return 0; }

static struct im_device *im_device_new(void *target, void *draw, int version) {
    struct dd_image s;
    bl_dd_image(target, &s);
    struct present p = {.width = s.width, .height = s.height, .format = X8R8G8B8, .windowed = 1};
    struct device *core = NULL;
    static struct object factory = {.refs = 1000};
    if (w_IDirect3D9_CreateDevice(&factory, 0, 1, 0, 0, &p, &core)) return NULL;
    struct im_device *d = im_new(sizeof *d, IM_DEVICE);
    d->version = version, d->core = core, d->target = target, d->draw = draw;
    struct state *st = &core->s;
    st->states[7] = bl_dd_attached(target, 0x20000) != NULL;
    st->states[137] = version == 7;
    st->viewport = (__typeof__(st->viewport)){0, 0, s.width, s.height, 0, 1};
    if (version < 7) d->texture_blend = 2;
    d->next = im_devices, im_devices = d;
    im_bind_target(d);
    return d;
}
//= i32 IDirect3D2_CreateDevice(ptr, ptr, ptr, ptr)
int x_IDirect3D2_CreateDevice(struct im_face *f, const void *guid, uint32_t surface, uint32_t *to) {
    struct im_d3d *d3d = im_this(f);
    void *target = bl_dd_surface(surface);
    *to = 0;
    struct im_device *d = target ? im_device_new(target, d3d->draw, 2) : NULL;
    if (!d) return 0x80070057;
    bl_dd_hold(target), d->holds = true;
    *to = im_device_face(d, 2);
    return 0;
}
//= i32 IDirect3D3_CreateDevice(ptr, ptr, ptr, ptr, ptr)
int x_IDirect3D3_CreateDevice(struct im_face *f, const void *guid, uint32_t surface, uint32_t *to, void *outer) {
    int r = x_IDirect3D2_CreateDevice(f, guid, surface, to);
    if (!r) ((struct im_device *)im_behind(*to))->version = 3, *to = im_device_face(im_behind(*to), 3);
    return r;
}
//= i32 IDirect3D7_CreateDevice(ptr, ptr, ptr, ptr)
int x_IDirect3D7_CreateDevice(struct im_face *f, const void *guid, uint32_t surface, uint32_t *to) {
    int r = x_IDirect3D2_CreateDevice(f, guid, surface, to);
    if (!r) {
        struct im_device *d = im_behind(*to);
        d->version = 7, d->texture_blend = 0, d->core->s.states[137] = 1;
        *to = im_device_face(d, 7);
    }
    return r;
}

// ---- Vertex buffers -------------------------------------------------------------

// D3DVERTEXBUFFERDESC: size, capabilities, format, count.
static uint32_t im_new_vertices(const uint32_t *desc, bool seven) {
    struct im_vertices *v = im_new(sizeof *v, IM_VERTICES);
    v->caps = desc[1], v->fvf = desc[2], v->count = desc[3];
    v->bytes = bl_guest(guest_calloc(v->count ?: 1, im_stride(v->fvf) ?: 4));
    return im_face(&v->o.faces[seven], v, seven ? "IDirect3DVertexBuffer7" : "IDirect3DVertexBuffer",
                   seven ? METHODS_VERTICES " ProcessVerticesStrided" : METHODS_VERTICES);
}
//= i32 IDirect3D3_CreateVertexBuffer(ptr, ptr, ptr, i32, ptr)
int x_IDirect3D3_CreateVertexBuffer(void *f, const uint32_t *desc, uint32_t *to, uint32_t flags, void *outer) {
    *to = im_new_vertices(desc, false);
    return 0;
}
//= i32 IDirect3D7_CreateVertexBuffer(ptr, ptr, ptr, i32)
int x_IDirect3D7_CreateVertexBuffer(void *f, const uint32_t *desc, uint32_t *to, uint32_t flags) {
    *to = im_new_vertices(desc, true);
    return 0;
}
//= i32 IDirect3DVertexBuffer_QueryInterface|IDirect3DVertexBuffer7_QueryInterface|IDirect3DLight_QueryInterface|IDirect3DExecuteBuffer_QueryInterface(ptr, ptr, ptr) = x_d3dim_self
//= i32 IDirect3DMaterial_QueryInterface|IDirect3DMaterial2_QueryInterface|IDirect3DMaterial3_QueryInterface(ptr, ptr, ptr) = x_d3dim_self
//= i32 IDirect3DViewport_QueryInterface|IDirect3DViewport2_QueryInterface|IDirect3DViewport3_QueryInterface(ptr, ptr, ptr) = x_d3dim_self
int x_d3dim_self(struct im_face *f, const uint32_t *iid, uint32_t *to) {
    ((struct im_object *)im_this(f))->refs++;
    *to = bl_guest(f);
    return 0;
}
//= i32 IDirect3DVertexBuffer_AddRef|IDirect3DVertexBuffer7_AddRef|IDirect3DLight_AddRef|IDirect3DExecuteBuffer_AddRef(ptr) = x_d3dim_addref
//= i32 IDirect3DMaterial_AddRef|IDirect3DMaterial2_AddRef|IDirect3DMaterial3_AddRef(ptr) = x_d3dim_addref
//= i32 IDirect3DViewport_AddRef|IDirect3DViewport2_AddRef|IDirect3DViewport3_AddRef(ptr) = x_d3dim_addref
int x_d3dim_addref(struct im_face *f) { return ++((struct im_object *)im_this(f))->refs; }
//= i32 IDirect3DVertexBuffer_Release|IDirect3DVertexBuffer7_Release|IDirect3DLight_Release|IDirect3DExecuteBuffer_Release(ptr) = x_d3dim_release
//= i32 IDirect3DMaterial_Release|IDirect3DMaterial2_Release|IDirect3DMaterial3_Release(ptr) = x_d3dim_release
//= i32 IDirect3DViewport_Release|IDirect3DViewport2_Release|IDirect3DViewport3_Release(ptr) = x_d3dim_release
int x_d3dim_release(struct im_face *f) {
    struct im_object *o = im_this(f);
    int left = --o->refs;
    if (left) return left;
    if (o->kind == IM_VERTICES) guest_free(H(((struct im_vertices *)o)->bytes));
    else if (o->kind == IM_MATERIAL) im_unhandle(((struct im_material *)o)->handle);
    else if (o->kind == IM_EXECUTE) guest_free(H(((struct im_execute *)o)->bytes)), free(((struct im_execute *)o)->made);
    im_drop(o);
    return 0;
}
//= i32 IDirect3DVertexBuffer_Lock|IDirect3DVertexBuffer7_Lock(ptr, i32, ptr, ptr) = x_d3dim_VertexLock
int x_d3dim_VertexLock(struct im_face *f, uint32_t flags, uint32_t *bytes, uint32_t *size) {
    struct im_vertices *v = im_this(f);
    *bytes = v->bytes;
    if (size) *size = v->count * im_stride(v->fvf);
    return 0;
}
//= i32 IDirect3DVertexBuffer_Unlock|IDirect3DVertexBuffer7_Unlock(ptr) = x_d3dim_nothing
//= i32 IDirect3DVertexBuffer_Optimize|IDirect3DVertexBuffer7_Optimize(ptr, ptr, i32) = x_d3dim_nothing2
int x_d3dim_nothing2(void *f, void *a, uint32_t b) { return 0; }
//= i32 IDirect3DVertexBuffer_GetVertexBufferDesc|IDirect3DVertexBuffer7_GetVertexBufferDesc(ptr, ptr) = x_d3dim_VertexDesc
int x_d3dim_VertexDesc(struct im_face *f, uint32_t *to) {
    struct im_vertices *v = im_this(f);
    to[1] = v->caps, to[2] = v->fvf, to[3] = v->count;
    return 0;
}
// D3DVOP_TRANSFORM 1, LIGHT 0x400.
//= i32 IDirect3DVertexBuffer_ProcessVertices|IDirect3DVertexBuffer7_ProcessVertices(ptr, i32, i32, i32, ptr, i32, ptr, i32) = x_d3dim_ProcessVertices
int x_d3dim_ProcessVertices(struct im_face *f, uint32_t op, uint32_t at, uint32_t count, struct im_face *source, uint32_t from,
                            struct im_face *device, uint32_t flags) {
    struct im_vertices *to = im_this(f), *v = im_this(source);
    struct im_device *d = im_this(device);
    if (!v || !d || at + count > to->count || from + count > v->count) return 0x80070057;
    im_process(d->core, (uint8_t *)H(v->bytes) + from * im_stride(v->fvf), v->fvf, im_stride(v->fvf),
               (uint8_t *)H(to->bytes) + at * im_stride(to->fvf), to->fvf, count, op & 1, op & 0x400);
    return 0;
}
// D3DDRAWPRIMITIVESTRIDEDDATA: where each part of a vertex is, and how far apart.
static uint8_t *im_gather_strided(const uint32_t *data, uint32_t fvf, uint32_t count) {
    int stride = im_stride(fvf);
    uint8_t *out = calloc(count ?: 1, stride ?: 4);
    int at = 0;
    struct { uint32_t here; int size, which; } parts[12];
    int n = 0;
    uint32_t position = fvf & 0x400e;
    parts[n++] = (__typeof__(parts[0])){0, position == 4 ? 16 : 12, 0};
    if (fvf & 0x10) parts[n++] = (__typeof__(parts[0])){0, 12, 1};
    if (fvf & 0x40) parts[n++] = (__typeof__(parts[0])){0, 4, 2};
    if (fvf & 0x80) parts[n++] = (__typeof__(parts[0])){0, 4, 3};
    static const int sizes[] = {8, 12, 16, 4};
    for (int i = 0; i < (int)(fvf >> 8 & 15) && i < 8; i++) parts[n++] = (__typeof__(parts[0])){0, sizes[fvf >> (16 + 2 * i) & 3], 4 + i};
    for (int p = 0; p < n; p++) {
        uint32_t address = data[2 * parts[p].which], step = data[2 * parts[p].which + 1];
        const uint8_t *from = address ? H(address) : NULL;
        for (uint32_t i = 0; from && i < count; i++) memcpy(out + i * stride + at, from + i * step, parts[p].size);
        at += parts[p].size;
    }
    return out;
}
//= i32 IDirect3DVertexBuffer7_ProcessVerticesStrided(ptr, i32, i32, i32, ptr, i32, ptr, i32)
int x_IDirect3DVertexBuffer7_ProcessVerticesStrided(struct im_face *f, uint32_t op, uint32_t at, uint32_t count, const uint32_t *data,
                                                   uint32_t fvf, struct im_face *device, uint32_t flags) {
    struct im_vertices *to = im_this(f);
    struct im_device *d = im_this(device);
    if (!data || !d || at + count > to->count) return 0x80070057;
    uint8_t *from = im_gather_strided(data, fvf, count);
    im_process(d->core, from, fvf, im_stride(fvf), (uint8_t *)H(to->bytes) + at * im_stride(to->fvf), to->fvf, count, op & 1, op & 0x400);
    free(from);
    return 0;
}

// ---- Devices --------------------------------------------------------------------

//= i32 IDirect3DDevice_QueryInterface|IDirect3DDevice2_QueryInterface|IDirect3DDevice3_QueryInterface|IDirect3DDevice7_QueryInterface(ptr, ptr, ptr) = x_d3ddev_QueryInterface
int x_d3ddev_QueryInterface(struct im_face *f, const uint32_t *iid, uint32_t *to) {
    struct im_device *d = im_this(f);
    // IDirect3DDevice, 2 and 3.
    int version = iid[0] == 0x64108800 ? 1 : iid[0] == 0x93281501 ? 2 : iid[0] == 0xb0ab3b60 ? 3 : 0;
    if (!version && d->version == 1 && d->target) return bl_dd_query(d->target, iid, to);
    *to = 0;
    if (!version && iid[0]) return 0x80004002;
    d->o.refs++;
    if (version && d->version < 7 && d->version < version) d->version = version;
    *to = version ? im_device_face(d, version) : bl_guest(f);
    return 0;
}
//= i32 IDirect3DDevice_AddRef|IDirect3DDevice2_AddRef|IDirect3DDevice3_AddRef|IDirect3DDevice7_AddRef(ptr) = x_d3ddev_AddRef
int x_d3ddev_AddRef(struct im_face *f) {
    struct im_device *d = im_this(f);
    if (d->version == 1 && !d->holds && d->target) bl_dd_hold(d->target);
    return ++d->o.refs;
}
//= i32 IDirect3DDevice_Release|IDirect3DDevice2_Release|IDirect3DDevice3_Release|IDirect3DDevice7_Release(ptr) = x_d3ddev_Release
int x_d3ddev_Release(struct im_face *f) {
    struct im_device *d = im_this(f);
    void *target = d->target;
    bool shared = d->version == 1 && !d->holds && target;
    int left = --d->o.refs;
    if (left) {
        if (shared) bl_dd_release(target);
        return left;
    }
    if (target) bl_d3d_sync(target, 1);
    for (struct im_device **p = &im_devices; *p; p = &(*p)->next)
        if (*p == d) {
            *p = d->next;
            break;
        }
    bool d_holds = d->holds;
    free(d->gathered), free(d->indices);
    im_drop(&d->o);
    if (target && (shared || d_holds)) bl_dd_release(target);
    return 0;
}
//= i32 IDirect3DDevice_Initialize(ptr, ptr, ptr, ptr) = x_d3dim_nothing
//= i32 IDirect3DDevice_GetCaps|IDirect3DDevice2_GetCaps|IDirect3DDevice3_GetCaps(ptr, ptr, ptr) = x_d3ddev_GetCaps
int x_d3ddev_GetCaps(void *f, uint32_t *hardware, uint32_t *software) {
    if (hardware) im_describe_device(hardware);
    if (software) im_describe_device(software);
    return 0;
}
//= i32 IDirect3DDevice7_GetCaps(ptr, ptr)
int x_IDirect3DDevice7_GetCaps(void *f, uint32_t *to) {
    im_describe_device7(to, 0xf5049e78);
    to[50] = 0x11d24861, to[51] = 0xa00007a4, to[52] = 0xa82906c9;
    return 0;
}
// The formats a texture may have.
static const uint32_t im_texture_formats[][7] = {   // flags, fourcc, bits, red, green, blue, alpha
    {0x40, 0, 16, 0xf800, 0x7e0, 0x1f, 0}, {0x41, 0, 16, 0x7c00, 0x3e0, 0x1f, 0x8000}, {0x41, 0, 16, 0xf00, 0xf0, 0xf, 0xf000},
    {0x40, 0, 16, 0x7c00, 0x3e0, 0x1f, 0}, {0x40, 0, 32, 0xff0000, 0xff00, 0xff, 0}, {0x41, 0, 32, 0xff0000, 0xff00, 0xff, 0xff000000},
    {0x60, 0, 8, 0, 0, 0, 0}, {4, DXT1, 0, 0, 0, 0, 0}, {4, DXT3, 0, 0, 0, 0, 0}, {4, DXT5, 0, 0, 0, 0, 0},
};
#define IM_FORMATS (sizeof im_texture_formats / sizeof *im_texture_formats)
static void im_enumerate_formats(uint32_t callback, uint32_t context, bool described) {
    // A DDSURFACEDESC, or only the format in it, at 72.
    uint32_t *d = guest_calloc(1, 108);
    for (size_t i = 0; i < IM_FORMATS; i++) {
        const uint32_t *f = im_texture_formats[i];
        memset(d, 0, 108);
        d[0] = 108, d[1] = 0x1001, d[26] = 0x1000;
        im_pixel_format(d + 18, f[0], f[1], f[2], f[3], f[4], f[5], f[6]);
        if (!(uint32_t)bl_callback(bl_cpu, callback, bl_guest(described ? d : d + 18), context, 0, 0)) break;
    }
    guest_free(d);
}
//= i32 IDirect3DDevice_EnumTextureFormats|IDirect3DDevice2_EnumTextureFormats(ptr, i32, i32) = x_d3ddev_EnumDescribed
int x_d3ddev_EnumDescribed(void *f, uint32_t callback, uint32_t context) {
    im_enumerate_formats(callback, context, true);
    return 0;
}
//= i32 IDirect3DDevice3_EnumTextureFormats|IDirect3DDevice7_EnumTextureFormats(ptr, i32, i32) = x_d3ddev_EnumFormats
int x_d3ddev_EnumFormats(void *f, uint32_t callback, uint32_t context) {
    im_enumerate_formats(callback, context, false);
    return 0;
}
//= i32 IDirect3DDevice_BeginScene|IDirect3DDevice2_BeginScene|IDirect3DDevice3_BeginScene|IDirect3DDevice7_BeginScene(ptr) = x_d3ddev_BeginScene
int x_d3ddev_BeginScene(struct im_face *f) {
    struct im_device *d = im_this(f);
    d->scene = true;
    return 0;
}
//= i32 IDirect3DDevice_EndScene|IDirect3DDevice2_EndScene|IDirect3DDevice3_EndScene|IDirect3DDevice7_EndScene(ptr) = x_d3ddev_EndScene
int x_d3ddev_EndScene(struct im_face *f) {
    im_scene_end(im_this(f));
    return 0;
}
//= i32 IDirect3DDevice_GetDirect3D(ptr, ptr)
int x_IDirect3DDevice_GetDirect3D(struct im_face *f, uint32_t *to) {
    struct im_device *d = im_this(f);
    *to = d->draw ? im_factory(d->draw, 0) : 0;
    return d->draw ? 0 : 0x80070057;
}
//= i32 IDirect3DDevice2_GetDirect3D(ptr, ptr)
int x_IDirect3DDevice2_GetDirect3D(struct im_face *f, uint32_t *to) {
    struct im_device *d = im_this(f);
    *to = d->draw ? im_factory(d->draw, 1) : 0;
    return d->draw ? 0 : 0x80070057;
}
//= i32 IDirect3DDevice3_GetDirect3D(ptr, ptr)
int x_IDirect3DDevice3_GetDirect3D(struct im_face *f, uint32_t *to) {
    struct im_device *d = im_this(f);
    *to = d->draw ? im_factory(d->draw, 2) : 0;
    return d->draw ? 0 : 0x80070057;
}
//= i32 IDirect3DDevice7_GetDirect3D(ptr, ptr)
int x_IDirect3DDevice7_GetDirect3D(struct im_face *f, uint32_t *to) {
    struct im_device *d = im_this(f);
    *to = d->draw ? im_factory(d->draw, 3) : 0;
    return d->draw ? 0 : 0x80070057;
}
//= i32 IDirect3DDevice2_SetRenderTarget|IDirect3DDevice3_SetRenderTarget|IDirect3DDevice7_SetRenderTarget(ptr, i32, i32) = x_d3ddev_SetRenderTarget
int x_d3ddev_SetRenderTarget(struct im_face *f, uint32_t surface, uint32_t flags) {
    struct im_device *d = im_this(f);
    void *target = bl_dd_surface(surface);
    if (!target) return 0x80070057;
    bl_dd_hold(target);
    if (d->target) {
        bl_d3d_sync(d->target, 1);
        if (d->holds) bl_dd_release(d->target);
    }
    d->target = target, d->holds = true;
    im_bind_target(d);
    struct device *c = d->core;
    c->s.viewport = (__typeof__(c->s.viewport)){0, 0, c->color[0]->width, c->color[0]->height, 0, 1};
    return 0;
}
//= i32 IDirect3DDevice2_GetRenderTarget|IDirect3DDevice3_GetRenderTarget|IDirect3DDevice7_GetRenderTarget(ptr, ptr) = x_d3ddev_GetRenderTarget
int x_d3ddev_GetRenderTarget(struct im_face *f, uint32_t *to) {
    struct im_device *d = im_this(f);
    *to = 0;
    if (!d->target) return 0x80070057;
    // Version 7 gives the surface of its own version.
    static const uint32_t iids[3][4] = {{0x6c14db81, 0, 0, 0}, {0x0b2b8630, 0, 0, 0}, {0x06675a80, 0, 0, 0}};
    return bl_dd_query(d->target, iids[d->version == 7 ? 2 : d->version == 3 ? 1 : 0], to);
}

// The state of the older versions, much of it now that of the stages.
static void im_render_state(struct im_device *d, uint32_t n, uint32_t v) {
    struct device *c = d->core;
    uint32_t *sampler = c->s.sampler[0];
    if (n == 41) d->color_key = v;
    if (n < 256) w_IDirect3DDevice9_SetRenderState(c, n, v);
    if (d->version == 7) return;
    switch (n) {
    case 1: {                                            // texture by handle
        void *surface = im_handled(v);
        im_set_texture(d, 0, surface);
        break;
    }
    case 3: sampler[1] = sampler[2] = v ?: 1; break;     // addressing
    case 17: sampler[5] = v == 2 || v == 6 ? 2 : 1; break;
    case 18:                                             // smaller: how one is filtered, and between sizes
        sampler[6] = v == 2 || v == 4 || v == 6 ? 2 : 1;
        sampler[7] = v == 3 || v == 4 ? 1 : v >= 5 ? 2 : 0;
        break;
    case 21: d->texture_blend = v; break;
    case 44: sampler[1] = v; break;
    case 45: sampler[2] = v; break;
    }
}
//= i32 IDirect3DDevice2_SetRenderState|IDirect3DDevice3_SetRenderState|IDirect3DDevice7_SetRenderState(ptr, i32, i32) = x_d3ddev_SetRenderState
int x_d3ddev_SetRenderState(struct im_face *f, uint32_t n, uint32_t v) {
    im_render_state(im_this(f), n, v);
    return 0;
}
//= i32 IDirect3DDevice2_GetRenderState|IDirect3DDevice3_GetRenderState|IDirect3DDevice7_GetRenderState(ptr, i32, ptr) = x_d3ddev_GetRenderState
int x_d3ddev_GetRenderState(struct im_face *f, uint32_t n, uint32_t *v) {
    struct im_device *d = im_this(f);
    *v = n == 41 ? d->color_key : n < 256 ? d->core->s.states[n] : 0;
    return 0;
}
// The first world matrix, and the three that vertices are blended with.
static uint32_t im_transform(uint32_t which) { return which == 1 ? 256 : which >= 4 && which <= 6 ? 253 + which : which; }
//= i32 IDirect3DDevice2_SetTransform|IDirect3DDevice3_SetTransform|IDirect3DDevice7_SetTransform(ptr, i32, ptr) = x_d3ddev_SetTransform
int x_d3ddev_SetTransform(struct im_face *f, uint32_t which, const matrix *m) {
    return w_IDirect3DDevice9_SetTransform(((struct im_device *)im_this(f))->core, im_transform(which), m);
}
//= i32 IDirect3DDevice2_GetTransform|IDirect3DDevice3_GetTransform|IDirect3DDevice7_GetTransform(ptr, i32, ptr) = x_d3ddev_GetTransform
int x_d3ddev_GetTransform(struct im_face *f, uint32_t which, matrix *m) {
    return w_IDirect3DDevice9_GetTransform(((struct im_device *)im_this(f))->core, im_transform(which), m);
}
//= i32 IDirect3DDevice2_MultiplyTransform|IDirect3DDevice3_MultiplyTransform|IDirect3DDevice7_MultiplyTransform(ptr, i32, ptr) = x_d3ddev_MultiplyTransform
int x_d3ddev_MultiplyTransform(struct im_face *f, uint32_t which, const matrix *m) {
    return w_IDirect3DDevice9_MultiplyTransform(((struct im_device *)im_this(f))->core, im_transform(which), m);
}

static void im_apply_material(struct im_device *d, uint32_t handle) {
    struct im_material *m = im_handled(handle);
    d->material = handle;
    if (m) w_IDirect3DDevice9_SetMaterial(d->core, m->m);
}
// D3DLIGHTSTATE: 1 material, 2 ambient, 4 fog mode, 5 to 7 its range.
static void im_light_state(struct im_device *d, uint32_t n, uint32_t v) {
    uint32_t *states = d->core->s.states;
    if (n == 1) im_apply_material(d, v);
    else if (n == 2) states[139] = v;
    else if (n == 4) states[140] = v;
    else if (n >= 5 && n <= 7) states[36 + n - 5] = v;
    else if (n == 8) states[141] = v;
}
//= i32 IDirect3DDevice2_SetLightState|IDirect3DDevice3_SetLightState(ptr, i32, i32) = x_d3ddev_SetLightState
int x_d3ddev_SetLightState(struct im_face *f, uint32_t n, uint32_t v) {
    im_light_state(im_this(f), n, v);
    return 0;
}
//= i32 IDirect3DDevice2_GetLightState|IDirect3DDevice3_GetLightState(ptr, i32, ptr) = x_d3ddev_GetLightState
int x_d3ddev_GetLightState(struct im_face *f, uint32_t n, uint32_t *v) {
    struct im_device *d = im_this(f);
    uint32_t *states = d->core->s.states;
    *v = n == 1 ? d->material : n == 2 ? states[139] : n == 3 ? 2 : n == 4 ? states[140] : n >= 5 && n <= 7 ? states[36 + n - 5]
        : n == 8 ? states[141] : 0;
    return 0;
}

//= i32 IDirect3DDevice2_DrawPrimitive(ptr, i32, i32, ptr, i32, i32)
int x_IDirect3DDevice2_DrawPrimitive(struct im_face *f, uint32_t type, uint32_t vertex, const void *v, uint32_t count, uint32_t flags) {
    return im_draw(im_this(f), type, im_fvf(vertex), v, count, NULL, 0);
}
//= i32 IDirect3DDevice2_DrawIndexedPrimitive(ptr, i32, i32, ptr, i32, ptr, i32, i32)
int x_IDirect3DDevice2_DrawIndexedPrimitive(struct im_face *f, uint32_t type, uint32_t vertex, const void *v, uint32_t count,
                                           const uint16_t *indices, uint32_t n, uint32_t flags) {
    return im_draw(im_this(f), type, im_fvf(vertex), v, count, indices, n);
}
//= i32 IDirect3DDevice3_DrawPrimitive|IDirect3DDevice7_DrawPrimitive(ptr, i32, i32, ptr, i32, i32) = x_d3ddev_DrawPrimitive
int x_d3ddev_DrawPrimitive(struct im_face *f, uint32_t type, uint32_t fvf, const void *v, uint32_t count, uint32_t flags) {
    return im_draw(im_this(f), type, fvf, v, count, NULL, 0);
}
//= i32 IDirect3DDevice3_DrawIndexedPrimitive|IDirect3DDevice7_DrawIndexedPrimitive(ptr, i32, i32, ptr, i32, ptr, i32, i32) = x_d3ddev_DrawIndexed
int x_d3ddev_DrawIndexed(struct im_face *f, uint32_t type, uint32_t fvf, const void *v, uint32_t count, const uint16_t *indices,
                         uint32_t n, uint32_t flags) {
    return im_draw(im_this(f), type, fvf, v, count, indices, n);
}
//= i32 IDirect3DDevice3_DrawPrimitiveStrided|IDirect3DDevice7_DrawPrimitiveStrided(ptr, i32, i32, ptr, i32, i32) = x_d3ddev_Strided
int x_d3ddev_Strided(struct im_face *f, uint32_t type, uint32_t fvf, const uint32_t *data, uint32_t count, uint32_t flags) {
    uint8_t *v = im_gather_strided(data, fvf, count);
    int r = im_draw(im_this(f), type, fvf, v, count, NULL, 0);
    free(v);
    return r;
}
//= i32 IDirect3DDevice3_DrawIndexedPrimitiveStrided|IDirect3DDevice7_DrawIndexedPrimitiveStrided(ptr, i32, i32, ptr, i32, ptr, i32, i32) = x_d3ddev_IndexedStrided
int x_d3ddev_IndexedStrided(struct im_face *f, uint32_t type, uint32_t fvf, const uint32_t *data, uint32_t count,
                            const uint16_t *indices, uint32_t n, uint32_t flags) {
    uint8_t *v = im_gather_strided(data, fvf, count);
    int r = im_draw(im_this(f), type, fvf, v, count, indices, n);
    free(v);
    return r;
}
//= i32 IDirect3DDevice3_DrawPrimitiveVB(ptr, i32, ptr, i32, i32, i32)
//= i32 IDirect3DDevice7_DrawPrimitiveVB(ptr, i32, ptr, i32, i32, i32) = x_IDirect3DDevice3_DrawPrimitiveVB
int x_IDirect3DDevice3_DrawPrimitiveVB(struct im_face *f, uint32_t type, struct im_face *buffer, uint32_t start, uint32_t count, uint32_t flags) {
    struct im_vertices *v = im_this(buffer);
    if (!v || start + count > v->count) return 0x80070057;
    return im_draw(im_this(f), type, v->fvf, (uint8_t *)H(v->bytes) + start * im_stride(v->fvf), count, NULL, 0);
}
//= i32 IDirect3DDevice3_DrawIndexedPrimitiveVB(ptr, i32, ptr, ptr, i32, i32)
int x_IDirect3DDevice3_DrawIndexedPrimitiveVB(struct im_face *f, uint32_t type, struct im_face *buffer, const uint16_t *indices,
                                             uint32_t n, uint32_t flags) {
    struct im_vertices *v = im_this(buffer);
    if (!v) return 0x80070057;
    return im_draw(im_this(f), type, v->fvf, H(v->bytes), v->count, indices, n);
}
//= i32 IDirect3DDevice7_DrawIndexedPrimitiveVB(ptr, i32, ptr, i32, i32, ptr, i32, i32)
int x_IDirect3DDevice7_DrawIndexedPrimitiveVB(struct im_face *f, uint32_t type, struct im_face *buffer, uint32_t start, uint32_t count,
                                             const uint16_t *indices, uint32_t n, uint32_t flags) {
    struct im_vertices *v = im_this(buffer);
    if (!v || start + count > v->count) return 0x80070057;
    return im_draw(im_this(f), type, v->fvf, (uint8_t *)H(v->bytes) + start * im_stride(v->fvf), count, indices, n);
}

static void im_gather(struct im_device *d, const void *vertex) {
    int stride = im_stride(d->fvf);
    if (d->gathered_count == d->gathered_room) {
        d->gathered_room = d->gathered_room ? d->gathered_room * 2 : 256;
        d->gathered = realloc(d->gathered, (size_t)d->gathered_room * 256);
    }
    memcpy(d->gathered + (size_t)d->gathered_count++ * stride, vertex, stride);
}
static void im_index(struct im_device *d, uint16_t i) {
    if (d->index_count == d->index_room) {
        d->index_room = d->index_room ? d->index_room * 2 : 256;
        d->indices = realloc(d->indices, d->index_room * 2);
    }
    d->indices[d->index_count++] = i;
}
//= i32 IDirect3DDevice2_Begin|IDirect3DDevice3_Begin(ptr, i32, i32, i32) = x_d3ddev_Begin
int x_d3ddev_Begin(struct im_face *f, uint32_t type, uint32_t vertex, uint32_t flags) {
    struct im_device *d = im_this(f);
    d->type = type, d->fvf = im_fvf(vertex), d->gathered_count = d->index_count = 0, d->indexed_count = 0;
    return 0;
}
//= i32 IDirect3DDevice2_BeginIndexed|IDirect3DDevice3_BeginIndexed(ptr, i32, i32, ptr, i32, i32) = x_d3ddev_BeginIndexed
int x_d3ddev_BeginIndexed(struct im_face *f, uint32_t type, uint32_t vertex, const uint8_t *v, uint32_t count, uint32_t flags) {
    struct im_device *d = im_this(f);
    x_d3ddev_Begin(f, type, vertex, flags);
    for (uint32_t i = 0; v && i < count; i++) im_gather(d, v + i * im_stride(d->fvf));
    d->indexed_count = count;
    return 0;
}
//= i32 IDirect3DDevice2_Vertex|IDirect3DDevice3_Vertex(ptr, ptr) = x_d3ddev_Vertex
int x_d3ddev_Vertex(struct im_face *f, const void *v) {
    im_gather(im_this(f), v);
    return 0;
}
//= i32 IDirect3DDevice2_Index|IDirect3DDevice3_Index(ptr, i32) = x_d3ddev_Index
int x_d3ddev_Index(struct im_face *f, uint32_t i) {
    im_index(im_this(f), i);
    return 0;
}
//= i32 IDirect3DDevice2_End|IDirect3DDevice3_End(ptr, i32) = x_d3ddev_End
int x_d3ddev_End(struct im_face *f, uint32_t flags) {
    struct im_device *d = im_this(f);
    im_draw(d, d->type, d->fvf, d->gathered, d->gathered_count, d->indexed_count ? d->indices : NULL, d->index_count);
    d->gathered_count = d->index_count = 0;
    return 0;
}

//= i32 IDirect3DDevice2_SetClipStatus|IDirect3DDevice3_SetClipStatus|IDirect3DDevice7_SetClipStatus(ptr, ptr) = x_d3dim_nothing1
//= i32 IDirect3DDevice7_PreLoad(ptr, ptr) = x_d3dim_nothing1
int x_d3dim_nothing1(void *f, void *a) { return 0; }
// D3DCLIPSTATUS: everything is within the screen.
//= i32 IDirect3DDevice2_GetClipStatus|IDirect3DDevice3_GetClipStatus|IDirect3DDevice7_GetClipStatus(ptr, ptr) = x_d3ddev_GetClipStatus
int x_d3ddev_GetClipStatus(void *f, uint32_t *to) {
    memset(to, 0, 32);
    return 0;
}
//= i32 IDirect3DDevice3_ComputeSphereVisibility|IDirect3DDevice7_ComputeSphereVisibility(ptr, ptr, ptr, i32, i32, ptr) = x_d3ddev_Visibility
int x_d3ddev_Visibility(void *f, const void *centers, const void *radii, uint32_t count, uint32_t flags, uint32_t *to) {
    memset(to, 0, 4 * count);
    return 0;
}
//= i32 IDirect3DDevice_GetStats|IDirect3DDevice2_GetStats|IDirect3DDevice3_GetStats(ptr, ptr) = x_d3ddev_GetStats
int x_d3ddev_GetStats(void *f, uint32_t *to) {
    memset(to + 1, 0, 20);
    return 0;
}
//= i32 IDirect3DDevice3_ValidateDevice|IDirect3DDevice7_ValidateDevice(ptr, ptr) = x_d3ddev_Validate
int x_d3ddev_Validate(void *f, uint32_t *passes) {
    if (passes) *passes = 1;
    return 0;
}

//= i32 IDirect3DDevice3_SetTexture(ptr, i32, i32)
//= i32 IDirect3DDevice7_SetTexture(ptr, i32, i32)
int x_IDirect3DDevice7_SetTexture(struct im_face *f, uint32_t stage, uint32_t surface) {
    struct im_device *d = im_this(f);
    if (stage >= 8) return 0x80070057;
    d->textures[stage] = surface;
    im_set_texture(d, stage, bl_dd_surface(surface));
    return 0;
}
// Version 3 names a texture by its IDirect3DTexture2, which is the surface too.
int x_IDirect3DDevice3_SetTexture(struct im_face *f, uint32_t stage, uint32_t texture) {
    struct im_device *d = im_this(f);
    if (stage >= 8) return 0x80070057;
    d->textures[stage] = texture;
    im_set_texture(d, stage, texture ? im_behind(texture) : NULL);
    return 0;
}
//= i32 IDirect3DDevice3_GetTexture|IDirect3DDevice7_GetTexture(ptr, i32, ptr) = x_d3ddev_GetTexture
int x_d3ddev_GetTexture(struct im_face *f, uint32_t stage, uint32_t *to) {
    struct im_device *d = im_this(f);
    *to = 0;
    if (stage >= 8 || !d->bound[stage]) return 0;
    bl_dd_hold(d->bound[stage]);
    *to = d->textures[stage];
    return 0;
}
// Versions 3 and 7 keep the sampler's settings with the stage. Their filters are
// numbered otherwise than those of version 9.
static int im_sampler_of(uint32_t what) {
    return what == 13 ? 1 : what == 14 ? 2 : what == 15 ? 4 : what >= 16 && what <= 21 ? (int)what - 11 : 0;
}
//= i32 IDirect3DDevice3_SetTextureStageState|IDirect3DDevice7_SetTextureStageState(ptr, i32, i32, i32) = x_d3ddev_SetStage
int x_d3ddev_SetStage(struct im_face *f, uint32_t stage, uint32_t what, uint32_t value) {
    struct im_device *d = im_this(f);
    struct device *c = d->core;
    if (stage >= 8) return 0x80070057;
    if (what == 12) return w_IDirect3DDevice9_SetSamplerState(c, stage, 1, value), w_IDirect3DDevice9_SetSamplerState(c, stage, 2, value);
    // A program that sets the stages itself has no use for the older way.
    if (what >= 1 && what <= 6) d->texture_blend = 0;
    int s = im_sampler_of(what);
    if (what == 16) value = value == 2 ? 2 : value == 5 ? 3 : 1;
    if (what == 18) value = value ? value - 1 : 0;
    return s ? w_IDirect3DDevice9_SetSamplerState(c, stage, s, value) : w_IDirect3DDevice9_SetTextureStageState(c, stage, what, value);
}
//= i32 IDirect3DDevice3_GetTextureStageState|IDirect3DDevice7_GetTextureStageState(ptr, i32, i32, ptr) = x_d3ddev_GetStage
int x_d3ddev_GetStage(struct im_face *f, uint32_t stage, uint32_t what, uint32_t *value) {
    struct device *c = ((struct im_device *)im_this(f))->core;
    if (stage >= 8) return 0x80070057;
    int s = what == 12 ? 1 : im_sampler_of(what);
    int r = s ? w_IDirect3DDevice9_GetSamplerState(c, stage, s, value) : w_IDirect3DDevice9_GetTextureStageState(c, stage, what, value);
    if (what == 16) *value = *value == 3 ? 5 : *value;
    if (what == 18) *value += 1;
    return r;
}

// ---- Version 7 ------------------------------------------------------------------

//= i32 IDirect3DDevice7_Clear(ptr, i32, ptr, i32, i32, float, i32)
int x_IDirect3DDevice7_Clear(struct im_face *f, uint32_t count, const rect *rects, uint32_t flags, uint32_t color, float z, uint32_t stencil) {
    struct im_device *d = im_this(f);
    if (!im_ready(d)) return 0;
    w_IDirect3DDevice9_Clear(d->core, count, rects, flags, color, z, stencil);
    if (flags & 1) im_drew(d);
    if (!d->scene) im_scene_end(d);
    return 0;
}
// D3DVIEWPORT7 is D3DVIEWPORT9.
//= i32 IDirect3DDevice7_SetViewport(ptr, ptr)
int x_IDirect3DDevice7_SetViewport(struct im_face *f, const void *v) {
    return w_IDirect3DDevice9_SetViewport(((struct im_device *)im_this(f))->core, v);
}
//= i32 IDirect3DDevice7_GetViewport(ptr, ptr)
int x_IDirect3DDevice7_GetViewport(struct im_face *f, void *v) {
    return w_IDirect3DDevice9_GetViewport(((struct im_device *)im_this(f))->core, v);
}
//= i32 IDirect3DDevice7_SetMaterial(ptr, ptr)
int x_IDirect3DDevice7_SetMaterial(struct im_face *f, const float *m) {
    return w_IDirect3DDevice9_SetMaterial(((struct im_device *)im_this(f))->core, m);
}
//= i32 IDirect3DDevice7_GetMaterial(ptr, ptr)
int x_IDirect3DDevice7_GetMaterial(struct im_face *f, float *m) {
    return w_IDirect3DDevice9_GetMaterial(((struct im_device *)im_this(f))->core, m);
}
//= i32 IDirect3DDevice7_SetLight(ptr, i32, ptr)
int x_IDirect3DDevice7_SetLight(struct im_face *f, uint32_t n, const struct light *light) {
    return w_IDirect3DDevice9_SetLight(((struct im_device *)im_this(f))->core, n, light);
}
//= i32 IDirect3DDevice7_GetLight(ptr, i32, ptr)
int x_IDirect3DDevice7_GetLight(struct im_face *f, uint32_t n, struct light *light) {
    return w_IDirect3DDevice9_GetLight(((struct im_device *)im_this(f))->core, n, light);
}
//= i32 IDirect3DDevice7_LightEnable(ptr, i32, i32)
int x_IDirect3DDevice7_LightEnable(struct im_face *f, uint32_t n, int on) {
    return w_IDirect3DDevice9_LightEnable(((struct im_device *)im_this(f))->core, n, on);
}
//= i32 IDirect3DDevice7_GetLightEnable(ptr, i32, ptr)
int x_IDirect3DDevice7_GetLightEnable(struct im_face *f, uint32_t n, int *on) {
    return w_IDirect3DDevice9_GetLightEnable(((struct im_device *)im_this(f))->core, n, on);
}
//= i32 IDirect3DDevice7_SetClipPlane(ptr, i32, ptr)
int x_IDirect3DDevice7_SetClipPlane(struct im_face *f, uint32_t n, const float *plane) {
    return w_IDirect3DDevice9_SetClipPlane(((struct im_device *)im_this(f))->core, n, plane);
}
//= i32 IDirect3DDevice7_GetClipPlane(ptr, i32, ptr)
int x_IDirect3DDevice7_GetClipPlane(struct im_face *f, uint32_t n, float *plane) {
    return w_IDirect3DDevice9_GetClipPlane(((struct im_device *)im_this(f))->core, n, plane);
}
// State blocks have numbers for the program.
static uint32_t im_keep(struct im_device *d, struct stateblock *b) {
    for (int i = 0; b && i < 32; i++)
        if (!d->handles[i]) {
            d->handles[i] = bl_guest(b);
            return i + 1;
        }
    return 0;
}
static struct stateblock *im_kept(struct im_device *d, uint32_t h) { return h && h <= 32 && d->handles[h - 1] ? H(d->handles[h - 1]) : NULL; }
//= i32 IDirect3DDevice7_BeginStateBlock(ptr)
int x_IDirect3DDevice7_BeginStateBlock(struct im_face *f) {
    return w_IDirect3DDevice9_BeginStateBlock(((struct im_device *)im_this(f))->core);
}
//= i32 IDirect3DDevice7_EndStateBlock(ptr, ptr)
int x_IDirect3DDevice7_EndStateBlock(struct im_face *f, uint32_t *to) {
    struct im_device *d = im_this(f);
    struct stateblock *b = NULL;
    int r = w_IDirect3DDevice9_EndStateBlock(d->core, &b);
    *to = r ? 0 : im_keep(d, b);
    return r;
}
//= i32 IDirect3DDevice7_CreateStateBlock(ptr, i32, ptr)
int x_IDirect3DDevice7_CreateStateBlock(struct im_face *f, uint32_t type, uint32_t *to) {
    struct im_device *d = im_this(f);
    struct stateblock *b = NULL;
    int r = w_IDirect3DDevice9_CreateStateBlock(d->core, type, &b);
    *to = r ? 0 : im_keep(d, b);
    return r;
}
//= i32 IDirect3DDevice7_ApplyStateBlock(ptr, i32)
int x_IDirect3DDevice7_ApplyStateBlock(struct im_face *f, uint32_t h) {
    struct stateblock *b = im_kept(im_this(f), h);
    return b ? w_IDirect3DStateBlock9_Apply(b) : 0x80070057;
}
//= i32 IDirect3DDevice7_CaptureStateBlock(ptr, i32)
int x_IDirect3DDevice7_CaptureStateBlock(struct im_face *f, uint32_t h) {
    struct stateblock *b = im_kept(im_this(f), h);
    return b ? w_IDirect3DStateBlock9_Capture(b) : 0x80070057;
}
//= i32 IDirect3DDevice7_DeleteStateBlock(ptr, i32)
int x_IDirect3DDevice7_DeleteStateBlock(struct im_face *f, uint32_t h) {
    struct im_device *d = im_this(f);
    struct stateblock *b = im_kept(d, h);
    if (!b) return 0x80070057;
    w_d3d9_Release(&b->o);
    d->handles[h - 1] = 0;
    return 0;
}
// Copy a texture, with its smaller ones, into another.
static void im_copy_texture(void *to, const point *at, void *from, const rect *part) {
    point where = at ? *at : (point){0, 0};
    for (int level = 0; to && from && level < 16; level++) {
        struct dd_image d, s;
        bl_d3d_sync(from, 0), bl_d3d_sync(to, 1);
        bl_dd_image(to, &d), bl_dd_image(from, &s);
        rect r = part ? *part : (rect){0, 0, s.width, s.height};
        bool dxt = s.flags & 4;
        if (dxt && s.fourcc == d.fourcc && s.width == d.width && s.height == d.height) {
            memcpy(d.bytes, s.bytes, (size_t)rows_of(s.fourcc, s.height) * pitch_of(s.fourcc, s.width));
        } else if (!dxt && s.bits >= 8 && s.bits == d.bits) {
            int bytes = (s.bits + 7) / 8;
            for (int y = 0; y < r.bottom - r.top; y++) {
                int sy = r.top + y, dy = where.y + y, width = r.right - r.left;
                if (sy < 0 || sy >= (int)s.height || dy < 0 || dy >= (int)d.height) continue;
                if (where.x + width > (int)d.width) width = d.width - where.x;
                if (r.left + width > (int)s.width) width = s.width - r.left;
                if (width > 0) memcpy(d.bytes + dy * d.pitch + where.x * bytes, s.bytes + sy * s.pitch + r.left * bytes, (size_t)width * bytes);
            }
        }
        bl_dd_wrote(to);
        to = bl_dd_attached(to, 0x400000), from = bl_dd_attached(from, 0x400000);
        where.x /= 2, where.y /= 2;
        if (part) part = NULL;
    }
}
//= i32 IDirect3DDevice7_Load(ptr, i32, ptr, i32, ptr, i32)
int x_IDirect3DDevice7_Load(struct im_face *f, uint32_t to, const point *at, uint32_t from, const rect *part, uint32_t flags) {
    im_copy_texture(bl_dd_surface(to), at, bl_dd_surface(from), part);
    return 0;
}
//= i32 IDirect3DDevice7_GetInfo(ptr, i32, ptr, i32)
int x_IDirect3DDevice7_GetInfo(void *f, uint32_t what, void *to, uint32_t size) { return 1; }

// ---- Textures of versions 1 to 3 ------------------------------------------------

//= i32 IDirect3DTexture_QueryInterface|IDirect3DTexture2_QueryInterface(ptr, ptr, ptr) = x_d3dtex_QueryInterface
int x_d3dtex_QueryInterface(struct im_face *f, const uint32_t *iid, uint32_t *to) {
    void *surface = im_this(f);
    int r = bl_d3d_query(surface, 1, iid, to);
    return r == 1 ? bl_dd_query(surface, iid, to) : r;
}
//= i32 IDirect3DTexture_AddRef|IDirect3DTexture2_AddRef(ptr) = x_d3dtex_AddRef
int x_d3dtex_AddRef(struct im_face *f) {
    bl_dd_hold(im_this(f));
    return 2;
}
//= i32 IDirect3DTexture_Release|IDirect3DTexture2_Release(ptr) = x_d3dtex_Release
int x_d3dtex_Release(struct im_face *f) {
    bl_dd_release(im_this(f));
    return 0;
}
//= i32 IDirect3DTexture_Initialize(ptr, ptr, ptr) = x_d3dim_nothing2
//= i32 IDirect3DTexture_Unload(ptr) = x_d3dim_nothing
//= i32 IDirect3DTexture_PaletteChanged|IDirect3DTexture2_PaletteChanged(ptr, i32, i32) = x_d3dtex_Changed
int x_d3dtex_Changed(void *f, uint32_t from, uint32_t count) { return 0; }
//= i32 IDirect3DTexture_GetHandle|IDirect3DTexture2_GetHandle(ptr, ptr, ptr) = x_d3dtex_GetHandle
int x_d3dtex_GetHandle(struct im_face *f, void *device, uint32_t *to) {
    struct im_surface *m = im_of(im_this(f));
    if (!m->handle) m->handle = im_handle(im_this(f));
    *to = m->handle;
    return 0;
}
//= i32 IDirect3DTexture_Load|IDirect3DTexture2_Load(ptr, ptr) = x_d3dtex_Load
int x_d3dtex_Load(struct im_face *f, struct im_face *from) {
    void *to = im_this(f), *source = im_this(from);
    im_copy_texture(to, NULL, source, NULL);
    return 0;
}

// ---- Materials and lights -------------------------------------------------------

// D3DMATERIAL: size, four colors, power, a texture and a ramp.
//= i32 IDirect3DMaterial_Initialize(ptr, ptr) = x_d3dim_nothing1
//= i32 IDirect3DMaterial_Reserve|IDirect3DMaterial_Unreserve(ptr) = x_d3dim_nothing
//= i32 IDirect3DMaterial_SetMaterial|IDirect3DMaterial2_SetMaterial|IDirect3DMaterial3_SetMaterial(ptr, ptr) = x_d3dmat_Set
int x_d3dmat_Set(struct im_face *f, const uint32_t *from) {
    struct im_material *m = im_this(f);
    memcpy(m->m, from + 1, 68);
    m->texture = from[0] >= 76 ? from[18] : 0;
    for (struct im_device *d = im_devices; d; d = d->next)
        if (m->handle && d->material == m->handle) im_apply_material(d, m->handle);
    return 0;
}
//= i32 IDirect3DMaterial_GetMaterial|IDirect3DMaterial2_GetMaterial|IDirect3DMaterial3_GetMaterial(ptr, ptr) = x_d3dmat_Get
int x_d3dmat_Get(struct im_face *f, uint32_t *to) {
    struct im_material *m = im_this(f);
    memcpy(to + 1, m->m, 68);
    if (to[0] >= 76) to[18] = m->texture;
    return 0;
}
//= i32 IDirect3DMaterial_GetHandle|IDirect3DMaterial2_GetHandle|IDirect3DMaterial3_GetHandle(ptr, ptr, ptr) = x_d3dmat_Handle
int x_d3dmat_Handle(struct im_face *f, void *device, uint32_t *to) {
    struct im_material *m = im_this(f);
    if (!m->handle) m->handle = im_handle(m);
    *to = m->handle;
    return 0;
}
// D3DLIGHT: size, type, color, position, direction, range, falloff, three of
// attenuation, theta, phi; D3DLIGHT2 adds flags.
//= i32 IDirect3DLight_Initialize(ptr, ptr) = x_d3dim_nothing1
//= i32 IDirect3DLight_SetLight(ptr, ptr)
int x_IDirect3DLight_SetLight(struct im_face *f, const uint32_t *from) {
    struct im_light *l = im_this(f);
    const float *v = (const float *)from;
    memset(&l->light, 0, sizeof l->light);
    l->light.type = from[1] == 4 ? 3 : from[1];   // parallel points are directional
    memcpy(l->light.diffuse, v + 2, 16);
    memcpy(l->light.specular, v + 2, 16);
    memcpy(l->light.position, v + 6, 12);
    memcpy(l->light.direction, v + 9, 12);
    l->light.range = v[12], l->light.falloff = v[13];
    memcpy(l->light.attenuation, v + 14, 12);
    l->light.theta = v[17], l->light.phi = v[18];
    l->flags = from[0] >= 80 ? from[19] : 1;
    l->set = true;
    return 0;
}
//= i32 IDirect3DLight_GetLight(ptr, ptr)
int x_IDirect3DLight_GetLight(struct im_face *f, uint32_t *to) {
    struct im_light *l = im_this(f);
    float *v = (float *)to;
    to[1] = l->light.type;
    memcpy(v + 2, l->light.diffuse, 16);
    memcpy(v + 6, l->light.position, 12);
    memcpy(v + 9, l->light.direction, 12);
    v[12] = l->light.range, v[13] = l->light.falloff;
    memcpy(v + 14, l->light.attenuation, 12);
    v[17] = l->light.theta, v[18] = l->light.phi;
    if (to[0] >= 80) to[19] = l->flags;
    return 0;
}

// ---- Viewports ------------------------------------------------------------------

// Put a viewport and its lights into force.
static void im_apply_viewport(struct im_device *d, struct im_viewport *v) {
    struct device *c = d->core;
    float minz, maxz;
    memcpy(&minz, &v->data[9], 4), memcpy(&maxz, &v->data[10], 4);
    if (!(maxz > minz)) minz = 0, maxz = 1;
    uint32_t x = v->data[1], y = v->data[2], w = v->data[3], h = v->data[4];
    if (w && h) c->s.viewport = (__typeof__(c->s.viewport)){x, y, w, h, minz, maxz};
    for (int i = 0; i < 8; i++) {
        struct im_light *l = im_behind(v->lights[i]);
        if (l && l->set) c->s.lights[i] = l->light;
        c->s.lit[i] = l && l->set && l->flags & 1;
    }
}
static struct im_viewport *im_current(struct im_device *d) { return im_behind(d->viewport); }
static void im_refresh(struct im_viewport *v) {
    if (v->device && im_current(v->device) == v) im_apply_viewport(v->device, v);
}
//= i32 IDirect3DDevice_AddViewport|IDirect3DDevice2_AddViewport|IDirect3DDevice3_AddViewport(ptr, i32) = x_d3ddev_AddViewport
int x_d3ddev_AddViewport(struct im_face *f, uint32_t viewport) {
    struct im_device *d = im_this(f);
    struct im_viewport *v = im_behind(viewport);
    if (!v) return 0x80070057;
    for (int i = 0; i < 8; i++)
        if (!d->viewports[i]) {
            d->viewports[i] = viewport, v->device = d, v->o.refs++;
            if (!d->viewport) d->viewport = viewport;
            return 0;
        }
    return 0x80004005;
}
//= i32 IDirect3DDevice_DeleteViewport|IDirect3DDevice2_DeleteViewport|IDirect3DDevice3_DeleteViewport(ptr, i32) = x_d3ddev_DeleteViewport
int x_d3ddev_DeleteViewport(struct im_face *f, uint32_t viewport) {
    struct im_device *d = im_this(f);
    for (int i = 0; i < 8; i++)
        if (d->viewports[i] == viewport) {
            struct im_viewport *v = im_behind(viewport);
            d->viewports[i] = 0, v->device = NULL;
            if (d->viewport == viewport) d->viewport = 0;
            x_d3dim_release(H(viewport));
            return 0;
        }
    return 0x80070057;
}
//= i32 IDirect3DDevice_NextViewport|IDirect3DDevice2_NextViewport|IDirect3DDevice3_NextViewport(ptr, i32, ptr, i32) = x_d3ddev_NextViewport
int x_d3ddev_NextViewport(struct im_face *f, uint32_t after, uint32_t *to, uint32_t flags) {
    struct im_device *d = im_this(f);
    int at = -1, last = -1;
    for (int i = 0; i < 8; i++)
        if (d->viewports[i]) {
            last = i;
            if (d->viewports[i] == after) at = i;
        }
    *to = 0;
    int i = flags == 2 ? -1 : at;   // the first, or the one after
    if (flags == 4) i = last - 1;
    while (++i < 8)
        if (d->viewports[i]) {
            *to = d->viewports[i];
            ((struct im_object *)im_behind(*to))->refs++;
            return 0;
        }
    return 0x80070057;
}
//= i32 IDirect3DDevice2_SetCurrentViewport|IDirect3DDevice3_SetCurrentViewport(ptr, i32) = x_d3ddev_SetViewport
int x_d3ddev_SetViewport(struct im_face *f, uint32_t viewport) {
    struct im_device *d = im_this(f);
    struct im_viewport *v = im_behind(viewport);
    if (!v) return 0x80070057;
    d->viewport = viewport, v->device = d;
    im_apply_viewport(d, v);
    return 0;
}
//= i32 IDirect3DDevice2_GetCurrentViewport|IDirect3DDevice3_GetCurrentViewport(ptr, ptr) = x_d3ddev_GetViewport
int x_d3ddev_GetViewport(struct im_face *f, uint32_t *to) {
    struct im_device *d = im_this(f);
    *to = d->viewport;
    if (!d->viewport) return 0x80070057;
    im_current(d)->o.refs++;
    return 0;
}
//= i32 IDirect3DViewport_Initialize|IDirect3DViewport2_Initialize|IDirect3DViewport3_Initialize(ptr, ptr) = x_d3dim_nothing1
// D3DVIEWPORT: size, x, y, width, height, two scales, two maxima, two depths.
//= i32 IDirect3DViewport_SetViewport|IDirect3DViewport2_SetViewport|IDirect3DViewport3_SetViewport(ptr, ptr) = x_d3dview_Set
int x_d3dview_Set(struct im_face *f, const uint32_t *from) {
    struct im_viewport *v = im_this(f);
    memcpy(v->data, from, 20);
    v->data[9] = from[9], v->data[10] = from[10];
    im_refresh(v);
    return 0;
}
//= i32 IDirect3DViewport_GetViewport|IDirect3DViewport2_GetViewport|IDirect3DViewport3_GetViewport(ptr, ptr) = x_d3dview_Get
int x_d3dview_Get(struct im_face *f, uint32_t *to) {
    struct im_viewport *v = im_this(f);
    float scale[4] = {v->data[3] / 2.0f, v->data[4] / 2.0f, 1, 1};
    memcpy(to + 1, v->data + 1, 16);
    memcpy(to + 5, scale, 16);
    to[9] = v->data[9], to[10] = v->data[10];
    return 0;
}
//= i32 IDirect3DViewport2_SetViewport2|IDirect3DViewport3_SetViewport2(ptr, ptr) = x_d3dview_Set2
int x_d3dview_Set2(struct im_face *f, const uint32_t *from) {
    struct im_viewport *v = im_this(f);
    memcpy(v->data, from, 44);
    im_refresh(v);
    return 0;
}
//= i32 IDirect3DViewport2_GetViewport2|IDirect3DViewport3_GetViewport2(ptr, ptr) = x_d3dview_Get2
int x_d3dview_Get2(struct im_face *f, uint32_t *to) {
    struct im_viewport *v = im_this(f);
    memcpy(to + 1, v->data + 1, 40);
    return 0;
}
// D3DTRANSFORMDATA: size, input and its stride, output and its stride.
//= i32 IDirect3DViewport_TransformVertices|IDirect3DViewport2_TransformVertices|IDirect3DViewport3_TransformVertices(ptr, i32, ptr, i32, ptr) = x_d3dview_Transform
int x_d3dview_Transform(struct im_face *f, uint32_t count, const uint32_t *data, uint32_t flags, uint32_t *offscreen) {
    struct im_viewport *v = im_this(f);
    if (!v->device || !data) return 0x80070057;
    im_apply_viewport(v->device, v);
    const uint8_t *in = H(data[1]);
    uint8_t *out = H(data[3]);
    for (uint32_t i = 0; i < count; i++) {
        float from[3], to[4];
        memcpy(from, in + i * data[2], 12);
        im_process(v->device->core, (uint8_t *)from, 2, 12, (uint8_t *)to, 4, 1, true, false);
        memcpy(out + i * data[4], to, 16);
    }
    if (offscreen) *offscreen = 0;
    return 0;
}
// D3DLIGHTDATA: size, elements and their stride, vertices with transformed
// positions and their stride. An element is a position and a normal of the
// model, and the vertex's two colors are written.
//= i32 IDirect3DViewport_LightElements|IDirect3DViewport2_LightElements|IDirect3DViewport3_LightElements(ptr, i32, ptr) = x_d3dview_LightElements
int x_d3dview_LightElements(struct im_face *f, uint32_t count, const uint32_t *data) {
    struct im_viewport *v = im_this(f);
    if (!v->device || !data || !data[1] || !data[3]) return 0x80070057;
    im_apply_viewport(v->device, v);
    struct device *c = v->device->core;
    const float *w = c->s.world.m;
    const uint8_t *in = H(data[1]);
    uint8_t *out = H(data[3]);
    for (uint32_t n = 0; n < count; n++, in += data[2], out += data[4]) {
        float p[6], there[3], facing[3];
        memcpy(p, in, sizeof p);
        for (int i = 0; i < 3; i++) {
            there[i] = p[0] * w[i] + p[1] * w[4 + i] + p[2] * w[8 + i] + w[12 + i];
            facing[i] = p[3] * w[i] + p[4] * w[4 + i] + p[5] * w[8 + i];
        }
        im_normalize(facing);
        uint32_t color[2];
        color[0] = im_lit(c, there, facing, &color[1]);
        memcpy(out + 16, color, 8);
    }
    return 0;
}
//= i32 IDirect3DViewport_SetBackground|IDirect3DViewport2_SetBackground|IDirect3DViewport3_SetBackground(ptr, i32) = x_d3dview_SetBackground
int x_d3dview_SetBackground(struct im_face *f, uint32_t material) {
    ((struct im_viewport *)im_this(f))->background = material;
    return 0;
}
//= i32 IDirect3DViewport_GetBackground|IDirect3DViewport2_GetBackground|IDirect3DViewport3_GetBackground(ptr, ptr, ptr) = x_d3dview_GetBackground
int x_d3dview_GetBackground(struct im_face *f, uint32_t *material, uint32_t *valid) {
    struct im_viewport *v = im_this(f);
    *material = v->background;
    if (valid) *valid = v->background != 0;
    return 0;
}
//= i32 IDirect3DViewport_SetBackgroundDepth|IDirect3DViewport2_SetBackgroundDepth|IDirect3DViewport3_SetBackgroundDepth|IDirect3DViewport3_SetBackgroundDepth2(ptr, ptr) = x_d3dim_nothing1
//= i32 IDirect3DViewport_GetBackgroundDepth|IDirect3DViewport2_GetBackgroundDepth|IDirect3DViewport3_GetBackgroundDepth|IDirect3DViewport3_GetBackgroundDepth2(ptr, ptr, ptr) = x_d3dview_GetDepth
int x_d3dview_GetDepth(void *f, uint32_t *surface, uint32_t *valid) {
    *surface = 0;
    if (valid) *valid = 0;
    return 0;
}
static int im_clear_view(struct im_viewport *v, uint32_t count, const rect *rects, uint32_t flags, uint32_t color, float z, uint32_t stencil) {
    struct im_device *d = v->device;
    if (!d) return 0x80070057;
    if (!im_ready(d)) return 0;
    struct device *c = d->core;
    __typeof__(c->s.viewport) was = c->s.viewport;
    uint32_t x = v->data[1], y = v->data[2], w = v->data[3], h = v->data[4];
    if (w && h) c->s.viewport = (__typeof__(was)){x, y, w, h, 0, 1};
    w_IDirect3DDevice9_Clear(c, count, rects, flags, color, z, stencil);
    c->s.viewport = was;
    if (flags & 1) im_drew(d);
    if (!d->scene) im_scene_end(d);
    return 0;
}
// The color of the background is that of its material.
//= i32 IDirect3DViewport_Clear|IDirect3DViewport2_Clear|IDirect3DViewport3_Clear(ptr, i32, ptr, i32) = x_d3dview_Clear
int x_d3dview_Clear(struct im_face *f, uint32_t count, const rect *rects, uint32_t flags) {
    struct im_viewport *v = im_this(f);
    struct im_material *m = im_handled(v->background);
    return im_clear_view(v, count, rects, flags, m ? im_argb(m->m) : 0xff000000, 1, 0);
}
//= i32 IDirect3DViewport3_Clear2(ptr, i32, ptr, i32, i32, float, i32)
int x_IDirect3DViewport3_Clear2(struct im_face *f, uint32_t count, const rect *rects, uint32_t flags, uint32_t color, float z, uint32_t stencil) {
    return im_clear_view(im_this(f), count, rects, flags, color, z, stencil);
}
//= i32 IDirect3DViewport_AddLight|IDirect3DViewport2_AddLight|IDirect3DViewport3_AddLight(ptr, i32) = x_d3dview_AddLight
int x_d3dview_AddLight(struct im_face *f, uint32_t light) {
    struct im_viewport *v = im_this(f);
    struct im_light *l = im_behind(light);
    for (int i = 0; l && i < 8; i++)
        if (!v->lights[i]) {
            v->lights[i] = light, l->o.refs++;
            im_refresh(v);
            return 0;
        }
    return 0x80070057;
}
//= i32 IDirect3DViewport_DeleteLight|IDirect3DViewport2_DeleteLight|IDirect3DViewport3_DeleteLight(ptr, i32) = x_d3dview_DeleteLight
int x_d3dview_DeleteLight(struct im_face *f, uint32_t light) {
    struct im_viewport *v = im_this(f);
    for (int i = 0; i < 8; i++)
        if (v->lights[i] == light) {
            v->lights[i] = 0;
            x_d3dim_release(H(light));
            im_refresh(v);
            return 0;
        }
    return 0x80070057;
}
//= i32 IDirect3DViewport_NextLight|IDirect3DViewport2_NextLight|IDirect3DViewport3_NextLight(ptr, i32, ptr, i32) = x_d3dview_NextLight
int x_d3dview_NextLight(struct im_face *f, uint32_t after, uint32_t *to, uint32_t flags) {
    struct im_viewport *v = im_this(f);
    int at = -1;
    for (int i = 0; i < 8; i++)
        if (v->lights[i] == after) at = i;
    *to = 0;
    for (int i = flags == 2 ? 0 : at + 1; i < 8; i++)
        if (v->lights[i]) {
            *to = v->lights[i];
            ((struct im_object *)im_behind(*to))->refs++;
            return 0;
        }
    return 0x80070057;
}

// ---- Execute buffers and matrices (version 1) -----------------------------------

// D3DEXECUTEBUFFERDESC: size, flags, capabilities, length, address.
//= i32 IDirect3DDevice_CreateExecuteBuffer(ptr, ptr, ptr, ptr)
int x_IDirect3DDevice_CreateExecuteBuffer(struct im_face *f, const uint32_t *desc, uint32_t *to, void *outer) {
    struct im_execute *e = im_new(sizeof *e, IM_EXECUTE);
    e->size = desc[3];
    e->bytes = bl_guest(guest_calloc(e->size ?: 1, 1));
    *to = im_face(&e->o.faces[0], e, "IDirect3DExecuteBuffer", METHODS_EXECUTE);
    return 0;
}
//= i32 IDirect3DExecuteBuffer_Initialize(ptr, ptr, ptr) = x_d3dim_nothing2
//= i32 IDirect3DExecuteBuffer_Unlock(ptr) = x_d3dim_nothing
//= i32 IDirect3DExecuteBuffer_Lock(ptr, ptr)
int x_IDirect3DExecuteBuffer_Lock(struct im_face *f, uint32_t *desc) {
    struct im_execute *e = im_this(f);
    desc[1] = 1 | 2 | 4, desc[2] = 0, desc[3] = e->size, desc[4] = e->bytes;
    return 0;
}
// D3DEXECUTEDATA: size, vertex offset and count, instruction offset and length,
// offset of what is transformed, and a status.
//= i32 IDirect3DExecuteBuffer_SetExecuteData(ptr, ptr)
int x_IDirect3DExecuteBuffer_SetExecuteData(struct im_face *f, const uint32_t *data) {
    memcpy(((struct im_execute *)im_this(f))->data, data, 48);
    return 0;
}
//= i32 IDirect3DExecuteBuffer_GetExecuteData(ptr, ptr)
int x_IDirect3DExecuteBuffer_GetExecuteData(struct im_face *f, uint32_t *to) {
    memcpy(to, ((struct im_execute *)im_this(f))->data, 48);
    return 0;
}
// Goes through the instructions, and tells of the first that is none or that
// reaches past the end.
//= i32 IDirect3DExecuteBuffer_Validate(ptr, ptr, i32, i32, i32)
int x_IDirect3DExecuteBuffer_Validate(struct im_face *f, uint32_t *offset, uint32_t callback, uint32_t context, uint32_t flags) {
    struct im_execute *e = im_this(f);
    static const uint8_t sizes[15] = {0, 4, 4, 8, 8, 12, 8, 8, 8, 16, 8, 0, 16, 4, 24};
    uint32_t at = e->data[3], end = at + e->data[4], bad = 0xffffffff;
    if (end > e->size || end < at) bad = at;
    const uint8_t *base = H(e->bytes);
    while (bad == 0xffffffff && at + 4 <= end) {
        uint8_t op = base[at], size = base[at + 1];
        uint16_t count = base[at + 2] | base[at + 3] << 8;
        if (op == 11) break;   // the end
        if (!op || op > 14 || size != sizes[op] || at + 4 + (uint32_t)size * count > end) bad = at;
        else at += 4 + (uint32_t)size * count;
    }
    if (bad == 0xffffffff) return 0;
    if (offset) *offset = bad;
    if (callback) bl_callback(bl_cpu, callback, context, bad, 0, 0);
    return 0x80004005;
}
//= i32 IDirect3DExecuteBuffer_Optimize(ptr, i32)
int x_IDirect3DExecuteBuffer_Optimize(void *f, uint32_t a) { return 0; }

static matrix im_matrices[256];
static bool im_matrix_used[256];
//= i32 IDirect3DDevice_CreateMatrix(ptr, ptr)
int x_IDirect3DDevice_CreateMatrix(void *f, uint32_t *to) {
    for (int i = 1; i < 256; i++)
        if (!im_matrix_used[i]) {
            im_matrix_used[i] = true, identity(&im_matrices[i]);
            *to = i;
            return 0;
        }
    *to = 0;
    return 0x8007000e;
}
//= i32 IDirect3DDevice_SetMatrix(ptr, i32, ptr)
int x_IDirect3DDevice_SetMatrix(void *f, uint32_t h, const matrix *m) {
    if (h >= 256 || !im_matrix_used[h]) return 0x80070057;
    im_matrices[h] = *m;
    return 0;
}
//= i32 IDirect3DDevice_GetMatrix(ptr, i32, ptr)
int x_IDirect3DDevice_GetMatrix(void *f, uint32_t h, matrix *m) {
    if (h >= 256 || !im_matrix_used[h]) return 0x80070057;
    *m = im_matrices[h];
    return 0;
}
//= i32 IDirect3DDevice_DeleteMatrix(ptr, i32)
int x_IDirect3DDevice_DeleteMatrix(void *f, uint32_t h) {
    if (h >= 256 || !im_matrix_used[h]) return 0x80070057;
    im_matrix_used[h] = false;
    return 0;
}
//= i32 IDirect3DDevice_SwapTextureHandles|IDirect3DDevice2_SwapTextureHandles(ptr, ptr, ptr) = x_d3ddev_Swap
int x_d3ddev_Swap(void *f, struct im_face *a, struct im_face *b) {
    struct im_surface *one = im_of(im_this(a)), *two = im_of(im_this(b));
    uint32_t h = one->handle;
    one->handle = two->handle, two->handle = h;
    if (one->handle) im_handles[one->handle] = im_this(a);
    if (two->handle) im_handles[two->handle] = im_this(b);
    return 0;
}
// Picking runs an execute buffer, and instead of drawing notes the triangles
// that cover a point: D3DPICKRECORD, with where in the instructions it is and
// how deep.
static struct pick_record { uint8_t op, pad; uint16_t unused; uint32_t offset; float z; } im_picked[256];
static uint32_t im_picks;
static bool im_picking;
static int im_pick_x, im_pick_y;
static void im_pick_triangle(const uint8_t *vertices, const uint16_t *corner, uint32_t offset) {
    float p[3][3], weight[3];
    for (int i = 0; i < 3; i++) memcpy(p[i], vertices + (size_t)corner[i] * 32, 12);
    float x = im_pick_x + 0.5f, y = im_pick_y + 0.5f;
    float area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
    if (area == 0) return;
    for (int i = 0; i < 3; i++) {
        const float *a = p[(i + 1) % 3], *b = p[(i + 2) % 3];
        weight[i] = ((a[0] - x) * (b[1] - y) - (b[0] - x) * (a[1] - y)) / area;
        if (weight[i] < 0) return;
    }
    if (im_picks < 256)
        im_picked[im_picks++] = (struct pick_record){3, 0, 0, offset, weight[0] * p[0][2] + weight[1] * p[1][2] + weight[2] * p[2][2]};
}
extern int x_IDirect3DDevice_Execute(struct im_face *f, uint32_t buffer, uint32_t viewport, uint32_t flags);
//= i32 IDirect3DDevice_Pick(ptr, i32, i32, i32, ptr) = x_d3ddev_Pick
int x_d3ddev_Pick(struct im_face *f, uint32_t buffer, uint32_t viewport, uint32_t flags, const int *area) {
    if (!area) return 0x80070057;
    im_picking = true, im_picks = 0, im_pick_x = area[0], im_pick_y = area[1];
    int result = x_IDirect3DDevice_Execute(f, buffer, viewport, flags);
    im_picking = false;
    return result;
}
//= i32 IDirect3DDevice_GetPickRecords(ptr, ptr, ptr)
int x_IDirect3DDevice_GetPickRecords(void *f, uint32_t *count, struct pick_record *to) {
    if (to) memcpy(to, im_picked, im_picks * sizeof *to);
    *count = im_picks;
    return 0;
}

// The instructions of an execute buffer. Each begins with an operation, the
// size of one of its items, and their number.
//= i32 IDirect3DDevice_Execute(ptr, i32, i32, i32)
int x_IDirect3DDevice_Execute(struct im_face *f, uint32_t buffer, uint32_t viewport, uint32_t flags) {
    struct im_device *d = im_this(f);
    struct im_execute *e = im_behind(buffer);
    struct im_viewport *v = im_behind(viewport);
    if (!e) return 0x80070057;
    d->version = 1;
    if (v) d->viewport = viewport, v->device = d, im_apply_viewport(d, v);
    struct device *c = d->core;
    const uint8_t *base = H(e->bytes);
    uint32_t vertices = e->data[1], count = e->data[2], at = e->data[3], length = e->data[4];
    if (at + length > e->size || vertices + count * 32 > e->size) return 0x80070057;
    // The vertices as they are drawn: transformed, 32 bytes each.
    uint32_t room = count ?: 1;
    free(e->made);
    e->made = calloc(room, 32), e->count = room;
    memcpy(e->made, base + vertices, (size_t)count * 32);
    uint16_t *list = NULL;
    uint32_t used = 0, size = 0;
    const uint8_t *p = base + at, *end = p + length;
    for (int steps = 0; p + 4 <= end && steps < 100000; steps++) {
        uint32_t op = p[0], each = p[1], n = p[2] | p[3] << 8;
        const uint8_t *item = p + 4;
        if (op == 11) break;   // exit
        p = item + (size_t)each * n;
        if (p > end) break;
        if (op == 3 || op == 2 || op == 1) {
            used = 0;
            for (uint32_t i = 0; i < n; i++, item += each) {
                if (size < used + 512) size = used + 1024, list = realloc(list, size * 2);
                if (op == 3) memcpy(list + used, item, 6), used += 3;
                else if (op == 2) memcpy(list + used, item, 4), used += 2;
                else {   // a run of points: how many and from which
                    uint16_t run[2];
                    memcpy(run, item, 4);
                    for (uint32_t k = 0; k < run[0] && used < size; k++) list[used++] = run[1] + k;
                }
            }
            bool in_range = true;
            for (uint32_t i = 0; i < used; i++) in_range &= list[i] < room;
            if (im_picking) {
                // The offset is that of the triangle from the first instruction.
                for (uint32_t i = 0; op == 3 && in_range && i + 2 < used; i += 3)
                    im_pick_triangle(e->made, list + i, (uint32_t)(p - (size_t)each * n - (base + at)) + i / 3 * each);
                continue;
            }
            if (used && in_range) im_draw(d, op == 3 ? 4 : op == 2 ? 2 : 1, 0x1c4, e->made, room, list, used);
            continue;
        }
        for (uint32_t i = 0; i < n; i++, item += each) {
            uint32_t a[4] = {0};
            memcpy(a, item, each < 16 ? each : 16);
            if (op == 4) {            // load a matrix into another
                if (a[0] < 256 && a[1] < 256) im_matrices[a[0]] = im_matrices[a[1]];
            } else if (op == 5) {     // multiply two into a third
                if (a[0] < 256 && a[1] < 256 && a[2] < 256) im_matrices[a[0]] = times(&im_matrices[a[1]], &im_matrices[a[2]]);
            } else if (op == 6) {     // which matrix a transform is
                if (a[1] < 256) w_IDirect3DDevice9_SetTransform(c, im_transform(a[0]), &im_matrices[a[1]]);
            } else if (op == 7) {
                im_light_state(d, a[0], a[1]);
            } else if (op == 8) {
                im_render_state(d, a[0], a[1]);
            } else if (op == 9) {     // process vertices: how, from, to, how many
                uint16_t start = item[4] | item[5] << 8, to = item[6] | item[7] << 8;
                uint32_t many;
                memcpy(&many, item + 8, 4);
                if (start + many > count || to + many > room) continue;
                uint32_t how = a[0] & 7;   // 0 light and transform, 1 transform, 2 copy
                const uint8_t *from = base + vertices + (size_t)start * 32;
                uint8_t *out = e->made + (size_t)to * 32;
                if (how == 2) memcpy(out, from, (size_t)many * 32);
                else im_process(c, from, how == 0 ? 0x112 : 0x1e2, 32, out, 0x1c4, many, true, how == 0);
            } else if (op == 10) {    // load a texture by handle
                void *to = im_handled(a[0]), *from = im_handled(a[1]);
                if (to && from) im_copy_texture(to, NULL, from, NULL);
            } else if (op == 12) {    // branch: mask, value, negate, offset
                uint32_t status = e->data[11];
                bool take = ((status & a[0]) == a[1]) != (a[2] != 0);
                if (take) {
                    if (!a[3]) { p = end; break; }
                    p = item - 4 + a[3];
                    break;
                }
            }
        }
    }
    free(list);
    return 0;
}
