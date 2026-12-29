// Timers, messages to threads, files of chunks, converters of sound and streams
// of notes: what winmm, msacm32 and others say goes to report.txt. The same
// program runs on Windows and recompiled, and the files should agree. No note
// that it plays can be heard.
typedef unsigned U;
typedef unsigned short W;
typedef unsigned char B;
typedef short S;
#define SC __stdcall
#define IMPORT extern "C" __declspec(dllimport)
extern "C" {
int _fltused;
void *__cdecl memset(void *p, int v, U n) { for (volatile B *b = (B *)p; n--;) *b++ = (B)v; return p; }
void *__cdecl memcpy(void *p, const void *q, U n) { volatile B *b = (B *)p; const B *c = (const B *)q; while (n--) *b++ = *c++; return p; }
}
IMPORT int SC CloseHandle(void *);
IMPORT void *SC CreateEventA(void *, int, int, const char *);
IMPORT void *SC CreateFileA(const char *, U, U, void *, U, U, void *);
IMPORT void *SC CreateThread(void *, U, U(SC *)(void *), void *, U, U *);
IMPORT void SC ExitProcess(U);
IMPORT int SC GetExitCodeThread(void *, U *);
IMPORT U SC GetFileSize(void *, U *);
IMPORT U SC GetLastError();
IMPORT void *SC GetProcAddress(void *, const char *);
IMPORT void *SC LoadLibraryA(const char *);
IMPORT int SC SetEvent(void *);
IMPORT void SC Sleep(U);
IMPORT U SC WaitForSingleObject(void *, U);
IMPORT int SC WriteFile(void *, const void *, U, U *, void *);
IMPORT char *SC lstrcatA(char *, const char *);
IMPORT int SC lstrlenA(const char *);
IMPORT int SC PeekMessageA(void *, void *, U, U, U);
IMPORT int __cdecl wsprintfA(char *, const char *, ...);

struct Header { char *data; U length, recorded, user, flags; Header *next; U reserved, offset, more[8]; };
struct Convert { U size, status, user; B *from; U length, used, from_user; B *to; U room, made, to_user, reserved[10]; };
struct Chunk { U id, size, type, data, flags; };
struct Info { U flags, kind; void *procedure; U error, task, size; char *buffer, *next, *end_read, *end_write; U start, disk, more[3], a, b, file; };
#pragma pack(push, 1)
struct Format { W tag, channels; U rate, average; W align, bits, extra, samples; S more[15]; };
#pragma pack(pop)

#define FUNCTIONS(X) \
  X(kernel32, void, ExitThread, (U)) X(user32, int, PostThreadMessageA, (U, U, U, long)) X(user32, int, GetMessageA, (U *, void *, U, U)) \
  X(ole32, int, StringFromGUID2, (const void *, W *, int)) \
  X(winmm, U, timeSetEvent, (U, U, void *, U, U)) X(winmm, U, timeKillEvent, (U)) X(winmm, U, timeGetTime, ()) \
  X(winmm, U, mmioOpenA, (const char *, Info *, U)) X(winmm, U, mmioClose, (U, U)) X(winmm, int, mmioRead, (U, void *, int)) \
  X(winmm, int, mmioWrite, (U, const void *, int)) X(winmm, int, mmioSeek, (U, int, int)) X(winmm, U, mmioDescend, (U, Chunk *, const Chunk *, U)) \
  X(winmm, U, mmioAscend, (U, Chunk *, U)) X(winmm, U, mmioCreateChunk, (U, Chunk *, U)) X(winmm, U, mmioGetInfo, (U, Info *, U)) \
  X(winmm, U, mmioSetInfo, (U, const Info *, U)) X(winmm, U, mmioAdvance, (U, Info *, U)) X(winmm, U, mmioStringToFOURCCA, (const char *, U)) \
  X(winmm, U, midiOutGetNumDevs, ()) X(winmm, U, midiOutOpen, (U *, U, void *, U, U)) X(winmm, U, midiOutClose, (U)) \
  X(winmm, U, midiOutShortMsg, (U, U)) X(winmm, U, midiOutReset, (U)) \
  X(winmm, U, midiOutPrepareHeader, (U, Header *, U)) X(winmm, U, midiOutUnprepareHeader, (U, Header *, U)) \
  X(winmm, U, midiStreamOpen, (U *, U *, U, void *, U, U)) X(winmm, U, midiStreamClose, (U)) X(winmm, U, midiStreamOut, (U, Header *, U)) \
  X(winmm, U, midiStreamRestart, (U)) X(winmm, U, midiStreamPause, (U)) X(winmm, U, midiStreamStop, (U)) \
  X(winmm, U, midiStreamProperty, (U, U *, U)) X(winmm, U, midiStreamPosition, (U, U *, U)) \
  X(msacm32, U, acmFormatSuggest, (U, const Format *, Format *, U, U)) X(msacm32, U, acmStreamOpen, (U *, U, const Format *, const Format *, void *, void *, U, U)) \
  X(msacm32, U, acmStreamClose, (U, U)) X(msacm32, U, acmStreamSize, (U, U, U *, U)) X(msacm32, U, acmStreamPrepareHeader, (U, Convert *, U)) \
  X(msacm32, U, acmStreamUnprepareHeader, (U, Convert *, U)) X(msacm32, U, acmStreamConvert, (U, Convert *, U))
#define DECLARE(dll, result, name, arguments) static result(SC *name) arguments;
FUNCTIONS(DECLARE)

static char report[32768];
// Written with braces, so that what it is given is asked in that order.
struct line {
    template <class... T> line(const char *name, T... all) {
        U v[5] = {(U)all...};
        char s[256];
        wsprintfA(s, "%s %d %d %d %d\n", name, v[0], v[1], v[2], v[3]);
        lstrcatA(report, s);
    }
};
static U sum(const void *q, U n) { const B *p = (const B *)q; U s = 0; while (n--) s = s * 31 + *p++; return s; }
static U tag(const char *s) { return *(const U *)s; }
static int within(U v, U low, U high) { return v >= low && v <= high; }

// ---- Threads and timers

static volatile U count, seen, last_user, last_message;
static void SC tick(U id, U message, U user, U, U) { count++, seen = id, last_user = user, last_message = message; }
static void SC once_more(U, U, U, U, U) { if (++count < 3) timeSetEvent(5, 0, (void *)once_more, 0, 0); }
static U SC leaver(void *) { ExitThread(77); return 1; }
static U got[8];
static U SC listener(void *ready) {
    U m[7];
    PeekMessageA(m, 0, 0, 0, 0);
    SetEvent(ready);
    while (GetMessageA(m, 0, 0, 0) > 0) got[0]++, got[1] += m[1], got[2] += m[2], got[3] += m[3], got[4] |= m[0];
    return m[2];
}
static void threads() {
    U code = 0, id;
    void *t = CreateThread(0, 0, leaver, 0, 0, 0);
    U done = WaitForSingleObject(t, 5000);
    GetExitCodeThread(t, &code);
    line{"left", done, code};
    void *ready = CreateEventA(0, 0, 0, 0);
    t = CreateThread(0, 0, listener, ready, 0, &id);
    WaitForSingleObject(ready, 5000);
    int a = PostThreadMessageA(id, 0x401, 5, 6), b = PostThreadMessageA(id, 0x402, 7, 8), c = PostThreadMessageA(id, 0x12, 9, 0);
    done = WaitForSingleObject(t, 5000);
    GetExitCodeThread(t, &code);
    line{"posted", a, b, c, done};
    line{"received", got[0], got[1], got[2], got[3]};
    line{"quit with", code, got[4]};
    a = PostThreadMessageA(0x7ffffffc, 0x401, 0, 0);
    line{"to nobody", a, GetLastError()};
    static const U guid[4] = {0x12345678, 0xdef09abc, 0x04030201, 0x08070605};
    W wide[40];
    a = StringFromGUID2(guid, wide, 40);
    line{"spelled", a, sum(wide, 78), StringFromGUID2(guid, wide, 38)};
}
static void timers() {
    U began = timeGetTime(), id = timeSetEvent(20, 0, (void *)tick, 1234, 1);
    Sleep(500);
    U killed = timeKillEvent(id), n = count;
    Sleep(100);
    line{"periodic", within(n, 15, 26), count - n <= 1, killed, last_user};
    line{"told", seen == id, last_message, timeKillEvent(id)};
    count = 0;
    id = timeSetEvent(30, 0, (void *)tick, 5, 0);
    Sleep(200);
    line{"once", count, last_user};
    count = 0;
    timeSetEvent(5, 0, (void *)once_more, 0, 0);
    Sleep(200);
    line{"from itself", count};
    void *event = CreateEventA(0, 0, 0, 0);
    began = timeGetTime();
    id = timeSetEvent(50, 0, event, 0, 0x10);
    U set = WaitForSingleObject(event, 5000);
    line{"an event", set, within(timeGetTime() - began, 45, 120), WaitForSingleObject(event, 100)};
    id = timeSetEvent(20, 0, event, 0, 0x11);
    U all = 0;
    for (int i = 0; i < 5; i++) all |= WaitForSingleObject(event, 1000);
    line{"events", all, timeKillEvent(id)};
    line{"none", timeSetEvent(0, 0, (void *)tick, 0, 0) != 0, timeSetEvent(2000000, 0, (void *)tick, 0, 0)};
}

// ---- Files of chunks

static char file[4096];
static U at, end;
static int sought[2];
// A file that the program keeps itself.
static long SC procedure(Info *info, U message, long a, long b) {
    if (message == 3) { at = 0; return a && info->more[0] == 99 ? 0 : 259; }
    if (message == 4) return 0;
    if (message == 0) { U n = (U)b < end - at ? b : end - at; memcpy((void *)a, file + at, n), at += n, info->disk += n; return n; }
    if (message == 1) { memcpy(file + at, (void *)a, b), at += b, info->disk += b; if (at > end) end = at; return b; }
    if (message == 2) { sought[0] = a, sought[1] = b, at = b == 0 ? a : b == 1 ? at + a : end + a; return info->disk = at; }
    return -1;
}
static void put(U f) {
    Chunk riff = {0, 0, tag("WAVE")}, part = {tag("fmt ")}, list = {0, 0, tag("INFO")}, name = {tag("INAM")};
    U a = mmioCreateChunk(f, &riff, 0x20), b = mmioCreateChunk(f, &part, 0);
    int w = mmioWrite(f, "0123456789abcdef", 16);
    line{"created", a, b, w, mmioAscend(f, &part, 0)};
    a = mmioCreateChunk(f, &list, 0x40), b = mmioCreateChunk(f, &name, 0);
    // An odd length is filled up.
    mmioWrite(f, "odd", 3);
    line{"a list", a, b, mmioAscend(f, &name, 0), mmioAscend(f, &list, 0)};
    part.id = tag("data"), part.size = 5;
    mmioCreateChunk(f, &part, 0);
    mmioWrite(f, "samples!", 8);
    line{"data", mmioAscend(f, &part, 0), mmioAscend(f, &riff, 0), part.size, riff.size};
    line{"its end", mmioSeek(f, 0, 1), mmioSeek(f, 0, 2), mmioSeek(f, -4, 2)};
}
static void take(U f) {
    char s[64] = "";
    Chunk riff = {}, part = {}, list = {};
    mmioSeek(f, 0, 0);
    riff.type = tag("AVI ");
    line{"another type", mmioDescend(f, &riff, 0, 0x20), mmioSeek(f, 0, 1)};
    riff.type = tag("WAVE");
    line{"riff", mmioDescend(f, &riff, 0, 0x20), riff.size, riff.data, mmioSeek(f, 0, 1)};
    part.id = tag("data");
    line{"data", mmioDescend(f, &part, &riff, 0x10), part.size, part.data, mmioSeek(f, 0, 1)};
    int n = mmioRead(f, s, 60);
    line{"read", n, sum(s, n), mmioRead(f, s, 10)};
    line{"ascended", mmioAscend(f, &part, 0), mmioSeek(f, 0, 1)};
    part.id = tag("fact");
    mmioSeek(f, 12, 0);
    line{"not there", mmioDescend(f, &part, &riff, 0x10)};
    mmioSeek(f, 12, 0);
    line{"the first", mmioDescend(f, &part, &riff, 0), part.id == tag("fmt "), part.size, part.type};
    line{"then", mmioAscend(f, &part, 0), mmioSeek(f, 0, 1)};
    list.type = tag("INFO");
    line{"list", mmioDescend(f, &list, &riff, 0x40), list.size, list.data, mmioSeek(f, 0, 1)};
    part.id = tag("INAM");
    line{"in it", mmioDescend(f, &part, &list, 0x10), part.size, mmioRead(f, s, part.size), sum(s, 3)};
}
static void chunks() {
    Info info = {};
    U f = mmioOpenA("none.wav", &info, 0);
    line{"no file", f, info.error, mmioOpenA("none.wav", 0, 0x4000)};
    f = mmioOpenA("made.wav", 0, 0x1002);
    put(f), take(f);
    line{"closed", mmioClose(f, 0), mmioOpenA("made.wav", 0, 0x4000) != 0};
    // What the program reads through the buffer itself.
    f = mmioOpenA("made.wav", 0, 0x10000);
    U a = mmioGetInfo(f, &info, 0), total = 0, bytes = 0;
    for (;;) {
        if (info.next == info.end_read) {
            if (mmioAdvance(f, &info, 0) || info.next == info.end_read) break;
        }
        total = total * 31 + (B)*info.next++, bytes++;
    }
    line{"by the buffer", a, bytes, total, mmioSetInfo(f, &info, 0)};
    line{"where it is", mmioSeek(f, 0, 1), info.size, mmioClose(f, 0)};

    static char memory[256];
    memset(&info, 0, sizeof info);
    info.kind = tag("MEM "), info.size = 256, info.buffer = memory;
    f = mmioOpenA(0, &info, 0x1002);
    Chunk part = {tag("fmt ")};
    a = mmioCreateChunk(f, &part, 0);
    int n = mmioWrite(f, "memory", 6);
    line{"in memory", a, n, mmioAscend(f, &part, 0), sum(memory, 14)};
    line{"its end", mmioSeek(f, 0, 2), mmioSeek(f, 2, 2), mmioSeek(f, -2, 2)};
    line{"too much", mmioSeek(f, 250, 0), mmioWrite(f, "0123456789", 10), mmioSeek(f, 0, 1)};
    mmioSeek(f, 0, 0);
    line{"again", mmioDescend(f, &part, 0, 0x10), part.size, mmioClose(f, 0)};

    memset(&info, 0, sizeof info);
    info.procedure = (void *)procedure, info.more[0] = 99;
    f = mmioOpenA("a name", &info, 0x1002);
    put(f), take(f);
    line{"sought", sought[0], sought[1]};
    line{"a procedure", mmioClose(f, 0), end, sum(file, end)};
    info.more[0] = 1;
    f = mmioOpenA("a name", &info, 0);
    line{"that will not", f, info.error};
    line{"names", mmioStringToFOURCCA("ab", 0), mmioStringToFOURCCA("abcdef", 0x10)};
}

// ---- Converters

static Format pcm(W channels, U rate, W bits) {
    W align = channels * bits / 8;
    return {1, channels, rate, rate * align, align, bits};
}
static Format law(W tag, W channels, U rate) { return {tag, channels, rate, rate * channels, channels, 8}; }
static void show(const char *name, U result, const Format &f) {
    char s[128];
    wsprintfA(s, "%s %d: %d %d %d %d", name, result, f.tag, f.channels, f.rate, f.average);
    lstrcatA(report, s);
    line{"", f.align, f.bits, f.extra, f.tag == 1 || f.tag == 6 || f.tag == 7 ? 0 : f.samples};
}
static B source[65536], target[65536], back[65536];
struct Run { U result, used, made; };
static Run convert(const Format &a, const Format &b, void *from, U length, void *to, U room, U flags = 0x34) {
    U h = 0;
    Run r = {acmStreamOpen(&h, 0, &a, &b, 0, 0, 0, 4)};
    if (r.result) return r;
    Convert c = {sizeof c};
    c.from = (B *)from, c.length = length, c.to = (B *)to, c.room = room;
    r.result = acmStreamPrepareHeader(h, &c, 0);
    if (!r.result) r.result = acmStreamConvert(h, &c, flags);
    r.used = c.used, r.made = c.made;
    acmStreamUnprepareHeader(h, &c, 0), acmStreamClose(h, 0);
    return r;
}
// The largest and the mean difference of 16-bit sounds.
static void apart(const char *name, const S *a, const S *b, U n, int most, int mean) {
    int worst = 0, all = 0;
    for (U i = 0; i < n; i++) { int d = a[i] - b[i]; if (d < 0) d = -d; if (d > worst) worst = d; all += d; }
    line{name, worst <= most, all <= mean * (int)n};
}
// A sound that rises and falls, without a library of functions.
static void waves(S *to, U frames, U channels, U period) {
    for (U i = 0; i < frames; i++)
        for (U c = 0; c < channels; c++) {
            int p = (int)(i * (c + 1) % period) * 4 - 2 * (int)period, half = (int)period;
            int x = p < 0 ? p + half : half - p;
            to[i * channels + c] = (S)(x * 9000 / half);
        }
}
static void SC callback(U, U, U, U, U) {}
static void converters() {
    Format a = pcm(2, 22050, 16), b = {}, ima = {0x11, 1, 22050, 11100, 512, 4, 2, 1017}, ms = {2, 2, 22050, 22311, 1024, 4, 32, 1012, {7, 256, 0, 512, -256, 0, 0, 192, 64, 240, 0, 460, -208, 392, -232}};
    U r = acmFormatSuggest(0, &a, &b, sizeof b, 0);
    line{"suggested for pcm", r, b.tag != 0};
    b = {}, r = acmFormatSuggest(0, &ima, &b, sizeof b, 0), show("for ima", r, b);
    b = {}, r = acmFormatSuggest(0, &ms, &b, sizeof b, 0), show("for ms", r, b);
    b = {}, b.tag = 1, r = acmFormatSuggest(0, &ima, &b, sizeof b, 0x10000), show("as pcm", r, b);
    a = law(7, 1, 8000), b = {}, r = acmFormatSuggest(0, &a, &b, sizeof b, 0), show("for mu-law", r, b);
    a = pcm(1, 22050, 16), b = {}, b.tag = 0x11, r = acmFormatSuggest(0, &a, &b, sizeof b, 0x10000), show("ima", r, b);
    a = pcm(2, 44100, 16), b = {}, b.tag = 2, r = acmFormatSuggest(0, &a, &b, sizeof b, 0x10000), show("ms", r, b);
    b = {}, b.tag = 0x1234, r = acmFormatSuggest(0, &a, &b, sizeof b, 0x10000), line{"unknown", r};

    static S wave[16384];
    waves(wave, 4096, 2, 200);
    a = pcm(2, 22050, 16);
    // Queries and sizes.
    b = pcm(1, 22050, 8);
    line{"possible", acmStreamOpen(0, 0, &a, &b, 0, 0, 0, 1), acmStreamOpen(0, 0, &a, &ima, 0, 0, 0, 1), acmStreamOpen(0, 0, &ima, &ms, 0, 0, 0, 1)};
    U h = 0, size = 0, other = 0;
    acmStreamOpen(&h, 0, &ms, &a, 0, 0, 0, 4);
    r = acmStreamSize(h, 2048, &size, 0);
    line{"size of ms", r, size, acmStreamSize(h, 8096, &other, 1), other};
    Convert c = {sizeof c};
    c.from = source, c.length = 1024, c.to = target, c.room = 8096;
    r = acmStreamConvert(h, &c, 4);
    line{"unprepared", r, acmStreamPrepareHeader(h, &c, 0), c.status, acmStreamUnprepareHeader(h, &c, 0)};
    line{"closed", acmStreamClose(h, 0)};
    b = pcm(2, 44100, 16);
    r = acmStreamOpen(&h, 0, &a, &b, 0, (void *)callback, 321, 0x30000);
    line{"at once", r, acmStreamOpen(0, 0, &a, &b, 0, (void *)callback, 321, 0x30001)};
    line{"by itself", acmStreamOpen(&h, 0, &a, &b, 0, (void *)callback, 321, 0x30002), acmStreamOpen(&h, 0, &a, &b, 0, 0, 0, 2)};
    r = acmStreamOpen(&h, 0, &a, &b, 0, 0, 0, 0);
    line{"opened", r};
    r = acmStreamSize(h, 4000, &size, 0);
    line{"size twice", r, size, acmStreamSize(h, 8000, &other, 1), other};
    acmStreamClose(h, 0);

    // Everything that is exact.
    for (U i = 0; i < 512; i++) source[i] = (B)i;
    Run x = convert(law(7, 1, 8000), pcm(1, 8000, 16), source, 256, target, 512);
    line{"mu-law", x.result, x.used, x.made, sum(target, 512)};
    x = convert(pcm(1, 8000, 16), law(7, 1, 8000), target, 512, back, 256);
    line{"to mu-law", x.result, x.used, x.made, sum(back, 127)};
    x = convert(law(6, 1, 8000), pcm(1, 8000, 16), source, 256, target, 512);
    line{"a-law", x.result, x.used, x.made, sum(target, 512)};
    x = convert(pcm(1, 8000, 16), law(6, 1, 8000), target, 512, back, 256);
    line{"to a-law", x.result, x.used, x.made, sum(back, 256)};
    x = convert(a, pcm(2, 22050, 8), wave, 4096, target, 2048);
    line{"to 8 bits", x.result, x.used, x.made, sum(target, 2048)};
    x = convert(pcm(2, 22050, 8), a, target, 2048, back, 4096);
    line{"to 16 bits", x.result, x.used, x.made, sum(back, 4096)};
    x = convert(pcm(1, 22050, 16), a, wave, 2048, target, 4096);
    line{"to stereo", x.result, x.used, x.made, sum(target, 4096)};
    x = convert(a, pcm(1, 22050, 16), wave, 4096, target, 2048);
    line{"to mono", x.result, x.used, x.made, sum(target, 2048)};
    // Blocks of the compressed forms, which any numbers make.
    U seed = 7;
    for (U i = 0; i < 4096; i++) seed = seed * 1103515245 + 12345, source[i] = (B)(seed >> 16);
    for (U i = 0; i < 4096; i += 512) source[i + 2] = 40, source[i + 3] = 0;
    x = convert(ima, pcm(1, 22050, 16), source, 1024, target, 8192);
    line{"ima", x.result, x.used, x.made, sum(target, x.made)};
    Format two = ima;
    two.channels = 2, two.align = 1024, two.average = 22201;
    for (U i = 0; i < 4096; i += 1024) source[i + 6] = 30, source[i + 7] = 0;
    x = convert(two, a, source, 2048, target, 16384);
    line{"ima of two", x.result, x.used, x.made, sum(target, x.made)};
    for (U i = 0; i < 4096; i += 1024) source[i] = 1, source[i + 1] = 5, source[i + 3] = source[i + 5] = 1;
    x = convert(ms, a, source, 2048, target, 16384);
    line{"ms", x.result, x.used, x.made, sum(target, x.made)};
    x = convert(ms, a, source, 1500, target, 16384, 4);
    line{"a part", x.result, x.used, x.made};
    // What comes near.
    x = convert(a, ms, wave, 1012 * 4 * 2, target, 4096);
    Run y = convert(ms, a, target, x.made, back, 32768);
    line{"to ms", x.result, x.used, x.made, y.made};
    apart("and back", wave, (S *)back, 1012 * 4, 2500, 250);
    x = convert(a, two, wave, 1017 * 4 * 2, target, 4096);
    y = convert(two, a, target, x.made, back, 32768);
    line{"to ima", x.result, x.used, x.made, y.made};
    apart("and back", wave, (S *)back, 1017 * 4, 6000, 400);
    static S slow[4096], fast[8192];
    waves(slow, 2000, 1, 200), waves(fast, 4000, 1, 400);
    x = convert(pcm(1, 11025, 16), pcm(1, 22050, 16), slow, 4000, back, 8000);
    line{"faster", x.result, x.used, x.made};
    apart("it is", fast, (S *)back, 3900, 700, 200);
    x = convert(pcm(1, 22050, 16), pcm(1, 11025, 16), fast, 8000, back, 4000);
    line{"slower", x.result, x.used, x.made};
    apart("it is", slow, (S *)back, 1900, 700, 250);
}

// ---- Notes

static volatile U opened, closed, finished, reached, reached_at, instance;
static void SC notes(U, U message, U user, U about, U) {
    if (message == 0x3c7) opened++, instance = user;
    if (message == 0x3c8) closed++;
    if (message == 0x3c9) finished++;
    if (message == 0x3ca) reached++, reached_at = ((Header *)about)->offset;
}
static void streams() {
    if (!midiOutGetNumDevs()) return;
    U h = 0, device = 0, r = midiOutOpen(&h, 0, (void *)notes, 42, 0x30000);
    line{"midi", r, opened, instance};
    // A program, and a note of no strength.
    line{"messages", midiOutShortMsg(h, 0x05c0), midiOutShortMsg(h, 0x003c90), midiOutReset(h)};
    r = midiOutClose(h);
    line{"shut", r, closed, midiOutClose(0x1234567)};

    r = midiStreamOpen(&h, &device, 1, (void *)notes, 43, 0x30000);
    line{"stream", r, opened, instance};
    U division[2] = {8, 480}, tempo[2] = {8, 0};
    r = midiStreamProperty(h, division, 0x80000001);
    line{"properties", r, midiStreamProperty(h, tempo, 0x40000002), tempo[1]};
    // 100 ms at 120 a minute, then 50 at twice that, with a callback between.
    static U events[] = {0, 0, 0x003c90, 96, 0, 0x42000000, 0, 0, 0x01000000 | 250000, 96, 0, 0x003c80};
    static Header one, two;
    one.data = two.data = (char *)events, one.length = one.recorded = two.length = two.recorded = sizeof events;
    r = midiStreamOut(h, &one, sizeof one);
    line{"unprepared", r, midiOutPrepareHeader(h, &one, sizeof one), midiOutPrepareHeader(h, &two, sizeof two), one.flags};
    r = midiStreamOut(h, &one, sizeof one);
    line{"queued", r, midiStreamOut(h, &two, sizeof two), finished, one.flags & 5};
    U began = timeGetTime();
    line{"restarted", midiStreamRestart(h)};
    while (finished < 2 && timeGetTime() - began < 3000) Sleep(1);
    U took = timeGetTime() - began;
    line{"played", finished, reached, reached_at, within(took, 200, 500)};
    line{"headers", one.flags & 7, two.flags & 7, midiOutUnprepareHeader(h, &one, sizeof one), midiOutUnprepareHeader(h, &two, sizeof two)};
    U position[3] = {0x20};
    r = midiStreamPosition(h, position, 12);
    line{"position", r, position[0], within(position[1], 380, 900)};
    midiStreamProperty(h, tempo, 0x40000002);
    line{"tempo now", tempo[1]};
    // One that is stopped comes back at once.
    static U late[] = {48000, 0, 0x02000000};
    one.data = (char *)late, one.length = one.recorded = sizeof late, one.flags = 0;
    midiOutPrepareHeader(h, &one, sizeof one);
    r = midiStreamOut(h, &one, sizeof one);
    Sleep(50);
    U before = finished;
    line{"waiting", r, before, midiStreamPause(h), midiStreamStop(h)};
    Sleep(100);
    line{"stopped", finished, one.flags & 7, midiOutUnprepareHeader(h, &one, sizeof one)};
    r = midiStreamClose(h);
    line{"closed", r, closed};
}

extern "C" void SC start() {
    const char *missing = 0;
#define FIND(dll, result, name, arguments) name = (result(SC *) arguments)GetProcAddress(LoadLibraryA(#dll ".dll"), #name); if (!name) missing = #name;
    FUNCTIONS(FIND)
    if (missing) lstrcatA(report, "missing "), lstrcatA(report, missing), lstrcatA(report, "\n");
    else threads(), timers(), chunks(), converters(), streams();
    void *f = CreateFileA("report.txt", 0x40000000, 0, 0, 2, 0x80, 0);
    U n;
    WriteFile(f, report, lstrlenA(report), &n, 0);
    CloseHandle(f);
    ExitProcess(0);
}
