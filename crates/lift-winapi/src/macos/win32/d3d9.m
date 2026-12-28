// Direct3D 9 for 32-bit programs: the functions of d3d9.m, which the family
// shares, and here those that give or take pointers.

// D3DPRESENT_PARAMETERS, in which the window is 4 bytes.
static struct present present_of9(const uint32_t *p) {
    return (struct present){p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7], p[8], p[9], p[10], p[11], p[12], p[13]};
}
// What the call fills in.
static void present_back(uint32_t *p, const struct present *d) { p[0] = d->width, p[1] = d->height, p[2] = d->format, p[3] = d->count; }

// Operation 2 reads and 3 writes the x87 control word (see lift-x86).
extern uint64_t x86_state(void *cpu, uint32_t operation, uint64_t a, uint64_t b);

//= i32 IDirect3D9_QueryInterface|IDirect3DDevice9_QueryInterface|IDirect3DVertexBuffer9_QueryInterface|IDirect3DIndexBuffer9_QueryInterface|IDirect3DTexture9_QueryInterface|IDirect3DSurface9_QueryInterface|IDirect3DVertexDeclaration9_QueryInterface|IDirect3DVertexShader9_QueryInterface|IDirect3DPixelShader9_QueryInterface|IDirect3DCubeTexture9_QueryInterface|IDirect3DVolumeTexture9_QueryInterface|IDirect3DStateBlock9_QueryInterface|IDirect3DQuery9_QueryInterface|IDirect3DSwapChain9_QueryInterface(ptr, ptr, ptr) = x_d3d9_QueryInterface
int x_d3d9_QueryInterface(struct object *o, const void *iid, uint32_t *to) {
    struct object *p = NULL;
    int r = w_d3d9_QueryInterface(o, iid, &p);
    *to = bl_guest(p);
    return r;
}

//= i32 Direct3DCreate9(i32)
uint32_t x_Direct3DCreate9(uint32_t version) {
    nine = true;
    return bl_guest(w_Direct3DCreate9(version));
}

//= i32 IDirect3D9_GetAdapterMonitor(ptr, i32)
int x_IDirect3D9_GetAdapterMonitor(struct object *f, uint32_t a) {
    return w_IDirect3D9_GetAdapterMonitor(f, a);
}

//= i32 IDirect3D9_CreateDevice(ptr, i32, i32, i64, i32, ptr, ptr)
int x_IDirect3D9_CreateDevice(struct object *f, uint32_t adapter, uint32_t type, handle focus, uint32_t flags, uint32_t *p, uint32_t *to) {
    struct present wide = present_of9(p);
    struct device *d = NULL;
    int r = w_IDirect3D9_CreateDevice(f, adapter, type, focus, flags, &wide, &d);
    *to = bl_guest(d);
    if (r) return r;
    // Direct3D leaves the x87 rounding to single precision, unless asked not
    // to (D3DCREATE_FPU_PRESERVE). Programs compute with that.
    if (!(flags & 2)) {
        uint64_t control = x86_state(bl_cpu, 2, 0, 0);
        x86_state(bl_cpu, 3, control & ~0x300u, 0);
    }
    present_back(p, &d->present);
    fill_screen(d, &wide);
    return 0;
}

//= i32 IDirect3DDevice9_Reset(ptr, ptr)
int x_IDirect3DDevice9_Reset(struct device *d, uint32_t *p) {
    struct present wide = present_of9(p);
    int r = w_IDirect3DDevice9_Reset(d, &wide);
    present_back(p, &d->present);
    fill_screen(d, &wide);
    return r;
}

//= i32 IDirect3DDevice9_GetDirect3D(ptr, ptr)
int x_IDirect3DDevice9_GetDirect3D(struct device *d, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_GetDirect3D(d, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_GetCreationParameters(ptr, ptr)
int x_IDirect3DDevice9_GetCreationParameters(struct device *d, uint32_t *to) {
    to[0] = 0, to[1] = 1, to[2] = d->window, to[3] = 0x40;
    return 0;
}

//= i32 IDirect3DDevice9_GetBackBuffer(ptr, i32, i32, i32, ptr)
int x_IDirect3DDevice9_GetBackBuffer(struct device *d, uint32_t chain, uint32_t n, uint32_t type, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_GetBackBuffer(d, chain, n, type, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_GetSwapChain(ptr, i32, ptr)
int x_IDirect3DDevice9_GetSwapChain(struct device *d, uint32_t n, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_GetSwapChain(d, n, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_CreateAdditionalSwapChain(ptr, ptr, ptr)
int x_IDirect3DDevice9_CreateAdditionalSwapChain(struct device *d, uint32_t *present, uint32_t *to) {
    struct present wide = present_of9(present);
    void *p = NULL;
    int r = w_IDirect3DDevice9_CreateAdditionalSwapChain(d, &wide, (void *)&p);
    if (to) *to = bl_guest(p);
    if (!r) present_back(present, &wide);
    return r;
}

//= i32 IDirect3DDevice9_CreateTexture(ptr, i32, i32, i32, i32, i32, i32, ptr, ptr)
int x_IDirect3DDevice9_CreateTexture(struct device *d, uint32_t width, uint32_t height, uint32_t levels, uint32_t usage, uint32_t format, uint32_t pool, uint32_t *to, void *share) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_CreateTexture(d, width, height, levels, usage, format, pool, (void *)&p, share);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_CreateVolumeTexture(ptr, i32, i32, i32, i32, i32, i32, i32, ptr, ptr)
int x_IDirect3DDevice9_CreateVolumeTexture(struct device *d, uint32_t width, uint32_t height, uint32_t depth, uint32_t levels, uint32_t usage, uint32_t format, uint32_t pool, uint32_t *to, void *share) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_CreateVolumeTexture(d, width, height, depth, levels, usage, format, pool, (void *)&p, share);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_CreateCubeTexture(ptr, i32, i32, i32, i32, i32, ptr, ptr)
int x_IDirect3DDevice9_CreateCubeTexture(struct device *d, uint32_t edge, uint32_t levels, uint32_t usage, uint32_t format, uint32_t pool, uint32_t *to, void *share) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_CreateCubeTexture(d, edge, levels, usage, format, pool, (void *)&p, share);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_CreateVertexBuffer(ptr, i32, i32, i32, i32, ptr, ptr)
int x_IDirect3DDevice9_CreateVertexBuffer(struct device *d, uint32_t length, uint32_t usage, uint32_t fvf, uint32_t pool, uint32_t *to, void *share) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_CreateVertexBuffer(d, length, usage, fvf, pool, (void *)&p, share);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_CreateIndexBuffer(ptr, i32, i32, i32, i32, ptr, ptr)
int x_IDirect3DDevice9_CreateIndexBuffer(struct device *d, uint32_t length, uint32_t usage, uint32_t format, uint32_t pool, uint32_t *to, void *share) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_CreateIndexBuffer(d, length, usage, format, pool, (void *)&p, share);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_CreateRenderTarget(ptr, i32, i32, i32, i32, i32, i32, ptr, ptr)
int x_IDirect3DDevice9_CreateRenderTarget(struct device *d, uint32_t width, uint32_t height, uint32_t format, uint32_t samples, uint32_t quality, int lockable, uint32_t *to, void *share) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_CreateRenderTarget(d, width, height, format, samples, quality, lockable, (void *)&p, share);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_CreateDepthStencilSurface(ptr, i32, i32, i32, i32, i32, i32, ptr, ptr)
int x_IDirect3DDevice9_CreateDepthStencilSurface(struct device *d, uint32_t width, uint32_t height, uint32_t format, uint32_t samples, uint32_t quality, int discard, uint32_t *to, void *share) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_CreateDepthStencilSurface(d, width, height, format, samples, quality, discard, (void *)&p, share);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_CreateOffscreenPlainSurface(ptr, i32, i32, i32, i32, ptr, ptr)
int x_IDirect3DDevice9_CreateOffscreenPlainSurface(struct device *d, uint32_t width, uint32_t height, uint32_t format, uint32_t pool, uint32_t *to, void *share) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_CreateOffscreenPlainSurface(d, width, height, format, pool, (void *)&p, share);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_GetRenderTarget(ptr, i32, ptr)
int x_IDirect3DDevice9_GetRenderTarget(struct device *d, uint32_t n, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_GetRenderTarget(d, n, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_GetDepthStencilSurface(ptr, ptr)
int x_IDirect3DDevice9_GetDepthStencilSurface(struct device *d, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_GetDepthStencilSurface(d, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_GetTexture(ptr, i32, ptr)
int x_IDirect3DDevice9_GetTexture(struct device *d, uint32_t n, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_GetTexture(d, n, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_CreateStateBlock(ptr, i32, ptr)
int x_IDirect3DDevice9_CreateStateBlock(struct device *d, uint32_t type, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_CreateStateBlock(d, type, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_EndStateBlock(ptr, ptr)
int x_IDirect3DDevice9_EndStateBlock(struct device *d, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_EndStateBlock(d, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_CreateVertexDeclaration(ptr, ptr, ptr)
int x_IDirect3DDevice9_CreateVertexDeclaration(struct device *d, const void *elements, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_CreateVertexDeclaration(d, elements, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_CreateVertexShader(ptr, ptr, ptr)
int x_IDirect3DDevice9_CreateVertexShader(struct device *d, const uint32_t *code, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_CreateVertexShader(d, code, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_CreatePixelShader(ptr, ptr, ptr)
int x_IDirect3DDevice9_CreatePixelShader(struct device *d, const uint32_t *code, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_CreatePixelShader(d, code, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_GetVertexDeclaration(ptr, ptr)
int x_IDirect3DDevice9_GetVertexDeclaration(struct device *d, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_GetVertexDeclaration(d, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_GetVertexShader(ptr, ptr)
int x_IDirect3DDevice9_GetVertexShader(struct device *d, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_GetVertexShader(d, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_GetPixelShader(ptr, ptr)
int x_IDirect3DDevice9_GetPixelShader(struct device *d, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_GetPixelShader(d, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_GetIndices(ptr, ptr)
int x_IDirect3DDevice9_GetIndices(struct device *d, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_GetIndices(d, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_GetStreamSource(ptr, i32, ptr, ptr, ptr)
int x_IDirect3DDevice9_GetStreamSource(struct device *d, uint32_t n, uint32_t *to, uint32_t *offset, uint32_t *stride) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_GetStreamSource(d, n, (void *)&p, offset, stride);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DDevice9_CreateQuery(ptr, i32, ptr)
int x_IDirect3DDevice9_CreateQuery(struct device *d, uint32_t type, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DDevice9_CreateQuery(d, type, to ? (void *)&p : NULL);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DVertexBuffer9_GetDevice(ptr, ptr)
int x_IDirect3DVertexBuffer9_GetDevice(struct object *o, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DVertexBuffer9_GetDevice(o, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DIndexBuffer9_GetDevice(ptr, ptr)
int x_IDirect3DIndexBuffer9_GetDevice(struct object *o, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DIndexBuffer9_GetDevice(o, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DTexture9_GetDevice(ptr, ptr)
int x_IDirect3DTexture9_GetDevice(struct object *o, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DTexture9_GetDevice(o, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DSurface9_GetDevice(ptr, ptr)
int x_IDirect3DSurface9_GetDevice(struct object *o, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DSurface9_GetDevice(o, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DVertexDeclaration9_GetDevice(ptr, ptr)
int x_IDirect3DVertexDeclaration9_GetDevice(struct object *o, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DVertexDeclaration9_GetDevice(o, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DVertexShader9_GetDevice(ptr, ptr)
int x_IDirect3DVertexShader9_GetDevice(struct object *o, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DVertexShader9_GetDevice(o, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DPixelShader9_GetDevice(ptr, ptr)
int x_IDirect3DPixelShader9_GetDevice(struct object *o, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DPixelShader9_GetDevice(o, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DSurface9_GetContainer(ptr, ptr, ptr)
int x_IDirect3DSurface9_GetContainer(struct surface *s, const void *iid, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DSurface9_GetContainer(s, iid, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DTexture9_GetSurfaceLevel(ptr, i32, ptr)
int x_IDirect3DTexture9_GetSurfaceLevel(struct texture *t, uint32_t level, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DTexture9_GetSurfaceLevel(t, level, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DVertexBuffer9_Lock|IDirect3DIndexBuffer9_Lock(ptr, i32, i32, ptr, i32) = x_d3d9_lock
int x_d3d9_lock(struct buffer *b, uint32_t offset, uint32_t size, uint32_t *to, uint32_t flags) {
    void *p = NULL;
    int r = w_IDirect3DVertexBuffer9_Lock(b, offset, size, &p, flags);
    if (!r) *to = bl_guest(p);
    return r;
}

//= i32 IDirect3DTexture9_LockRect(ptr, i32, ptr, ptr, i32)
int x_IDirect3DTexture9_LockRect(struct texture *t, uint32_t level, struct locked32 *to, const rect *part, uint32_t flags) {
    struct locked l;
    return narrow_lock(w_IDirect3DTexture9_LockRect(t, level, &l, part, flags), &l, to);
}

//= i32 IDirect3DSurface9_LockRect(ptr, ptr, ptr, i32)
int x_IDirect3DSurface9_LockRect(struct surface *s, struct locked32 *to, const rect *part, uint32_t flags) {
    struct locked l;
    return narrow_lock(w_IDirect3DSurface9_LockRect(s, &l, part, flags), &l, to);
}

//= i32 IDirect3DSurface9_GetDC(ptr, ptr)
int x_IDirect3DSurface9_GetDC(struct surface *s, uint32_t *to) {
    handle h = 0;
    int r = w_IDirect3DSurface9_GetDC(s, &h);
    *to = h;
    return r;
}
//= i32 IDirect3DCubeTexture9_GetDevice(ptr, ptr)
int x_IDirect3DCubeTexture9_GetDevice(struct object *o, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DCubeTexture9_GetDevice(o, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}
//= i32 IDirect3DVolumeTexture9_GetDevice(ptr, ptr)
int x_IDirect3DVolumeTexture9_GetDevice(struct object *o, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DVolumeTexture9_GetDevice(o, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}
//= i32 IDirect3DStateBlock9_GetDevice(ptr, ptr)
int x_IDirect3DStateBlock9_GetDevice(struct object *o, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DStateBlock9_GetDevice(o, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}
//= i32 IDirect3DQuery9_GetDevice(ptr, ptr)
int x_IDirect3DQuery9_GetDevice(struct object *o, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DQuery9_GetDevice(o, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}
//= i32 IDirect3DSwapChain9_GetDevice(ptr, ptr)
int x_IDirect3DSwapChain9_GetDevice(struct object *o, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DSwapChain9_GetDevice(o, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}
//= i32 IDirect3DSwapChain9_GetBackBuffer(ptr, i32, i32, ptr)
int x_IDirect3DSwapChain9_GetBackBuffer(struct swapchain *c, uint32_t n, uint32_t type, uint32_t *to) {
    struct surface *p = NULL;
    int r = w_IDirect3DSwapChain9_GetBackBuffer(c, n, type, &p);
    *to = bl_guest(p);
    return r;
}
//= i32 IDirect3DSwapChain9_GetPresentParameters(ptr, ptr)
int x_IDirect3DSwapChain9_GetPresentParameters(struct swapchain *c, uint32_t *to) {
    const struct present *p = &c->device->present;
    uint32_t narrow[14] = {p->width, p->height, p->format, p->count, p->samples, p->quality, p->swap, p->window,
                           p->windowed, p->depth_stencil, p->depth_format, p->flags, p->refresh, p->interval};
    memcpy(to, narrow, sizeof narrow);
    return 0;
}
//= i32 IDirect3DCubeTexture9_GetCubeMapSurface(ptr, i32, i32, ptr)
int x_IDirect3DCubeTexture9_GetCubeMapSurface(struct texture *t, uint32_t face, uint32_t level, uint32_t *to) {
    struct surface *p = NULL;
    int r = w_IDirect3DCubeTexture9_GetCubeMapSurface(t, face, level, &p);
    *to = bl_guest(p);
    return r;
}
//= i32 IDirect3DCubeTexture9_LockRect(ptr, i32, i32, ptr, ptr, i32)
int x_IDirect3DCubeTexture9_LockRect(struct texture *t, uint32_t face, uint32_t level, struct locked32 *to, const rect *part, uint32_t flags) {
    struct locked l;
    return narrow_lock(w_IDirect3DCubeTexture9_LockRect(t, face, level, &l, part, flags), &l, to);
}
//= i32 IDirect3DVolumeTexture9_LockBox(ptr, i32, ptr, ptr, i32)
int x_IDirect3DVolumeTexture9_LockBox(struct texture *t, uint32_t level, uint32_t *to, const uint32_t *box, uint32_t flags) {
    struct locked_box l;
    int r = w_IDirect3DVolumeTexture9_LockBox(t, level, &l, box, flags);
    if (!r) to[0] = l.pitch, to[1] = l.slice, to[2] = bl_guest(l.bits);
    return r;
}

//= i32 IDirect3DVolumeTexture9_GetVolumeLevel(ptr, i32, ptr)
int x_IDirect3DVolumeTexture9_GetVolumeLevel(struct texture *t, uint32_t level, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DVolumeTexture9_GetVolumeLevel(t, level, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}
//= i32 IDirect3DVolume9_GetDevice(ptr, ptr)
int x_IDirect3DVolume9_GetDevice(struct object *o, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DVolume9_GetDevice(o, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}
//= i32 IDirect3DVolume9_GetContainer(ptr, ptr, ptr)
int x_IDirect3DVolume9_GetContainer(struct volume *v, const void *iid, uint32_t *to) {
    void *p = NULL;
    int r = w_IDirect3DVolume9_GetContainer(v, iid, (void *)&p);
    if (to) *to = bl_guest(p);
    return r;
}
