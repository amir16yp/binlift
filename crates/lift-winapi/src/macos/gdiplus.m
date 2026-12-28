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

#include "windows_api.h"

struct graphics {
    CGContextRef cg;
    // As the context was at first, apart from the program's transform.
    CGAffineTransform base;
    // Whether the middle of a pixel is at whole coordinates.
    bool centred, smooth;
    int saved;
};
struct brush { uint32_t color; };
struct pen { uint32_t color; float width; int cap, join; };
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
int w_GdiplusStartup(stored *token, const void *input, void *output) {
    *token = 1;
    if (output) memset(output, 0, 2 * sizeof(stored));
    return 0;
}

// ---- Graphics --------------------------------------------------------------

static struct graphics *new_graphics(CGContextRef cg) {
    struct graphics *g = calloc(1, sizeof *g);
    *g = (struct graphics){cg, CGContextGetCTM(cg), true, false, 0};
    CGContextSetShouldAntialias(cg, false);
    CGContextSetInterpolationQuality(cg, kCGInterpolationHigh);
    return g;
}
int w_GdipCreateFromHDC(handle h, stored *to) {
    struct dc *d = object_of(h, DC);
    CGContextRef cg = d ? independent_context(d) : NULL;
    if (!cg) return 2;
    *to = as_stored(new_graphics(cg));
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
    g->smooth = mode == 2 || mode == 4 || mode == 5;
    CGContextSetShouldAntialias(g->cg, g->smooth);
    return 0;
}
int w_GdipSetPixelOffsetMode(struct graphics *g, int mode) {
    g->centred = mode != 2 && mode != 4;
    return 0;
}
int w_GdipSetCompositingMode(struct graphics *g, int mode) {
    CGContextSetBlendMode(g->cg, mode ? kCGBlendModeCopy : kCGBlendModeNormal);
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
    if (mode > 1) return 6;
    CGContextClipToRect(g->cg, CGRectMake(x, y, w, h));
    return 0;
}

// ---- Tools -----------------------------------------------------------------

int w_GdipCreateSolidFill(uint32_t argb, stored *to) {
    struct brush *b = malloc(sizeof *b);
    b->color = argb;
    *to = as_stored(b);
    return 0;
}
int w_GdipCreatePen1(uint32_t argb, float width, int unit, stored *to) {
    struct pen *p = malloc(sizeof *p);
    *p = (struct pen){argb, width, 0, 0};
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
static int stroke(struct graphics *g, const struct pen *p, CGPathRef path) {
    static const CGLineCap caps[] = {kCGLineCapButt, kCGLineCapSquare, kCGLineCapRound};
    enter(g, p->color);
    CGAffineTransform t = CGContextGetCTM(g->cg);
    double scale = hypot(t.a, t.b);
    CGContextSetLineWidth(g->cg, scale && p->width * scale < 1 ? 1 / scale : p->width);
    CGContextSetLineCap(g->cg, p->cap >= 0 && p->cap < 3 ? caps[p->cap] : kCGLineCapButt);
    CGContextSetLineJoin(g->cg, p->join == 1 ? kCGLineJoinBevel : p->join == 2 ? kCGLineJoinRound : kCGLineJoinMiter);
    CGContextAddPath(g->cg, path);
    CGContextStrokePath(g->cg);
    CGContextRestoreGState(g->cg);
    return 0;
}
static int fill(struct graphics *g, const struct brush *b, CGPathRef path, bool winding) {
    enter(g, b->color);
    CGContextAddPath(g->cg, path);
    if (winding) CGContextFillPath(g->cg);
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
    CGContextFillRect(g->cg, CGRectMake(x, y, w, h));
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

enum { PLAIN = 0x26200a, MULTIPLIED = 0xe200b, OPAQUE = 0x22009 };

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
    if (w <= 0 || h <= 0 || (format != PLAIN && format != MULTIPLIED && format != OPAQUE)) return 2;
    if (bits && format == MULTIPLIED && stride > 0) {
        // The program keeps drawing into its own memory.
        *to = as_stored(new_bitmap(w, h, bits, stride, false));
        return 0;
    }
    struct bitmap *made = new_bitmap(w, h, NULL, 0, false);
    *to = as_stored(made);
    if (bits) convert(bits, stride, format, made->bits, made->stride, MULTIPLIED, w, h);
    return 0;
}
int w_GdipGetImageWidth(struct bitmap *b, uint32_t *to) {
    *to = b->width;
    return 0;
}
int w_GdipGetImageHeight(struct bitmap *b, uint32_t *to) {
    *to = b->height;
    return 0;
}
int w_GdipDisposeImage(struct bitmap *b) {
    if (!b) return 2;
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
    if (format != PLAIN && format != MULTIPLIED && format != OPAQUE) return 6;
    struct locked *l = malloc(sizeof *l);
    *l = (struct locked){NULL, x, y, flags & 2};
    to->width = w, to->height = h, to->format = format, to->reserved = as_stored(l);
    // 4 means that the program brings the memory.
    if (!(flags & 4)) {
        to->stride = w * 4;
        to->bits = as_stored(l->bits = calloc(h, w * 4));
    }
    if (flags & 1 || !(flags & 4))
        convert(b->bits + (size_t)y * b->stride + x * 4, b->stride, MULTIPLIED, unstored(to->bits), to->stride, format, w, h);
    return 0;
}
int w_GdipBitmapUnlockBits(struct bitmap *b, struct data *d) {
    struct locked *l = unstored(d->reserved);
    if (!l) return 8;
    if (l->writes)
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
