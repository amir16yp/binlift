// Draws with GDI into a bitmap and reads the pixels back into report.txt, and
// draws a picture of it all into its window.
typedef unsigned U;
typedef unsigned short W;
typedef unsigned char B;
#define SC __stdcall
#define API __declspec(dllimport)
struct Rect { int l, t, r, b; };
struct Point { int x, y; };
struct Info { U size; int width, height; W planes, bpp; U compression, image; int x, y; U used, important; U colors[4]; };
struct Class { U style; long (SC *proc)(void *, U, U, long); int extra, words; void *instance, *icon, *cursor, *brush; const char *menu, *name; };
struct Message { void *window; U message, w; long l; U time; int x, y; };
struct Paint { void *dc; int erase; Rect area; char rest[40]; };
extern "C" {
int _fltused;
API void SC ExitProcess(U);
API void *SC CreateFileA(const char *, U, U, void *, U, U, void *);
API int SC WriteFile(void *, const void *, U, U *, void *);
API int SC CloseHandle(void *);
API U SC GetFileAttributesA(const char *);
API unsigned short SC RegisterClassA(const Class *);
API void *SC CreateWindowExA(U, const char *, const char *, U, int, int, int, int, void *, void *, void *, void *);
API int SC GetMessageA(Message *, void *, U, U);
API long SC DispatchMessageA(const Message *);
API long SC DefWindowProcA(void *, U, U, long);
API void *SC BeginPaint(void *, Paint *);
API int SC EndPaint(void *, const Paint *);
API void *SC GetDC(void *);
API int SC ReleaseDC(void *, void *);
API int SC FillRect(void *, const Rect *, void *);
API int SC DrawTextA(void *, const char *, int, Rect *, U);
API void *SC CreateCompatibleDC(void *);
API int SC DeleteDC(void *);
API void *SC CreateDIBSection(void *, const Info *, U, void **, void *, U);
API void *SC CreateCompatibleBitmap(void *, int, int);
API void *SC CreateBitmap(int, int, U, U, const void *);
API void *SC SelectObject(void *, void *);
API int SC DeleteObject(void *);
API void *SC GetStockObject(int);
API void *SC CreateSolidBrush(U);
API void *SC CreateHatchBrush(int, U);
API void *SC CreatePen(int, int, U);
API void *SC CreateFontA(int, int, int, int, int, U, U, U, U, U, U, U, U, const char *);
API void *SC CreateRectRgn(int, int, int, int);
API int SC CombineRgn(void *, void *, void *, int);
API int SC SelectClipRgn(void *, void *);
API int SC Rectangle(void *, int, int, int, int);
API int SC Ellipse(void *, int, int, int, int);
API int SC RoundRect(void *, int, int, int, int, int, int);
API int SC Pie(void *, int, int, int, int, int, int, int, int);
API int SC Polygon(void *, const Point *, int);
API int SC PolyBezier(void *, const Point *, U);
API int SC MoveToEx(void *, int, int, Point *);
API int SC LineTo(void *, int, int);
API U SC SetPixel(void *, int, int, U);
API U SC GetPixel(void *, int, int);
API int SC FloodFill(void *, int, int, U);
API int SC BitBlt(void *, int, int, int, int, void *, int, int, U);
API int SC StretchBlt(void *, int, int, int, int, void *, int, int, int, int, U);
API int SC StretchDIBits(void *, int, int, int, int, int, int, int, int, const void *, const Info *, U, U);
API int SC GetDIBits(void *, void *, U, U, void *, Info *, U);
API int SC PatBlt(void *, int, int, int, int, U);
API U SC SetTextColor(void *, U);
API int SC SetBkMode(void *, int);
API int SC TextOutA(void *, int, int, const char *, int);
API int SC GetTextExtentPoint32A(void *, const char *, int, Point *);
API int SC SetROP2(void *, int);
API int SC SetViewportOrgEx(void *, int, int, Point *);
API int SC SaveDC(void *);
API int SC RestoreDC(void *, int);
API int SC BeginPath(void *);
API int SC EndPath(void *);
API int SC StrokeAndFillPath(void *);
API int SC GdiAlphaBlend(void *, int, int, int, int, void *, int, int, int, int, U);
API int SC GdiTransparentBlt(void *, int, int, int, int, void *, int, int, int, int, U);
API int SC GdiGradientFill(void *, const void *, U, const void *, U, U);
API int SC GdiplusStartup(U *, const void *, void *);
API int SC GdipCreateFromHDC(void *, void **);
API int SC GdipDeleteGraphics(void *);
API int SC GdipSetSmoothingMode(void *, int);
API int SC GdipGraphicsClear(void *, U);
API int SC GdipCreateSolidFill(U, void **);
API int SC GdipCreatePen1(U, float, int, void **);
API int SC GdipCreateLineBrushI(const Point *, const Point *, U, U, int, void **);
API int SC GdipFillRectangleI(void *, void *, int, int, int, int);
API int SC GdipFillEllipse(void *, void *, float, float, float, float);
API int SC GdipDrawEllipse(void *, void *, float, float, float, float);
API int SC GdipCreateBitmapFromScan0(int, int, int, int, void *, void **);
API int SC GdipGetImageGraphicsContext(void *, void **);
API int SC GdipBitmapGetPixel(void *, int, int, U *);
API int SC GdipCreateBitmapFromFile(const W *, void **);
API int SC GdipGetImageWidth(void *, U *);
API int SC GdipDrawImageRectI(void *, void *, int, int, int, int);
API int SC GdipCreateFontFamilyFromName(const W *, void *, void **);
API int SC GdipCreateFont(void *, float, int, int, void **);
API int SC GdipDrawString(void *, const W *, int, void *, const float *, void *, void *);
}

static char report[4000];
static int length;
static void say(const char *what, U value) {
    while (*what) report[length++] = *what++;
    report[length++] = ' ';
    for (int shift = 20; shift >= 0; shift -= 4) report[length++] = "0123456789abcdef"[value >> shift & 15];
    report[length++] = '\n';
}

static const U RED = 0x0000ff, GREEN = 0x00ff00, BLUE = 0xff0000, WHITE = 0xffffff, BLACK = 0;

// Everything, in a picture of 320 by 240.
static void picture(void *dc) {
    Rect all = {0, 0, 320, 240};
    void *white = GetStockObject(0);
    FillRect(dc, &all, white);
    void *red = CreateSolidBrush(RED), *blue = CreatePen(0, 3, BLUE), *hatch = CreateHatchBrush(5, 0x008000);
    void *brush = SelectObject(dc, red), *pen = SelectObject(dc, blue);
    Rectangle(dc, 10, 10, 70, 50);
    Ellipse(dc, 80, 10, 140, 50);
    SelectObject(dc, hatch);
    RoundRect(dc, 150, 10, 220, 50, 20, 20);
    SelectObject(dc, red);
    Pie(dc, 230, 10, 300, 60, 300, 10, 230, 10);
    Point star[5] = {{40, 60}, {60, 120}, {10, 80}, {70, 80}, {20, 120}};
    Polygon(dc, star, 5);
    Point bend[4] = {{80, 110}, {100, 40}, {130, 140}, {150, 70}};
    PolyBezier(dc, bend, 4);
    Point corners[2] = {{0, 0}, {0, 0}};
    (void)corners;
    struct { int x, y; W r, g, b, a; } ends[2] = {{160, 60, 0xff00, 0, 0, 0}, {300, 100, 0, 0, 0xff00, 0}};
    U mesh[2] = {0, 1};
    GdiGradientFill(dc, ends, 2, mesh, 1, 0);
    BeginPath(dc);
    MoveToEx(dc, 170, 110, 0);
    LineTo(dc, 200, 140);
    LineTo(dc, 160, 140);
    EndPath(dc);
    StrokeAndFillPath(dc);
    void *font = CreateFontA(-24, 0, 0, 0, 700, 0, 0, 0, 1, 0, 0, 4, 0, "Arial");
    void *old = SelectObject(dc, font);
    SetBkMode(dc, 1);
    SetTextColor(dc, 0x800000);
    TextOutA(dc, 10, 150, "GDI text in a browser", 21);
    Rect box = {10, 185, 310, 235};
    FillRect(dc, &box, GetStockObject(1));
    DrawTextA(dc, "Centred, and wrapped where it does not fit on one line", -1, &box, 0x11);
    SelectObject(dc, old);
    SelectObject(dc, pen);
    SelectObject(dc, brush);
    DeleteObject(font);
    DeleteObject(red);
    DeleteObject(blue);
    DeleteObject(hatch);
}

// GDI+ into a bitmap of its own, checked by its pixels.
static void plus() {
    void *image = 0, *g = 0, *brush = 0, *file = 0;
    say("plus.bitmap", GdipCreateBitmapFromScan0(32, 32, 0, 0x26200a, 0, &image));
    GdipGetImageGraphicsContext(image, &g);
    GdipGraphicsClear(g, 0xffffffff);
    GdipCreateSolidFill(0x80ff0000, &brush);
    GdipFillRectangleI(g, brush, 4, 4, 8, 8);
    U pixel = 0;
    GdipBitmapGetPixel(image, 6, 6, &pixel);
    say("plus.half", pixel & 0xffffff);
    GdipBitmapGetPixel(image, 12, 12, &pixel);
    say("plus.outside", pixel & 0xffffff);
    GdipSetSmoothingMode(g, 4);
    GdipFillEllipse(g, brush, 14, 14, 12, 12);
    GdipBitmapGetPixel(image, 20, 20, &pixel);
    say("plus.ellipse", pixel & 0xffffff);
    GdipDeleteGraphics(g);
    static const W name[] = {'d', 'o', 't', '.', 'p', 'n', 'g', 0};
    say("plus.file", GdipCreateBitmapFromFile(name, &file));
    U width = 0;
    GdipGetImageWidth(file, &width);
    say("plus.width", width);
}

// And onto the window, under what GDI drew.
static void plus_picture(void *dc) {
    void *g = 0, *brush = 0, *pen = 0, *file = 0, *family = 0, *font = 0, *ink = 0;
    GdipCreateFromHDC(dc, &g);
    GdipSetSmoothingMode(g, 4);
    Point from = {200, 110}, to = {310, 145};
    GdipCreateLineBrushI(&from, &to, 0xffffa000, 0xff8000ff, 0, &brush);
    GdipFillEllipse(g, brush, 205, 108, 60, 36);
    GdipCreatePen1(0xc0008060, 4, 2, &pen);
    GdipDrawEllipse(g, pen, 240, 108, 36, 36);
    static const W name[] = {'d', 'o', 't', '.', 'p', 'n', 'g', 0};
    if (GdipCreateBitmapFromFile(name, &file) == 0) GdipDrawImageRectI(g, file, 282, 108, 32, 32);
    static const W face[] = {'A', 'r', 'i', 'a', 'l', 0};
    static const W words[] = {'G', 'D', 'I', '+', 0};
    GdipCreateFontFamilyFromName(face, 0, &family);
    GdipCreateFont(family, 18, 3, 2, &font);
    GdipCreateSolidFill(0xff006000, &ink);
    float area[4] = {250, 150, 0, 0};
    GdipDrawString(g, words, -1, font, area, 0, ink);
    GdipDeleteGraphics(g);
}

static void checks() {
    Info info = {40, 64, -64, 1, 32, 0, 0, 0, 0, 0, 0, {0, 0, 0, 0}};
    U *bits = 0;
    void *dc = CreateCompatibleDC(0);
    void *dib = CreateDIBSection(dc, &info, 0, (void **)&bits, 0, 0);
    SelectObject(dc, dib);
    PatBlt(dc, 0, 0, 64, 64, 0x00ff0062); // WHITENESS
    say("white", bits[0] & 0xffffff);
    void *red = CreateSolidBrush(RED);
    SelectObject(dc, red);
    SelectObject(dc, GetStockObject(7)); // BLACK_PEN
    Rectangle(dc, 2, 2, 12, 12);
    say("rect.edge", GetPixel(dc, 2, 2));
    say("rect.inside", GetPixel(dc, 5, 5));
    say("rect.last", GetPixel(dc, 11, 11));
    say("rect.beyond", GetPixel(dc, 12, 12));
    say("dib.red", bits[5 * 64 + 5] & 0xffffff);
    MoveToEx(dc, 20, 5, 0);
    LineTo(dc, 30, 5);
    say("line.first", GetPixel(dc, 20, 5));
    say("line.last", GetPixel(dc, 30, 5));
    Ellipse(dc, 32, 2, 62, 32);
    say("ellipse.middle", GetPixel(dc, 47, 17));
    say("ellipse.corner", GetPixel(dc, 32, 2));
    say("ellipse.top", GetPixel(dc, 47, 2));
    SetPixel(dc, 1, 40, GREEN);
    say("pixel", GetPixel(dc, 1, 40));
    SetROP2(dc, 7); // R2_XORPEN
    void *white = CreatePen(0, 1, WHITE);
    SelectObject(dc, white);
    MoveToEx(dc, 1, 40, 0);
    LineTo(dc, 2, 40);
    say("xor", GetPixel(dc, 1, 40));
    SetROP2(dc, 13);
    BitBlt(dc, 2, 44, 10, 10, dc, 2, 2, 0x00cc0020);
    say("blit", GetPixel(dc, 5, 47));
    BitBlt(dc, 14, 44, 10, 10, dc, 2, 2, 0x00330008); // NOTSRCCOPY
    say("blit.not", GetPixel(dc, 17, 47));
    StretchBlt(dc, 26, 44, 20, 20, dc, 2, 2, 10, 10, 0x00cc0020);
    say("stretch", GetPixel(dc, 36, 54));
    void *clip = CreateRectRgn(50, 44, 55, 49), *more = CreateRectRgn(57, 44, 60, 49);
    say("region", CombineRgn(clip, clip, more, 2));
    SelectClipRgn(dc, clip);
    PatBlt(dc, 48, 44, 16, 8, 0x00000042); // BLACKNESS
    say("clip.in", GetPixel(dc, 51, 45));
    say("clip.between", GetPixel(dc, 56, 45));
    SelectClipRgn(dc, 0);
    SaveDC(dc);
    SetViewportOrgEx(dc, 0, 56, 0);
    SetPixel(dc, 3, 1, BLUE);
    RestoreDC(dc, -1);
    say("origin", GetPixel(dc, 3, 57));
    // Two rows from the bottom up, red over green, at 24 bits.
    Info small = {40, 2, 2, 1, 24, 0, 0, 0, 0, 0, 0, {0, 0, 0, 0}};
    B rows[16] = {0, 255, 0, 0, 255, 0, 0, 0, 0, 0, 255, 0, 0, 255, 0, 0};
    StretchDIBits(dc, 0, 58, 2, 2, 0, 0, 2, 2, rows, &small, 0, 0x00cc0020);
    say("dib.top", GetPixel(dc, 0, 58));
    say("dib.bottom", GetPixel(dc, 0, 59));
    // A mask of one bit: black where the source is white.
    void *memory = CreateCompatibleDC(0);
    static const B pattern[2] = {0x80, 0};
    void *mono = CreateBitmap(8, 1, 1, 1, pattern);
    SelectObject(memory, mono);
    SetTextColor(dc, BLUE);
    BitBlt(dc, 8, 58, 8, 1, memory, 0, 0, 0x00cc0020);
    say("mono.set", GetPixel(dc, 8, 58));
    say("mono.clear", GetPixel(dc, 9, 58));
    void *copy = CreateCompatibleBitmap(dc, 4, 4);
    SelectObject(memory, copy);
    PatBlt(memory, 0, 0, 4, 4, 0x00000042);
    GdiAlphaBlend(dc, 20, 58, 4, 4, memory, 0, 0, 4, 4, 128 << 16);
    say("alpha", GetPixel(dc, 21, 59));
    GdiTransparentBlt(dc, 50, 58, 4, 4, memory, 0, 0, 4, 4, BLACK);
    say("transparent", GetPixel(dc, 51, 59));
    FloodFill(dc, 47, 17, BLACK);
    say("flood", GetPixel(dc, 47, 17));
    Info got = info;
    U line[64];
    void *other = CreateCompatibleBitmap(dc, 1, 1);
    SelectObject(dc, other);
    say("getdibits", GetDIBits(dc, dib, 63 - 5, 1, line, &got, 0) << 16 | (line[5] >> 16 & 0xff));
    Point size = {0, 0};
    GetTextExtentPoint32A(dc, "abc", 3, &size);
    say("text.wide", size.x > 0 && size.y > 0);
    SelectObject(dc, dib);
    PatBlt(dc, 0, 0, 64, 64, 0x00ff0062);
    TextOutA(dc, 2, 2, "H", 1);
    int inked = 0;
    for (int i = 0; i < 64 * 64; i++) inked += (bits[i] & 0xffffff) != 0xffffff;
    say("text.drawn", inked > 10);
    DeleteDC(memory);
    DeleteDC(dc);
}

static long SC procedure(void *window, U message, U w, long l) {
    if (message != 0xf) return DefWindowProcA(window, message, w, l);
    Paint paint;
    void *dc = BeginPaint(window, &paint);
    picture(dc);
    plus_picture(dc);
    EndPaint(window, &paint);
    static int checked;
    if (!checked++) {
        checks();
        plus();
        void *file = CreateFileA("report.txt", 0x40000000, 0, 0, 2, 0x80, 0);
        U done;
        WriteFile(file, report, length, &done, 0);
        CloseHandle(file);
        // With `stay` beside it, the picture stays to be looked at.
        if (GetFileAttributesA("stay.txt") == ~0u) ExitProcess(0);
    }
    return 0;
}

extern "C" void start() {
    static const U input[4] = {1, 0, 0, 0};
    U token;
    GdiplusStartup(&token, input, 0);
    static Class wc = {0, procedure, 0, 0, 0, 0, 0, (void *)6, 0, "gdi"};
    RegisterClassA(&wc);
    CreateWindowExA(0, "gdi", "GDI", 0x10cf0000, 0, 0, 320, 240, 0, 0, 0, 0);
    Message m;
    while (GetMessageA(&m, 0, 0, 0) > 0) DispatchMessageA(&m);
    ExitProcess(1);
}
