// GDI+: shapes with smooth edges, drawn with CoreGraphics.
//
//= i32 GdiplusStartup(ptr, ptr, ptr)
//= void GdiplusShutdown(i64) = gp_nothing
//= ptr GdipAlloc(i64) = malloc
//= void GdipFree(ptr) = free
//= i32 GdipCreateFromHDC(i64, ptr)
//= i32 GdipGetImageGraphicsContext(ptr, ptr)
//= i32 GdipDeleteGraphics(ptr)
//= i32 GdipFlush(ptr, i32) => 0
//= i32 GdipSaveGraphics(ptr, ptr)
//= i32 GdipRestoreGraphics(ptr, i32)
//= i32 GdipGraphicsClear(ptr, i32)
//= i32 GdipSetSmoothingMode(ptr, i32)
//= i32 GdipSetPixelOffsetMode(ptr, i32)
//= i32 GdipSetInterpolationMode|GdipSetCompositingQuality|GdipSetTextRenderingHint(ptr, i32) => 0
//= i32 GdipSetCompositingMode(ptr, i32)
//= i32 GdipTranslateWorldTransform(ptr, float, float, i32)
//= i32 GdipScaleWorldTransform(ptr, float, float, i32)
//= i32 GdipRotateWorldTransform(ptr, float, i32)
//= i32 GdipResetWorldTransform(ptr)
//= i32 GdipSetClipPath(ptr, ptr, i32)
//= i32 GdipSetClipRect(ptr, float, float, float, float, i32)
//= i32 GdipCreateSolidFill(i32, ptr)
//= i32 GdipDeleteBrush(ptr) = gp_free
//= i32 GdipCreatePen1(i32, float, i32, ptr)
//= i32 GdipSetPenStartCap|GdipSetPenEndCap(ptr, i32) = gp_pen_cap
//= i32 GdipSetPenLineJoin(ptr, i32) = gp_pen_join
//= i32 GdipDeletePen(ptr) = gp_free
//= i32 GdipCreatePath(i32, ptr)
//= i32 GdipDeletePath(ptr)
//= i32 GdipResetPath(ptr)
//= i32 GdipStartPathFigure(ptr)
//= i32 GdipClosePathFigure(ptr)
//= i32 GdipAddPathLine(ptr, float, float, float, float)
//= i32 GdipAddPathBezier(ptr, float, float, float, float, float, float, float, float)
//= i32 GdipAddPathArc(ptr, float, float, float, float, float, float)
//= i32 GdipAddPathEllipse(ptr, float, float, float, float)
//= i32 GdipAddPathRectangle(ptr, float, float, float, float)
//= i32 GdipAddPathPath(ptr, ptr, i32)
//= i32 GdipCreatePathIter(ptr, ptr)
//= i32 GdipDeletePathIter(ptr)
//= i32 GdipPathIterNextSubpathPath(ptr, ptr, ptr, ptr)
//= i32 GdipDrawPath(ptr, ptr, ptr)
//= i32 GdipFillPath(ptr, ptr, ptr)
//= i32 GdipDrawLine(ptr, ptr, float, float, float, float)
//= i32 GdipDrawEllipse(ptr, ptr, float, float, float, float)
//= i32 GdipDrawRectangle(ptr, ptr, float, float, float, float)
//= i32 GdipFillEllipse(ptr, ptr, float, float, float, float)
//= i32 GdipFillRectangle(ptr, ptr, float, float, float, float)
//= i32 GdipFillRectangleI(ptr, ptr, i32, i32, i32, i32)
//= i32 GdipCreateBitmapFromScan0(i32, i32, i32, i32, ptr, ptr)
//= i32 GdipGetImageWidth(ptr, ptr)
//= i32 GdipGetImageHeight(ptr, ptr)
//= i32 GdipDisposeImage(ptr)
//= i32 GdipDrawImageRectI(ptr, ptr, i32, i32, i32, i32)
//= i32 GdipBitmapLockBits(ptr, ptr, i32, i32, ptr)
//= i32 GdipBitmapUnlockBits(ptr, ptr)
//= i32 GdipDrawLines(ptr, ptr, ptr, i32)
//= i32 GdipFillPolygon(ptr, ptr, ptr, i32, i32)
//= i32 GdipCreateMatrix(ptr)
//= i32 GdipDeleteMatrix(ptr)
//= i32 GdipTranslateMatrix(ptr, float, float, i32)
//= i32 GdipScaleMatrix(ptr, float, float, i32)
//= i32 GdipTransformPath(ptr, ptr)
//= i32 GdipSetClipRectI(ptr, i32, i32, i32, i32, i32)
//= i32 GdipSetPenDashArray(ptr, ptr, i32) => 0
//= i32 GdiplusNotificationHook(ptr)
//= void GdiplusNotificationUnhook(i64) = gp_nothing
//= i32 GdipCreateFromHDC2(i64, ptr, ptr)
//= i32 GdipCreateFromHWND(i64, ptr)
//= i32 GdipCreateFromHWNDICM(i64, ptr) = w_GdipCreateFromHWND
//= i32 GdipGetDC(ptr, ptr)
//= i32 GdipReleaseDC(ptr, i64) => 0
//= i32 GdipSetPageUnit(ptr, i32) => 0
//= i32 GdipSetPageScale(ptr, float) => 0
//= i32 GdipSetTextContrast(ptr, i32) => 0
//= i32 GdipGetDpiX|GdipGetDpiY(ptr, ptr) = gp_dpi
//= i32 GdipBeginContainer2(ptr, ptr) = w_GdipSaveGraphics
//= i32 GdipEndContainer(ptr, i32) = w_GdipRestoreGraphics
//= i32 GdipRotateMatrix(ptr, float, i32)
//= i32 GdipSetWorldTransform(ptr, ptr)
//= i32 GdipCreateMatrix2(float, float, float, float, float, float, ptr)
//= i32 GdipResetClip(ptr)
//= i32 GdipSetSolidFillColor(ptr, i32)
//= i32 GdipCreateLineBrush(ptr, ptr, i32, i32, i32, ptr)
//= i32 GdipCreateLineBrushI(ptr, ptr, i32, i32, i32, ptr)
//= i32 GdipCreateLineBrushFromRect(ptr, i32, i32, i32, i32, ptr)
//= i32 GdipCreateLineBrushFromRectI(ptr, i32, i32, i32, i32, ptr)
//= i32 GdipCloneBrush(ptr, ptr)
//= i32 GdipClonePen(ptr, ptr)
//= i32 GdipClonePath(ptr, ptr)
//= i32 GdipDeleteFont|GdipDeleteFontFamily|GdipDeleteStringFormat|GdipDisposeImageAttributes(ptr) = gp_free
//= i32 GdipCreatePen2(ptr, float, i32, ptr)
//= i32 GdipSetPenWidth(ptr, float)
//= i32 GdipSetPenColor(ptr, i32)
//= i32 GdipSetPenDashStyle|GdipSetPenMode(ptr, i32) => 0
//= i32 GdipSetPenMiterLimit(ptr, float) => 0
//= i32 GdipDrawRectangleI(ptr, ptr, i32, i32, i32, i32)
//= i32 GdipFillEllipseI(ptr, ptr, i32, i32, i32, i32)
//= i32 GdipDrawEllipseI(ptr, ptr, i32, i32, i32, i32)
//= i32 GdipFillRectangles(ptr, ptr, ptr, i32)
//= i32 GdipFillRectanglesI(ptr, ptr, ptr, i32)
//= i32 GdipDrawRectangles(ptr, ptr, ptr, i32)
//= i32 GdipDrawRectanglesI(ptr, ptr, ptr, i32)
//= i32 GdipDrawLineI(ptr, ptr, i32, i32, i32, i32)
//= i32 GdipDrawLinesI(ptr, ptr, ptr, i32)
//= i32 GdipDrawPolygon|GdipDrawClosedCurve(ptr, ptr, ptr, i32) = w_GdipDrawPolygon
//= i32 GdipDrawPolygonI(ptr, ptr, ptr, i32)
//= i32 GdipFillPolygonI(ptr, ptr, ptr, i32, i32)
//= i32 GdipFillPolygon2(ptr, ptr, ptr, i32)
//= i32 GdipFillPolygon2I(ptr, ptr, ptr, i32)
//= i32 GdipDrawArc(ptr, ptr, float, float, float, float, float, float)
//= i32 GdipDrawArcI(ptr, ptr, i32, i32, i32, i32, float, float)
//= i32 GdipFillPie(ptr, ptr, float, float, float, float, float, float)
//= i32 GdipFillPieI(ptr, ptr, i32, i32, i32, i32, float, float)
//= i32 GdipDrawPie(ptr, ptr, float, float, float, float, float, float)
//= i32 GdipDrawBeziers(ptr, ptr, ptr, i32)
//= i32 GdipDrawBezier(ptr, ptr, float, float, float, float, float, float, float, float)
//= i32 GdipClosePathFigures(ptr) = w_GdipClosePathFigure
//= i32 GdipAddPathLineI(ptr, i32, i32, i32, i32)
//= i32 GdipAddPathArcI(ptr, i32, i32, i32, i32, float, float)
//= i32 GdipAddPathRectangleI(ptr, i32, i32, i32, i32)
//= i32 GdipAddPathEllipseI(ptr, i32, i32, i32, i32)
//= i32 GdipAddPathPolygon(ptr, ptr, i32)
//= i32 GdipAddPathPolygonI(ptr, ptr, i32)
//= i32 GdipCreateBitmapFromHBITMAP(i64, i64, ptr)
//= i32 GdipCreateHBITMAPFromBitmap(ptr, ptr, i32)
//= i32 GdipCreateBitmapFromFile|GdipCreateBitmapFromFileICM|GdipLoadImageFromFile|GdipLoadImageFromFileICM(wpath, ptr) = gp_load_file
//= i32 GdipCreateBitmapFromStream|GdipCreateBitmapFromStreamICM|GdipLoadImageFromStream|GdipLoadImageFromStreamICM(ptr, ptr) = gp_load_stream
//= i32 GdipCreateBitmapFromResource(ptr, ptr, ptr)
//= i32 GdipSaveImageToFile(ptr, ptr, ptr, ptr) => 6
//= i32 GdipCloneImage(ptr, ptr)
//= i32 GdipGetImagePixelFormat(ptr, ptr)
//= i32 GdipGetImageDimension(ptr, ptr, ptr)
//= i32 GdipBitmapGetPixel(ptr, i32, i32, ptr)
//= i32 GdipBitmapSetPixel(ptr, i32, i32, i32)
//= i32 GdipDrawImage(ptr, ptr, float, float)
//= i32 GdipDrawImageI(ptr, ptr, i32, i32)
//= i32 GdipDrawImageRect(ptr, ptr, float, float, float, float)
//= i32 GdipDrawImagePointRect(ptr, ptr, float, float, float, float, float, float, i32)
//= i32 GdipDrawImagePointRectI(ptr, ptr, i32, i32, i32, i32, i32, i32, i32)
//= i32 GdipDrawImageRectRect(ptr, ptr, float, float, float, float, float, float, float, float, i32, ptr, ptr, ptr)
//= i32 GdipDrawImageRectRectI(ptr, ptr, i32, i32, i32, i32, i32, i32, i32, i32, i32, ptr, ptr, ptr)
//= i32 GdipDrawImagePoints(ptr, ptr, ptr, i32)
// How an image's colors are changed as it is drawn is not followed.
//= i32 GdipCreateImageAttributes(ptr)
//= i32 GdipSetImageAttributesWrapMode(ptr, i32, i32, i32) => 0
//= i32 GdipSetImageAttributesColorMatrix(ptr, i32, i32, ptr, ptr, i32) => 0
//= i32 GdipCreateFontFamilyFromName(ptr, ptr, ptr)
//= i32 GdipGetGenericFontFamilySansSerif(ptr)
//= i32 GdipGetGenericFontFamilySerif(ptr)
//= i32 GdipGetGenericFontFamilyMonospace(ptr)
//= i32 GdipCreateFont(ptr, float, i32, i32, ptr)
//= i32 GdipCreateFontFromDC(i64, ptr)
//= i32 GdipCreateStringFormat(i32, i32, ptr)
//= i32 GdipStringFormatGetGenericDefault|GdipStringFormatGetGenericTypographic(ptr) = gp_plain_format
//= i32 GdipSetStringFormatAlign(ptr, i32)
//= i32 GdipSetStringFormatLineAlign(ptr, i32)
//= i32 GdipSetStringFormatFlags|GdipSetStringFormatTrimming|GdipSetStringFormatHotkeyPrefix(ptr, i32) => 0
//= i32 GdipDrawString(ptr, ptr, i32, ptr, ptr, ptr, ptr)
//= i32 GdipMeasureString(ptr, ptr, i32, ptr, ptr, ptr, ptr, ptr, ptr)
// Regions of GDI are not made into GDI+'s: what is drawn is not clipped by one.
//= i32 GdipCreateRegionHrgn(i64, ptr)
//= i32 GdipSetClipRegion(ptr, ptr, i32) => 0
//= i32 GdipFillRegion(ptr, ptr, ptr) => 0
//= i32 GdipDeleteRegion(ptr) => 0
//= i32 GdipCreateFontFromLogfontA(i64, ptr, ptr) => 3
//= i32 GdipImageRotateFlip(ptr, i32) => 0

#include "windows_api.h"

struct graphics {
    CGContextRef cg;
    // As the context was at first, apart from the program's transform.
    CGAffineTransform base;
    // Whether the middle of a pixel is at whole coordinates.
    bool centred, smooth, copy;
    int saved;
    // The device context drawn through, if any.
    handle dc;
};
// A color, or with `linear` from a point and a color to another, over and over.
struct brush { uint32_t color; bool linear; CGPoint from, to; uint32_t end; };
struct pen { struct brush paint; float width; int cap, join; };
struct path {
    CGMutablePathRef cg;
    bool winding, open;
};
struct iterator { CGMutablePathRef *parts; bool *closed; int count, at; };

void gp_nothing(uint64_t token) {}
int gp_free(void *p) {
    free(p);
    return 0;
}
#ifdef BL32
extern uint32_t bl_named(const char *name) __asm("_bl32.named");
#endif
int w_GdiplusNotificationHook(stored *token) {
    if (token) *token = 1;
    return 0;
}
int gp_dpi(struct graphics *g, float *to) {
    *to = 96;
    return 0;
}
int w_GdiplusStartup(stored *token, const uint32_t *input, stored *output) {
    *token = 1;
    if (output) memset(output, 0, 2 * sizeof(stored));
#ifdef BL32
    // A program that asks for no thread of GDI+'s own is given what to call
    // before and after its messages instead.
    if (output && input && input[2]) {
        output[0] = bl_named("GdiplusNotificationHook");
        output[1] = bl_named("GdiplusNotificationUnhook");
    }
#endif
    return 0;
}

// ---- Graphics --------------------------------------------------------------

static struct graphics *new_graphics(CGContextRef cg) {
    struct graphics *g = calloc(1, sizeof *g);
    *g = (struct graphics){.cg = cg, .base = CGContextGetCTM(cg), .centred = true};
    // Below all, so that the clip can be taken back.
    CGContextSaveGState(cg);
    CGContextSetShouldAntialias(cg, false);
    CGContextSetInterpolationQuality(cg, kCGInterpolationHigh);
    return g;
}
int w_GdipCreateFromHDC(handle h, stored *to) {
    struct dc *d = object_of(h, DC);
    CGContextRef cg = d ? independent_context(d) : NULL;
    if (!cg) return 2;
    struct graphics *g = new_graphics(cg);
    g->dc = h;
    *to = as_stored(g);
    return 0;
}
int w_GdipGetImageGraphicsContext(struct bitmap *b, stored *to) {
    *to = as_stored(new_graphics(bitmap_context(b)));
    return 0;
}
int w_GdipDeleteGraphics(struct graphics *g) {
    if (!g) return 2;
    CGContextRelease(g->cg);
    free(g);
    return 0;
}
// Restoring one state drops those saved after it.
int w_GdipSaveGraphics(struct graphics *g, uint32_t *state) {
    CGContextSaveGState(g->cg);
    *state = ++g->saved;
    return 0;
}
int w_GdipRestoreGraphics(struct graphics *g, uint32_t state) {
    for (; g->saved >= (int)state && g->saved; g->saved--) CGContextRestoreGState(g->cg);
    return 0;
}
int w_GdipSetSmoothingMode(struct graphics *g, int mode) {
    // High quality and both kinds of smoothing.
    g->smooth = mode == 2 || mode >= 4;
    CGContextSetShouldAntialias(g->cg, g->smooth);
    return 0;
}
int w_GdipSetPixelOffsetMode(struct graphics *g, int mode) {
    g->centred = mode != 2 && mode != 4;
    return 0;
}
int w_GdipSetCompositingMode(struct graphics *g, int mode) {
    g->copy = mode == 1;
    CGContextSetBlendMode(g->cg, g->copy ? kCGBlendModeCopy : kCGBlendModeNormal);
    return 0;
}

// A new transform goes in front of the others, or behind them if `order` is 1.
static int transform(struct graphics *g, CGAffineTransform t, int order) {
    if (order == 0) {
        CGContextConcatCTM(g->cg, t);
        return 0;
    }
    CGAffineTransform now = CGContextGetCTM(g->cg);
    CGAffineTransform world = CGAffineTransformConcat(now, CGAffineTransformInvert(g->base));
    CGContextConcatCTM(g->cg, CGAffineTransformInvert(now));
    CGContextConcatCTM(g->cg, CGAffineTransformConcat(CGAffineTransformConcat(world, t), g->base));
    return 0;
}
int w_GdipTranslateWorldTransform(struct graphics *g, float x, float y, int order) {
    return transform(g, CGAffineTransformMakeTranslation(x, y), order);
}
int w_GdipScaleWorldTransform(struct graphics *g, float x, float y, int order) {
    return transform(g, CGAffineTransformMakeScale(x, y), order);
}
int w_GdipRotateWorldTransform(struct graphics *g, float degrees, int order) {
    return transform(g, CGAffineTransformMakeRotation(degrees * M_PI / 180), order);
}
int w_GdipResetWorldTransform(struct graphics *g) {
    CGContextConcatCTM(g->cg, CGAffineTransformInvert(CGContextGetCTM(g->cg)));
    CGContextConcatCTM(g->cg, g->base);
    return 0;
}

static void use(struct graphics *g, uint32_t argb) {
    static CGColorSpaceRef space;
    if (!space) space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGFloat v[4] = {(argb >> 16 & 255) / 255.0, (argb >> 8 & 255) / 255.0, (argb & 255) / 255.0, (argb >> 24) / 255.0};
    CGColorRef c = CGColorCreate(space, v);
    CGContextSetFillColorWithColor(g->cg, c);
    CGContextSetStrokeColorWithColor(g->cg, c);
    CGColorRelease(c);
}
int w_GdipGraphicsClear(struct graphics *g, uint32_t argb) {
    CGContextSaveGState(g->cg);
    use(g, argb);
    CGContextSetBlendMode(g->cg, kCGBlendModeCopy);
    CGContextFillRect(g->cg, CGContextGetClipBoundingBox(g->cg));
    CGContextRestoreGState(g->cg);
    return 0;
}

int w_GdipResetClip(struct graphics *g) {
    // With states that were saved, what is clipped by them stays.
    if (g->saved) return 0;
    CGAffineTransform now = CGContextGetCTM(g->cg);
    CGContextRestoreGState(g->cg);
    CGContextSaveGState(g->cg);
    CGContextConcatCTM(g->cg, CGAffineTransformInvert(CGContextGetCTM(g->cg)));
    CGContextConcatCTM(g->cg, now);
    CGContextSetShouldAntialias(g->cg, g->smooth);
    CGContextSetBlendMode(g->cg, g->copy ? kCGBlendModeCopy : kCGBlendModeNormal);
    return 0;
}

// Only the modes that make the clip smaller: replacing one that is as large as
// the picture, and intersecting.
int w_GdipSetClipPath(struct graphics *g, struct path *p, int mode) {
    if (mode > 1) return 6;
    CGContextAddPath(g->cg, p->cg);
    if (p->winding) CGContextClip(g->cg);
    else CGContextEOClip(g->cg);
    return 0;
}
int w_GdipSetClipRect(struct graphics *g, float x, float y, float w, float h, int mode) {
    // `CombineMode`: replace, intersect, union, xor, exclude.
    if (mode == 4) {
        CGContextAddRect(g->cg, CGContextGetClipBoundingBox(g->cg));
        CGContextAddRect(g->cg, CGRectMake(x, y, w, h));
        CGContextEOClip(g->cg);
        return 0;
    }
    if (mode > 1) return 6;
    if (mode == 0) w_GdipResetClip(g);
    CGContextClipToRect(g->cg, CGRectMake(x, y, w, h));
    return 0;
}

// ---- Tools -----------------------------------------------------------------

int w_GdipCreateSolidFill(uint32_t argb, stored *to) {
    struct brush *b = calloc(1, sizeof *b);
    b->color = argb;
    *to = as_stored(b);
    return 0;
}
int w_GdipCreatePen1(uint32_t argb, float width, int unit, stored *to) {
    struct pen *p = malloc(sizeof *p);
    *p = (struct pen){{argb}, width, 0, 0};
    *to = as_stored(p);
    return 0;
}
int gp_pen_cap(struct pen *p, int cap) {
    p->cap = cap;
    return 0;
}
int gp_pen_join(struct pen *p, int join) {
    p->join = join;
    return 0;
}

// ---- Paths -----------------------------------------------------------------

static struct path *new_path(CGMutablePathRef cg, bool winding) {
    struct path *p = calloc(1, sizeof *p);
    *p = (struct path){cg, winding, false};
    return p;
}
int w_GdipCreatePath(int fill, stored *to) {
    *to = as_stored(new_path(CGPathCreateMutable(), fill));
    return 0;
}
int w_GdipDeletePath(struct path *p) {
    if (!p) return 2;
    CGPathRelease(p->cg);
    free(p);
    return 0;
}
int w_GdipResetPath(struct path *p) {
    CGPathRelease(p->cg);
    p->cg = CGPathCreateMutable();
    p->open = false;
    return 0;
}
int w_GdipStartPathFigure(struct path *p) {
    p->open = false;
    return 0;
}
int w_GdipClosePathFigure(struct path *p) {
    if (p->open) CGPathCloseSubpath(p->cg);
    p->open = false;
    return 0;
}
// A line joins what follows to the figure.
static void begin(struct path *p, CGFloat x, CGFloat y) {
    if (!p->open) {
        CGPathMoveToPoint(p->cg, NULL, x, y);
    } else {
        CGPoint at = CGPathGetCurrentPoint(p->cg);
        if (at.x != x || at.y != y) CGPathAddLineToPoint(p->cg, NULL, x, y);
    }
    p->open = true;
}
int w_GdipAddPathLine(struct path *p, float x1, float y1, float x2, float y2) {
    begin(p, x1, y1);
    CGPathAddLineToPoint(p->cg, NULL, x2, y2);
    return 0;
}
int w_GdipAddPathBezier(struct path *p, float x1, float y1, float x2, float y2, float x3, float y3, float x4, float y4) {
    begin(p, x1, y1);
    CGPathAddCurveToPoint(p->cg, NULL, x2, y2, x3, y3, x4, y4);
    return 0;
}
int w_GdipAddPathArc(struct path *p, float x, float y, float w, float h, float start, float sweep) {
    double a = start * M_PI / 180, by = sweep * M_PI / 180;
    // Quarters at most, each a curve on the unit circle.
    int n = MAX(1, (int)ceil(fabs(by) / (M_PI / 2) - 1e-6));
    double cx = x + w / 2, cy = y + h / 2, rx = w / 2, ry = h / 2, step = by / n, k = 4.0 / 3 * tan(step / 4);
    begin(p, cx + rx * cos(a), cy + ry * sin(a));
    for (int i = 0; i < n; i++, a += step) {
        double b = a + step;
        CGPathAddCurveToPoint(p->cg, NULL, cx + rx * (cos(a) - k * sin(a)), cy + ry * (sin(a) + k * cos(a)),
                              cx + rx * (cos(b) + k * sin(b)), cy + ry * (sin(b) - k * cos(b)), cx + rx * cos(b), cy + ry * sin(b));
    }
    return 0;
}
int w_GdipAddPathEllipse(struct path *p, float x, float y, float w, float h) {
    CGPathAddEllipseInRect(p->cg, NULL, CGRectMake(x, y, w, h));
    p->open = false;
    return 0;
}
int w_GdipAddPathRectangle(struct path *p, float x, float y, float w, float h) {
    CGPathAddRect(p->cg, NULL, CGRectMake(x, y, w, h));
    p->open = false;
    return 0;
}
int w_GdipAddPathPath(struct path *p, const struct path *other, int connect) {
    CGPathAddPath(p->cg, NULL, other->cg);
    p->open = other->open;
    return 0;
}

int w_GdipCreatePathIter(stored *to, struct path *p) {
    struct iterator *i = calloc(1, sizeof *i);
    *to = as_stored(i);
    if (!p) return 0;
    CGPathApplyWithBlock(p->cg, ^(const CGPathElement *e) {
        if (e->type == kCGPathElementMoveToPoint || !i->count) {
            i->parts = realloc(i->parts, (i->count + 1) * sizeof *i->parts);
            i->closed = realloc(i->closed, (i->count + 1) * sizeof *i->closed);
            i->closed[i->count] = false;
            i->parts[i->count++] = CGPathCreateMutable();
        }
        CGMutablePathRef part = i->parts[i->count - 1];
        const CGPoint *q = e->points;
        switch (e->type) {
        case kCGPathElementMoveToPoint: CGPathMoveToPoint(part, NULL, q[0].x, q[0].y); break;
        case kCGPathElementAddLineToPoint: CGPathAddLineToPoint(part, NULL, q[0].x, q[0].y); break;
        case kCGPathElementAddQuadCurveToPoint: CGPathAddQuadCurveToPoint(part, NULL, q[0].x, q[0].y, q[1].x, q[1].y); break;
        case kCGPathElementAddCurveToPoint: CGPathAddCurveToPoint(part, NULL, q[0].x, q[0].y, q[1].x, q[1].y, q[2].x, q[2].y); break;
        case kCGPathElementCloseSubpath: CGPathCloseSubpath(part); i->closed[i->count - 1] = true; break;
        }
    });
    return 0;
}
int w_GdipDeletePathIter(struct iterator *i) {
    if (!i) return 2;
    for (int n = 0; n < i->count; n++) CGPathRelease(i->parts[n]);
    free(i->parts);
    free(i->closed);
    free(i);
    return 0;
}
// The number of points of the next figure, or 0 after the last.
int w_GdipPathIterNextSubpathPath(struct iterator *i, int *count, struct path *p, int *closed) {
    *count = 0;
    *closed = 0;
    if (i->at >= i->count) return 0;
    if (p) {
        CGPathRelease(p->cg);
        p->cg = CGPathCreateMutableCopy(i->parts[i->at]);
        p->open = !i->closed[i->at];
    }
    __block int n = 0;
    CGPathApplyWithBlock(i->parts[i->at], ^(const CGPathElement *e) {
        static const int points[] = {1, 1, 2, 3, 0};
        n += points[e->type];
    });
    *count = n;
    *closed = i->closed[i->at++];
    return 0;
}

// ---- Drawing ---------------------------------------------------------------

static void enter(struct graphics *g, uint32_t argb) {
    CGContextSaveGState(g->cg);
    use(g, argb);
    if (g->centred) {
        // Half a pixel, whatever the scale.
        CGAffineTransform t = CGContextGetCTM(g->cg);
        double x = hypot(t.a, t.b), y = hypot(t.c, t.d);
        if (x && y) CGContextTranslateCTM(g->cg, 0.5 / x, 0.5 / y);
    }
}
// A gradient over all that is clipped to, repeated as often as it takes.
static void gradient(struct graphics *g, const struct brush *b) {
    double dx = b->to.x - b->from.x, dy = b->to.y - b->from.y, length = dx * dx + dy * dy;
    CGRect box = CGContextGetClipBoundingBox(g->cg);
    if (!length || CGRectIsEmpty(box)) {
        use(g, b->color);
        CGContextFillRect(g->cg, box);
        return;
    }
    double low = INFINITY, high = -INFINITY;
    for (int i = 0; i < 4; i++) {
        double x = i & 1 ? CGRectGetMaxX(box) : CGRectGetMinX(box), y = i & 2 ? CGRectGetMaxY(box) : CGRectGetMinY(box);
        double at = ((x - b->from.x) * dx + (y - b->from.y) * dy) / length;
        low = fmin(low, at), high = fmax(high, at);
    }
    int first = floor(low), periods = MIN(256, MAX(1, (int)ceil(high) - first));
    CGFloat *colors = malloc(periods * 8 * sizeof *colors), *places = malloc(periods * 2 * sizeof *places);
    for (int i = 0; i < periods * 2; i++) {
        uint32_t argb = i & 1 ? b->end : b->color;
        CGFloat v[4] = {(argb >> 16 & 255) / 255.0, (argb >> 8 & 255) / 255.0, (argb & 255) / 255.0, (argb >> 24) / 255.0};
        memcpy(colors + 4 * i, v, sizeof v);
        places[i] = (double)((i + 1) / 2) / periods;
    }
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGGradientRef made = CGGradientCreateWithColorComponents(space, colors, places, periods * 2);
    CGContextDrawLinearGradient(g->cg, made, CGPointMake(b->from.x + first * dx, b->from.y + first * dy),
                                CGPointMake(b->from.x + (first + periods) * dx, b->from.y + (first + periods) * dy), 0);
    CGGradientRelease(made), CGColorSpaceRelease(space);
    free(colors), free(places);
}
static int stroke(struct graphics *g, const struct pen *p, CGPathRef path) {
    static const CGLineCap caps[] = {kCGLineCapButt, kCGLineCapSquare, kCGLineCapRound};
    if (!g || !p) return 2;
    enter(g, p->paint.color);
    CGAffineTransform t = CGContextGetCTM(g->cg);
    double scale = hypot(t.a, t.b);
    CGContextSetLineWidth(g->cg, scale && p->width * scale < 1 ? 1 / scale : p->width);
    CGContextSetLineCap(g->cg, p->cap >= 0 && p->cap < 3 ? caps[p->cap] : kCGLineCapButt);
    CGContextSetLineJoin(g->cg, p->join == 1 ? kCGLineJoinBevel : p->join == 2 ? kCGLineJoinRound : kCGLineJoinMiter);
    CGContextAddPath(g->cg, path);
    if (p->paint.linear) {
        CGContextReplacePathWithStrokedPath(g->cg);
        CGContextClip(g->cg);
        gradient(g, &p->paint);
    } else {
        CGContextStrokePath(g->cg);
    }
    CGContextRestoreGState(g->cg);
    return 0;
}
static int fill(struct graphics *g, const struct brush *b, CGPathRef path, bool winding) {
    if (!g || !b) return 2;
    enter(g, b->color);
    CGContextAddPath(g->cg, path);
    if (b->linear) {
        if (winding) CGContextClip(g->cg);
        else CGContextEOClip(g->cg);
        gradient(g, b);
    } else if (winding) CGContextFillPath(g->cg);
    else CGContextEOFillPath(g->cg);
    CGContextRestoreGState(g->cg);
    return 0;
}
int w_GdipDrawPath(struct graphics *g, struct pen *pen, struct path *p) { return stroke(g, pen, p->cg); }
int w_GdipFillPath(struct graphics *g, struct brush *b, struct path *p) { return fill(g, b, p->cg, p->winding); }
int w_GdipDrawLine(struct graphics *g, struct pen *pen, float x1, float y1, float x2, float y2) {
    CGMutablePathRef p = CGPathCreateMutable();
    CGPathMoveToPoint(p, NULL, x1, y1);
    CGPathAddLineToPoint(p, NULL, x2, y2);
    stroke(g, pen, p);
    CGPathRelease(p);
    return 0;
}
int w_GdipDrawEllipse(struct graphics *g, struct pen *pen, float x, float y, float w, float h) {
    CGPathRef p = CGPathCreateWithEllipseInRect(CGRectMake(x, y, w, h), NULL);
    stroke(g, pen, p);
    CGPathRelease(p);
    return 0;
}
int w_GdipDrawRectangle(struct graphics *g, struct pen *pen, float x, float y, float w, float h) {
    CGPathRef p = CGPathCreateWithRect(CGRectMake(x, y, w, h), NULL);
    stroke(g, pen, p);
    CGPathRelease(p);
    return 0;
}
int w_GdipFillEllipse(struct graphics *g, struct brush *b, float x, float y, float w, float h) {
    CGPathRef p = CGPathCreateWithEllipseInRect(CGRectMake(x, y, w, h), NULL);
    fill(g, b, p, true);
    CGPathRelease(p);
    return 0;
}
int w_GdipFillRectangle(struct graphics *g, struct brush *b, float x, float y, float w, float h) {
    // Without smoothing whole pixels are filled.
    CGContextSaveGState(g->cg);
    use(g, b->color);
    if (b->linear) {
        CGContextClipToRect(g->cg, CGRectMake(x, y, w, h));
        gradient(g, b);
    } else {
        CGContextFillRect(g->cg, CGRectMake(x, y, w, h));
    }
    CGContextRestoreGState(g->cg);
    return 0;
}
int w_GdipFillRectangleI(struct graphics *g, struct brush *b, int x, int y, int w, int h) {
    return w_GdipFillRectangle(g, b, x, y, w, h);
}

// ---- Bitmaps ---------------------------------------------------------------
//
// Formats: 0x26200a has the colours as they are, 0xe200b multiplied by their
// alpha, and 0x22009 has no alpha. Bitmaps are kept in the second one.

enum { PLAIN = 0x26200a, MULTIPLIED = 0xe200b, OPAQUE = 0x22009, RGB24 = 0x21808, INDEXED = 0x30803 };

// What a program knows an image by, and the palette numbers of one of 8 bits.
struct known { struct bitmap *bitmap; int format; uint8_t *indices; struct known *next; };
static struct known *all_known;
static struct known *known(const struct bitmap *b) {
    for (struct known *k = all_known; k; k = k->next)
        if (k->bitmap == b) return k;
    return NULL;
}
static struct known *note(struct bitmap *b, int format) {
    struct known *k = known(b);
    if (!k) k = calloc(1, sizeof *k), k->bitmap = b, k->next = all_known, all_known = k;
    k->format = format;
    return k;
}
static void forget(struct bitmap *b) {
    for (struct known **k = &all_known; *k; k = &(*k)->next) {
        if ((*k)->bitmap != b) continue;
        struct known *gone = *k;
        *k = gone->next;
        free(gone->indices), free(gone);
        return;
    }
}
// Rows of a format without alpha into a bitmap.
static void load(struct bitmap *b, const uint8_t *from, int stride, int format) {
    for (int y = 0; y < b->height; y++) {
        const uint8_t *row = from + (ptrdiff_t)y * stride;
        uint8_t *d = b->bits + (size_t)y * b->stride;
        for (int x = 0; x < b->width; x++, d += 4) {
            if (format == RGB24) {
                memcpy(d, row + 3 * x, 3);
            } else if (format == 0x21005 || format == 0x21006 || format == 0x61007) {
                uint16_t v = row[2 * x] | row[2 * x + 1] << 8;
                int green = format == 0x21006 ? 6 : 5;
                d[0] = (v & 31) * 255 / 31;
                d[1] = (v >> 5 & ((1 << green) - 1)) * 255 / ((1 << green) - 1);
                d[2] = (v >> (5 + green) & 31) * 255 / 31;
            } else {
                d[0] = d[1] = d[2] = 0;
            }
            d[3] = 255;
        }
    }
}

static void convert(const uint8_t *from, int from_stride, int from_format, uint8_t *to, int to_stride, int to_format, int w, int h) {
    for (int y = 0; y < h; y++) {
        const uint8_t *s = from + (ptrdiff_t)y * from_stride;
        uint8_t *d = to + (ptrdiff_t)y * to_stride;
        for (int x = 0; x < w; x++, s += 4, d += 4) {
            int a = from_format == OPAQUE || to_format == OPAQUE ? 255 : s[3];
            for (int c = 0; c < 3; c++) {
                int v = s[c];
                if (from_format == PLAIN && to_format == MULTIPLIED) v = (v * a + 127) / 255;
                if (from_format == MULTIPLIED && to_format == PLAIN && a) v = MIN(255, (v * 255 + a / 2) / a);
                d[c] = v;
            }
            d[3] = a;
        }
    }
}
int w_GdipCreateBitmapFromScan0(int w, int h, int stride, int format, uint8_t *bits, stored *to) {
    *to = 0;
    if (w <= 0 || h <= 0) return 2;
    if (format != PLAIN && format != MULTIPLIED && format != OPAQUE) {
        struct bitmap *made = new_bitmap(w, h, NULL, 0, false);
        if (bits) load(made, bits, stride, format);
        note(made, format);
        *to = as_stored(made);
        return 0;
    }
    if (bits && format == MULTIPLIED && stride > 0) {
        // The program keeps drawing into its own memory.
        *to = as_stored(new_bitmap(w, h, bits, stride, false));
        return 0;
    }
    struct bitmap *made = new_bitmap(w, h, NULL, 0, false);
    note(made, format);
    *to = as_stored(made);
    if (bits) convert(bits, stride, format, made->bits, made->stride, MULTIPLIED, w, h);
    return 0;
}
int w_GdipGetImageWidth(struct bitmap *b, uint32_t *to) {
    if (!b) return 2;
    *to = b->width;
    return 0;
}
int w_GdipGetImageHeight(struct bitmap *b, uint32_t *to) {
    if (!b) return 2;
    *to = b->height;
    return 0;
}
int w_GdipDisposeImage(struct bitmap *b) {
    if (!b) return 2;
    forget(b);
    free_bitmap(b);
    return 0;
}
int w_GdipDrawImageRectI(struct graphics *g, struct bitmap *b, int x, int y, int w, int h) {
    CGContextRef cg = bitmap_context(b);
    CGImageRef image = CGBitmapContextCreateImage(cg);
    CGContextRelease(cg);
    CGContextSaveGState(g->cg);
    CGContextTranslateCTM(g->cg, x, y + h);
    CGContextScaleCTM(g->cg, 1, -1);
    CGContextDrawImage(g->cg, CGRectMake(0, 0, w, h), image);
    CGContextRestoreGState(g->cg);
    CGImageRelease(image);
    return 0;
}

struct data { uint32_t width, height; int32_t stride, format; stored bits, reserved; };
struct locked { uint8_t *bits; int x, y; bool writes; };
int w_GdipBitmapLockBits(struct bitmap *b, const int *area, uint32_t flags, int format, struct data *to) {
    int x = area ? area[0] : 0, y = area ? area[1] : 0, w = area ? area[2] : b->width, h = area ? area[3] : b->height;
    if (x < 0 || y < 0 || w <= 0 || h <= 0 || x + w > b->width || y + h > b->height) return 2;
    struct known *k = known(b);
    if (!format) format = k ? k->format : MULTIPLIED;
    if (format == INDEXED && (!k || !k->indices)) return 6;
    if (format != PLAIN && format != MULTIPLIED && format != OPAQUE && format != RGB24 && format != INDEXED) return 6;
    struct locked *l = malloc(sizeof *l);
    *l = (struct locked){NULL, x, y, flags & 2};
    to->width = w, to->height = h, to->format = format, to->reserved = as_stored(l);
    // 4 means that the program brings the memory.
    int each = format == RGB24 ? 3 : format == INDEXED ? 1 : 4;
    if (!(flags & 4)) {
        to->stride = (w * each + 3) & ~3;
        to->bits = as_stored(l->bits = calloc(h, to->stride));
    }
    if (format == INDEXED) {
        l->writes = false;
        for (int row = 0; row < h; row++)
            memcpy((uint8_t *)unstored(to->bits) + (ptrdiff_t)row * to->stride, k->indices + (size_t)(y + row) * b->width + x, w);
    } else if (format == RGB24) {
        if (flags & 1 || !(flags & 4))
            for (int row = 0; row < h; row++)
                for (int col = 0; col < w; col++)
                    memcpy((uint8_t *)unstored(to->bits) + (ptrdiff_t)row * to->stride + 3 * col,
                           b->bits + (size_t)(y + row) * b->stride + 4 * (x + col), 3);
    } else if (flags & 1 || !(flags & 4))
        convert(b->bits + (size_t)y * b->stride + x * 4, b->stride, MULTIPLIED, unstored(to->bits), to->stride, format, w, h);
    return 0;
}
int w_GdipBitmapUnlockBits(struct bitmap *b, struct data *d) {
    struct locked *l = unstored(d->reserved);
    if (!l) return 8;
    if (l->writes && d->format == RGB24)
        for (int row = 0; row < d->height; row++)
            for (int col = 0; col < d->width; col++) {
                uint8_t *p = b->bits + (size_t)(l->y + row) * b->stride + 4 * (l->x + col);
                memcpy(p, (uint8_t *)unstored(d->bits) + (ptrdiff_t)row * d->stride + 3 * col, 3);
                p[3] = 255;
            }
    else if (l->writes)
        convert(unstored(d->bits), d->stride, d->format, b->bits + (size_t)l->y * b->stride + l->x * 4, b->stride, MULTIPLIED, d->width, d->height);
    free(l->bits);
    free(l);
    d->reserved = 0;
    return 0;
}

static CGMutablePathRef polygon(const float *points, int n, bool closed) {
    CGMutablePathRef p = CGPathCreateMutable();
    CGPathMoveToPoint(p, NULL, points[0], points[1]);
    for (int i = 1; i < n; i++) CGPathAddLineToPoint(p, NULL, points[2 * i], points[2 * i + 1]);
    if (closed) CGPathCloseSubpath(p);
    return p;
}
int w_GdipDrawLines(struct graphics *g, struct pen *pen, const float *points, int n) {
    if (n < 2) return 2;
    CGMutablePathRef p = polygon(points, n, false);
    stroke(g, pen, p);
    CGPathRelease(p);
    return 0;
}
int w_GdipFillPolygon(struct graphics *g, struct brush *b, const float *points, int n, int mode) {
    if (n < 3) return 2;
    CGMutablePathRef p = polygon(points, n, true);
    fill(g, b, p, mode == 1);
    CGPathRelease(p);
    return 0;
}
int w_GdipCreateMatrix(stored *to) {
    CGAffineTransform *m = malloc(sizeof *m);
    *m = CGAffineTransformIdentity;
    *to = as_stored(m);
    return 0;
}
int w_GdipDeleteMatrix(CGAffineTransform *m) { return gp_free(m); }
static int combine(CGAffineTransform *m, CGAffineTransform t, int order) {
    *m = order ? CGAffineTransformConcat(*m, t) : CGAffineTransformConcat(t, *m);
    return 0;
}
int w_GdipTranslateMatrix(CGAffineTransform *m, float x, float y, int order) {
    return combine(m, CGAffineTransformMakeTranslation(x, y), order);
}
int w_GdipScaleMatrix(CGAffineTransform *m, float x, float y, int order) {
    return combine(m, CGAffineTransformMakeScale(x, y), order);
}
int w_GdipTransformPath(struct path *p, const CGAffineTransform *m) {
    if (!m) return 0;
    CGMutablePathRef changed = CGPathCreateMutableCopyByTransformingPath(p->cg, m);
    CGPathRelease(p->cg);
    p->cg = changed;
    return 0;
}
int w_GdipSetClipRectI(struct graphics *g, int x, int y, int width, int height, int mode) {
    return w_GdipSetClipRect(g, x, y, width, height, mode);
}

// ---- More of graphics ------------------------------------------------------

int w_GdipCreateFromHDC2(handle h, void *device, stored *to) { return w_GdipCreateFromHDC(h, to); }
extern uint64_t w_GetDC(uint64_t);
int w_GdipCreateFromHWND(uint64_t window, stored *to) { return w_GdipCreateFromHDC(w_GetDC(window), to); }
int w_GdipGetDC(struct graphics *g, stored *to) {
    if (!g || !g->dc) return 2;
    *to = (stored)g->dc;
    return 0;
}
int w_GdipCreateMatrix2(float a, float b, float c, float d, float e, float f, stored *to) {
    CGAffineTransform *m = malloc(sizeof *m);
    *m = CGAffineTransformMake(a, b, c, d, e, f);
    *to = as_stored(m);
    return 0;
}
int w_GdipRotateMatrix(CGAffineTransform *m, float degrees, int order) {
    return combine(m, CGAffineTransformMakeRotation(degrees * M_PI / 180), order);
}
int w_GdipSetWorldTransform(struct graphics *g, const CGAffineTransform *m) {
    w_GdipResetWorldTransform(g);
    CGContextConcatCTM(g->cg, *m);
    return 0;
}

// ---- Brushes and pens ------------------------------------------------------

int w_GdipSetSolidFillColor(struct brush *b, uint32_t argb) {
    *b = (struct brush){argb};
    return 0;
}
static int linear(CGPoint from, CGPoint to, uint32_t a, uint32_t b, stored *out) {
    struct brush *made = malloc(sizeof *made);
    *made = (struct brush){a, true, from, to, b};
    *out = as_stored(made);
    return 0;
}
int w_GdipCreateLineBrush(const float *from, const float *to, uint32_t a, uint32_t b, int wrap, stored *out) {
    return linear(CGPointMake(from[0], from[1]), CGPointMake(to[0], to[1]), a, b, out);
}
int w_GdipCreateLineBrushI(const int *from, const int *to, uint32_t a, uint32_t b, int wrap, stored *out) {
    return linear(CGPointMake(from[0], from[1]), CGPointMake(to[0], to[1]), a, b, out);
}
// Across, down, or from corner to corner of a box.
static int line_in(double x, double y, double w, double h, uint32_t a, uint32_t b, int mode, stored *out) {
    CGPoint from = CGPointMake(mode == 3 ? x + w : x, y);
    CGPoint to = CGPointMake(mode == 1 ? x : mode == 3 ? x : x + w, mode == 0 ? y : y + h);
    return linear(from, to, a, b, out);
}
int w_GdipCreateLineBrushFromRect(const float *r, uint32_t a, uint32_t b, int mode, int wrap, stored *out) {
    return line_in(r[0], r[1], r[2], r[3], a, b, mode, out);
}
int w_GdipCreateLineBrushFromRectI(const int *r, uint32_t a, uint32_t b, int mode, int wrap, stored *out) {
    return line_in(r[0], r[1], r[2], r[3], a, b, mode, out);
}
static int cloned(const void *from, size_t size, stored *to) {
    if (!from) return 2;
    *to = as_stored(memcpy(malloc(size), from, size));
    return 0;
}
int w_GdipCloneBrush(const struct brush *b, stored *to) { return cloned(b, sizeof *b, to); }
int w_GdipClonePen(const struct pen *p, stored *to) { return cloned(p, sizeof *p, to); }
int w_GdipClonePath(const struct path *p, stored *to) {
    struct path *made = new_path(CGPathCreateMutableCopy(p->cg), p->winding);
    made->open = p->open;
    *to = as_stored(made);
    return 0;
}
int w_GdipCreatePen2(const struct brush *b, float width, int unit, stored *to) {
    if (!b) return 2;
    struct pen *p = malloc(sizeof *p);
    *p = (struct pen){*b, width, 0, 0};
    *to = as_stored(p);
    return 0;
}
int w_GdipSetPenWidth(struct pen *p, float width) {
    p->width = width;
    return 0;
}
int w_GdipSetPenColor(struct pen *p, uint32_t argb) {
    p->paint = (struct brush){argb};
    return 0;
}

// ---- More shapes -----------------------------------------------------------

int w_GdipDrawRectangleI(struct graphics *g, struct pen *p, int x, int y, int w, int h) {
    return w_GdipDrawRectangle(g, p, x, y, w, h);
}
int w_GdipFillEllipseI(struct graphics *g, struct brush *b, int x, int y, int w, int h) {
    return w_GdipFillEllipse(g, b, x, y, w, h);
}
int w_GdipDrawEllipseI(struct graphics *g, struct pen *p, int x, int y, int w, int h) {
    return w_GdipDrawEllipse(g, p, x, y, w, h);
}
int w_GdipFillRectangles(struct graphics *g, struct brush *b, const float *r, int n) {
    for (int i = 0; i < n; i++, r += 4) w_GdipFillRectangle(g, b, r[0], r[1], r[2], r[3]);
    return 0;
}
int w_GdipFillRectanglesI(struct graphics *g, struct brush *b, const int *r, int n) {
    for (int i = 0; i < n; i++, r += 4) w_GdipFillRectangle(g, b, r[0], r[1], r[2], r[3]);
    return 0;
}
int w_GdipDrawRectangles(struct graphics *g, struct pen *p, const float *r, int n) {
    for (int i = 0; i < n; i++, r += 4) w_GdipDrawRectangle(g, p, r[0], r[1], r[2], r[3]);
    return 0;
}
int w_GdipDrawRectanglesI(struct graphics *g, struct pen *p, const int *r, int n) {
    for (int i = 0; i < n; i++, r += 4) w_GdipDrawRectangle(g, p, r[0], r[1], r[2], r[3]);
    return 0;
}
int w_GdipDrawLineI(struct graphics *g, struct pen *p, int x1, int y1, int x2, int y2) {
    return w_GdipDrawLine(g, p, x1, y1, x2, y2);
}
// The points as floats, to be freed.
static float *as_floats(const int *points, int n) {
    float *made = malloc((n > 0 ? n : 1) * 2 * sizeof *made);
    for (int i = 0; i < 2 * n; i++) made[i] = points[i];
    return made;
}
int w_GdipDrawLinesI(struct graphics *g, struct pen *p, const int *points, int n) {
    float *f = as_floats(points, n);
    int r = w_GdipDrawLines(g, p, f, n);
    free(f);
    return r;
}
int w_GdipDrawPolygon(struct graphics *g, struct pen *pen, const float *points, int n) {
    if (n < 2) return 2;
    CGMutablePathRef p = polygon(points, n, true);
    int r = stroke(g, pen, p);
    CGPathRelease(p);
    return r;
}
int w_GdipDrawPolygonI(struct graphics *g, struct pen *pen, const int *points, int n) {
    float *f = as_floats(points, n);
    int r = w_GdipDrawPolygon(g, pen, f, n);
    free(f);
    return r;
}
int w_GdipFillPolygonI(struct graphics *g, struct brush *b, const int *points, int n, int mode) {
    float *f = as_floats(points, n);
    int r = w_GdipFillPolygon(g, b, f, n, mode);
    free(f);
    return r;
}
int w_GdipFillPolygon2(struct graphics *g, struct brush *b, const float *points, int n) {
    return w_GdipFillPolygon(g, b, points, n, 0);
}
int w_GdipFillPolygon2I(struct graphics *g, struct brush *b, const int *points, int n) {
    return w_GdipFillPolygonI(g, b, points, n, 0);
}
// Part of an ellipse, or with `pie` the slice to its middle; the path is new.
static struct path *arc(float x, float y, float w, float h, float start, float sweep, bool pie) {
    struct path *p = new_path(CGPathCreateMutable(), false);
    w_GdipAddPathArc(p, x, y, w, h, start, MAX(-360, MIN(360, sweep)));
    if (pie) {
        CGPathAddLineToPoint(p->cg, NULL, x + w / 2, y + h / 2);
        CGPathCloseSubpath(p->cg);
    }
    return p;
}
static int drawn(struct graphics *g, struct pen *pen, struct path *p) {
    int r = stroke(g, pen, p->cg);
    w_GdipDeletePath(p);
    return r;
}
static int filled(struct graphics *g, struct brush *b, struct path *p) {
    int r = fill(g, b, p->cg, false);
    w_GdipDeletePath(p);
    return r;
}
int w_GdipDrawArc(struct graphics *g, struct pen *p, float x, float y, float w, float h, float start, float sweep) {
    return drawn(g, p, arc(x, y, w, h, start, sweep, false));
}
int w_GdipDrawArcI(struct graphics *g, struct pen *p, int x, int y, int w, int h, float start, float sweep) {
    return w_GdipDrawArc(g, p, x, y, w, h, start, sweep);
}
int w_GdipDrawPie(struct graphics *g, struct pen *p, float x, float y, float w, float h, float start, float sweep) {
    return drawn(g, p, arc(x, y, w, h, start, sweep, true));
}
int w_GdipFillPie(struct graphics *g, struct brush *b, float x, float y, float w, float h, float start, float sweep) {
    return filled(g, b, arc(x, y, w, h, start, sweep, true));
}
int w_GdipFillPieI(struct graphics *g, struct brush *b, int x, int y, int w, int h, float start, float sweep) {
    return w_GdipFillPie(g, b, x, y, w, h, start, sweep);
}
int w_GdipDrawBeziers(struct graphics *g, struct pen *pen, const float *f, int n) {
    if (n < 1) return 2;
    CGMutablePathRef p = CGPathCreateMutable();
    CGPathMoveToPoint(p, NULL, f[0], f[1]);
    for (int i = 1; i + 2 < n; i += 3)
        CGPathAddCurveToPoint(p, NULL, f[2 * i], f[2 * i + 1], f[2 * i + 2], f[2 * i + 3], f[2 * i + 4], f[2 * i + 5]);
    int r = stroke(g, pen, p);
    CGPathRelease(p);
    return r;
}
int w_GdipDrawBezier(struct graphics *g, struct pen *p, float a, float b, float c, float d, float e, float f, float h, float i) {
    float points[8] = {a, b, c, d, e, f, h, i};
    return w_GdipDrawBeziers(g, p, points, 4);
}
int w_GdipAddPathLineI(struct path *p, int x1, int y1, int x2, int y2) { return w_GdipAddPathLine(p, x1, y1, x2, y2); }
int w_GdipAddPathArcI(struct path *p, int x, int y, int w, int h, float start, float sweep) {
    return w_GdipAddPathArc(p, x, y, w, h, start, sweep);
}
int w_GdipAddPathRectangleI(struct path *p, int x, int y, int w, int h) { return w_GdipAddPathRectangle(p, x, y, w, h); }
int w_GdipAddPathEllipseI(struct path *p, int x, int y, int w, int h) { return w_GdipAddPathEllipse(p, x, y, w, h); }
int w_GdipAddPathPolygon(struct path *p, const float *points, int n) {
    if (n < 1) return 2;
    CGMutablePathRef made = polygon(points, n, true);
    CGPathAddPath(p->cg, NULL, made);
    CGPathRelease(made);
    p->open = false;
    return 0;
}
int w_GdipAddPathPolygonI(struct path *p, const int *points, int n) {
    float *f = as_floats(points, n);
    int r = w_GdipAddPathPolygon(p, f, n);
    free(f);
    return r;
}

// ---- Images ----------------------------------------------------------------

static struct bitmap *copy_bitmap(const struct bitmap *from, bool opaque) {
    struct bitmap *made = new_bitmap(from->width, from->height, NULL, 0, false);
    for (int y = 0; y < from->height; y++) {
        uint8_t *to = made->bits + (size_t)y * made->stride;
        memcpy(to, from->bits + (ptrdiff_t)y * from->stride, from->width * 4);
        if (opaque)
            for (int x = 0; x < from->width; x++) to[4 * x + 3] = 255;
    }
    return made;
}
int w_GdipCreateBitmapFromHBITMAP(handle h, handle palette, stored *to) {
    struct bitmap *from = object_of(h, BITMAP);
    if (!from) return 2;
    struct bitmap *made;
    if (from->depth == 32) {
        made = copy_bitmap(from, true);
    } else {
        made = new_bitmap(from->width, from->height, NULL, 0, false);
        CGContextRef in = bitmap_context(from), out = bitmap_context(made);
        CGImageRef image = CGBitmapContextCreateImage(in);
        CGContextTranslateCTM(out, 0, from->height);
        CGContextScaleCTM(out, 1, -1);
        CGContextDrawImage(out, CGRectMake(0, 0, from->width, from->height), image);
        CGImageRelease(image), CGContextRelease(in), CGContextRelease(out);
    }
    note(made, OPAQUE);
    *to = as_stored(made);
    return 0;
}
int w_GdipCreateHBITMAPFromBitmap(struct bitmap *b, stored *to, uint32_t background) {
    if (!b) return 2;
    *to = (stored)new_handle(BITMAP, copy_bitmap(b, false));
    return 0;
}
// The numbers of an 8-bit image in a bitmap file, which a lock may ask for.
static uint8_t *indices_of(const uint8_t *data, size_t length, int width, int height) {
    int32_t start, rows, bits = 0;
    if (length < 54 || data[0] != 'B' || data[1] != 'M') return NULL;
    memcpy(&start, data + 10, 4), memcpy(&rows, data + 22, 4), memcpy(&bits, data + 28, 2);
    size_t stride = (width + 3) & ~3;
    if (bits != 8 || start < 0 || start + stride * height > length) return NULL;
    uint8_t *made = malloc((size_t)width * height);
    for (int y = 0; y < height; y++)
        memcpy(made + (size_t)y * width, data + start + stride * (rows > 0 ? height - 1 - y : y), width);
    return made;
}
// An image of a file's bytes.
static int decode_picture(const uint8_t *data, size_t length, stored *to) {
    CFDataRef bytes = CFDataCreate(NULL, data, length);
    CGImageSourceRef source = CGImageSourceCreateWithData(bytes, NULL);
    CGImageRef image = source ? CGImageSourceCreateImageAtIndex(source, 0, NULL) : NULL;
    if (source) CFRelease(source);
    CFRelease(bytes);
    if (!image) return 3;
    int w = CGImageGetWidth(image), h = CGImageGetHeight(image);
    CGImageAlphaInfo alpha = CGImageGetAlphaInfo(image);
    bool opaque = alpha == kCGImageAlphaNone || alpha == kCGImageAlphaNoneSkipFirst || alpha == kCGImageAlphaNoneSkipLast;
    struct bitmap *made = new_bitmap(w, h, NULL, 0, false);
    CGContextRef cg = bitmap_context(made);
    // The colours as they are in the file.
    CGImageRef plain = CGImageCreateCopyWithColorSpace(image, CGBitmapContextGetColorSpace(cg));
    CGContextTranslateCTM(cg, 0, h);
    CGContextScaleCTM(cg, 1, -1);
    CGContextDrawImage(cg, CGRectMake(0, 0, w, h), plain ?: image);
    CGImageRelease(plain), CGImageRelease(image), CGContextRelease(cg);
    note(made, opaque ? RGB24 : PLAIN)->indices = indices_of(data, length, w, h);
    *to = as_stored(made);
    return 0;
}
int gp_load_file(const char *path, stored *to) {
    NSData *data = [[NSData alloc] initWithContentsOfFile:[NSString stringWithUTF8String:path]];
    if (!data) return 10;
    int r = decode_picture(data.bytes, data.length, to);
    [data release];
    return r;
}
// All of an `IStream`, by its `Read`.
int gp_load_stream(void *stream, stored *to) {
    if (!stream) return 2;
    stored *methods = unstored(*(stored *)stream);
    uint8_t *piece = malloc(65536), *all = NULL;
    uint32_t *done = malloc(4);
    size_t length = 0;
    for (;;) {
        *done = 0;
        call(methods[3], as_stored(stream), as_stored(piece), 65536, as_stored(done));
        uint32_t n = *done < 65536 ? *done : 65536;
        if (!n || length > 64 << 20) break;
        all = realloc(all, length + n);
        memcpy(all + length, piece, n), length += n;
    }
    int r = length ? decode_picture(all, length, to) : 3;
    free(piece), free(done), free(all);
    return r;
}
extern uint64_t w_LoadBitmapW(void *module, const utf16 *name);
int w_GdipCreateBitmapFromResource(void *module, const utf16 *name, stored *to) {
    handle h = w_LoadBitmapW(module, name);
    return h ? w_GdipCreateBitmapFromHBITMAP(h, 0, to) : 10;
}
static int format_of(const struct bitmap *b) {
    struct known *k = known(b);
    return k ? k->format : MULTIPLIED;
}
int w_GdipCloneImage(struct bitmap *b, stored *to) {
    if (!b) return 2;
    struct bitmap *made = copy_bitmap(b, false);
    note(made, format_of(b));
    *to = as_stored(made);
    return 0;
}
int w_GdipGetImagePixelFormat(struct bitmap *b, int *to) {
    if (!b) return 2;
    *to = format_of(b);
    return 0;
}
int w_GdipGetImageDimension(struct bitmap *b, float *width, float *height) {
    if (!b) return 2;
    *width = b->width, *height = b->height;
    return 0;
}
int w_GdipBitmapGetPixel(struct bitmap *b, int x, int y, uint32_t *to) {
    if (!b || x < 0 || y < 0 || x >= b->width || y >= b->height) return 2;
    convert(b->bits + (ptrdiff_t)y * b->stride + 4 * x, 0, MULTIPLIED, (uint8_t *)to, 0, PLAIN, 1, 1);
    return 0;
}
int w_GdipBitmapSetPixel(struct bitmap *b, int x, int y, uint32_t argb) {
    if (!b || x < 0 || y < 0 || x >= b->width || y >= b->height) return 2;
    convert((const uint8_t *)&argb, 0, PLAIN, b->bits + (ptrdiff_t)y * b->stride + 4 * x, 0, MULTIPLIED, 1, 1);
    return 0;
}

// A part of an image over three corners of where it goes: top left, top right
// and bottom left.
static int draw_image(struct graphics *g, struct bitmap *b, const float *to, float sx, float sy, float sw, float sh) {
    if (!g || !b || !sw || !sh) return 2;
    CGContextRef in = bitmap_context(b);
    CGImageRef all = CGBitmapContextCreateImage(in);
    CGContextRelease(in);
    CGContextSaveGState(g->cg);
    // From a square of one by one to where it goes.
    CGContextConcatCTM(g->cg, CGAffineTransformMake(to[2] - to[0], to[3] - to[1], to[4] - to[0], to[5] - to[1], to[0], to[1]));
    CGContextClipToRect(g->cg, CGRectMake(0, 0, 1, 1));
    // The whole image, so that the part fills the square, the right way up.
    CGContextTranslateCTM(g->cg, -sx / sw, (b->height - sy) / sh);
    CGContextScaleCTM(g->cg, 1, -1);
    CGContextDrawImage(g->cg, CGRectMake(0, 0, b->width / sw, b->height / sh), all);
    CGContextRestoreGState(g->cg);
    CGImageRelease(all);
    return 0;
}
static int image_in(struct graphics *g, struct bitmap *b, float x, float y, float w, float h, float sx, float sy, float sw, float sh) {
    float to[6] = {x, y, x + w, y, x, y + h};
    return draw_image(g, b, to, sx, sy, sw, sh);
}
int w_GdipDrawImageRect(struct graphics *g, struct bitmap *b, float x, float y, float w, float h) {
    return b ? image_in(g, b, x, y, w, h, 0, 0, b->width, b->height) : 2;
}
int w_GdipDrawImage(struct graphics *g, struct bitmap *b, float x, float y) {
    return b ? w_GdipDrawImageRect(g, b, x, y, b->width, b->height) : 2;
}
int w_GdipDrawImageI(struct graphics *g, struct bitmap *b, int x, int y) { return w_GdipDrawImage(g, b, x, y); }
int w_GdipDrawImagePointRect(struct graphics *g, struct bitmap *b, float x, float y, float sx, float sy, float sw, float sh, int unit) {
    return image_in(g, b, x, y, sw, sh, sx, sy, sw, sh);
}
int w_GdipDrawImagePointRectI(struct graphics *g, struct bitmap *b, int x, int y, int sx, int sy, int sw, int sh, int unit) {
    return image_in(g, b, x, y, sw, sh, sx, sy, sw, sh);
}
int w_GdipDrawImageRectRect(struct graphics *g, struct bitmap *b, float x, float y, float w, float h, float sx, float sy, float sw,
                            float sh, int unit, void *attributes, void *abort, void *data) {
    return image_in(g, b, x, y, w, h, sx, sy, sw, sh);
}
int w_GdipDrawImageRectRectI(struct graphics *g, struct bitmap *b, int x, int y, int w, int h, int sx, int sy, int sw, int sh,
                             int unit, void *attributes, void *abort, void *data) {
    return image_in(g, b, x, y, w, h, sx, sy, sw, sh);
}
int w_GdipDrawImagePoints(struct graphics *g, struct bitmap *b, const float *points, int n) {
    return b && n == 3 ? draw_image(g, b, points, 0, 0, b->width, b->height) : 2;
}
int w_GdipCreateImageAttributes(stored *to) {
    *to = as_stored(calloc(1, 4));
    return 0;
}

// ---- Text ------------------------------------------------------------------

struct family { utf16 name[32]; };
struct gfont { struct family family; float size; int style; };
struct format { int align, line, flags; };

static int family_named(const utf16 *name, stored *to) {
    struct family *f = calloc(1, sizeof *f);
    for (int i = 0; i < 31 && name[i]; i++) f->name[i] = name[i];
    *to = as_stored(f);
    return 0;
}
int w_GdipCreateFontFamilyFromName(const utf16 *name, void *collection, stored *to) { return family_named(name, to); }
static int generic(const char *name, stored *to) {
    utf16 *wide = bl_widen(name);
    family_named(wide, to);
    free(wide);
    return 0;
}
int w_GdipGetGenericFontFamilySansSerif(stored *to) { return generic("Arial", to); }
int w_GdipGetGenericFontFamilySerif(stored *to) { return generic("Times New Roman", to); }
int w_GdipGetGenericFontFamilyMonospace(stored *to) { return generic("Courier New", to); }
int w_GdipCreateFont(const struct family *f, float size, int style, int unit, stored *to) {
    if (!f) return 14;
    struct gfont *made = malloc(sizeof *made);
    // Points are 96/72 of a pixel; a pixel and the world's unit are one.
    *made = (struct gfont){*f, unit == 3 ? size * 96 / 72 : size, style};
    *to = as_stored(made);
    return 0;
}
int w_GdipCreateFontFromDC(handle h, stored *to) {
    struct dc *d = object_of(h, DC);
    if (!d) return 2;
    struct gfont *made = calloc(1, sizeof *made);
    struct font *f = d->font ? object_of(d->font, FONT) : NULL;
    made->size = 16;
    if (f) {
        int32_t height, weight;
        memcpy(&height, f->description, 4), memcpy(&weight, f->description + 16, 4);
        if (height) made->size = height < 0 ? -height : height / 1.15;
        made->style = (weight >= 600) | (f->description[20] ? 2 : 0) | (f->description[21] ? 4 : 0) | (f->description[22] ? 8 : 0);
        memcpy(made->family.name, f->description + 28, 62);
    }
    *to = as_stored(made);
    return 0;
}
int w_GdipCreateStringFormat(int flags, int language, stored *to) {
    struct format *f = malloc(sizeof *f);
    *f = (struct format){0, 0, flags};
    *to = as_stored(f);
    return 0;
}
int gp_plain_format(stored *to) { return w_GdipCreateStringFormat(0, 0, to); }
int w_GdipSetStringFormatAlign(struct format *f, int how) {
    f->align = how;
    return 0;
}
int w_GdipSetStringFormatLineAlign(struct format *f, int how) {
    f->line = how;
    return 0;
}

static CTLineRef text_line(CTFontRef font, const utf16 *s, size_t n) {
    const void *keys[2] = {kCTFontAttributeName, kCTForegroundColorFromContextAttributeName};
    const void *values[2] = {font, kCFBooleanTrue};
    CFDictionaryRef a = CFDictionaryCreate(NULL, keys, values, 2, &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
    CFStringRef text = CFStringCreateWithCharacters(NULL, s, n);
    CFAttributedStringRef both = CFAttributedStringCreate(NULL, text, a);
    CTLineRef line = CTLineCreateWithAttributedString(both);
    CFRelease(both), CFRelease(text), CFRelease(a);
    return line;
}
static double text_width(CTFontRef font, const utf16 *s, size_t n) {
    if (!n) return 0;
    CTLineRef line = text_line(font, s, n);
    double w = CTLineGetTypographicBounds(line, NULL, NULL, NULL);
    CFRelease(line);
    return ceil(w);
}
// The next line: how much of `s` it has, and in `*used` how much it takes.
static int next_line(CTFontRef font, const utf16 *s, int n, float width, bool wrapping, int *used) {
    int length = 0;
    while (length < n && s[length] != 10) length++;
    *used = length + (length < n);
    while (length && s[length - 1] == 13) length--;
    if (!wrapping || width <= 0 || text_width(font, s, length) <= width) return length;
    // At the last space that fits, or the first.
    int cut = -1;
    for (int i = 0; i < length; i++) {
        if (s[i] != 32) continue;
        if (cut >= 0 && text_width(font, s, i) > width) break;
        cut = i;
    }
    if (cut < 0) return length;
    *used = cut + 1;
    return cut;
}
struct laid { CTFontRef font; int lines; double tall, widest; };
static struct laid lay(const struct gfont *f, const utf16 *s, int n, float width, int flags) {
    struct laid l = {make_font(f->family.name, -MAX(1, (int)lroundf(f->size)), f->style & 1 ? 700 : 400, f->style & 2), 0, 0, 0};
    l.tall = ceil(CTFontGetAscent(l.font)) + ceil(CTFontGetDescent(l.font));
    for (int at = 0, used; at < n; at += used) {
        int length = next_line(l.font, s + at, n - at, width, !(flags & 0x1000), &used);
        l.widest = fmax(l.widest, text_width(l.font, s + at, length)), l.lines++;
    }
    return l;
}
int w_GdipDrawString(struct graphics *g, const utf16 *s, int count, const struct gfont *f, const float *area,
                     const struct format *format, const struct brush *b) {
    if (!g || !s || !f || !area) return 2;
    int n = count < 0 ? (int)bl_wcslen(s) : count;
    float x = area[0], y = area[1], w = area[2], h = area[3];
    int align = format ? format->align : 0, line_align = format ? format->line : 0, flags = format ? format->flags : 0;
    struct laid l = lay(f, s, n, w, flags);
    double block = l.tall * l.lines;
    double top = line_align == 1 ? y + (h - block) / 2 : line_align == 2 ? y + h - block : y;
    CGContextSaveGState(g->cg);
    use(g, b ? b->color : 0xff000000);
    CGContextSetShouldSmoothFonts(g->cg, false);
    CGContextSetShouldAntialias(g->cg, g->smooth);
    CGContextSetTextMatrix(g->cg, CGAffineTransformMakeScale(1, -1));
    for (int at = 0, used, i = 0; at < n; at += used, i++) {
        int length = next_line(l.font, s + at, n - at, w, !(flags & 0x1000), &used);
        double width = text_width(l.font, s + at, length);
        // With no width, the point is what it is aligned to.
        double left = round(align == 1 ? x + (w - width) / 2 : align == 2 ? x + w - width : x);
        double baseline = round(top + l.tall * i) + ceil(CTFontGetAscent(l.font));
        CTLineRef line = text_line(l.font, s + at, length);
        CGContextSetTextPosition(g->cg, left, baseline);
        CTLineDraw(line, g->cg);
        CFRelease(line);
        if (f->style & 4) CGContextFillRect(g->cg, CGRectMake(left, baseline + 1, width, 1));
        if (f->style & 8) CGContextFillRect(g->cg, CGRectMake(left, baseline - round(CTFontGetXHeight(l.font) / 2), width, 1));
    }
    CGContextRestoreGState(g->cg);
    CFRelease(l.font);
    return 0;
}
int w_GdipMeasureString(struct graphics *g, const utf16 *s, int count, const struct gfont *f, const float *area,
                        const struct format *format, float *bounds, int *fitted, int *filled_lines) {
    if (!g || !s || !f || !area || !bounds) return 2;
    int n = count < 0 ? (int)bl_wcslen(s) : count;
    struct laid l = lay(f, s, n, area[2], format ? format->flags : 0);
    bounds[0] = area[0], bounds[1] = area[1], bounds[2] = l.widest, bounds[3] = l.tall * l.lines;
    if (fitted) *fitted = n;
    if (filled_lines) *filled_lines = l.lines;
    CFRelease(l.font);
    return 0;
}
int w_GdipCreateRegionHrgn(handle region, stored *to) {
    *to = 1;
    return 0;
}
