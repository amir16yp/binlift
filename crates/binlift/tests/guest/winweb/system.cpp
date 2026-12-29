// Asks Windows for many things and writes what it was told to report.txt. The
// same program runs on Windows and recompiled, and the files should agree.
typedef unsigned U;
typedef unsigned short W;
typedef unsigned char B;
#define SC __stdcall
#define API __declspec(dllimport)
extern "C" {
int _fltused;
struct Overlapped { U status, moved, low, high; void *event; };
struct Interface { void **table; };
API int SC CloseHandle(void *);
API void *SC CreateEventA(void *, int, int, const char *);
API void *SC CreateFileA(const char *, U, U, void *, U, U, void *);
API void *SC CreateFileMappingA(void *, void *, U, U, U, const char *);
API void *SC CreateThread(void *, U, U(SC *)(void *), void *, U, U *);
API void SC ExitProcess(U);
API void *SC FindResourceA(void *, const char *, const char *);
API int SC FreeLibrary(void *);
API int SC GetExitCodeThread(void *, U *);
API U SC GetFileAttributesA(const char *);
API U SC GetFileSize(void *, U *);
API U SC GetFullPathNameA(const char *, U, char *, char **);
API U SC GetLastError();
API U SC GetModuleFileNameA(void *, char *, U);
API void *SC GetModuleHandleA(const char *);
API int SC GetOverlappedResult(void *, Overlapped *, U *, int);
API void *SC GetProcAddress(void *, const char *);
API int SC IsValidCodePage(U);
API void *SC LoadLibraryA(const char *);
API void *SC LoadResource(void *, void *);
API void *SC LockResource(void *);
API void *SC MapViewOfFile(void *, U, U, U, U);
API int SC ReadFile(void *, void *, U, U *, Overlapped *);
API int SC SetEvent(void *);
API U SC SetFilePointer(void *, int, int *, U);
API U SC SizeofResource(void *, void *);
API void SC Sleep(U);
API int SC UnmapViewOfFile(const void *);
API U SC WaitForSingleObject(void *, U);
API U SC WaitForSingleObjectEx(void *, U, int);
API int SC WriteFile(void *, const void *, U, U *, Overlapped *);
API char *SC lstrcatA(char *, const char *);
API int SC lstrcmpiA(const char *, const char *);
API char *SC lstrcpyA(char *, const char *);
API int SC lstrlenA(const char *);
API void *SC CreateWindowExA(U, const char *, const char *, U, int, int, int, int, void *, void *, void *, void *);
API long SC DefWindowProcA(void *, U, U, long);
API long SC DispatchMessageA(const void *);
API int SC GetCursorPos(int *);
API U SC MapVirtualKeyA(U, U);
API int SC PeekMessageA(void *, void *, U, U, U);
API W SC RegisterClassA(const void *);
API int __cdecl wsprintfA(char *, const char *, ...);
API long SC RegOpenKeyExA(void *, const char *, U, U, void **);
API long SC RegQueryValueExA(void *, const char *, U *, U *, void *, U *);
API long SC CoInitialize(void *);
API long SC CoCreateInstance(const U *, void *, U, const U *, void **);
API long SC DirectInput8Create(void *, U, const U *, void **, void *);
API W SC htons(W);
API U SC inet_addr(const char *);
API int SC WSAStartup(W, void *);
API int one();
API int one_threads();
void *__cdecl memset(void *p, int v, U n) { for (volatile B *b = (B *)p; n--;) *b++ = (B)v; return p; }
void *__cdecl memcpy(void *p, const void *q, U n) { volatile B *b = (B *)p; const B *c = (const B *)q; while (n--) *b++ = *c++; return p; }
}

static char report[16384];
static void text(const char *s) { lstrcatA(report, s); }
static void line(const char *name, U a, U b = 0, U c = 0) {
    char s[256];
    wsprintfA(s, "%s %u %u %u\n", name, a, b, c);
    text(s);
}
static U sum(const B *p, U n) { U s = 0; while (n--) s = s * 31 + *p++; return s; }

static void formats() {
    char s[512];
    int n = wsprintfA(s, "[%d|%5d|%-5d|%05d|%.3d|%u|%x|%#X|%08lx]", -12, 34, 34, -34, 5, 4000000000u, 0xbeef, 0xbeef, 0x1234);
    text(s), line(" formats", n);
    wsprintfA(s, "[%s|%6s|%-6s|%.2s|%c|%%|%6d|%S|%ls]\n", "abc", "abc", "abc", "abc", 'x', 42, L"wide", L"too");
    text(s);
    line("strings", lstrcmpiA("Hello", "hELLO"), lstrcmpiA("a", "B") < 0, lstrlenA(lstrcpyA(s, "four")));
}

static void files() {
    static B data[8192];
    U n = 9;
    int got;
    void *f = CreateFileA("big.bin", 0x80000000, 1, 0, 3, 0, 0);
    line("big", f != (void *)-1, GetFileSize(f, 0));
    SetFilePointer(f, 1048570, 0, 0);
    got = ReadFile(f, data, 20, &n, 0);
    line("over a piece", got, n, sum(data, 20));
    line("then at", SetFilePointer(f, 0, 0, 1));
    Overlapped o = {0, 0, 3000000, 0, CreateEventA(0, 1, 0, 0)};
    got = ReadFile(f, data, 8192, &n, &o);
    line("overlapped", got, n, sum(data, 8192));
    U event = WaitForSingleObjectEx(o.event, 1000, 0);
    got = GetOverlappedResult(f, &o, &n, 1);
    line("its event", event, got, n);
    line("then at", SetFilePointer(f, 0, 0, 1));
    SetFilePointer(f, -3, 0, 2);
    got = ReadFile(f, data, 10, &n, 0);
    line("the end", got, n, sum(data, 3));
    got = ReadFile(f, data, 10, &n, 0);
    line("after it", got, n);
    o.low = 0x7000000;
    got = ReadFile(f, data, 10, &n, &o);
    line("past it", got, GetLastError(), n);
    // Spaces and dots at the end of a name do not count.
    line("loose names", GetFileAttributesA("big.bin ") != ~0u, GetFileAttributesA("BIG.BIN. .") != ~0u, GetFileAttributesA("big. bin") != ~0u);
    void *m = CreateFileMappingA(f, 0, 2, 0, 0, 0);
    const B *view = (const B *)MapViewOfFile(m, 4, 0, 0x200000, 5000);
    U seen = sum(view, 5000);
    line("mapped", seen, UnmapViewOfFile(view), CloseHandle(m));
    CloseHandle(f);
    m = CreateFileMappingA((void *)-1, 0, 4, 0, 65536, 0);
    char *a = (char *)MapViewOfFile(m, 0xf001f, 0, 0, 0);
    lstrcpyA(a + 100, "shared");
    text((char *)MapViewOfFile(m, 0xf001f, 0, 0, 0) + 100), line(" memory", 0);

    f = CreateFileA("made.txt", 0x40000000, 0, 0, 2, 0x80, 0);
    WriteFile(f, "0123456789", 10, &n, 0), CloseHandle(f);
    f = CreateFileA("made.txt", 0xc0000000, 0, 0, 3, 0x80, 0);
    SetFilePointer(f, 4, 0, 0), WriteFile(f, "xy", 2, &n, 0), SetFilePointer(f, 0, 0, 0);
    got = ReadFile(f, data, 100, &n, 0);
    line("changed", got, n, sum(data, n)), CloseHandle(f);
    char path[260], *name;
    U length = GetFullPathNameA("some\\..\\other\\.\\file.dat ", 260, path, &name);
    text(name - 6), line(" path", length == (U)lstrlenA(path), path[1] == ':');
}

static void resources() {
    void *r = FindResourceA(0, "greeting", (const char *)10), *seven = FindResourceA(0, "#7", (const char *)10);
    const B *s = (const B *)LockResource(LoadResource(0, r));
    line("resource", SizeofResource(0, r), sum(s, SizeofResource(0, r)), SizeofResource(0, seven));
    line("no resource", FindResourceA(0, "NONE", (const char *)10) != 0);
}

static U SC thread(void *event) { SetEvent(event); return one() + 1; }
static void modules() {
    line("started", one());
    void *event = CreateEventA(0, 0, 0, 0), *t = CreateThread(0, 0, thread, event, 0, 0);
    U code = 0;
    U set = WaitForSingleObject(event, 5000), done = WaitForSingleObject(t, 5000);
    GetExitCodeThread(t, &code);
    line("thread", set, done, code);
    line("told of threads", one_threads() > 0);
    void *three = LoadLibraryA("three.dll");
    int(__cdecl * f)() = (int(__cdecl *)())GetProcAddress(three, "three");
    int first = f(), second = f();
    line("loaded", first, second, GetProcAddress(three, (const char *)1) == (void *)f);
    line("handles", GetModuleHandleA("THREE.DLL") == three, GetProcAddress(three, "four") != 0);
    char file[260];
    GetModuleFileNameA(three, file, 260);
    text(file + lstrlenA(file) - 9), line(" its file", 0);
    FreeLibrary(three);
    three = LoadLibraryA("three.dll");
    line("again", ((int(__cdecl *)())GetProcAddress(three, "three"))());
}

static long query(Interface *o, const void *iid, void *to) {
    return ((long(SC *)(void *, const void *, void *))o->table[0])(o, iid, to);
}
static void objects() {
    static const U graph[4] = {0xe436ebb3, 0x11ce524f, 0x2000539f, 0x70a70baf},
        builder[4] = {0x56a868a9, 0x11ce0ad4, 0x20003ab0, 0x70a70baf},
        others[4][4] = {{0x56a868b1, 0x11ce0ad4, 0x20003ab0, 0x70a70baf}, {0x56a868c0, 0x11ce0ad4, 0x20003ab0, 0x70a70baf},
            {0x56a868b4, 0x11ce0ad4, 0x20003ab0, 0x70a70baf}, {0x12345678, 0, 0, 0}},
        none[4] = {0x11112222, 1, 2, 3};
    Interface *g = 0, *o;
    CoInitialize(0);
    line("graph", CoCreateInstance(graph, 0, 1, builder, (void **)&g));
    for (int i = 0; i < 4; i++) line("its interface", query(g, others[i], &o));
    line("no class", CoCreateInstance(none, 0, 1, builder, (void **)&o));
    void *key;
    line("no key", RegOpenKeyExA((void *)0x80000001, "Software\\binlift no such key", 0, 0x20019, &key));
    char documents[260] = "";
    U kind = 0, size = 260;
    long opened = RegOpenKeyExA((void *)0x80000001, "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Shell Folders", 0, 0x20019, &key);
    long asked = RegQueryValueExA(key, "Personal", 0, &kind, documents, &size);
    line("documents", opened | asked, kind, documents[1] == ':');
    static B wsa[1024];
    line("sockets", WSAStartup(0x101, wsa), htons(0x1234), inet_addr("1.2.3.4"));
    line("keys", MapVirtualKeyA('A', 0), MapVirtualKeyA(0x2a, 1), MapVirtualKeyA(0x36, 3));
    line("more keys", MapVirtualKeyA(0x1b, 0), MapVirtualKeyA(0x1c, 1), MapVirtualKeyA('Q', 2));
    line("code pages", IsValidCodePage(1252), IsValidCodePage(9999));
}

// Only recompiled, with keys and movements that the test sends.
static U messages[8];
static long SC procedure(void *w, U m, U a, long b) {
    if (m == 0x100) messages[0] = a, messages[1] = b;
    if (m == 0x104) messages[2] = a, messages[3] = b;
    if (m == 0x200) messages[4] = b;
    if (m == 0x20a) messages[5] = a;
    return DefWindowProcA(w, m, a, b);
}
static void input() {
    static const U iid[4] = {0xbf798030, 0x4da2483a, 0xa98959aa, 0x9e6ef60a},
        mouse_id[4] = {0x6f1d2b60, 0x11cfd5a0, 0x4544c7bf, 0x5453}, keyboard_id[4] = {0x6f1d2b61, 0x11cfd5a0, 0x4544c7bf, 0x5453};
    static struct { U style; void *f; int a, b; void *c[5]; const char *name; } c;
    c.f = (void *)procedure, c.name = "test";
    RegisterClassA(&c);
    void *w = CreateWindowExA(0, "test", "test", 0x10000000, 0, 0, 640, 480, 0, 0, 0, 0);
    Interface *di, *mouse, *keyboard;
    line("input", DirectInput8Create(0, 0x800, iid, (void **)&di, 0));
    auto create = (long(SC *)(void *, const U *, Interface **, void *))di->table[3];
    long a = create(di, mouse_id, &mouse, 0), b = create(di, keyboard_id, &keyboard, 0);
    line("devices", a, b);
    ((long(SC *)(void *))mouse->table[7])(mouse);
    int at[4] = {}, now[4];
    B keys[256];
    U message[7];
    for (int i = 0; i < 1000 && !(at[3] & 0x80); i++) {
        ((long(SC *)(void *, U, void *))mouse->table[9])(mouse, 16, now);
        for (int n = 0; n < 3; n++) at[n] += now[n];
        at[3] = now[3];
        while (PeekMessageA(message, w, 0, 0, 1)) DispatchMessageA(message);
        Sleep(5);
    }
    ((long(SC *)(void *, U, void *))keyboard->table[9])(keyboard, 256, keys);
    line("moved", at[0], at[1], at[2]);
    line("down", at[3], keys[0x1e], keys[0xb8]);
    GetCursorPos(now);
    line("cursor", now[0], now[1]);
    line("key", messages[0], messages[1]);
    line("system key", messages[2], messages[3]);
    line("mouse", messages[4], messages[5]);
}

extern "C" void SC start() {
    formats(), files(), resources(), modules(), objects();
    if (GetFileAttributesA("input.txt") != ~0u) input();
    void *f = CreateFileA("report.txt", 0x40000000, 0, 0, 2, 0x80, 0);
    U n;
    WriteFile(f, report, lstrlenA(report), &n, 0);
    CloseHandle(f);
    ExitProcess(0);
}
