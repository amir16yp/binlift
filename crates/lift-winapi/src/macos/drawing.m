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
//= i64 CreateBrushIndirect(ptr)
//= i64 CreatePatternBrush(i64)
//= i64 ExtCreatePen(i32, i32, ptr, i32, ptr)
//= i64 CreateRoundRectRgn(i32, i32, i32, i32, i32, i32)
//= i32 FillRgn(i64, i64, i64)
//= i32 MaskBlt(i64, i32, i32, i32, i32, i64, i32, i32, i64, i32, i32, i32)
//= i32 BeginPath|EndPath|WidenPath(i64) => 1
//= i64 PathToRegion(i64) => 0
//= i32 EnumFontFamiliesExW(i64, ptr, ptr, i64, i32)
//= i32 AddFontResourceW(ptr)
//= i32 RemoveFontResourceW(ptr) => 1
//= i32 GetFontResourceInfoW(ptr, ptr, ptr, i32) => 0
//= i32 GetTextFaceW(i64, i32, ptr)
//= i32 StartDocW(i64, ptr) => -1
//= i32 StartPage|EndPage|EndDoc|AbortDoc(i64) => -1
//= i64 GetEnhMetaFileHeader(i64, i32, ptr) => 0
//= i32 PlayEnhMetaFile(i64, i64, ptr) => 0
//= i32 DeleteEnhMetaFile(i64) => 0
//= i32 ExcludeClipRect(i64, i32, i32, i32, i32)
//= i32 SetMapMode(i64, i32) => 1
//= i32 GetMapMode(i64) => 1
//= i32 SetGraphicsMode(i64, i32) => 1
//= i32 GetGraphicsMode(i64) => 1
//= i32 SetLayout(i64, i32) => 0
//= i32 GetLayout(i64) => 0
//= i32 GdiSetBatchLimit(i32) => 1
//= i32 GdiGetBatchLimit() => 1
//= i32 ExtFloodFill(i64, i32, i32, i32, i32)
//= i32 FloodFill(i64, i32, i32, i32)
//= i32 GetBkColor(i64)
//= i32 GetBkMode(i64)
//= i32 SetTextAlign(i64, i32)
//= i32 GetTextAlign(i64)
//= i32 SetROP2(i64, i32)
//= i32 GetROP2(i64)
//= i32 SetPolyFillMode(i64, i32)
//= i32 GetPolyFillMode(i64)
//= i32 SetStretchBltMode(i64, i32)
//= i32 GetStretchBltMode(i64)
//= i32 SetDCBrushColor(i64, i32)
//= i32 GetDCBrushColor(i64)
//= i32 SetDCPenColor(i64, i32)
//= i32 GetDCPenColor(i64)
//= i32 SetTextCharacterExtra(i64, i32)
//= i32 GetTextCharacterExtra(i64)
//= i32 SetTextJustification(i64, i32, i32) => 1
//= i32 SetBrushOrgEx(i64, i32, i32, ptr)
//= i32 GetBrushOrgEx(i64, ptr)
//= i32 SetWindowOrgEx(i64, i32, i32, ptr)
//= i32 GetWindowOrgEx(i64, ptr)
//= i32 GetViewportOrgEx(i64, ptr)
//= i32 OffsetWindowOrgEx(i64, i32, i32, ptr)
//= i32 OffsetViewportOrgEx(i64, i32, i32, ptr)
//= i32 SetWindowExtEx|SetViewportExtEx(i64, i32, i32, ptr) = w_set_extent
//= i32 GetWindowExtEx|GetViewportExtEx(i64, ptr) = w_get_extent
//= i32 GetCurrentPositionEx(i64, ptr)
//= i64 CreateDCA|CreateDCW|CreateICA|CreateICW(ptr, ptr, ptr, ptr) = w_CreateDCW
//= i32 CancelDC(i64) => 1
//= i32 SetRectRgn(i64, i32, i32, i32, i32)
//= i32 CombineRgn(i64, i64, i64, i32)
//= i32 EqualRgn(i64, i64)
//= i32 PtInRegion(i64, i32, i32)
//= i32 RectInRegion(i64, ptr)
//= i32 PtVisible(i64, i32, i32)
//= i32 RectVisible(i64, ptr)
//= i32 ExtSelectClipRgn(i64, i64, i32)
//= i32 OffsetClipRgn(i64, i32, i32)
//= i32 PaintRgn(i64, i64)
//= i32 FrameRgn(i64, i64, i64, i32, i32)
//= i32 InvertRgn(i64, i64)
//= i64 CreateEllipticRgn(i32, i32, i32, i32) = w_CreateRectRgn
//= i64 CreateEllipticRgnIndirect(ptr) = w_CreateRectRgnIndirect
//= i64 CreatePolygonRgn(ptr, i32, i32)
//= i32 Arc(i64, i32, i32, i32, i32, i32, i32, i32, i32)
//= i32 ArcTo(i64, i32, i32, i32, i32, i32, i32, i32, i32)
//= i32 Chord(i64, i32, i32, i32, i32, i32, i32, i32, i32)
//= i32 Pie(i64, i32, i32, i32, i32, i32, i32, i32, i32)
//= i32 PolylineTo(i64, ptr, i32)
//= i32 PolyBezierTo(i64, ptr, i32)
//= i32 PolyPolygon(i64, ptr, ptr, i32)
//= i32 PolyPolyline(i64, ptr, ptr, i32)
//= i32 GradientFill|GdiGradientFill(i64, ptr, i32, ptr, i32, i32) = w_GradientFill
//= i64 CreateHatchBrush(i32, i32)
//= i64 CreateDIBPatternBrushPt(ptr, i32)
//= i64 CreatePenIndirect(ptr)
//= i32 TransparentBlt|GdiTransparentBlt(i64, i32, i32, i32, i32, i64, i32, i32, i32, i32, i32) = w_TransparentBlt
//= i32 StretchDIBits(i64, i32, i32, i32, i32, i32, i32, i32, i32, ptr, ptr, i32, i32)
//= i32 SetDIBitsToDevice(i64, i32, i32, i32, i32, i32, i32, i32, i32, ptr, ptr, i32)
//= i32 GetDIBColorTable(i64, i32, i32, ptr)
//= i32 SetDIBColorTable(i64, i32, i32, ptr)
//= i32 GetBitmapBits(i64, i32, ptr)
//= i32 SetBitmapBits(i64, i32, ptr)
//= i32 GetBitmapDimensionEx(i64, ptr)
//= i64 CreateDiscardableBitmap(i64, i32, i32) = w_CreateCompatibleBitmap
//= i64 CreatePalette(ptr)
//= i64 CreateHalftonePalette(i64)
//= i64 SelectPalette(i64, i64, i32)
//= i32 RealizePalette(i64)
//= i32 UpdateColors(i64) => 1
//= i32 UnrealizeObject(i64) => 1
//= i32 ResizePalette(i64, i32)
//= i32 GetPaletteEntries(i64, i32, i32, ptr)
//= i32 SetPaletteEntries(i64, i32, i32, ptr)
//= i32 AnimatePalette(i64, i32, i32, ptr) = w_SetPaletteEntries
//= i32 GetSystemPaletteEntries(i64, i32, i32, ptr)
//= i32 GetSystemPaletteUse(i64) => 1
//= i32 SetSystemPaletteUse(i64, i32) => 1
//= i32 GetNearestPaletteIndex(i64, i32)
//= i32 GetNearestColor(i64, i32)
//= i32 GetTextCharset(i64) => 0
//= i32 GetTextCharsetInfo(i64, ptr, i32) => 0
//= i32 GetFontData(i64, i32, i32, ptr, i32) => -1
//= i32 GetKerningPairsA|GetKerningPairsW(i64, i32, ptr) => 0
//= i32 GetFontLanguageInfo(i64) => 0
//= i32 SetMapperFlags(i64, i32) => 0
//= i32 GetRasterizerCaps(ptr, i32)
//= i32 GetCharWidth32W|GetCharWidthW(i64, i32, i32, ptr) = w_GetCharWidth32W
//= i32 GetCharWidth32A|GetCharWidthA(i64, i32, i32, ptr) = w_GetCharWidth32W
//= i32 GetCharABCWidthsA|GetCharABCWidthsW(i64, i32, i32, ptr) = w_GetCharABCWidthsW
//= i32 GetTextExtentExPointW(i64, ptr, i32, i32, ptr, ptr, ptr)
//= i32 GetTextExtentExPointA(i64, ptr, i32, i32, ptr, ptr, ptr)
//= i32 GetGlyphOutlineA|GetGlyphOutlineW(i64, i32, i32, ptr, i32, ptr, ptr) = w_GetGlyphOutlineW
//= i32 GetOutlineTextMetricsA|GetOutlineTextMetricsW(i64, i32, ptr) => 0
//= i32 EnumFontFamiliesW(i64, ptr, ptr, i64)
//= i32 EnumFontsW(i64, ptr, ptr, i64) = w_EnumFontFamiliesW
//= i32 EnumFontFamiliesExA(i64, ptr, ptr, i64, i32)
//= i32 EnumFontFamiliesA(i64, ptr, ptr, i64)
//= i32 EnumFontsA(i64, ptr, ptr, i64) = w_EnumFontFamiliesA
//= i64 CreateFontIndirectA(ptr)
//= i64 CreateFontA(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, ptr)
//= i32 TextOutA(i64, i32, i32, ptr, i32)
//= i32 ExtTextOutA(i64, i32, i32, i32, ptr, ptr, i32, ptr)
//= i32 DrawTextA(i64, ptr, i32, ptr, i32)
//= i32 GetTextExtentPoint32A|GetTextExtentPointA(i64, ptr, i32, ptr) = w_GetTextExtentPoint32A
//= i32 GetTextMetricsA(i64, ptr)
//= i32 GetTextFaceA(i64, i32, ptr)
//= i32 GetObjectA(i64, i32, ptr)
//= i32 AddFontResourceA(ptr)
//= i32 RemoveFontResourceA(ptr) => 1
//= i64 CreateBitmapIndirect(ptr)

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

// The display mode that a program has set, in place of the screen's own: its
// picture fills the screen as far as its proportions allow, and the rest is
// black. Everything that is counted in pixels is counted in those of the mode.
int bl_mode_width, bl_mode_height;
double screen_scale(void) {
    if (bl_mode_width) {
        CGSize s = NSScreen.screens.firstObject.frame.size;
        return MAX(bl_mode_width / s.width, bl_mode_height / s.height);
    }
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
    if (b) free(b->palette);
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
static uint32_t *colors_of(const struct info *h) {
    // BITMAPINFOHEADER has more fields than declared: the number of colours is
    // the first of the last two.
    uint32_t *c = calloc(256, 4), n = 1u << h->depth, given = h->unused[2];
    memcpy(c, (const uint8_t *)h + h->size, (given && given < n ? given : n) * 4);
    return c;
}
// The screen has no palette, but programs keep theirs in these, with red in the
// lowest byte.
struct palette { uint32_t count, colors[256]; };
// The colour table of a picture. With `use` 1 it does not have colours, but
// 16-bit places in the palette of the device context, where blue is lowest.
static uint32_t *table_of(handle dc, const struct info *h, uint32_t use) {
    if (use != 1) return colors_of(h);
    struct dc *d = object_of(dc, DC);
    struct palette *p = d ? object_of(d->palette, PALETTE) : NULL;
    uint32_t *c = calloc(256, 4), n = 1u << h->depth, given = h->unused[2];
    const uint16_t *places = (const uint16_t *)((const uint8_t *)h + h->size);
    for (uint32_t i = 0; p && i < (given && given < n ? given : n); i++) {
        if (places[i] >= p->count) continue;
        uint32_t e = p->colors[places[i]];
        c[i] = (e & 0xff) << 16 | (e & 0xff00) | (e >> 16 & 0xff);
    }
    return c;
}
handle w_CreateDIBSection(handle dc, const struct info *info, uint32_t use, void **bits, handle section, uint32_t offset) {
    // A program that does not ask for the pixels cannot tell how they are kept.
    int depth = bits ? info->depth : 32;
    if (depth != 1 && depth != 4 && depth != 8 && depth != 16 && depth != 24 && depth != 32) {
        if (bits) *bits = NULL;
        bl_error(87);
        return 0;
    }
    struct bitmap *b = new_bitmap(info->width, abs(info->height), NULL, (info->width * depth + 31) / 32 * 4, info->height > 0);
    b->depth = depth;
    if (depth <= 8) b->palette = table_of(dc, info, use);
    // The masks of 16 bits follow the header.
    if (depth == 16 && info->compression == 3) b->green6 = ((const uint32_t *)((const uint8_t *)info + 40))[1] == 0x7e0;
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
    d->rop = 13, d->fill = d->stretch = 1, d->brush_color = 0xffffff;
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
    if (!kind || (kind > REGION && kind != PALETTE)) return 0;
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
    if (old) *old = d->viewport_origin;
    d->viewport_origin = (point){x, y};
    d->viewport = (point){x - d->window_origin.x, y - d->window_origin.y};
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
    case 8: case 118: return bl_mode_width ?: s.width * k;
    case 10: case 117: return bl_mode_height ?: s.height * k;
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
// The colour of the stock brush that a device context has.
static uint32_t dc_brush_color = 0xffffff;
static bool brush_color(handle h, uint32_t *color) {
    struct brush *b = object_of(h, BRUSH);
    if (h && h == w_GetStockObject(18)) *color = dc_brush_color;
    else if (b) *color = b->color;
    else if (h && h < 64) *color = w_GetSysColor((int)h - 1);
    else return false;
    return !b || !b->hollow;
}
static int combine(handle, int, int, int, int, handle, int, int, int, int, uint32_t, bool, uint32_t);
int w_FillRect(handle dc, const rect *r, handle brush) {
    WITH_DC(d, dc);
    uint32_t c;
    if (!brush_color(brush, &c)) return 1;
    if (d->bitmap->depth != 32) {
        handle old = d->brush;
        d->brush = brush < 64 ? w_CreateSolidBrush(c) : brush;
        combine(dc, r->left, r->top, r->right - r->left, r->bottom - r->top, 0, 0, 0, 0, 0, 0xf00021, false, 0);
        if (brush < 64) w_DeleteObject(d->brush);
        d->brush = old;
        return 1;
    }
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
int w_MoveToEx(handle dc, int x, int y, point *old) {
    struct dc *d = object_of(dc, DC);
    if (!d) return 0;
    if (old) *old = d->pen_at;
    d->pen_at = (point){x, y};
    return 1;
}
int w_LineTo(handle dc, int x, int y) {
    WITH_DC(d, dc);
    struct pen *pen = object_of(d->pen ?: w_GetStockObject(7), PEN);
    if (pen && pen->style != 5) {
        fill_color(d->cg, pen->color);
        CGContextSetLineWidth(d->cg, pen->width);
        CGContextMoveToPoint(d->cg, d->pen_at.x + 0.5, d->pen_at.y + 0.5);
        CGContextAddLineToPoint(d->cg, x + 0.5, y + 0.5);
        CGContextStrokePath(d->cg);
    }
    d->pen_at = (point){x, y};
    return 1;
}
int w_SetPixelV(handle dc, int x, int y, uint32_t c) {
    WITH_DC(d, dc);
    fill_color(d->cg, c);
    CGContextFillRect(d->cg, CGRectMake(x, y, 1, 1));
    return 1;
}
uint32_t w_SetPixel(handle dc, int x, int y, uint32_t c) { return w_SetPixelV(dc, x, y, c) ? c : -1; }
static uint32_t color_at(struct bitmap *, int, int);
uint32_t w_GetPixel(handle dc, int x, int y) {
    struct dc *d = object_of(dc, DC);
    if (!d || !d->bitmap) return -1;
    x += d->origin.x + d->viewport.x, y += d->origin.y + d->viewport.y;
    if (x < 0 || y < 0 || x >= d->bitmap->width || y >= d->bitmap->height) return -1;
    uint32_t c = color_at(d->bitmap, x, y);
    return (c >> 16 & 255) | (c & 0xff00) | (c & 255) << 16;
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
// A pixel of any depth as 0xRRGGBB, with the top byte as it is.
static uint32_t color_at(struct bitmap *b, int x, int y) {
    const uint8_t *row = b->bits + (size_t)(b->bottom_up ? b->height - 1 - y : y) * b->stride;
    uint32_t v;
    switch (b->depth) {
    case 32: return ((const uint32_t *)row)[x];
    case 24: return 0xff000000 | row[3 * x + 2] << 16 | row[3 * x + 1] << 8 | row[3 * x];
    case 16:
        v = ((const uint16_t *)row)[x];
        if (b->green6) return 0xff000000 | (v >> 11) * 255 / 31 << 16 | (v >> 5 & 63) * 255 / 63 << 8 | (v & 31) * 255 / 31;
        return 0xff000000 | (v >> 10 & 31) * 255 / 31 << 16 | (v >> 5 & 31) * 255 / 31 << 8 | (v & 31) * 255 / 31;
    case 8: v = row[x]; break;
    case 4: v = row[x / 2] >> (x & 1 ? 0 : 4) & 15; break;
    case 1: v = row[x / 8] >> (7 - (x & 7)) & 1; break;
    default: return 0;
    }
    return 0xff000000 | (b->palette ? b->palette[v] & 0xffffff : b->depth == 1 ? v * 0xffffff : v * 0x010101);
}
static uint32_t nearest(const uint32_t *palette, int n, uint32_t c) {
    uint32_t best = 0, least = ~0u;
    for (int i = 0; i < n; i++) {
        int r = (int)(palette[i] >> 16 & 255) - (int)(c >> 16 & 255), g = (int)(palette[i] >> 8 & 255) - (int)(c >> 8 & 255),
            b = (int)(palette[i] & 255) - (int)(c & 255);
        uint32_t far = r * r + g * g + b * b;
        if (far < least) least = far, best = i;
    }
    return best;
}
static void set_color_at(struct bitmap *b, int x, int y, uint32_t c) {
    uint8_t *row = b->bits + (size_t)(b->bottom_up ? b->height - 1 - y : y) * b->stride;
    uint32_t v = 0;
    if (b->depth <= 8) v = b->palette ? nearest(b->palette, 1 << b->depth, c) : (c & 0xffffff) != 0 ? (1u << b->depth) - 1 : 0;
    switch (b->depth) {
    case 32: ((uint32_t *)row)[x] = c; break;
    case 24: row[3 * x] = c, row[3 * x + 1] = c >> 8, row[3 * x + 2] = c >> 16; break;
    case 16:
        ((uint16_t *)row)[x] = b->green6 ? (c >> 19 & 31) << 11 | (c >> 10 & 63) << 5 | (c >> 3 & 31)
                                         : (c >> 19 & 31) << 10 | (c >> 11 & 31) << 5 | (c >> 3 & 31);
        break;
    case 8: row[x] = v; break;
    case 4: row[x / 2] = x & 1 ? (row[x / 2] & 0xf0) | v : (row[x / 2] & 15) | v << 4; break;
    case 1: row[x / 8] = (row[x / 8] & ~(0x80 >> (x & 7))) | v << (7 - (x & 7)); break;
    }
}
static bool brush_color(handle h, uint32_t *color);
// Copy pixel by pixel, for what CoreGraphics does not do: other depths, and any
// of the 256 ways to combine source, destination and brush, which the third
// byte of `op` is a table of. A negative size mirrors.
static int combine(handle to, int x, int y, int w, int h, handle from, int fx, int fy, int fw, int fh, uint32_t op, bool keyed, uint32_t key) {
    struct dc *d = object_of(to, DC), *s = object_of(from, DC);
    if (!d || !d->bitmap || !w || !h) return 0;
    if (s && !s->bitmap) return 0;
    uint32_t brush = 0, table = op >> 16 & 255;
    brush_color(d->brush ?: w_GetStockObject(0), &brush);
    brush = (brush & 255) << 16 | (brush & 0xff00) | (brush >> 16 & 255);
    key = (key & 255) << 16 | (key & 0xff00) | (key >> 16 & 255);
    rect limits = intersect(d->limits, (rect){0, 0, d->bitmap->width, d->bitmap->height});
    if (d->clipped) limits = intersect(limits, (rect){d->clip.left + d->origin.x, d->clip.top + d->origin.y, d->clip.right + d->origin.x, d->clip.bottom + d->origin.y});
    int across = abs(w), down = abs(h);
    // From another place of the same bitmap, the rows must not run into each other.
    uint32_t *line = s ? malloc((size_t)across * 4) : NULL;
    bool up = s && s->bitmap == d->bitmap && y + d->origin.y > fy + s->origin.y;
    for (int n = 0; n < down; n++) {
        int j = up ? down - 1 - n : n;
        int ty = (h < 0 ? y + h + 1 + j : y + j) + d->origin.y + d->viewport.y;
        if (ty < limits.top || ty >= limits.bottom) continue;
        if (s) {
            int part = (h < 0) != (fh < 0) ? down - 1 - j : j;
            int sy = (int)((int64_t)part * abs(fh) / down) + (fh < 0 ? fy + fh + 1 : fy) + s->origin.y + s->viewport.y;
            for (int i = 0; i < across; i++) {
                int step = (w < 0) != (fw < 0) ? across - 1 - i : i;
                int sx = (int)((int64_t)step * abs(fw) / across) + (fw < 0 ? fx + fw + 1 : fx) + s->origin.x + s->viewport.x;
                bool there = sx >= 0 && sy >= 0 && sx < s->bitmap->width && sy < s->bitmap->height;
                line[i] = there ? color_at(s->bitmap, sx, sy) : 0;
            }
        }
        for (int i = 0; i < across; i++) {
            int tx = (w < 0 ? x + w + 1 + i : x + i) + d->origin.x + d->viewport.x;
            if (tx < limits.left || tx >= limits.right) continue;
            uint32_t S = s ? line[i] : 0, D = color_at(d->bitmap, tx, ty), result = 0;
            if (keyed && (S & 0xffffff) == key) continue;
            if (table == 0xcc) result = S;
            else
                for (int k = 0; k < 8; k++)
                    if (table >> k & 1) result |= (k & 4 ? brush : ~brush) & (k & 2 ? S : ~S) & (k & 1 ? D : ~D);
            set_color_at(d->bitmap, tx, ty, result | 0xff000000);
        }
    }
    free(line);
    return 1;
}
static int copy(handle to, int x, int y, int w, int h, handle from, int fx, int fy, int fw, int fh, CGBlendMode mode, double alpha) {
    WITH_DC(d, to);
    struct dc *s = object_of(from, DC);
    if (!s || !s->bitmap || w <= 0 || h <= 0) return s != NULL;
    if (s->bitmap->depth != 32 || d->bitmap->depth != 32) return combine(to, x, y, w, h, from, fx, fy, fw, fh, 0xcc0020, false, 0);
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
    op &= 0xffffff;
    if (op != 0x42 && op != 0xff0062 && op != 0xf00021) return combine(dc, x, y, w, h, 0, 0, 0, 0, 0, op, false, 0);
    if (d->bitmap && d->bitmap->depth != 32) return combine(dc, x, y, w, h, 0, 0, 0, 0, 0, op, false, 0);
    rect r = {x, y, x + w, y + h};
    handle brush = op == 0x42 ? w_GetStockObject(4) : op == 0xff0062 ? w_GetStockObject(0) : d->brush ?: w_GetStockObject(0);
    return w_FillRect(dc, &r, brush);
}
int w_BitBlt(handle to, int x, int y, int w, int h, handle from, int fx, int fy, uint32_t op) {
    op &= 0xffffff;
    if (op == 0x42 || op == 0xff0062 || op == 0xf00021) return w_PatBlt(to, x, y, w, h, op);
    if (op != 0xcc0020) return combine(to, x, y, w, h, from, fx, fy, w, h, op, false, 0);
    return copy(to, x, y, w, h, from, fx, fy, w, h, kCGBlendModeCopy, 1);
}
int w_StretchBlt(handle to, int x, int y, int w, int h, handle from, int fx, int fy, int fw, int fh, uint32_t op) {
    op &= 0xffffff;
    if (op == 0x42 || op == 0xff0062 || op == 0xf00021) return w_PatBlt(to, x, y, w, h, op);
    if (op != 0xcc0020 || w < 0 || h < 0 || fw < 0 || fh < 0) return combine(to, x, y, w, h, from, fx, fy, fw, fh, op, false, 0);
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
    if (d->align & 1) x = d->pen_at.x, y = d->pen_at.y;
    int across = d->align & 6 || d->align & 1 ? width_of(d, s, n) : 0;
    if ((d->align & 6) == 6) x -= across / 2;
    else if (d->align & 2) x -= across;
    else if (d->align & 1) d->pen_at.x += across;
    if ((d->align & 24) == 24) y -= ceil(CTFontGetAscent(font_of(d)));
    else if (d->align & 8) y -= height_of(d);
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
    if (s && gaps) {
        // Each character has its distance to the next.
        for (uint32_t i = 0; i < n; x += gaps[i++]) write_line(d, x, y, s + i, 1);
    } else if (s) write_line(d, x, y, s, n);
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
    d->window_origin = s.window_origin, d->viewport_origin = s.viewport_origin, d->align = s.align, d->pen_at = s.pen_at;
    d->rop = s.rop, d->fill = s.fill, d->stretch = s.stretch, d->palette = s.palette;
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

// Rows laid out as a header says, as a bitmap. Not to be freed as one.
static struct bitmap rows_as(const struct header *h, const void *bits, const uint32_t *palette) {
    struct bitmap b = {h->width, abs(h->height), (h->width * h->depth + 31) / 32 * 4, h->depth, h->height > 0, false, (uint8_t *)bits, (uint32_t *)palette};
    if (h->depth == 16 && h->compression == 3) b.green6 = ((const uint32_t *)((const uint8_t *)h + 40))[1] == 0x7e0;
    return b;
}
// Copy between a bitmap and `count` rows from `first` on.
static int move_bits(handle dc, struct bitmap *b, uint32_t first, uint32_t count, uint8_t *bits, const struct header *h, bool get, uint32_t use) {
    int depth = h->depth, height = abs(h->height), done = 0;
    if (!b || (depth != 1 && depth != 4 && depth != 8 && depth != 16 && depth != 24 && depth != 32)) return 0;
    if (h->compression && h->compression != 3) return 0;
    uint32_t *palette = depth > 8 ? NULL : get ? calloc(256, 4) : table_of(dc, (const struct info *)h, use);
    if (palette && get) {
        for (int i = 0; i < 1 << depth; i++) palette[i] = b->palette && b->depth == depth ? b->palette[i] : i * 0xffu / ((1 << depth) - 1) * 0x010101;
        memcpy((uint8_t *)h + h->size, palette, 4u << depth);
    }
    struct bitmap theirs = rows_as(h, bits, palette);
    // The first row that is there is not the first of the picture.
    theirs.bottom_up = false;
    for (uint32_t n = 0; n < count && first + n < (uint32_t)height; n++, done++) {
        int y = h->height > 0 ? height - 1 - (int)(first + n) : (int)(first + n);
        if (y >= b->height) continue;
        for (int x = 0; x < h->width && x < b->width; x++) {
            if (get) set_color_at(&theirs, x, n, color_at(b, x, y));
            else set_color_at(b, x, y, color_at(&theirs, x, n) | 0xff000000);
        }
    }
    free(palette);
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
    return move_bits(dc, b, first, count, bits, h, true, use);
}
int w_SetDIBits(handle dc, handle bitmap, uint32_t first, uint32_t count, const void *bits, const struct header *h, uint32_t use) {
    return move_bits(dc, object_of(bitmap, BITMAP), first, count, (uint8_t *)bits, h, false, use);
}
handle w_CreateDIBitmap(handle dc, const struct header *h, uint32_t init, const void *bits, const struct header *info, uint32_t use) {
    handle bitmap = w_CreateCompatibleBitmap(dc, h->width, abs(h->height));
    if (init & 4 && bits) w_SetDIBits(dc, bitmap, 0, abs(info->height), bits, info, use);
    return bitmap;
}
int w_TransparentBlt(handle to, int x, int y, int w, int h, handle from, int fx, int fy, int fw, int fh, uint32_t key) {
    return combine(to, x, y, w, h, from, fx, fy, fw, fh, 0xcc0020, true, key);
}
int w_MaskBlt(handle to, int x, int y, int w, int h, handle from, int fx, int fy, handle mask, int mx, int my, uint32_t op) {
    return w_BitBlt(to, x, y, w, h, from, fx, fy, op);
}

// ---- Fonts -----------------------------------------------------------------

// Programs ask which of these are there; macOS has most under the same names.
static int enumerate(const utf16 *face, uint64_t f, int64_t parameter, bool narrow) {
    static const char *const names[] = {"Arial", "Courier New", "Georgia", "Helvetica", "Menlo", "Segoe UI", "Tahoma",
                                        "Times New Roman", "Trebuchet MS", "Verdana"};
    int result = 1;
    for (size_t i = 0; i < sizeof names / sizeof *names && result; i++) {
        uint8_t *font = calloc(1, 348), *metrics = calloc(1, 100);
        utf16 *name = bl_widen(names[i]);
        bool asked = !face || !*face;
        for (size_t c = 0; !asked && text_lower(face[c]) == text_lower(name[c]); c++)
            if (!face[c]) asked = true;
        if (asked) {
            *(int32_t *)font = -16, *(int32_t *)(font + 16) = 400;
            if (narrow) {
                strcpy((char *)font + 28, names[i]);
                strcpy((char *)font + 60, names[i]);
            } else {
                memcpy(font + 28, name, (bl_wcslen(name) + 1) * 2);
                memcpy(font + 92, name, (bl_wcslen(name) + 1) * 2);
            }
            *(int32_t *)metrics = 19, *(int32_t *)(metrics + 4) = 15, *(int32_t *)(metrics + 8) = 4;
            result = (int)call(f, (uint64_t)font, (uint64_t)metrics, 4, parameter);
        }
        free(name);
        free(font);
        free(metrics);
    }
    return result;
}
int w_EnumFontFamiliesExW(handle dc, const uint8_t *wanted, uint64_t f, int64_t parameter, uint32_t flags) {
    return enumerate(wanted ? (const utf16 *)(wanted + 28) : NULL, f, parameter, false);
}
int w_EnumFontFamiliesW(handle dc, const utf16 *family, uint64_t f, int64_t parameter) {
    return enumerate(family, f, parameter, false);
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

// ---- More state --------------------------------------------------------------

#define GETTER(name, field) int name(handle dc) { struct dc *d = object_of(dc, DC); return d ? (int)d->field : 0; }
GETTER(w_GetBkColor, back)
GETTER(w_GetBkMode, mode)
SETTER(w_SetTextAlign, align)
GETTER(w_GetTextAlign, align)
SETTER(w_SetROP2, rop)
GETTER(w_GetROP2, rop)
SETTER(w_SetPolyFillMode, fill)
GETTER(w_GetPolyFillMode, fill)
SETTER(w_SetStretchBltMode, stretch)
GETTER(w_GetStretchBltMode, stretch)
SETTER(w_SetTextCharacterExtra, gap)
GETTER(w_GetTextCharacterExtra, gap)
SETTER(w_SetDCPenColor, pen_color)
GETTER(w_GetDCPenColor, pen_color)
GETTER(w_GetDCBrushColor, brush_color)
int w_SetDCBrushColor(handle dc, uint32_t color) {
    struct dc *d = object_of(dc, DC);
    if (!d) return -1;
    uint32_t old = d->brush_color;
    d->brush_color = dc_brush_color = color;
    return old;
}
int w_SetBrushOrgEx(handle dc, int x, int y, point *old) {
    if (old) *old = (point){0, 0};
    return 1;
}
int w_GetBrushOrgEx(handle dc, point *to) {
    *to = (point){0, 0};
    return 1;
}
int w_SetWindowOrgEx(handle dc, int x, int y, point *old) {
    struct dc *d = object_of(dc, DC);
    if (!d) return 0;
    if (old) *old = d->window_origin;
    d->window_origin = (point){x, y};
    d->viewport = (point){d->viewport_origin.x - x, d->viewport_origin.y - y};
    renew(d);
    return 1;
}
int w_GetWindowOrgEx(handle dc, point *to) {
    struct dc *d = object_of(dc, DC);
    if (d) *to = d->window_origin;
    return d != NULL;
}
int w_GetViewportOrgEx(handle dc, point *to) {
    struct dc *d = object_of(dc, DC);
    if (d) *to = d->viewport_origin;
    return d != NULL;
}
int w_OffsetWindowOrgEx(handle dc, int x, int y, point *old) {
    struct dc *d = object_of(dc, DC);
    return d ? w_SetWindowOrgEx(dc, d->window_origin.x + x, d->window_origin.y + y, old) : 0;
}
int w_OffsetViewportOrgEx(handle dc, int x, int y, point *old) {
    struct dc *d = object_of(dc, DC);
    return d ? w_SetViewportOrgEx(dc, d->viewport_origin.x + x, d->viewport_origin.y + y, old) : 0;
}
// A unit is always a pixel.
int w_set_extent(handle dc, int x, int y, point *old) {
    static bool said;
    if ((x != 1 || y != 1) && !said) said = true, fprintf(stderr, "gdi: scaled coordinates are not implemented\n");
    if (old) *old = (point){1, 1};
    return 1;
}
int w_get_extent(handle dc, point *to) {
    *to = (point){1, 1};
    return 1;
}
int w_GetCurrentPositionEx(handle dc, point *to) {
    struct dc *d = object_of(dc, DC);
    if (d) *to = d->pen_at;
    return d != NULL;
}
extern uint64_t w_GetDC(uint64_t);
handle w_CreateDCW(const void *driver, const void *device, const void *port, const void *mode) { return w_GetDC(0); }

// ---- More of regions ------------------------------------------------------------

int w_SetRectRgn(handle h, int l, int t, int r, int b) {
    rect *o = object_of(h, REGION);
    if (o) *o = (rect){l, t, r, b};
    return o != NULL;
}
static rect joined(rect a, rect b) {
    if (complexity(a) == 1) return b;
    if (complexity(b) == 1) return a;
    return (rect){MIN(a.left, b.left), MIN(a.top, b.top), MAX(a.right, b.right), MAX(a.bottom, b.bottom)};
}
// What is left of `a`, if that is a rectangle, or else all of it.
static rect without(rect a, rect b) {
    b = intersect(a, b);
    if (complexity(b) == 1) return a;
    bool wide = b.left == a.left && b.right == a.right, high = b.top == a.top && b.bottom == a.bottom;
    if (wide && high) return (rect){0};
    if (wide && b.top == a.top) a.top = b.bottom;
    else if (wide && b.bottom == a.bottom) a.bottom = b.top;
    else if (high && b.left == a.left) a.left = b.right;
    else if (high && b.right == a.right) a.right = b.left;
    return a;
}
static rect combined(rect a, rect b, int how) {
    return how == 1 ? intersect(a, b) : how == 2 || how == 3 ? joined(a, b) : how == 4 ? without(a, b) : a;
}
int w_CombineRgn(handle to, handle one, handle two, int how) {
    rect *t = object_of(to, REGION), *a = object_of(one, REGION), *b = object_of(two, REGION);
    if (!t || !a || (!b && how != 5)) return 0;
    *t = combined(*a, b ? *b : *a, how);
    return complexity(*t);
}
int w_ExtSelectClipRgn(handle dc, handle region, int how) {
    WITH_DC(d, dc);
    rect *r = object_of(region, REGION);
    if (!r) return how == 5 ? w_SelectClipRgn(dc, 0) : 0;
    rect all = {-0x8000, -0x8000, 0x7fff, 0x7fff}, old = d->clipped ? d->clip : all;
    d->clip = how == 5 ? *r : combined(old, *r, how);
    d->clipped = true;
    renew(d);
    return complexity(d->clip);
}
int w_ExcludeClipRect(handle dc, int l, int t, int r, int b) {
    WITH_DC(d, dc);
    rect old = d->clipped ? d->clip : (rect){-d->origin.x, -d->origin.y, d->bitmap->width - d->origin.x, d->bitmap->height - d->origin.y};
    d->clip = without(old, (rect){l + d->viewport.x, t + d->viewport.y, r + d->viewport.x, b + d->viewport.y});
    d->clipped = true;
    renew(d);
    return complexity(d->clip);
}
int w_OffsetClipRgn(handle dc, int x, int y) {
    WITH_DC(d, dc);
    d->clip = (rect){d->clip.left + x, d->clip.top + y, d->clip.right + x, d->clip.bottom + y};
    renew(d);
    return complexity(d->clip);
}
int w_EqualRgn(handle one, handle two) {
    rect *a = object_of(one, REGION), *b = object_of(two, REGION);
    return a && b && !memcmp(a, b, sizeof *a);
}
static bool holds(const rect *r, int x, int y) { return r && x >= r->left && x < r->right && y >= r->top && y < r->bottom; }
int w_PtInRegion(handle h, int x, int y) { return holds(object_of(h, REGION), x, y); }
int w_RectInRegion(handle h, const rect *r) {
    rect *o = object_of(h, REGION);
    return o && complexity(intersect(*o, *r)) == 2;
}
int w_PtVisible(handle dc, int x, int y) {
    rect r;
    return w_GetClipBox(dc, &r) && holds(&r, x, y);
}
int w_RectVisible(handle dc, const rect *r) {
    rect c;
    return w_GetClipBox(dc, &c) && complexity(intersect(c, *r)) == 2;
}
int w_PaintRgn(handle dc, handle region) {
    struct dc *d = object_of(dc, DC);
    return d ? w_FillRgn(dc, region, d->brush ?: w_GetStockObject(0)) : 0;
}
int w_FrameRgn(handle dc, handle region, handle brush, int width, int height) {
    rect r;
    if (!w_GetRgnBox(region, &r)) return 0;
    rect edges[4] = {{r.left, r.top, r.right, r.top + height}, {r.left, r.bottom - height, r.right, r.bottom},
                     {r.left, r.top, r.left + width, r.bottom}, {r.right - width, r.top, r.right, r.bottom}};
    for (int i = 0; i < 4; i++) w_FillRect(dc, &edges[i], brush);
    return 1;
}
int w_InvertRgn(handle dc, handle region) {
    rect r;
    return w_GetRgnBox(region, &r) ? w_PatBlt(dc, r.left, r.top, r.right - r.left, r.bottom - r.top, 0x550009) : 0;
}
handle w_CreatePolygonRgn(const point *p, int n, int mode) {
    rect r = {0x7fffffff, 0x7fffffff, -0x7fffffff, -0x7fffffff};
    for (int i = 0; i < n; i++) r = (rect){MIN(r.left, p[i].x), MIN(r.top, p[i].y), MAX(r.right, p[i].x), MAX(r.bottom, p[i].y)};
    return n > 0 ? w_CreateRectRgnIndirect(&r) : 0;
}

// ---- More shapes ---------------------------------------------------------------

// Part of an ellipse, from the ray through one point to that through another,
// against the clock. `how`: a an arc, c closed by a line, p by the centre.
static int part_of_ellipse(handle dc, int l, int t, int r, int b, int x1, int y1, int x2, int y2, int how) {
    WITH_DC(d, dc);
    double w = (r - l) / 2.0, h = (b - t) / 2.0, x = l + w, y = t + h;
    if (w <= 0 || h <= 0) return 0;
    double from = atan2((y1 - y) / h, (x1 - x) / w), to = atan2((y2 - y) / h, (x2 - x) / w);
    CGMutablePathRef path = CGPathCreateMutable();
    CGAffineTransform m = CGAffineTransformMake(w, 0, 0, h, x, y);
    if (how == 'p') CGPathMoveToPoint(path, NULL, x, y);
    if (how == 't') CGPathMoveToPoint(path, NULL, d->pen_at.x + 0.5, d->pen_at.y + 0.5);
    CGPathAddArc(path, &m, 0, 0, 1, from, to, true);
    if (how == 'p' || how == 'c') CGPathCloseSubpath(path);
    if (how == 't') d->pen_at = (point){x + w * cos(to), y + h * sin(to)};
    finish_shape(d, d->cg, path, how == 'p' || how == 'c');
    CGPathRelease(path);
    return 1;
}
int w_Arc(handle dc, int l, int t, int r, int b, int x1, int y1, int x2, int y2) { return part_of_ellipse(dc, l, t, r, b, x1, y1, x2, y2, 'a'); }
int w_ArcTo(handle dc, int l, int t, int r, int b, int x1, int y1, int x2, int y2) { return part_of_ellipse(dc, l, t, r, b, x1, y1, x2, y2, 't'); }
int w_Chord(handle dc, int l, int t, int r, int b, int x1, int y1, int x2, int y2) { return part_of_ellipse(dc, l, t, r, b, x1, y1, x2, y2, 'c'); }
int w_Pie(handle dc, int l, int t, int r, int b, int x1, int y1, int x2, int y2) { return part_of_ellipse(dc, l, t, r, b, x1, y1, x2, y2, 'p'); }
static int points_from_here(handle dc, const point *at, int n, int kind) {
    struct dc *d = object_of(dc, DC);
    if (!d || n < 1) return 0;
    point *all = malloc((n + 1) * sizeof *all);
    all[0] = d->pen_at;
    memcpy(all + 1, at, n * sizeof *all);
    int done = points(dc, all, n + 1, kind);
    d->pen_at = at[n - 1];
    free(all);
    return done;
}
int w_PolylineTo(handle dc, const point *at, int n) { return points_from_here(dc, at, n, 'l'); }
int w_PolyBezierTo(handle dc, const point *at, int n) { return points_from_here(dc, at, n, 'b'); }
int w_PolyPolyline(handle dc, const point *at, const uint32_t *counts, uint32_t n) {
    for (uint32_t i = 0; i < n; at += counts[i++]) points(dc, at, counts[i], 'l');
    return 1;
}
int w_PolyPolygon(handle dc, const point *at, const int *counts, int n) {
    WITH_DC(d, dc);
    CGMutablePathRef path = CGPathCreateMutable();
    for (int i = 0; i < n; at += counts[i++])
        for (int k = 0; k < counts[i]; k++) {
            if (k) CGPathAddLineToPoint(path, NULL, at[k].x + 0.5, at[k].y + 0.5);
            else CGPathMoveToPoint(path, NULL, at[k].x + 0.5, at[k].y + 0.5);
            if (k == counts[i] - 1) CGPathCloseSubpath(path);
        }
    finish_shape(d, d->cg, path, true);
    CGPathRelease(path);
    return 1;
}
struct corner { int x, y; uint16_t red, green, blue, alpha; };
int w_GradientFill(handle dc, const struct corner *v, uint32_t count, const uint32_t *mesh, uint32_t n, uint32_t mode) {
    WITH_DC(d, dc);
    if (mode > 1) {
        static bool said;
        if (!said) said = true, fprintf(stderr, "gdi: triangles with gradients are not implemented\n");
        return 0;
    }
    for (uint32_t i = 0; i < n; i++) {
        if (mesh[2 * i] >= count || mesh[2 * i + 1] >= count) return 0;
        struct corner a = v[mesh[2 * i]], b = v[mesh[2 * i + 1]];
        CGFloat colors[8] = {a.red / 65535.0, a.green / 65535.0, a.blue / 65535.0, 1, b.red / 65535.0, b.green / 65535.0, b.blue / 65535.0, 1};
        CGGradientRef g = CGGradientCreateWithColorComponents(rgb(), colors, NULL, 2);
        CGContextSaveGState(d->cg);
        CGContextClipToRect(d->cg, CGRectStandardize(CGRectMake(a.x, a.y, b.x - a.x, b.y - a.y)));
        CGContextDrawLinearGradient(d->cg, g, CGPointMake(a.x, a.y), mode ? CGPointMake(a.x, b.y) : CGPointMake(b.x, a.y), 0);
        CGContextRestoreGState(d->cg);
        CGGradientRelease(g);
    }
    return 1;
}
int w_ExtFloodFill(handle dc, int x, int y, uint32_t color, uint32_t how) {
    struct dc *d = object_of(dc, DC);
    if (!d || !d->bitmap) return 0;
    struct bitmap *b = d->bitmap;
    x += d->origin.x + d->viewport.x, y += d->origin.y + d->viewport.y;
    rect limits = intersect(d->limits, (rect){0, 0, b->width, b->height});
    uint32_t wanted = (color & 255) << 16 | (color & 0xff00) | (color >> 16 & 255), brush = 0;
    brush_color(d->brush ?: w_GetStockObject(0), &brush);
    brush = 0xff000000 | (brush & 255) << 16 | (brush & 0xff00) | (brush >> 16 & 255);
    // 0 fills up to the colour, 1 what has the colour.
#define FILLS(x, y) (holds(&limits, x, y) && !seen[(size_t)(y) * b->width + (x)] && ((color_at(b, x, y) & 0xffffff) == wanted) == (how != 0))
    uint8_t *seen = calloc((size_t)b->width * b->height ?: 1, 1);
    point *stack = malloc(sizeof *stack * 64);
    size_t used = 0, room = 64;
    bool any = FILLS(x, y);
    if (any) stack[used++] = (point){x, y}, seen[(size_t)y * b->width + x] = 1;
    while (used) {
        point p = stack[--used];
        set_color_at(b, p.x, p.y, brush);
        point next[4] = {{p.x + 1, p.y}, {p.x - 1, p.y}, {p.x, p.y + 1}, {p.x, p.y - 1}};
        if (used + 4 > room) stack = realloc(stack, (room *= 2) * sizeof *stack);
        for (int i = 0; i < 4; i++)
            if (FILLS(next[i].x, next[i].y)) seen[(size_t)next[i].y * b->width + next[i].x] = 1, stack[used++] = next[i];
    }
    free(seen);
    free(stack);
    return any;
}
int w_FloodFill(handle dc, int x, int y, uint32_t color) { return w_ExtFloodFill(dc, x, y, color, 0); }

// Patterns are not drawn: hatching is its colour, others a middle grey.
handle w_CreateHatchBrush(int hatch, uint32_t color) { return new_brush(color, false); }
handle w_CreateDIBPatternBrushPt(const void *dib, uint32_t use) { return new_brush(0x808080, false); }
handle w_CreatePenIndirect(const uint32_t *p) { return w_CreatePen(p[0], p[1], p[3]); }

// ---- More bits -----------------------------------------------------------------

int w_StretchDIBits(handle dc, int x, int y, int w, int h, int fx, int fy, int fw, int fh, const void *bits, const struct header *info,
                    uint32_t use, uint32_t op) {
    if (!bits || (info->compression && info->compression != 3)) return 0;
    uint32_t *palette = info->depth <= 8 ? table_of(dc, (const struct info *)info, use) : NULL;
    struct bitmap from = rows_as(info, bits, palette);
    struct bitmap *b = new_bitmap(from.width, from.height, NULL, 0, false);
    for (int j = 0; j < from.height; j++)
        for (int i = 0; i < from.width; i++) ((uint32_t *)(b->bits + (size_t)j * b->stride))[i] = color_at(&from, i, j) | 0xff000000;
    free(palette);
    handle memory = new_dc(b, (point){0, 0}, (rect){0, 0, b->width, b->height}, 0);
    // Rows count from the bottom of the picture if it is kept that way.
    if (info->height > 0) fy = from.height - fy - fh;
    int done = w_StretchBlt(dc, x, y, w, h, memory, fx, fy, fw, fh, op);
    delete_dc(memory);
    free_bitmap(b);
    return done ? from.height : 0;
}
int w_SetDIBitsToDevice(handle dc, int x, int y, uint32_t w, uint32_t h, int fx, int fy, uint32_t first, uint32_t count, const void *bits,
                        const struct header *info, uint32_t use) {
    if (!first && count >= (uint32_t)abs(info->height)) return w_StretchDIBits(dc, x, y, w, h, fx, fy, w, h, bits, info, use, 0xcc0020);
    // A band of the picture.
    struct { struct header h; uint32_t colors[256]; } part;
    size_t size = MIN(sizeof part, info->size + (info->depth <= 8 ? 4u << info->depth : 12));
    memcpy(&part, info, size);
    part.h.height = info->height > 0 ? (int)count : -(int)count;
    int top = info->height > 0 ? info->height - (int)(first + count) : (int)first;
    return w_StretchDIBits(dc, x, y + top, w, count, fx, 0, w, count, bits, &part.h, use, 0xcc0020) ? count : 0;
}
int w_GetDIBColorTable(handle dc, uint32_t first, uint32_t n, uint32_t *to) {
    struct dc *d = object_of(dc, DC);
    if (!d || !d->bitmap || !d->bitmap->palette || first >= 256) return 0;
    n = MIN(n, 256 - first);
    memcpy(to, d->bitmap->palette + first, n * 4);
    return n;
}
int w_SetDIBColorTable(handle dc, uint32_t first, uint32_t n, const uint32_t *from) {
    struct dc *d = object_of(dc, DC);
    if (!d || !d->bitmap || !d->bitmap->palette || first >= 256) return 0;
    n = MIN(n, 256 - first);
    memcpy(d->bitmap->palette + first, from, n * 4);
    return n;
}
int w_GetBitmapBits(handle h, int size, void *to) {
    struct bitmap *b = object_of(h, BITMAP);
    if (!b) return 0;
    int all = b->stride * b->height;
    if (!to) return all;
    size = MIN(size, all);
    memcpy(to, b->bits, size);
    return size;
}
int w_SetBitmapBits(handle h, uint32_t size, const void *from) {
    struct bitmap *b = object_of(h, BITMAP);
    if (!b) return 0;
    size = MIN(size, (uint32_t)(b->stride * b->height));
    memcpy(b->bits, from, size);
    return size;
}
int w_GetBitmapDimensionEx(handle h, point *to) {
    *to = (point){0, 0};
    return object_of(h, BITMAP) != NULL;
}

// ---- Palettes -------------------------------------------------------------------

static void twenty(uint32_t *c) {
    static const uint32_t first[10] = {0, 0x80, 0x8000, 0x8080, 0x800000, 0x800080, 0x808000, 0xc0c0c0, 0xc0dcc0, 0xf0caa6};
    static const uint32_t last[10] = {0xf0fbff, 0xa4a0a0, 0x808080, 0xff, 0xff00, 0xffff, 0xff0000, 0xff00ff, 0xffff00, 0xffffff};
    memcpy(c, first, 40), memcpy(c + 246, last, 40);
}
handle w_CreatePalette(const uint16_t *from) {
    struct palette *p = calloc(1, sizeof *p);
    p->count = MIN(from[1], 256);
    memcpy(p->colors, from + 2, p->count * 4);
    return new_handle(PALETTE, p);
}
handle w_CreateHalftonePalette(handle dc) {
    struct palette *p = calloc(1, sizeof *p);
    p->count = 256;
    for (int i = 0; i < 216; i++) p->colors[10 + i] = (i % 6) * 51 | (i / 6 % 6) * 51 << 8 | (i / 36) * 51 << 16;
    twenty(p->colors);
    return new_handle(PALETTE, p);
}
handle w_SelectPalette(handle dc, handle palette, int background) {
    struct dc *d = object_of(dc, DC);
    if (!d || !object_of(palette, PALETTE)) return d && palette == w_GetStockObject(15) ? palette : 0;
    handle old = d->palette ?: w_GetStockObject(15);
    d->palette = palette;
    return old;
}
int w_RealizePalette(handle dc) { return 0; }
int w_ResizePalette(handle h, uint32_t n) {
    struct palette *p = object_of(h, PALETTE);
    if (!p || n > 256) return 0;
    p->count = n;
    return 1;
}
int w_GetPaletteEntries(handle h, uint32_t first, uint32_t n, uint32_t *to) {
    struct palette *p = object_of(h, PALETTE);
    if (!p) return 0;
    if (!to) return p->count;
    if (first >= p->count) return 0;
    n = MIN(n, p->count - first);
    memcpy(to, p->colors + first, n * 4);
    return n;
}
int w_SetPaletteEntries(handle h, uint32_t first, uint32_t n, const uint32_t *from) {
    struct palette *p = object_of(h, PALETTE);
    if (!p || first >= p->count) return 0;
    n = MIN(n, p->count - first);
    memcpy(p->colors + first, from, n * 4);
    return n;
}
int w_GetSystemPaletteEntries(handle dc, uint32_t first, uint32_t n, uint32_t *to) {
    uint32_t all[256] = {0};
    twenty(all);
    if (first >= 256) return 0;
    n = MIN(n, 256 - first);
    if (to) memcpy(to, all + first, n * 4);
    return n;
}
int w_GetNearestPaletteIndex(handle h, uint32_t color) {
    struct palette *p = object_of(h, PALETTE);
    return p ? nearest(p->colors, p->count, color) : -1;
}
int w_GetNearestColor(handle dc, uint32_t color) { return color & 0xffffff; }

// ---- More of text -----------------------------------------------------------------

int w_GetRasterizerCaps(uint16_t *to, uint32_t size) {
    memcpy(to, (uint16_t[]){6, 3, 9}, MIN(size, 6));
    return 1;
}
int w_GetCharWidth32W(handle dc, uint32_t first, uint32_t last, int *to) {
    WITH_DC(d, dc);
    for (uint32_t c = first; c <= last; c++) to[c - first] = width_of(d, (const utf16[]){c}, 1);
    return 1;
}
int w_GetCharABCWidthsW(handle dc, uint32_t first, uint32_t last, int *to) {
    WITH_DC(d, dc);
    for (uint32_t c = first; c <= last; c++, to += 3) to[0] = 0, to[1] = width_of(d, (const utf16[]){c}, 1), to[2] = 0;
    return 1;
}
int w_GetTextExtentExPointW(handle dc, const utf16 *s, int n, int room, int *fits, int *widths, point *size) {
    WITH_DC(d, dc);
    int count = 0;
    for (int i = 0; i < n && (fits || widths); i++) {
        int w = width_of(d, s, i + 1);
        if (fits && w > room) break;
        if (widths) widths[i] = w;
        count++;
    }
    if (fits) *fits = count;
    *size = (point){width_of(d, s, n), height_of(d)};
    return 1;
}
struct glyph { uint32_t width, height; point origin; int16_t next, down; };
uint32_t w_GetGlyphOutlineW(handle dc, uint32_t character, uint32_t format, struct glyph *g, uint32_t size, uint8_t *to, const void *turn) {
    struct dc *d = object_of(dc, DC);
    uint32_t what = format & 0x7f;
    if (!d || (what > 1 && (what < 4 || what > 6))) return -1;
    CTFontRef f = font_of(d);
    CGGlyph id = character;
    if (!(format & 0x80)) {
        UniChar c = character;
        CTFontGetGlyphsForCharacters(f, &c, &id, 1);
    }
    CGSize advance;
    CTFontGetAdvancesForGlyphs(f, kCTFontOrientationHorizontal, &id, &advance, 1);
    CGRect box = CTFontGetBoundingRectsForGlyphs(f, kCTFontOrientationHorizontal, &id, NULL, 1);
    int l = floor(box.origin.x), b = floor(box.origin.y), r = ceil(CGRectGetMaxX(box)), t = ceil(CGRectGetMaxY(box));
    int w = MAX(r - l, 1), h = MAX(t - b, 1);
    *g = (struct glyph){w, h, {l, t}, lround(advance.width), 0};
    int stride = what == 1 ? (w + 31) / 32 * 4 : (w + 3) & ~3;
    if (!what) return 0;
    if (!to || !size) return stride * h;
    if (size < (uint32_t)(stride * h)) return -1;
    uint8_t *grey = calloc(h, w);
    CGColorSpaceRef space = CGColorSpaceCreateDeviceGray();
    CGContextRef cg = CGBitmapContextCreate(grey, w, h, 8, w, space, kCGImageAlphaNone);
    CGContextSetGrayFillColor(cg, 1, 1);
    CGContextSetShouldAntialias(cg, what != 1);
    CGPoint at = {-l, -b};
    CTFontDrawGlyphs(f, &id, &at, 1, cg);
    CGContextRelease(cg);
    CGColorSpaceRelease(space);
    memset(to, 0, stride * h);
    int levels = what == 4 ? 4 : what == 5 ? 16 : 64;
    for (int y = 0; y < h; y++)
        for (int x = 0; x < w; x++) {
            uint8_t v = grey[y * w + x];
            if (what != 1) to[y * stride + x] = v * levels / 255;
            else if (v >= 128) to[y * stride + x / 8] |= 0x80 >> (x & 7);
        }
    free(grey);
    return stride * h;
}

// ---- The functions of 8-bit text ----------------------------------------------------

// `n` characters as UTF-16; `n` becomes the number of those.
static utf16 *wide_text(const char *s, int *n) {
    if (*n < 0) *n = strlen(s);
    char *copy = malloc(*n + 1);
    memcpy(copy, s, *n);
    copy[*n] = 0;
    utf16 *w = bl_widen(copy);
    free(copy);
    *n = bl_wcslen(w);
    return w;
}
handle w_CreateFontIndirectA(const uint8_t *logfont) {
    uint8_t wide[92] = {0};
    char face[33] = {0};
    memcpy(wide, logfont, 28);
    memcpy(face, logfont + 28, 32);
    utf16 *w = bl_widen(face);
    memcpy(wide + 28, w, MIN(bl_wcslen(w), 31) * 2);
    free(w);
    return w_CreateFontIndirectW(wide);
}
handle w_CreateFontA(int height, int width, int escapement, int orientation, int weight, uint32_t italic, uint32_t underline,
                     uint32_t strike, uint32_t charset, uint32_t out, uint32_t clip, uint32_t quality, uint32_t pitch, const char *face) {
    utf16 *w = bl_widen(face ? face : "");
    handle h = w_CreateFontW(height, width, escapement, orientation, weight, italic, underline, strike, charset, out, clip, quality, pitch, w);
    free(w);
    return h;
}
int w_TextOutA(handle dc, int x, int y, const char *s, int n) {
    utf16 *w = wide_text(s, &n);
    int r = w_TextOutW(dc, x, y, w, n);
    free(w);
    return r;
}
int w_ExtTextOutA(handle dc, int x, int y, uint32_t options, const rect *area, const char *s, uint32_t count, const int *gaps) {
    int n = s ? count : 0;
    utf16 *w = s ? wide_text(s, &n) : NULL;
    int r = w_ExtTextOutW(dc, x, y, options, area, w, n, gaps);
    free(w);
    return r;
}
int w_DrawTextA(handle dc, const char *s, int n, rect *area, uint32_t flags) {
    utf16 *w = wide_text(s, &n);
    int r = w_DrawTextW(dc, w, n, area, flags);
    free(w);
    return r;
}
int w_GetTextExtentPoint32A(handle dc, const char *s, int n, point *to) {
    utf16 *w = wide_text(s, &n);
    int r = w_GetTextExtentPoint32W(dc, w, n, to);
    free(w);
    return r;
}
int w_GetTextExtentExPointA(handle dc, const char *s, int n, int room, int *fits, int *widths, point *size) {
    utf16 *w = wide_text(s, &n);
    int r = w_GetTextExtentExPointW(dc, w, n, room, fits, widths, size);
    free(w);
    return r;
}
int w_GetTextMetricsA(handle dc, uint8_t *to) {
    int32_t wide[15];
    if (!w_GetTextMetricsW(dc, wide)) return 0;
    memcpy(to, wide, 44);
    // The first, last, default and break characters, and five single bytes.
    memcpy(to + 44, (uint8_t[12]){32, 255, 31, 32}, 12);
    return 1;
}
int w_GetTextFaceA(handle dc, int room, char *to) {
    utf16 w[64];
    if (!w_GetTextFaceW(dc, 64, w)) return 0;
    char *s = bl_narrow(w);
    int n = strlen(s) + 1;
    if (to && room > 0) snprintf(to, room, "%s", s), n = MIN(n, room);
    free(s);
    return n;
}
int w_GetObjectA(handle h, int size, void *to) {
    if (kind_of(h) != FONT) return w_GetObjectW(h, size, to);
    if (!to) return 60;
    uint8_t wide[94] = {0}, narrow[60] = {0};
    w_GetObjectW(h, 92, wide);
    memcpy(narrow, wide, 28);
    char *face = bl_narrow((const utf16 *)(wide + 28));
    snprintf((char *)narrow + 28, 32, "%s", face);
    free(face);
    size = MIN(size, 60);
    memcpy(to, narrow, size);
    return size;
}
static int enumerate_narrow(const char *face, uint64_t f, int64_t parameter) {
    utf16 *w = face ? bl_widen(face) : NULL;
    int r = enumerate(w, f, parameter, true);
    free(w);
    return r;
}
int w_EnumFontFamiliesExA(handle dc, const char *wanted, uint64_t f, int64_t parameter, uint32_t flags) {
    return enumerate_narrow(wanted ? wanted + 28 : NULL, f, parameter);
}
int w_EnumFontFamiliesA(handle dc, const char *family, uint64_t f, int64_t parameter) { return enumerate_narrow(family, f, parameter); }
int w_AddFontResourceA(const char *file) {
    utf16 *w = bl_widen(file);
    int r = w_AddFontResourceW(w);
    free(w);
    return r;
}

// ---- As 32-bit programs have them too --------------------------------------

struct described_bitmap { int32_t type, width, height, stride; uint16_t planes, depth; stored bits; };
handle w_CreateBitmapIndirect(const struct described_bitmap *b) {
    return w_CreateBitmap(b->width, b->height, b->planes, b->depth, unstored(b->bits));
}
