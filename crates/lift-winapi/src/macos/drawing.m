// The graphics device interface, drawn with CoreGraphics and CoreText.
//
//= i32 BitBlt(i64, i32, i32, i32, i32, i64, i32, i32, i32)
//= i32 StretchBlt(i64, i32, i32, i32, i32, i64, i32, i32, i32, i32, i32)
//= i32 AlphaBlend|GdiAlphaBlend(i64, i32, i32, i32, i32, i64, i32, i32, i32, i32, i32) = w_AlphaBlend
//= i32 PatBlt(i64, i32, i32, i32, i32, i32)
//= i64 CreateBitmap(i32, i32, i32, i32, ptr)
//= i64 CreateCompatibleBitmap(i64, i32, i32)
//= i64 CreateDIBSection(i64, ptr, i32, ptr, i64, i32)
//= i64 CreateCompatibleDC(i64)
//= i32 DeleteDC(i64)
//= i64 CreateFontIndirectW(ptr)
//= i64 CreateFontW(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, ptr)
//= i64 CreateRectRgn(i32, i32, i32, i32)
//= i64 CreateRectRgnIndirect(ptr)
//= i32 OffsetRgn(i64, i32, i32)
//= i32 GetRgnBox(i64, ptr)
//= i32 SelectClipRgn(i64, i64)
//= i32 ExcludeClipRect(i64, i32, i32, i32, i32) => 2
//= i32 IntersectClipRect(i64, i32, i32, i32, i32)
//= i32 GetClipRgn(i64, i64)
//= i32 GetClipBox(i64, ptr)
//= i64 CreateSolidBrush(i32)
//= i64 CreatePen(i32, i32, i32)
//= i32 DeleteObject(i64)
//= i64 SelectObject(i64, i64)
//= i64 GetCurrentObject(i64, i32)
//= i64 GetStockObject(i32)
//= i32 GetObjectW(i64, i32, ptr)
//= i32 GetObjectType(i64)
//= i32 GdiFlush() => 1
//= i32 GetMapMode(i64) => 1
//= i32 DPtoLP(i64, ptr, i32)
//= i32 LPtoDP(i64, ptr, i32)
//= i32 SetViewportOrgEx(i64, i32, i32, ptr)
//= i32 SetBkMode(i64, i32)
//= i32 SetBkColor(i64, i32)
//= i32 SetTextColor(i64, i32)
//= i32 GetTextColor(i64)
//= i32 SetPixelV(i64, i32, i32, i32)
//= i32 SetPixel(i64, i32, i32, i32)
//= i32 GetPixel(i64, i32, i32)
//= i32 MoveToEx(i64, i32, i32, ptr)
//= i32 LineTo(i64, i32, i32)
//= i32 Rectangle(i64, i32, i32, i32, i32)
//= i32 Ellipse(i64, i32, i32, i32, i32)
//= i32 FillRect(i64, ptr, i64)
//= i32 FrameRect(i64, ptr, i64)
//= i32 TextOutW(i64, i32, i32, ptr, i32)
//= i32 ExtTextOutW(i64, i32, i32, i32, ptr, ptr, i32, ptr)
//= i32 DrawTextW(i64, ptr, i32, ptr, i32)
//= i32 GetTextExtentPoint32W|GetTextExtentPointW(i64, ptr, i32, ptr) = w_GetTextExtentPoint32W
//= i32 GetTextMetricsW(i64, ptr)
//= i32 GetGlyphIndicesW(i64, ptr, i32, ptr, i32)
//= i32 GetDeviceCaps(i64, i32)
//= i32 Polygon(i64, ptr, i32)
//= i32 Polyline(i64, ptr, i32)
//= i32 PolyBezier(i64, ptr, i32)
//= i32 RoundRect(i64, i32, i32, i32, i32, i32, i32)
//= i32 SaveDC(i64)
//= i32 RestoreDC(i64, i32)
//= i32 GetDIBits(i64, i64, i32, i32, ptr, ptr, i32)
//= i32 SetDIBits(i64, i64, i32, i32, ptr, ptr, i32)
//= i64 CreateDIBitmap(i64, ptr, i32, ptr, ptr, i32)
//= i32 GetDIBColorTable(i64, i32, i32, ptr) => 0
//= i64 CreateBrushIndirect(ptr)
//= i64 CreatePatternBrush(i64)
//= i64 ExtCreatePen(i32, i32, ptr, i32, ptr)
//= i64 CreateRoundRectRgn(i32, i32, i32, i32, i32, i32)
//= i32 FillRgn(i64, i64, i64)
//= i32 SetDCBrushColor|SetPolyFillMode|SetStretchBltMode|SetMapMode(i64, i32) => 1
//= i32 SetROP2|GetROP2(i64) => 13
//= i32 ExtFloodFill(i64, i32, i32, i32, i32) => 0
//= i32 GdiTransparentBlt(i64, i32, i32, i32, i32, i64, i32, i32, i32, i32, i32)
//= i32 MaskBlt(i64, i32, i32, i32, i32, i64, i32, i32, i64, i32, i32, i32)
//= i32 BeginPath|EndPath|WidenPath(i64) => 1
//= i64 PathToRegion(i64) => 0
//= i32 EnumFontFamiliesExW(i64, ptr, ptr, i64, i32)
//= i32 EnumFontFamiliesW(i64, ptr, ptr, i64)
//= i32 AddFontResourceW(ptr)
//= i32 RemoveFontResourceW(ptr) => 1
//= i32 GetFontResourceInfoW(ptr, ptr, ptr, i32) => 0
//= i32 GetTextFaceW(i64, i32, ptr)
//= i32 GetOutlineTextMetricsW(i64, i32, ptr) => 0
//= i32 StartDocW(i64, ptr) => -1
//= i32 StartPage|EndPage|EndDoc|AbortDoc(i64) => -1
//= i64 GetEnhMetaFileHeader(i64, i32, ptr) => 0
//= i32 PlayEnhMetaFile(i64, i64, ptr) => 0
//= i32 DeleteEnhMetaFile(i64) => 0

#include "windows_api.h"

// ---- Handles ---------------------------------------------------------------

static struct { int kind; void *object; } *handles;
static uint32_t used, room, vacant;

handle new_handle(int kind, void *object) {
    uint32_t n = 0;
    if (vacant) {
        while (handles[n].kind) n++;
        vacant--;
    } else {
        if (used == room) handles = realloc(handles, (room = room * 2 + 64) * sizeof *handles);
        n = used++;
    }
    handles[n].kind = kind;
    handles[n].object = object;
    return 0x10000 + 4 * (handle)n;
}
int kind_of(handle h) {
    uint64_t n = (uint32_t)h - 0x10000u;
    return h && n % 4 == 0 && n / 4 < used ? handles[n / 4].kind : 0;
}
void *object_of(handle h, int kind) {
    return kind_of(h) == kind ? handles[((uint32_t)h - 0x10000) / 4].object : NULL;
}
void *drop_handle(handle h) {
    int kind = kind_of(h);
    void *o = kind ? object_of(h, kind) : NULL;
    if (kind) {
        handles[((uint32_t)h - 0x10000) / 4].kind = 0;
        vacant++;
    }
    return o;
}

// ---- Bitmaps ---------------------------------------------------------------

double screen_scale(void) {
    static double scale;
    if (!scale) scale = NSScreen.mainScreen.backingScaleFactor ?: 1;
    return scale;
}

static CGColorSpaceRef rgb(void) {
    static CGColorSpaceRef space;
    if (!space) space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    return space;
}

struct bitmap *new_bitmap(int width, int height, void *bits, int stride, bool bottom_up) {
    struct bitmap *b = calloc(1, sizeof *b);
    *b = (struct bitmap){width, height, stride ?: width * 4, 32, bottom_up, !bits, bits};
    if (!bits) b->bits = calloc(height ?: 1, b->stride ?: 1);
    return b;
}
void free_bitmap(struct bitmap *b) {
    if (b && b->owned) free(b->bits);
    free(b);
}
CGContextRef bitmap_context(struct bitmap *b) {
    CGContextRef cg = CGBitmapContextCreate(b->depth == 32 ? b->bits : NULL, b->width, b->height, 8, b->depth == 32 ? b->stride : 0,
                                            rgb(), kCGImageAlphaPremultipliedFirst | (uint32_t)kCGBitmapByteOrder32Little);
    if (cg && !b->bottom_up) {
        CGContextTranslateCTM(cg, 0, b->height);
        CGContextScaleCTM(cg, 1, -1);
    }
    return cg;
}

static uint8_t *pixel(struct bitmap *b, int x, int y) {
    return b->bits + (size_t)(b->bottom_up ? b->height - 1 - y : y) * b->stride + x * 4;
}

handle w_CreateBitmap(int width, int height, int planes, int depth, const void *bits) {
    struct bitmap *b;
    if (depth == 32) {
        b = new_bitmap(width, height, NULL, 0, false);
        if (bits) memcpy(b->bits, bits, (size_t)b->stride * height);
    } else {
        b = calloc(1, sizeof *b);
        *b = (struct bitmap){width, height, (width * depth + 15) / 16 * 2, depth, false, true, NULL};
        b->bits = calloc(height ?: 1, b->stride ?: 1);
        if (bits) memcpy(b->bits, bits, (size_t)b->stride * height);
    }
    return new_handle(BITMAP, b);
}
handle w_CreateCompatibleBitmap(handle dc, int width, int height) {
    return new_handle(BITMAP, new_bitmap(width, height, NULL, 0, false));
}
struct info { uint32_t size; int32_t width, height; uint16_t planes, depth; uint32_t compression, bytes, unused[4]; };
handle w_CreateDIBSection(handle dc, const struct info *info, uint32_t use, void **bits, handle section, uint32_t offset) {
    // A program that does not ask for the pixels cannot tell how they are kept.
    if (info->depth != 32 && (bits || info->depth != 24)) {
        if (bits) *bits = NULL;
        bl_error(87);
        return 0;
    }
    struct bitmap *b = new_bitmap(info->width, abs(info->height), NULL, 0, info->height > 0);
    if (bits) *bits = b->bits;
    return new_handle(BITMAP, b);
}

// ---- Device contexts -------------------------------------------------------

static CGRect cg_rect(rect r) { return CGRectMake(r.left, r.top, r.right - r.left, r.bottom - r.top); }

static void place(struct dc *d, CGContextRef cg) {
    CGContextClipToRect(cg, cg_rect(d->limits));
    CGContextTranslateCTM(cg, d->origin.x, d->origin.y);
    if (d->clipped) CGContextClipToRect(cg, cg_rect(d->clip));
    CGContextTranslateCTM(cg, d->viewport.x, d->viewport.y);
    CGContextSetInterpolationQuality(cg, kCGInterpolationNone);
}
// Clips can only shrink, so start over.
static void renew(struct dc *d) {
    if (!d->cg) return;
    CGContextRestoreGState(d->cg);
    CGContextSaveGState(d->cg);
    place(d, d->cg);
}
static void attach(struct dc *d, struct bitmap *b) {
    if (d->cg) CGContextRelease(d->cg);
    d->bitmap = b;
    d->cg = b ? bitmap_context(b) : NULL;
    if (d->cg) CGContextSaveGState(d->cg);
    renew(d);
}
CGContextRef independent_context(struct dc *d) {
    if (!d->bitmap) return NULL;
    CGContextRef cg = bitmap_context(d->bitmap);
    if (cg) place(d, cg);
    return cg;
}
handle new_dc(struct bitmap *b, point origin, rect limits, handle window) {
    struct dc *d = calloc(1, sizeof *d);
    d->origin = origin;
    d->limits = limits;
    d->window = window;
    d->mode = 2;
    d->back = 0xffffff;
    attach(d, b);
    return d->self = new_handle(DC, d);
}
void delete_dc(handle h) {
    struct dc *d = object_of(h, DC);
    if (!d) return;
    if (d->cg) CGContextRelease(d->cg);
    free(d);
    drop_handle(h);
}
handle w_CreateCompatibleDC(handle dc) {
    // It starts with one pixel.
    static struct bitmap *one;
    if (!one) one = new_bitmap(1, 1, NULL, 0, false);
    return new_dc(one, (point){0, 0}, (rect){0, 0, 1, 1}, 0);
}
int w_DeleteDC(handle dc) {
    delete_dc(dc);
    return 1;
}
#define WITH_DC(d, h) struct dc *d = object_of(h, DC); if (!d || !d->cg) return 0

// ---- Regions: rectangles only ----------------------------------------------

static rect intersect(rect a, rect b) {
    rect r = {MAX(a.left, b.left), MAX(a.top, b.top), MIN(a.right, b.right), MIN(a.bottom, b.bottom)};
    return r.left < r.right && r.top < r.bottom ? r : (rect){0};
}
static int complexity(rect r) { return r.left < r.right && r.top < r.bottom ? 2 : 1; }
handle w_CreateRectRgn(int l, int t, int r, int b) {
    rect *o = malloc(sizeof *o);
    *o = (rect){l, t, r, b};
    return new_handle(REGION, o);
}
handle w_CreateRectRgnIndirect(const rect *r) { return w_CreateRectRgn(r->left, r->top, r->right, r->bottom); }
int w_OffsetRgn(handle h, int x, int y) {
    rect *r = object_of(h, REGION);
    if (!r) return 0;
    *r = (rect){r->left + x, r->top + y, r->right + x, r->bottom + y};
    return complexity(*r);
}
int w_GetRgnBox(handle h, rect *to) {
    rect *r = object_of(h, REGION);
    if (!r) return 0;
    *to = *r;
    return complexity(*r);
}
int w_SelectClipRgn(handle dc, handle region) {
    WITH_DC(d, dc);
    rect *r = object_of(region, REGION);
    d->clipped = r;
    if (r) d->clip = *r;
    renew(d);
    return r ? complexity(*r) : 2;
}
int w_IntersectClipRect(handle dc, int l, int t, int r, int b) {
    WITH_DC(d, dc);
    rect new = {l + d->viewport.x, t + d->viewport.y, r + d->viewport.x, b + d->viewport.y};
    d->clip = d->clipped ? intersect(d->clip, new) : new;
    d->clipped = true;
    renew(d);
    return complexity(d->clip);
}
int w_GetClipRgn(handle dc, handle region) {
    struct dc *d = object_of(dc, DC);
    rect *r = object_of(region, REGION);
    if (!d || !r) return -1;
    if (d->clipped) *r = d->clip;
    return d->clipped;
}
int w_GetClipBox(handle dc, rect *to) {
    WITH_DC(d, dc);
    rect r = intersect(d->limits, (rect){0, 0, d->bitmap->width, d->bitmap->height});
    r = (rect){r.left - d->origin.x, r.top - d->origin.y, r.right - d->origin.x, r.bottom - d->origin.y};
    if (d->clipped) r = intersect(r, d->clip);
    *to = (rect){r.left - d->viewport.x, r.top - d->viewport.y, r.right - d->viewport.x, r.bottom - d->viewport.y};
    return complexity(r);
}

// ---- Objects ---------------------------------------------------------------

struct brush { uint32_t color; bool hollow; };
struct pen { uint32_t color; int width, style; };
struct font { CTFontRef font; uint8_t description[92]; };

static handle new_brush(uint32_t color, bool hollow) {
    struct brush *b = malloc(sizeof *b);
    *b = (struct brush){color, hollow};
    return new_handle(BRUSH, b);
}
handle w_CreateSolidBrush(uint32_t color) { return new_brush(color, false); }
handle w_CreatePen(int style, int width, uint32_t color) {
    struct pen *p = malloc(sizeof *p);
    *p = (struct pen){color, MAX(width, 1), style};
    return new_handle(PEN, p);
}

// The fonts of Windows have relatives here.
CTFontRef make_font(const utf16 *face, int height, int weight, bool italic) {
    char *name = bl_narrow(face);
    double size = height ? fabs((double)height) : 12 * screen_scale();
    if (strcasestr(name, "semibold")) weight = 600;
    if (strcasestr(name, "light")) weight = 300;
    double w = weight >= 800 ? NSFontWeightHeavy : weight >= 700 ? NSFontWeightBold : weight >= 600 ? NSFontWeightSemibold
             : weight >= 500 ? NSFontWeightMedium : weight && weight < 400 ? NSFontWeightLight : NSFontWeightRegular;
    NSFont *font;
    NSString *known = [NSString stringWithUTF8String:name];
    bool mono = strcasestr(name, "consol") || strcasestr(name, "courier") || strcasestr(name, "mono") || strcasestr(name, "terminal");
    bool system = !*name || strcasestr(name, "segoe") || strcasestr(name, "shell dlg") || strcasestr(name, "sans serif")
               || strcasestr(name, "tahoma") || strcasestr(name, "system");
    if (mono) {
        font = [NSFont monospacedSystemFontOfSize:size weight:w];
    } else {
        font = system ? nil : [NSFont fontWithName:known size:size];
        if (font && weight >= 600) font = [NSFontManager.sharedFontManager convertFont:font toHaveTrait:NSBoldFontMask];
        if (!font) font = [NSFont systemFontOfSize:size weight:w];
    }
    if (italic) font = [NSFontManager.sharedFontManager convertFont:font toHaveTrait:NSItalicFontMask];
    // A positive height is that of the line.
    if (height > 0) {
        double line = CTFontGetAscent((CTFontRef)font) + CTFontGetDescent((CTFontRef)font);
        font = [NSFont fontWithDescriptor:font.fontDescriptor size:size * size / line];
    }
    free(name);
    return (CTFontRef)[font retain];
}
handle w_CreateFontIndirectW(const uint8_t *logfont) {
    int32_t height, weight;
    memcpy(&height, logfont, 4);
    memcpy(&weight, logfont + 16, 4);
    struct font *f = malloc(sizeof *f);
    memcpy(f->description, logfont, 92);
    f->font = make_font((const utf16 *)(logfont + 28), height, weight, logfont[20]);
    return new_handle(FONT, f);
}
handle w_CreateFontW(int height, int width, int escapement, int orientation, int weight, uint32_t italic, uint32_t underline,
                     uint32_t strike, uint32_t charset, uint32_t out, uint32_t clip, uint32_t quality, uint32_t pitch, const utf16 *face) {
    struct { int32_t numbers[5]; uint8_t bytes[8]; utf16 face[32]; } f = {{height, width, escapement, orientation, weight},
        {italic, underline, strike, charset, out, clip, quality, pitch}, {0}};
    for (int i = 0; face && i < 31 && face[i]; i++) f.face[i] = face[i];
    return w_CreateFontIndirectW((const uint8_t *)&f);
}

handle w_GetStockObject(int n) {
    static handle stock[20];
    static const uint32_t grey[] = {0xffffff, 0xc0c0c0, 0x808080, 0x404040, 0};
    if (n < 0 || n > 19) return 0;
    if (!stock[n]) {
        if (n < 5) stock[n] = new_brush(grey[n], false);
        else if (n == 5) stock[n] = new_brush(0, true);
        else if (n < 9) stock[n] = w_CreatePen(n == 8 ? 5 : 0, 1, n == 6 ? 0xffffff : 0);
        else if (n == 18) stock[n] = new_brush(0xffffff, false);
        else if (n == 19) stock[n] = w_CreatePen(0, 1, 0);
        else stock[n] = w_CreateFontW(-12 * screen_scale(), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 0, 0, NULL);
    }
    return stock[n];
}
int w_DeleteObject(handle h) {
    for (int i = 0; i < 20; i++)
        if (h == w_GetStockObject(i)) return 1;
    int kind = kind_of(h);
    if (!kind || kind > REGION) return 0;
    void *o = drop_handle(h);
    if (kind == BITMAP) {
        free_bitmap(o);
        return 1;
    }
    if (kind == FONT) CFRelease(((struct font *)o)->font);
    free(o);
    return 1;
}
handle w_SelectObject(handle dc, handle h) {
    struct dc *d = object_of(dc, DC);
    if (!d) return 0;
    handle *slot;
    switch (kind_of(h)) {
    case BITMAP: {
        struct bitmap *b = object_of(h, BITMAP);
        handle old = d->bitmap_handle;
        if (!old) {
            static handle one;
            if (!one) one = w_CreateBitmap(1, 1, 1, 32, NULL);
            old = one;
        }
        d->bitmap_handle = h;
        d->limits = (rect){0, 0, b->width, b->height};
        attach(d, b);
        return old;
    }
    case BRUSH: slot = &d->brush; break;
    case PEN: slot = &d->pen; break;
    case FONT: slot = &d->font; break;
    case REGION: return w_SelectClipRgn(dc, h);
    default: return 0;
    }
    handle old = *slot;
    *slot = h;
    return old ?: w_GetStockObject(slot == &d->brush ? 0 : slot == &d->pen ? 7 : 13);
}
handle w_GetCurrentObject(handle dc, uint32_t type) {
    struct dc *d = object_of(dc, DC);
    if (!d) return 0;
    switch (type) {
    case 1: return d->pen ?: w_GetStockObject(7);
    case 2: return d->brush ?: w_GetStockObject(0);
    case 6: return d->font ?: w_GetStockObject(13);
    case 7: return d->bitmap_handle;
    default: return 0;
    }
}
uint32_t w_GetObjectType(handle h) {
    static const uint8_t types[] = {[BITMAP] = 7, [BRUSH] = 2, [PEN] = 1, [FONT] = 6, [REGION] = 8, [DC] = 3};
    int kind = kind_of(h);
    if (kind == DC && !((struct dc *)object_of(h, DC))->window) return 10;
    return kind <= DC ? types[kind] : 0;
}
int w_GetObjectW(handle h, int size, void *to) {
    struct { int32_t type, width, height, stride; uint16_t planes, depth; void *bits; struct info info; uint32_t masks[3]; handle section; uint32_t offset; } b = {0};
    const void *from;
    int need;
    switch (kind_of(h)) {
    case BITMAP: {
        struct bitmap *o = object_of(h, BITMAP);
        b.width = o->width, b.height = o->height, b.stride = o->stride, b.planes = 1, b.depth = o->depth, b.bits = o->bits;
        b.info = (struct info){40, o->width, o->bottom_up ? o->height : -o->height, 1, o->depth, 0, o->stride * o->height};
        from = &b, need = size >= 104 ? 104 : 32;
        break;
    }
    case FONT: from = ((struct font *)object_of(h, FONT))->description, need = 92; break;
    case BRUSH: {
        struct brush *o = object_of(h, BRUSH);
        b.type = o->hollow, b.width = o->color;
        from = &b, need = 16;
        break;
    }
    case PEN: {
        struct pen *o = object_of(h, PEN);
        b.type = o->style, b.width = o->width, b.stride = o->color;
        from = &b, need = 16;
        break;
    }
    default: return 0;
    }
    if (!to) return need;
    if (size < need) need = size;
    memcpy(to, from, need);
    return need;
}

// ---- State -----------------------------------------------------------------

#define SETTER(name, field) \
    int name(handle dc, int v) { struct dc *d = object_of(dc, DC); if (!d) return 0; int old = d->field; d->field = v; return old; }
SETTER(w_SetBkMode, mode)
SETTER(w_SetBkColor, back)
SETTER(w_SetTextColor, text)
int w_GetTextColor(handle dc) {
    struct dc *d = object_of(dc, DC);
    return d ? d->text : -1;
}
int w_SetViewportOrgEx(handle dc, int x, int y, point *old) {
    struct dc *d = object_of(dc, DC);
    if (!d) return 0;
    if (old) *old = d->viewport;
    d->viewport = (point){x, y};
    renew(d);
    return 1;
}
int w_DPtoLP(handle dc, point *p, int n) {
    struct dc *d = object_of(dc, DC);
    for (int i = 0; d && i < n; i++) p[i] = (point){p[i].x - d->viewport.x, p[i].y - d->viewport.y};
    return d != NULL;
}
int w_LPtoDP(handle dc, point *p, int n) {
    struct dc *d = object_of(dc, DC);
    for (int i = 0; d && i < n; i++) p[i] = (point){p[i].x + d->viewport.x, p[i].y + d->viewport.y};
    return d != NULL;
}
int w_GetDeviceCaps(handle dc, int what) {
    CGSize s = NSScreen.mainScreen.frame.size;
    double k = screen_scale();
    switch (what) {
    case 8: case 118: return s.width * k;
    case 10: case 117: return s.height * k;
    case 12: return 32;
    case 14: return 1;
    case 24: return -1;
    case 88: case 90: return 96 * k;
    case 38: return 0x7e99;
    case 104: return -1;
    default: return 0;
    }
}

// ---- Shapes ----------------------------------------------------------------

static void fill_color(CGContextRef cg, uint32_t c) {
    CGFloat v[4] = {(c & 255) / 255.0, (c >> 8 & 255) / 255.0, (c >> 16 & 255) / 255.0, 1};
    CGColorRef color = CGColorCreate(rgb(), v);
    CGContextSetFillColorWithColor(cg, color);
    CGContextSetStrokeColorWithColor(cg, color);
    CGColorRelease(color);
}
extern uint32_t w_GetSysColor(int);
// A brush can also be one more than the number of a system colour.
static bool brush_color(handle h, uint32_t *color) {
    struct brush *b = object_of(h, BRUSH);
    if (b) *color = b->color;
    else if (h && h < 64) *color = w_GetSysColor((int)h - 1);
    else return false;
    return !b || !b->hollow;
}
int w_FillRect(handle dc, const rect *r, handle brush) {
    WITH_DC(d, dc);
    uint32_t c;
    if (!brush_color(brush, &c)) return 1;
    fill_color(d->cg, c);
    CGContextSetShouldAntialias(d->cg, false);
    // Windows leaves the alpha at 0. That only shows with black, which is how
    // programs let what is behind a window's frame shine through.
    if (c & 0xffffff) CGContextFillRect(d->cg, cg_rect(*r));
    else CGContextClearRect(d->cg, cg_rect(*r));
    CGContextSetShouldAntialias(d->cg, true);
    return 1;
}
int w_FrameRect(handle dc, const rect *r, handle brush) {
    rect edges[4] = {{r->left, r->top, r->right, r->top + 1}, {r->left, r->bottom - 1, r->right, r->bottom},
                     {r->left, r->top, r->left + 1, r->bottom}, {r->right - 1, r->top, r->right, r->bottom}};
    for (int i = 0; i < 4; i++) w_FillRect(dc, &edges[i], brush);
    return 1;
}
static void shape(struct dc *d, CGRect r, bool round) {
    uint32_t c;
    CGPathRef p = round ? CGPathCreateWithEllipseInRect(r, NULL) : CGPathCreateWithRect(r, NULL);
    if (brush_color(d->brush ?: w_GetStockObject(0), &c)) {
        fill_color(d->cg, c);
        CGContextAddPath(d->cg, p);
        CGContextFillPath(d->cg);
    }
    struct pen *pen = object_of(d->pen ?: w_GetStockObject(7), PEN);
    if (pen && pen->style != 5) {
        fill_color(d->cg, pen->color);
        CGContextSetLineWidth(d->cg, pen->width);
        CGContextAddPath(d->cg, p);
        CGContextStrokePath(d->cg);
    }
    CGPathRelease(p);
}
int w_Rectangle(handle dc, int l, int t, int r, int b) {
    WITH_DC(d, dc);
    shape(d, CGRectMake(l + 0.5, t + 0.5, r - l - 1, b - t - 1), false);
    return 1;
}
int w_Ellipse(handle dc, int l, int t, int r, int b) {
    WITH_DC(d, dc);
    shape(d, CGRectMake(l + 0.5, t + 0.5, r - l - 1, b - t - 1), true);
    return 1;
}
static point pen_at;
int w_MoveToEx(handle dc, int x, int y, point *old) {
    if (old) *old = pen_at;
    pen_at = (point){x, y};
    return 1;
}
int w_LineTo(handle dc, int x, int y) {
    WITH_DC(d, dc);
    struct pen *pen = object_of(d->pen ?: w_GetStockObject(7), PEN);
    if (pen && pen->style != 5) {
        fill_color(d->cg, pen->color);
        CGContextSetLineWidth(d->cg, pen->width);
        CGContextMoveToPoint(d->cg, pen_at.x + 0.5, pen_at.y + 0.5);
        CGContextAddLineToPoint(d->cg, x + 0.5, y + 0.5);
        CGContextStrokePath(d->cg);
    }
    pen_at = (point){x, y};
    return 1;
}
int w_SetPixelV(handle dc, int x, int y, uint32_t c) {
    WITH_DC(d, dc);
    fill_color(d->cg, c);
    CGContextFillRect(d->cg, CGRectMake(x, y, 1, 1));
    return 1;
}
uint32_t w_SetPixel(handle dc, int x, int y, uint32_t c) { return w_SetPixelV(dc, x, y, c) ? c : -1; }
uint32_t w_GetPixel(handle dc, int x, int y) {
    struct dc *d = object_of(dc, DC);
    if (!d || !d->bitmap || d->bitmap->depth != 32) return -1;
    x += d->origin.x + d->viewport.x, y += d->origin.y + d->viewport.y;
    if (x < 0 || y < 0 || x >= d->bitmap->width || y >= d->bitmap->height) return -1;
    uint8_t *p = pixel(d->bitmap, x, y);
    return p[2] | p[1] << 8 | p[0] << 16;
}

// ---- Copying ---------------------------------------------------------------

static CGImageRef part_of(struct dc *from, int x, int y, int w, int h) {
    CGContextRef cg = bitmap_context(from->bitmap);
    CGImageRef all = CGBitmapContextCreateImage(cg);
    CGContextRelease(cg);
    x += from->origin.x + from->viewport.x, y += from->origin.y + from->viewport.y;
    // Rows as in memory.
    if (from->bitmap->bottom_up) y = from->bitmap->height - y - h;
    CGImageRef part = CGImageCreateWithImageInRect(all, CGRectMake(x, y, w, h));
    CGImageRelease(all);
    return part;
}
static int copy(handle to, int x, int y, int w, int h, handle from, int fx, int fy, int fw, int fh, CGBlendMode mode, double alpha) {
    WITH_DC(d, to);
    struct dc *s = object_of(from, DC);
    if (!s || !s->bitmap || s->bitmap->depth != 32 || w <= 0 || h <= 0) return s != NULL;
    // What is outside of the source is left alone.
    if (w == fw && h == fh) {
        point o = {s->origin.x + s->viewport.x, s->origin.y + s->viewport.y};
        rect r = intersect((rect){fx + o.x, fy + o.y, fx + o.x + w, fy + o.y + h}, (rect){0, 0, s->bitmap->width, s->bitmap->height});
        if (complexity(r) == 1) return 1;
        x += r.left - o.x - fx, y += r.top - o.y - fy;
        fx = r.left - o.x, fy = r.top - o.y;
        w = fw = r.right - r.left, h = fh = r.bottom - r.top;
    }
    CGImageRef image = part_of(s, fx, fy, fw, fh);
    if (!image) return 0;
    CGContextSaveGState(d->cg);
    CGContextSetBlendMode(d->cg, mode);
    CGContextSetAlpha(d->cg, alpha);
    CGContextSetInterpolationQuality(d->cg, w == fw && h == fh ? kCGInterpolationNone : kCGInterpolationHigh);
    // Images are drawn upwards.
    CGContextTranslateCTM(d->cg, x, y);
    if (!s->bitmap->bottom_up) {
        CGContextTranslateCTM(d->cg, 0, h);
        CGContextScaleCTM(d->cg, 1, -1);
    }
    CGContextDrawImage(d->cg, CGRectMake(0, 0, w, h), image);
    CGContextRestoreGState(d->cg);
    CGImageRelease(image);
    return 1;
}
int w_PatBlt(handle dc, int x, int y, int w, int h, uint32_t op) {
    struct dc *d = object_of(dc, DC);
    if (!d) return 0;
    rect r = {x, y, x + w, y + h};
    handle brush = op == 0x42 ? w_GetStockObject(4) : op == 0xff0062 ? w_GetStockObject(0) : d->brush ?: w_GetStockObject(0);
    return w_FillRect(dc, &r, brush);
}
int w_BitBlt(handle to, int x, int y, int w, int h, handle from, int fx, int fy, uint32_t op) {
    op &= 0xffffff;
    if (op == 0x42 || op == 0xff0062 || op == 0xf00021) return w_PatBlt(to, x, y, w, h, op);
    return copy(to, x, y, w, h, from, fx, fy, w, h, kCGBlendModeCopy, 1);
}
int w_StretchBlt(handle to, int x, int y, int w, int h, handle from, int fx, int fy, int fw, int fh, uint32_t op) {
    return copy(to, x, y, w, h, from, fx, fy, fw, fh, kCGBlendModeCopy, 1);
}
int w_AlphaBlend(handle to, int x, int y, int w, int h, handle from, int fx, int fy, int fw, int fh, uint32_t blend) {
    return copy(to, x, y, w, h, from, fx, fy, fw, fh, kCGBlendModeNormal, (blend >> 16 & 255) / 255.0);
}

// ---- Text ------------------------------------------------------------------

static CTFontRef font_of(struct dc *d) {
    struct font *f = object_of(d->font ?: w_GetStockObject(13), FONT);
    return f->font;
}
static CTLineRef line_of(struct dc *d, const utf16 *s, size_t n) {
    static CFStringRef keys[2];
    if (!keys[0]) keys[0] = kCTFontAttributeName, keys[1] = kCTForegroundColorFromContextAttributeName;
    CFTypeRef values[2] = {font_of(d), kCFBooleanTrue};
    CFDictionaryRef a = CFDictionaryCreate(NULL, (const void **)keys, values, 2, &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
    CFStringRef text = CFStringCreateWithCharacters(NULL, s, n);
    CFAttributedStringRef both = CFAttributedStringCreate(NULL, text, a);
    CTLineRef line = CTLineCreateWithAttributedString(both);
    CFRelease(both), CFRelease(text), CFRelease(a);
    return line;
}
static int width_of(struct dc *d, const utf16 *s, size_t n) {
    if (!n) return 0;
    CTLineRef line = line_of(d, s, n);
    double w = CTLineGetTypographicBounds(line, NULL, NULL, NULL);
    CFRelease(line);
    return ceil(w);
}
static int height_of(struct dc *d) {
    return ceil(CTFontGetAscent(font_of(d))) + ceil(CTFontGetDescent(font_of(d)));
}
// The corner at the top left is at x and y.
static void write_line(struct dc *d, int x, int y, const utf16 *s, size_t n) {
    if (!n) return;
    if (d->mode == 2) {
        fill_color(d->cg, d->back);
        CGContextFillRect(d->cg, CGRectMake(x, y, width_of(d, s, n), height_of(d)));
    }
    CTLineRef line = line_of(d, s, n);
    fill_color(d->cg, d->text);
    CGContextSaveGState(d->cg);
    CGContextSetShouldSmoothFonts(d->cg, false);
    CGContextSetTextMatrix(d->cg, CGAffineTransformMakeScale(1, -1));
    CGContextSetTextPosition(d->cg, x, y + ceil(CTFontGetAscent(font_of(d))));
    CTLineDraw(line, d->cg);
    CGContextRestoreGState(d->cg);
    CFRelease(line);
}
int w_TextOutW(handle dc, int x, int y, const utf16 *s, int n) {
    WITH_DC(d, dc);
    write_line(d, x, y, s, n);
    return 1;
}
int w_ExtTextOutW(handle dc, int x, int y, uint32_t options, const rect *r, const utf16 *s, uint32_t n, const int *gaps) {
    WITH_DC(d, dc);
    if (options & 2 && r) {
        fill_color(d->cg, d->back);
        CGContextFillRect(d->cg, cg_rect(*r));
    }
    CGContextSaveGState(d->cg);
    if (options & 4 && r) CGContextClipToRect(d->cg, cg_rect(*r));
    if (s) write_line(d, x, y, s, n);
    CGContextRestoreGState(d->cg);
    return 1;
}
int w_GetTextExtentPoint32W(handle dc, const utf16 *s, int n, point *to) {
    WITH_DC(d, dc);
    *to = (point){width_of(d, s, n), height_of(d)};
    return 1;
}
int w_GetTextMetricsW(handle dc, int32_t *to) {
    WITH_DC(d, dc);
    CTFontRef f = font_of(d);
    memset(to, 0, 60);
    to[1] = ceil(CTFontGetAscent(f)), to[2] = ceil(CTFontGetDescent(f)), to[0] = to[1] + to[2];
    to[4] = ceil(CTFontGetLeading(f));
    to[5] = width_of(d, (const utf16[]){'x'}, 1), to[6] = width_of(d, (const utf16[]){'W'}, 1);
    to[7] = 400, to[9] = to[10] = 96 * screen_scale();
    return 1;
}
int w_GetGlyphIndicesW(handle dc, const utf16 *s, int n, uint16_t *to, uint32_t flags) {
    WITH_DC(d, dc);
    CGGlyph *g = calloc(n + 1, sizeof *g);
    CTFontGetGlyphsForCharacters(font_of(d), s, g, n);
    for (int i = 0; i < n; i++) to[i] = g[i] || !(flags & 1) ? g[i] : 0xffff;
    free(g);
    return n;
}

// Flags: 1 centred, 2 right, 4 centred vertically, 8 bottom, 0x10 breaks words,
// 0x20 one line, 0x100 not clipped, 0x400 only measures, 0x800 has no & for
// underlining, 0x4000, 0x8000 and 0x40000 put an ellipsis.
int w_DrawTextW(handle dc, const utf16 *from, int count, rect *r, uint32_t flags) {
    WITH_DC(d, dc);
    size_t n = count < 0 ? bl_wcslen(from) : count, m = 0;
    utf16 *s = malloc((n + 2) * 2);
    for (size_t i = 0; i < n; i++) {
        if (from[i] == '&' && !(flags & 0x800) && i + 1 < n) i++;
        if (from[i] == '\r' || (from[i] == '\n' && flags & 0x20)) {
            if (flags & 0x20) s[m++] = ' ';
            continue;
        }
        s[m++] = from[i];
    }
    int line = height_of(d), room = r->right - r->left, widest = 0, lines = 0;
    struct { size_t at, n; int width; } all[256];
    for (size_t at = 0; at < m && lines < 256;) {
        size_t end = at;
        while (end < m && s[end] != '\n') end++;
        size_t next = end + (end < m), cut = end;
        if (flags & 0x10 && !(flags & 0x20)) {
            while (cut > at && width_of(d, s + at, cut - at) > room) {
                size_t space = cut - 1;
                while (space > at && s[space] != ' ') space--;
                if (space == at) break;
                cut = space;
            }
            if (cut < end) next = cut + 1;
        }
        all[lines].at = at, all[lines].n = cut - at;
        all[lines].width = width_of(d, s + at, cut - at);
        widest = MAX(widest, all[lines].width);
        lines++;
        at = next;
    }
    int height = MAX(lines, 1) * line;
    if (flags & 0x400) {
        r->right = r->left + widest;
        r->bottom = r->top + height;
        free(s);
        return height;
    }
    CGContextSaveGState(d->cg);
    if (!(flags & 0x100)) CGContextClipToRect(d->cg, cg_rect(*r));
    int y = r->top;
    if (flags & 0x20 && flags & 4) y += (r->bottom - r->top - height) / 2;
    if (flags & 0x20 && flags & 8) y = r->bottom - height;
    for (int i = 0; i < lines; i++, y += line) {
        utf16 *t = s + all[i].at;
        size_t k = all[i].n;
        utf16 *shorter = NULL;
        if (flags & 0x4c000 && all[i].width > room) {
            shorter = malloc((k + 1) * 2);
            memcpy(shorter, t, k * 2);
            while (k) {
                shorter[k - 1] = 0x2026;
                if (width_of(d, shorter, k) <= room) break;
                k--;
            }
            t = shorter;
            all[i].width = width_of(d, t, k);
        }
        int x = flags & 1 ? r->left + (room - all[i].width) / 2 : flags & 2 ? r->right - all[i].width : r->left;
        write_line(d, x, y, t, k);
        free(shorter);
    }
    CGContextRestoreGState(d->cg);
    free(s);
    return height;
}

// ---- Shapes of many points -------------------------------------------------

// Fill with the brush and outline with the pen, as `Rectangle` does.
static void finish_shape(struct dc *d, CGContextRef cg, CGPathRef path, bool fill) {
    uint32_t color;
    if (fill && brush_color(d->brush, &color)) {
        fill_color(cg, color);
        CGContextAddPath(cg, path);
        CGContextEOFillPath(cg);
    }
    struct pen *p = object_of(d->pen, PEN);
    if (!p || p->style != 5) {
        uint32_t c = p ? p->color : 0;
        CGContextSetRGBStrokeColor(cg, (c & 255) / 255.0, (c >> 8 & 255) / 255.0, (c >> 16 & 255) / 255.0, 1);
        CGContextSetLineWidth(cg, p && p->width > 1 ? p->width : 1);
        CGContextAddPath(cg, path);
        CGContextStrokePath(cg);
    }
}
static int points(handle dc, const point *at, int n, int kind) {
    struct dc *d = object_of(dc, DC);
    if (!d || n < 2) return 0;
    CGMutablePathRef path = CGPathCreateMutable();
    double x = d->viewport.x + 0.5, y = d->viewport.y + 0.5;
    CGPathMoveToPoint(path, NULL, at[0].x + x, at[0].y + y);
    if (kind == 'b')
        for (int i = 1; i + 2 < n; i += 3)
            CGPathAddCurveToPoint(path, NULL, at[i].x + x, at[i].y + y, at[i + 1].x + x, at[i + 1].y + y, at[i + 2].x + x, at[i + 2].y + y);
    else
        for (int i = 1; i < n; i++) CGPathAddLineToPoint(path, NULL, at[i].x + x, at[i].y + y);
    if (kind == 'p') CGPathCloseSubpath(path);
    CGContextRef cg = independent_context(d);
    finish_shape(d, cg, path, kind == 'p');
    CGContextRelease(cg);
    CGPathRelease(path);
    return 1;
}
int w_Polygon(handle dc, const point *at, int n) { return points(dc, at, n, 'p'); }
int w_Polyline(handle dc, const point *at, int n) { return points(dc, at, n, 'l'); }
int w_PolyBezier(handle dc, const point *at, int n) { return points(dc, at, n, 'b'); }
int w_RoundRect(handle dc, int l, int t, int r, int b, int width, int height) {
    struct dc *d = object_of(dc, DC);
    if (!d || r <= l || b <= t) return 0;
    CGRect box = CGRectMake(l + d->viewport.x + 0.5, t + d->viewport.y + 0.5, r - l - 1, b - t - 1);
    CGPathRef path = CGPathCreateWithRoundedRect(box, MIN(width / 2.0, box.size.width / 2), MIN(height / 2.0, box.size.height / 2), NULL);
    CGContextRef cg = independent_context(d);
    finish_shape(d, cg, path, true);
    CGContextRelease(cg);
    CGPathRelease(path);
    return 1;
}

// ---- State -----------------------------------------------------------------

static struct saved { handle dc; struct dc state; } saved[32];
static int saved_count;
int w_SaveDC(handle dc) {
    struct dc *d = object_of(dc, DC);
    if (!d || saved_count == 32) return 0;
    saved[saved_count++] = (struct saved){dc, *d};
    return saved_count;
}
int w_RestoreDC(handle dc, int level) {
    struct dc *d = object_of(dc, DC);
    if (level < 0) level = saved_count + 1 + level;
    if (!d || level < 1 || level > saved_count || saved[level - 1].dc != dc) return 0;
    struct dc s = saved[level - 1].state;
    d->brush = s.brush, d->pen = s.pen, d->font = s.font, d->viewport = s.viewport;
    d->text = s.text, d->back = s.back, d->mode = s.mode;
    d->clipped = s.clipped, d->clip = s.clip;
    saved_count = level - 1;
    renew(d);
    return 1;
}

// ---- Brushes, pens and regions ---------------------------------------------

handle w_CreateBrushIndirect(const uint32_t *b) { return new_brush(b[1], b[0] == 1); }
// Patterns are not drawn; a middle grey stands for them.
handle w_CreatePatternBrush(handle bitmap) { return new_brush(0x808080, false); }
handle w_ExtCreatePen(uint32_t style, uint32_t width, const uint32_t *brush, uint32_t count, const void *dashes) {
    return w_CreatePen(style & 15, width, brush[1]);
}
handle w_CreateRoundRectRgn(int l, int t, int r, int b, int width, int height) { return w_CreateRectRgn(l, t, r, b); }
int w_FillRgn(handle dc, handle region, handle brush) {
    rect r;
    return w_GetRgnBox(region, &r) ? w_FillRect(dc, &r, brush) : 0;
}

// ---- Bits ------------------------------------------------------------------

struct header { uint32_t size; int32_t width, height; uint16_t planes, depth; uint32_t compression, image; int32_t x, y; uint32_t used, important; };

// Copy between a bitmap and rows of 24 or 32 bits laid out as a header says.
static int move_bits(struct bitmap *b, uint32_t first, uint32_t count, uint8_t *bits, const struct header *h, bool get) {
    int depth = h->depth, width = h->width, height = abs(h->height);
    if (!b || (depth != 24 && depth != 32) || b->depth < 24) return 0;
    int stride = (width * depth / 8 + 3) & ~3, done = 0;
    for (uint32_t n = 0; n < count && first + n < (uint32_t)height; n++, done++) {
        int y = h->height > 0 ? height - 1 - (int)(first + n) : (int)(first + n);
        if (y >= b->height) continue;
        for (int x = 0; x < width && x < b->width; x++) {
            uint8_t *mine = pixel(b, x, y), *theirs = bits + (size_t)stride * n + x * depth / 8;
            if (get) memcpy(theirs, mine, depth / 8);
            else {
                memcpy(mine, theirs, 3);
                mine[3] = 255;
            }
        }
    }
    return done;
}
int w_GetDIBits(handle dc, handle bitmap, uint32_t first, uint32_t count, void *bits, struct header *h, uint32_t use) {
    struct bitmap *b = object_of(bitmap, BITMAP);
    if (!b) return 0;
    if (!bits) {
        h->width = b->width, h->height = b->height, h->planes = 1, h->depth = 32, h->compression = 0;
        h->image = b->width * b->height * 4;
        return b->height;
    }
    return move_bits(b, first, count, bits, h, true);
}
int w_SetDIBits(handle dc, handle bitmap, uint32_t first, uint32_t count, const void *bits, const struct header *h, uint32_t use) {
    return move_bits(object_of(bitmap, BITMAP), first, count, (uint8_t *)bits, h, false);
}
handle w_CreateDIBitmap(handle dc, const struct header *h, uint32_t init, const void *bits, const struct header *info, uint32_t use) {
    handle bitmap = w_CreateCompatibleBitmap(dc, h->width, abs(h->height));
    if (init & 4 && bits) w_SetDIBits(dc, bitmap, 0, abs(info->height), bits, info, use);
    return bitmap;
}
int w_GdiTransparentBlt(handle to, int x, int y, int w, int h, handle from, int fx, int fy, int fw, int fh, uint32_t key) {
    return w_StretchBlt(to, x, y, w, h, from, fx, fy, fw, fh, 0x00cc0020);
}
int w_MaskBlt(handle to, int x, int y, int w, int h, handle from, int fx, int fy, handle mask, int mx, int my, uint32_t op) {
    return w_BitBlt(to, x, y, w, h, from, fx, fy, op);
}

// ---- Fonts -----------------------------------------------------------------

// Programs ask which of these are there; macOS has most under the same names.
int w_EnumFontFamiliesExW(handle dc, const uint8_t *wanted, uint64_t f, int64_t parameter, uint32_t flags) {
    static const char *const names[] = {"Arial", "Courier New", "Georgia", "Helvetica", "Menlo", "Segoe UI", "Tahoma",
                                        "Times New Roman", "Trebuchet MS", "Verdana"};
    int result = 1;
    const utf16 *face = wanted ? (const utf16 *)(wanted + 28) : 0;
    for (size_t i = 0; i < sizeof names / sizeof *names && result; i++) {
        uint8_t font[348] = {0}, metrics[100] = {0};
        utf16 *name = bl_widen(names[i]);
        bool asked = !face || !*face;
        for (size_t c = 0; !asked && text_lower(face[c]) == text_lower(name[c]); c++)
            if (!face[c]) asked = true;
        if (asked) {
            *(int32_t *)font = -16, *(int32_t *)(font + 16) = 400;
            memcpy(font + 28, name, (bl_wcslen(name) + 1) * 2);
            memcpy(font + 92, name, (bl_wcslen(name) + 1) * 2);
            *(int32_t *)metrics = 19, *(int32_t *)(metrics + 4) = 15, *(int32_t *)(metrics + 8) = 4;
            result = (int)call(f, (uint64_t)font, (uint64_t)metrics, 4, parameter);
        }
        free(name);
    }
    return result;
}
int w_EnumFontFamiliesW(handle dc, const utf16 *family, uint64_t f, int64_t parameter) {
    return w_EnumFontFamiliesExW(dc, 0, f, parameter, 0);
}
int w_AddFontResourceW(const utf16 *file) {
    @autoreleasepool {
        char *p = unix_path(file);
        bool ok = CTFontManagerRegisterFontsForURL((CFURLRef)[NSURL fileURLWithPath:@(p)], kCTFontManagerScopeProcess, NULL);
        free(p);
        return ok;
    }
}
int w_GetTextFaceW(handle dc, int room, utf16 *to) {
    struct dc *d = object_of(dc, DC);
    if (!d) return 0;
    @autoreleasepool {
        NSString *name = [(NSString *)CTFontCopyFamilyName(font_of(d)) autorelease];
        if (!to) return (int)name.length + 1;
        if (room < 1) return 0;
        int n = MIN((int)name.length, room - 1);
        [name getCharacters:to range:NSMakeRange(0, n)];
        to[n] = 0;
        return n + 1;
    }
}
