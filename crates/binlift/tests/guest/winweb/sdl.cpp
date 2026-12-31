// SDL 2 as a program of Windows uses it, through `SDL2.dll`.
typedef unsigned U;
extern "C" __declspec(dllimport) int SDL_Init(U);
extern "C" __declspec(dllimport) void SDL_Quit();
extern "C" __declspec(dllimport) const char *SDL_GetError();
extern "C" __declspec(dllimport) int SDL_SetError(const char *, ...);
extern "C" __declspec(dllimport) void *SDL_CreateWindow(const char *, int, int, int, int, U);
extern "C" __declspec(dllimport) void SDL_GetWindowSize(void *, int *, int *);
extern "C" __declspec(dllimport) void *SDL_GetWindowSurface(void *);
extern "C" __declspec(dllimport) int SDL_UpdateWindowSurface(void *);
extern "C" __declspec(dllimport) void *SDL_CreateRGBSurfaceWithFormat(U, int, int, int, U);
extern "C" __declspec(dllimport) int SDL_FillRect(void *, const void *, U);
extern "C" __declspec(dllimport) int SDL_UpperBlit(void *, const void *, void *, void *);
extern "C" __declspec(dllimport) void SDL_FreeSurface(void *);
extern "C" __declspec(dllimport) U SDL_MapRGB(const void *, unsigned char, unsigned char, unsigned char);
extern "C" __declspec(dllimport) void *SDL_CreateSoftwareRenderer(void *);
extern "C" __declspec(dllimport) int SDL_SetRenderDrawColor(void *, unsigned char, unsigned char, unsigned char, unsigned char);
extern "C" __declspec(dllimport) int SDL_RenderClear(void *);
extern "C" __declspec(dllimport) void *SDL_CreateTexture(void *, U, int, int, int);
extern "C" __declspec(dllimport) int SDL_LockTexture(void *, const void *, void **, int *);
extern "C" __declspec(dllimport) void SDL_UnlockTexture(void *);
extern "C" __declspec(dllimport) int SDL_RenderCopy(void *, void *, const void *, const void *);
extern "C" __declspec(dllimport) void SDL_RenderPresent(void *);
extern "C" __declspec(dllimport) int SDL_PushEvent(void *);
extern "C" __declspec(dllimport) int SDL_PollEvent(void *);
extern "C" __declspec(dllimport) void SDL_AddEventWatch(int (*)(void *, void *), void *);
extern "C" __declspec(dllimport) void *SDL_CreateThread(int (*)(void *), const char *, void *);
extern "C" __declspec(dllimport) void SDL_WaitThread(void *, int *);
extern "C" __declspec(dllimport) void *SDL_CreateMutex();
extern "C" __declspec(dllimport) int SDL_LockMutex(void *);
extern "C" __declspec(dllimport) int SDL_UnlockMutex(void *);
extern "C" __declspec(dllimport) void *SDL_CreateSemaphore(U);
extern "C" __declspec(dllimport) int SDL_SemWait(void *);
extern "C" __declspec(dllimport) int SDL_SemPost(void *);
extern "C" __declspec(dllimport) int SDL_AddTimer(U, U (*)(U, void *), void *);
extern "C" __declspec(dllimport) int SDL_RemoveTimer(int);
extern "C" __declspec(dllimport) void SDL_Delay(U);
extern "C" __declspec(dllimport) void *SDL_RWFromFile(const char *, const char *);
extern "C" __declspec(dllimport) U SDL_WriteLE32(void *, U);
extern "C" __declspec(dllimport) U SDL_ReadBE32(void *);
extern "C" __declspec(dllimport) int SDL_RWclose(void *);
extern "C" __declspec(dllimport) int SDL_SaveBMP_RW(void *, void *, int);
extern "C" __declspec(dllimport) void *SDL_LoadBMP_RW(void *, int);
extern "C" __declspec(dllimport) void *SDL_malloc(U);
extern "C" __declspec(dllimport) void SDL_free(void *);
extern "C" __declspec(dllimport) char *SDL_strdup(const char *);
extern "C" __declspec(dllimport) int SDL_snprintf(char *, U, const char *, ...);
extern "C" __declspec(dllimport) void SDL_qsort(void *, U, U, int (*)(const void *, const void *));
extern "C" __declspec(dllimport) double SDL_sqrt(double);
extern "C" __declspec(dllimport) int SDL_OpenAudioDevice(const char *, int, const void *, void *, int);
extern "C" __declspec(dllimport) void SDL_PauseAudioDevice(int, int);
extern "C" __declspec(dllimport) void SDL_CloseAudioDevice(int);
extern "C" __declspec(dllimport) void *__stdcall CreateFileA(const char *, U, U, void *, U, U, void *);
extern "C" __declspec(dllimport) int __stdcall WriteFile(void *, const void *, U, U *, void *);
extern "C" __declspec(dllimport) void __stdcall ExitProcess(U);
extern "C" int _fltused = 0;

struct Surface { U flags; U *format; int w, h, pitch; U *pixels; };
static char out[4096];
static int used;
static void say(const char *name, int value) { used += SDL_snprintf(out + used, sizeof out - used, "%s %d\n", name, value); }

static void *mutex, *ready;
static int counter, watched, ticks, sounded;
static int work(void *data) {
    for (int i = 0; i < 1000; i++) SDL_LockMutex(mutex), counter++, SDL_UnlockMutex(mutex);
    SDL_SemPost(ready);
    return *(int *)data + 1;
}
static int watch(void *data, void *event) {
    if (*(U *)event == 0x8000) watched += ((int *)event)[2];
    return 1;
}
static U tick(U interval, void *data) { return ++ticks < 3 ? interval : 0; }
static void sound(void *data, unsigned char *to, int length) { sounded += length > 0 && data == &sounded; }
static int order(const void *a, const void *b) { return *(const int *)a - *(const int *)b; }

extern "C" void __cdecl start() {
    say("init", SDL_Init(0x31));
    void *window = SDL_CreateWindow("t", 0, 0, 64, 48, 0);
    int w = 0, h = 0;
    SDL_GetWindowSize(window, &w, &h);
    say("window", window != 0), say("width", w), say("height", h);
    Surface *screen = (Surface *)SDL_GetWindowSurface(window);
    say("screen", screen->w * 1000 + screen->h);
    say("update", SDL_UpdateWindowSurface(window));

    Surface *a = (Surface *)SDL_CreateRGBSurfaceWithFormat(0, 8, 8, 32, 0x16362004), *b = (Surface *)SDL_CreateRGBSurfaceWithFormat(0, 8, 8, 32, 0x16362004);
    SDL_FillRect(a, 0, SDL_MapRGB(a->format, 1, 2, 3));
    SDL_UpperBlit(a, 0, b, 0);
    say("blit", b->pixels[9] & 0xffffff);

    void *renderer = SDL_CreateSoftwareRenderer(b);
    SDL_SetRenderDrawColor(renderer, 255, 0, 0, 255), SDL_RenderClear(renderer), SDL_RenderPresent(renderer);
    say("clear", b->pixels[0] & 0xffffff);
    void *texture = SDL_CreateTexture(renderer, 0x16362004, 1, 8, 8);
    void *locked = 0;
    int pitch = 0;
    say("lock", SDL_LockTexture(texture, 0, &locked, &pitch));
    for (int i = 0; i < 64; i++) ((U *)locked)[i] = 0x00ff00;
    SDL_UnlockTexture(texture);
    SDL_RenderCopy(renderer, texture, 0, 0), SDL_RenderPresent(renderer);
    say("copied", b->pixels[63] & 0xffffff);

    SDL_AddEventWatch(watch, 0);
    U event[14] = {0x8000, 0, 5, 7, 1234, 5678};
    say("push", SDL_PushEvent(event));
    U got[14] = {0};
    int found = 0;
    while (SDL_PollEvent(got))
        if (got[0] == 0x8000) found = got[2] == 5 && got[3] == 7 && got[4] == 1234 && got[5] == 5678;
    say("event", found), say("watched", watched);

    mutex = SDL_CreateMutex(), ready = SDL_CreateSemaphore(0);
    int given = 41, status = 0;
    void *thread = SDL_CreateThread(work, "worker", &given);
    SDL_SemWait(ready);
    SDL_WaitThread(thread, &status);
    say("thread", status), say("counter", counter);

    int timer = SDL_AddTimer(5, tick, 0);
    for (int i = 0; i < 200 && ticks < 3; i++) SDL_Delay(5);
    SDL_RemoveTimer(timer);
    say("ticks", ticks);

    void *file = SDL_RWFromFile("number.bin", "wb");
    SDL_WriteLE32(file, 0x01020304), SDL_RWclose(file);
    file = SDL_RWFromFile("number.bin", "rb");
    say("read", SDL_ReadBE32(file)), SDL_RWclose(file);
    say("save", SDL_SaveBMP_RW(a, SDL_RWFromFile("a.bmp", "wb"), 1));
    Surface *back = (Surface *)SDL_LoadBMP_RW(SDL_RWFromFile("a.bmp", "rb"), 1);
    say("load", back ? back->w : -1);

    char *copy = SDL_strdup("kept");
    say("strdup", copy[0] == 'k' && copy[3] == 't');
    SDL_free(copy), SDL_free(SDL_malloc(100));
    int numbers[] = {5, 3, 9, 1};
    SDL_qsort(numbers, 4, 4, order);
    say("sorted", numbers[0] * 1000 + numbers[1] * 100 + numbers[2] * 10 + numbers[3]);
    say("sqrt", (int)(SDL_sqrt(2.0) * 1000));
    SDL_SetError("bad %d", 7);
    const char *error = SDL_GetError();
    say("error", error[0] == 'b' && error[4] == '7');

    struct { int freq; unsigned short format; unsigned char channels, silence; unsigned short samples, padding; U size; void *callback, *data; } spec = {22050, 0x8010, 1, 0, 512, 0, 0, (void *)sound, &sounded};
    int device = SDL_OpenAudioDevice(0, 0, &spec, 0, 0);
    say("audio", device > 1);
    SDL_PauseAudioDevice(device, 0);
    for (int i = 0; i < 200 && !sounded; i++) SDL_Delay(5);
    SDL_CloseAudioDevice(device);
    say("sounded", sounded > 0);

    SDL_FreeSurface(back), SDL_FreeSurface(a);
    SDL_Quit();
    U n;
    void *report = CreateFileA("report.txt", 0x40000000, 0, 0, 2, 0x80, 0);
    WriteFile(report, out, used, &n, 0);
    ExitProcess(0);
}
