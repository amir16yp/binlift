// winmm: sound output to AudioToolbox, MIDI and whole
// files to AVFoundation, and the functions that read RIFF files.
#import <AVFoundation/AVFoundation.h>
#import <AudioToolbox/AudioToolbox.h>
#include <fcntl.h>
#include <limits.h>
#include <mach-o/dyld.h>
#include <pthread.h>
#include <sys/stat.h>
#include <unistd.h>
#include "guest.h"

typedef uint16_t utf16;
extern void bl_error(int) __asm("_bl.error");
extern char *bl_path(const char *) __asm("_bl.path");
extern char *bl_narrow(const utf16 *) __asm("_bl.narrow");
extern uint64_t bl_callback(void *, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t) __asm("_bl.callback");
extern void bl_enter(void) __asm("_bl.enter");
extern void bl_leave(void) __asm("_bl.leave");
extern void bl_count_threads(int) __asm("_bl32.count_threads");
extern int w_PostMessageW(uint64_t, uint32_t, uint64_t, int64_t);
extern int x_SetEvent(int64_t);

static bool muted(void) { return getenv("BINLIFT_MUTE") != NULL; }

// The queue of messages belongs to the main thread.
static void post(guest window, uint32_t message, guest wparam, guest lparam) {
    if (!window) return;
    dispatch_async(dispatch_get_main_queue(), ^{ w_PostMessageW(window, message, wparam, lparam); });
}

// Calls of the program's functions that come from the sound's side are made by
// one thread of the program's own.
struct notice { guest function, a, message, instance, b, c; };
static struct notice notices[256];
static unsigned first_notice, last_notice;
static pthread_mutex_t notice_lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t noticed = PTHREAD_COND_INITIALIZER;
static void *notify_thread(void *unused) {
    bl_enter();
    void *cpu = bl_thread_start(bl_new_id(), 0);
    bl_leave();
    for (;;) {
        pthread_mutex_lock(&notice_lock);
        while (first_notice == last_notice) pthread_cond_wait(&noticed, &notice_lock);
        struct notice n = notices[first_notice++ % 256];
        pthread_mutex_unlock(&notice_lock);
        bl_enter();
        // A callback of five arguments; the fifth is in none that are used.
        bl_callback(cpu, n.function, n.a, n.message, n.instance, n.b);
        bl_leave();
    }
    return NULL;
}
static void call_later(struct notice n) {
    static bool started;
    pthread_mutex_lock(&notice_lock);
    if (!started) {
        started = true;
        bl_count_threads(1);
        pthread_t t;
        pthread_create(&t, NULL, notify_thread, NULL);
        pthread_detach(t);
    }
    if (last_notice - first_notice < 256) notices[last_notice++ % 256] = n;
    pthread_cond_signal(&noticed);
    pthread_mutex_unlock(&notice_lock);
}

// How a device tells the program what became of it: a window's message, a
// function of five arguments, or an event.
void bl_sound_tell(uint32_t how, guest callback, uint32_t handle, guest instance, uint32_t message, guest one, guest two) {
    if (how == 0x10000) post(callback, message, handle, one);
    else if (how == 0x30000 && callback) call_later((struct notice){callback, handle, message, instance, one, two});
    else if (how == 0x50000) x_SetEvent(callback);
}

// ---- Wave output --------------------------------------------------------------

struct header { guest data; uint32_t length, recorded; guest user; uint32_t flags, loops; guest next, reserved; };
enum { DONE = 1, PREPARED = 2, BEGIN_LOOP = 4, END_LOOP = 8, QUEUED = 16 };
struct format { uint16_t tag, channels; uint32_t rate, bytes; uint16_t align, bits; };
#define PENDING 128
struct wave {
    AudioQueueRef queue;
    guest callback, instance;
    uint32_t how, handle;
    struct format format;
    bool paused, started;
    float volume;
    // Headers that are being played, and how many copies of each are left.
    struct { struct header *header; int left; } pending[PENDING];
};
#define WAVES 16
static struct wave *waves[WAVES];
static pthread_mutex_t wave_lock = PTHREAD_MUTEX_INITIALIZER;
#define WAVE 0x57000000
// What the mixer makes of all of them.
static float gain = 1;
static void set_volume(struct wave *w) {
    if (!muted()) AudioQueueSetParameter(w->queue, kAudioQueueParam_Volume, w->volume * gain);
}
void bl_wave_gain(float to) {
    gain = to;
    for (int i = 0; i < WAVES; i++)
        if (waves[i]) set_volume(waves[i]);
}

static struct wave *wave(uint32_t h) { return h - WAVE < WAVES ? waves[h - WAVE] : NULL; }

static void tell(struct wave *w, uint32_t message, guest parameter) {
    if (w->how == 0x10000) post(w->callback, message, w->handle, parameter);
    else if (w->how == 0x30000 && w->callback) call_later((struct notice){w->callback, w->handle, message, w->instance, parameter, 0});
    else if (w->how == 0x50000) x_SetEvent(w->callback);
}
static void finish(struct wave *w, int i) {
    struct header *h = w->pending[i].header;
    w->pending[i].header = NULL;
    h->flags = (h->flags | DONE) & ~QUEUED;
    tell(w, 0x3bd, bl_guest(h));
}
static void played(void *context, AudioQueueRef queue, AudioQueueBufferRef buffer) {
    struct wave *w = context;
    struct header *h = buffer->mUserData;
    pthread_mutex_lock(&wave_lock);
    for (int i = 0; i < PENDING; i++)
        if (w->pending[i].header == h && --w->pending[i].left <= 0) {
            finish(w, i);
            break;
        }
    pthread_mutex_unlock(&wave_lock);
    AudioQueueFreeBuffer(queue, buffer);
}

//= i32 waveOutGetNumDevs() => 1
struct capabilities { uint16_t maker, product; uint32_t version; char name[32]; uint32_t formats; uint16_t channels, reserved; uint32_t support; };
//= i32 waveOutGetDevCapsA(i32, ptr, i32)
int x_waveOutGetDevCapsA(uint32_t device, void *to, uint32_t size) {
    struct capabilities c = {1, 1, 0x100, "macOS", 0xfff, 2, 0, 4 | 8 | 0x20};
    memcpy(to, &c, size < sizeof c ? size : sizeof c);
    return 0;
}
//= i32 waveOutOpen(ptr, i32, ptr, i64, i64, i32)
int x_waveOutOpen(guest *to, uint32_t device, const struct format *f, guest callback, guest instance, uint32_t flags) {
    if (!f || f->tag != 1 || !f->rate || f->channels < 1 || f->channels > 2 || (f->bits != 8 && f->bits != 16)) return 32;
    if (flags & 1) return 0;
    int i = 0;
    while (i < WAVES && waves[i]) i++;
    if (i == WAVES) return 4;
    struct wave *w = calloc(1, sizeof *w);
    w->callback = callback, w->instance = instance, w->how = flags & 0x70000, w->handle = WAVE + i, w->format = *f;
    uint32_t frame = f->channels * f->bits / 8;
    AudioStreamBasicDescription d = {f->rate, kAudioFormatLinearPCM,
        (f->bits == 16 ? kLinearPCMFormatFlagIsSignedInteger : 0) | kAudioFormatFlagIsPacked, frame, 1, frame, f->channels, f->bits, 0};
    if (AudioQueueNewOutput(&d, played, w, NULL, NULL, 0, &w->queue)) {
        free(w);
        return 4;
    }
    if (muted()) AudioQueueSetParameter(w->queue, kAudioQueueParam_Volume, 0);
    w->volume = 1, set_volume(w);
    waves[i] = w;
    *to = w->handle;
    tell(w, 0x3bb, 0);
    return 0;
}
//= i32 waveOutPrepareHeader(i32, ptr, i32)
int x_waveOutPrepareHeader(uint32_t h, struct header *header, uint32_t size) {
    if (!wave(h)) return 5;
    header->flags = (header->flags | PREPARED) & ~(DONE | QUEUED);
    return 0;
}
//= i32 waveOutUnprepareHeader(i32, ptr, i32)
int x_waveOutUnprepareHeader(uint32_t h, struct header *header, uint32_t size) {
    if (!wave(h)) return 5;
    if (header->flags & QUEUED) return 33;
    header->flags &= ~PREPARED;
    return 0;
}
//= i32 waveOutWrite(i32, ptr, i32)
int x_waveOutWrite(uint32_t h, struct header *header, uint32_t size) {
    struct wave *w = wave(h);
    if (!w) return 5;
    if (!(header->flags & PREPARED)) return 34;
    pthread_mutex_lock(&wave_lock);
    int i = 0;
    while (i < PENDING && w->pending[i].header) i++;
    // Less than a millisecond of sound, with nothing before it, has been played
    // by the time anyone can look: programs try a device this way.
    bool queued = false;
    for (int n = 0; n < PENDING; n++) queued |= w->pending[n].header != NULL;
    uint32_t a_millisecond = w->format.rate * w->format.channels * w->format.bits / 8 / 1000;
    if (!queued && !w->paused && header->length < a_millisecond && !(header->flags & BEGIN_LOOP)) {
        header->flags |= DONE;
        tell(w, 0x3bd, bl_guest(header));
        pthread_mutex_unlock(&wave_lock);
        return 0;
    }
    if (i == PENDING) {
        pthread_mutex_unlock(&wave_lock);
        return 7;
    }
    // One that loops by itself is put in as many times as it says.
    int copies = (header->flags & (BEGIN_LOOP | END_LOOP)) == (BEGIN_LOOP | END_LOOP) ? header->loops : 1;
    copies = copies < 1 ? 1 : copies > 200 ? 200 : copies;
    header->flags = (header->flags | QUEUED) & ~DONE;
    w->pending[i].header = header, w->pending[i].left = copies;
    pthread_mutex_unlock(&wave_lock);
    for (int n = 0; n < copies; n++) {
        AudioQueueBufferRef b;
        if (!header->length || AudioQueueAllocateBuffer(w->queue, header->length, &b)) {
            pthread_mutex_lock(&wave_lock);
            if (w->pending[i].header == header) finish(w, i);
            pthread_mutex_unlock(&wave_lock);
            break;
        }
        memcpy(b->mAudioData, H(header->data), header->length);
        b->mAudioDataByteSize = header->length;
        b->mUserData = header;
        AudioQueueEnqueueBuffer(w->queue, b, 0, NULL);
    }
    if (!w->paused && !w->started) w->started = !AudioQueueStart(w->queue, NULL);
    return 0;
}
//= i32 waveOutPause(i32)
int x_waveOutPause(uint32_t h) {
    struct wave *w = wave(h);
    if (!w) return 5;
    w->paused = true;
    AudioQueuePause(w->queue);
    return 0;
}
//= i32 waveOutRestart(i32)
int x_waveOutRestart(uint32_t h) {
    struct wave *w = wave(h);
    if (!w) return 5;
    w->paused = false;
    w->started = !AudioQueueStart(w->queue, NULL);
    return 0;
}
//= i32 waveOutReset(i32)
int x_waveOutReset(uint32_t h) {
    struct wave *w = wave(h);
    if (!w) return 5;
    // Everything counts as played at once; what comes back later is not found.
    pthread_mutex_lock(&wave_lock);
    for (int i = 0; i < PENDING; i++)
        if (w->pending[i].header) finish(w, i);
    pthread_mutex_unlock(&wave_lock);
    AudioQueueStop(w->queue, true);
    w->started = w->paused = false;
    return 0;
}
//= i32 waveOutBreakLoop(i32) => 0
//= i32 waveOutClose(i32)
int x_waveOutClose(uint32_t h) {
    struct wave *w = wave(h);
    if (!w) return 5;
    for (int i = 0; i < PENDING; i++)
        if (w->pending[i].header) return 33;
    AudioQueueDispose(w->queue, true);
    waves[h - WAVE] = NULL;
    tell(w, 0x3bc, 0);
    free(w);
    return 0;
}
struct position { uint32_t type, value, more[1]; };
//= i32 waveOutGetPosition(i32, ptr, i32)
int x_waveOutGetPosition(uint32_t h, struct position *to, uint32_t size) {
    struct wave *w = wave(h);
    if (!w) return 5;
    AudioTimeStamp t = {0};
    uint64_t samples = w->started && !AudioQueueGetCurrentTime(w->queue, NULL, &t, NULL) && t.mSampleTime > 0 ? t.mSampleTime : 0;
    if (to->type == 1) to->value = samples * 1000 / w->format.rate;
    else if (to->type == 2) to->value = samples;
    else to->type = 4, to->value = samples * w->format.align;
    return 0;
}
//= i32 waveOutSetVolume(i32, i32)
int x_waveOutSetVolume(uint32_t h, uint32_t volume) {
    struct wave *w = wave(h);
    if (w) w->volume = (volume & 0xffff) / 65535.0f, set_volume(w);
    return 0;
}
//= i32 waveOutGetVolume(i32, ptr)
int x_waveOutGetVolume(uint32_t h, uint32_t *to) { return *to = 0xffffffff, 0; }
//= i32 waveOutGetID(i32, ptr)
int x_waveOutGetID(uint32_t h, uint32_t *to) { return *to = 0, wave(h) ? 0 : 5; }
//= i32 waveOutGetErrorTextA(i32, ptr, i32)
int x_waveOutGetErrorTextA(uint32_t error, char *to, uint32_t room) { return snprintf(to, room, "Sound error %u", error), 0; }

// There are no auxiliary devices.
//= i32 auxGetNumDevs() => 0
//= i32 auxGetDevCapsA(i32, ptr, i32) => 2
//= i32 auxSetVolume|auxGetVolume(i32, i32) => 2

// ---- Whole sounds --------------------------------------------------------------

static AVAudioPlayer *whole;
// With `SND_ASYNC` 1, `SND_MEMORY` 4 and `SND_LOOP` 8.
static int play(const char *name, uint32_t flags) {
    @autoreleasepool {
        [whole stop];
        [whole release];
        whole = nil;
        if (!name) return 1;
        // Sounds in resources and by the numbers of events are not there.
        if ((uintptr_t)name < 0x10000 || (flags & 0x40004) == 0x40004) return 1;
        NSData *data = nil;
        if (flags & 4) {
            uint32_t length;
            memcpy(&length, name + 4, 4);
            data = [NSData dataWithBytes:name length:length + 8];
        } else {
            char *path = bl_path(name);
            data = [NSData dataWithContentsOfFile:@(path)];
            guest_free(path);
        }
        if (!data) return 0;
        whole = [[AVAudioPlayer alloc] initWithData:data error:nil];
        if (!whole) return 0;
        whole.numberOfLoops = flags & 8 ? -1 : 0;
        if (muted()) whole.volume = 0;
        [whole play];
        if (!(flags & 1)) {
            bl_leave();
            while (whole.playing) usleep(10000);
            bl_enter();
        }
        return 1;
    }
}
//= i32 sndPlaySoundA(ptr, i32)
int x_sndPlaySoundA(const char *name, uint32_t flags) { return play(name, flags); }
//= i32 PlaySoundA(ptr, i64, i32)
int x_PlaySoundA(const char *name, int64_t module, uint32_t flags) { return play(name, flags); }
//= i32 PlaySoundW(ptr, i64, i32)
int x_PlaySoundW(const utf16 *name, int64_t module, uint32_t flags) {
    char *s = (uintptr_t)name >= 0x10000 && !(flags & 4) ? bl_narrow(name) : NULL;
    int r = play(s ? s : (const char *)name, flags);
    guest_free(s);
    return r;
}

// ---- MCI -----------------------------------------------------------------------
//
// Devices for files: MIDI, and waves.

#define DEVICES 16
static struct device { AVMIDIPlayer *midi; AVAudioPlayer *wave; bool used; unsigned play; char alias[64]; } devices[DEVICES];

static void notify(guest window, uint32_t id) { post(window, 0x3b9, 1, id); }
static void start(uint32_t id, guest window) {
    struct device *d = &devices[id - 1];
    unsigned play = ++d->play;
    void (^ended)(void) = ^{
        dispatch_async(dispatch_get_main_queue(), ^{
            if (devices[id - 1].play == play) notify(window, id);
        });
    };
    if (d->midi) {
        if (muted()) return;
        [d->midi play:window ? ended : nil];
    } else {
        if (muted()) d->wave.volume = 0;
        [d->wave play];
        if (window) dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (d->wave.duration - d->wave.currentTime) * NSEC_PER_SEC), dispatch_get_main_queue(), ended);
    }
}
// The parameters are a structure whose members are as far apart as pointers
// are long, but for the numbers of 32 bits, which are in the low halves.
static uint32_t command(uint32_t id, uint32_t message, uint32_t flags, guest *p) {
    if (message == 0x803) {   // open
        if (!(flags & 0x200) || !p || !p[3]) return 0x114;
        uint32_t n = 1;
        while (n <= DEVICES && devices[n - 1].used) n++;
        if (n > DEVICES) return 0x115;
        struct device *d = &devices[n - 1];
        char *path = bl_path(H(p[3]));
        NSURL *url = [NSURL fileURLWithPath:@(path)];
        const char *dot = strrchr(path, '.');
        if (dot && (!strcasecmp(dot, ".mid") || !strcasecmp(dot, ".midi") || !strcasecmp(dot, ".rmi")))
            d->midi = [[AVMIDIPlayer alloc] initWithContentsOfURL:url soundBankURL:nil error:nil];
        else
            d->wave = [[AVAudioPlayer alloc] initWithContentsOfURL:url error:nil];
        guest_free(path);
        if (!d->midi && !d->wave) return 0x113;
        d->used = true;
        if (flags & 0x400 && p[4]) snprintf(d->alias, sizeof d->alias, "%s", (const char *)H(p[4]));
        [d->midi prepareToPlay];
        p[1] = n;
        return 0;
    }
    if (id == 0xffffffff && message == 0x804) {
        for (uint32_t i = 1; i <= DEVICES; i++)
            if (devices[i - 1].used) command(i, message, 0, NULL);
        return 0;
    }
    if (id - 1 >= DEVICES || !devices[id - 1].used) return 0x101;
    struct device *d = &devices[id - 1];
    switch (message) {
    case 0x804:   // close
        d->play++;
        [d->midi stop];
        [d->wave stop];
        [d->midi release];
        [d->wave release];
        *d = (struct device){.play = d->play};
        break;
    case 0x806:   // play, from a time in milliseconds
        if (flags & 4 && p) d->midi.currentPosition = d->wave.currentTime = (uint32_t)p[1] / 1000.0;
        start(id, flags & 1 && p ? p[0] : 0);
        return 0;
    case 0x807:   // seek
        if (flags & 0x100) d->midi.currentPosition = d->wave.currentTime = 0;
        else if (flags & 8 && p) d->midi.currentPosition = d->wave.currentTime = (uint32_t)p[1] / 1000.0;
        break;
    case 0x808:   // stop
    case 0x809:   // pause
        d->play++;
        [d->midi stop];
        [d->wave pause];
        break;
    case 0x855:   // resume
        start(id, 0);
        break;
    case 0x814:   // status: length, mode or position
        if (!p) return 0x111;
        if ((uint32_t)p[2] == 1) p[1] = (d->midi ? d->midi.duration : d->wave.duration) * 1000;
        else if ((uint32_t)p[2] == 2) p[1] = (d->midi ? d->midi.currentPosition : d->wave.currentTime) * 1000;
        else if ((uint32_t)p[2] == 4) p[1] = d->midi.playing || d->wave.playing ? 526 : 525;
        else p[1] = 0;
        break;
    case 0x80d:   // set
        break;
    default:
        return 0x105;
    }
    if (flags & 1 && p) notify(p[0], id);
    return 0;
}
//= i32 mciSendCommandA(i32, i32, i32, ptr)
int x_mciSendCommandA(uint32_t id, uint32_t message, uint32_t flags, guest *parameters) {
    @autoreleasepool {
        return command(id, message, flags, parameters);
    }
}
//= i32 mciSendStringA(ptr, ptr, i32, i64)
int x_mciSendStringA(const char *text, char *answer, uint32_t room, int64_t window) {
    if (answer && room) *answer = 0;
    return 0x105;
}
//= i32 mciGetErrorStringA(i32, ptr, i32)
int x_mciGetErrorStringA(uint32_t error, char *to, uint32_t room) { return snprintf(to, room, "Sound error %u", error), 1; }

// ---- RIFF files ----------------------------------------------------------------

#define FILES 32
static FILE *files[FILES];
#define MMIO 0x4d000000
static FILE *file(uint32_t h) { return h - MMIO < FILES ? files[h - MMIO] : NULL; }
struct open_information { uint32_t flags, procedure_type; guest procedure; uint16_t error; };
// As on Windows, a file to be read whose name is not a full path is looked for
// in the program's folder first, and only then in the current one.
static FILE *beside_program(const char *name) {
    if (!name[0] || name[0] == '/' || name[0] == '\\' || name[1] == ':') return NULL;
    char program[PATH_MAX], real[PATH_MAX], path[PATH_MAX];
    uint32_t size = sizeof program;
    if (_NSGetExecutablePath(program, &size) || !realpath(program, real)) return NULL;
    *strrchr(real, '/') = 0;
    if (snprintf(path, sizeof path, "%s/%s", real, name) >= (int)sizeof path) return NULL;
    for (char *p = path + strlen(real); *p; p++)
        if (*p == '\\') *p = '/';
    return fopen(path, "rb");
}
//= i64 mmioOpenA(ptr, ptr, i32)
int64_t x_mmioOpenA(const char *name, struct open_information *info, uint32_t flags) {
    int i = 0;
    while (i < FILES && files[i]) i++;
    if (i < FILES && name) {
        char *path = bl_path(name);
        if (!(flags & 0x1003)) files[i] = beside_program(name);
        if (!files[i]) files[i] = fopen(path, flags & 0x1000 ? "w+b" : flags & 3 ? "r+b" : "rb");
        guest_free(path);
        if (files[i]) return MMIO + i;
    }
    if (info) info->error = 257;
    return 0;
}
//= i32 mmioClose(i32, i32)
int x_mmioClose(uint32_t h, uint32_t flags) {
    if (!file(h)) return 5;
    fclose(files[h - MMIO]);
    files[h - MMIO] = NULL;
    return 0;
}
//= i32 mmioRead(i32, ptr, i32)
int x_mmioRead(uint32_t h, void *to, int n) { return file(h) && n >= 0 ? (int)fread(to, 1, n, file(h)) : -1; }
//= i32 mmioWrite(i32, ptr, i32)
int x_mmioWrite(uint32_t h, const void *from, int n) { return file(h) && n >= 0 ? (int)fwrite(from, 1, n, file(h)) : -1; }
//= i32 mmioSeek(i32, i32, i32)
int x_mmioSeek(uint32_t h, int to, int how) { return file(h) && !fseek(file(h), to, how) ? (int)ftell(file(h)) : -1; }
struct chunk { uint32_t id, size, type, offset, flags; };
#define FOURCC(a, b, c, d) ((uint32_t)(a) | (b) << 8 | (c) << 16 | (uint32_t)(d) << 24)
//= i32 mmioDescend(i32, ptr, ptr, i32)
int x_mmioDescend(uint32_t h, struct chunk *to, const struct chunk *parent, uint32_t flags) {
    FILE *f = file(h);
    if (!f) return 5;
    uint32_t wanted_id = flags & 0x10 ? to->id : flags & 0x20 ? FOURCC('R', 'I', 'F', 'F') : flags & 0x40 ? FOURCC('L', 'I', 'S', 'T') : 0;
    uint32_t wanted_type = flags & 0x60 ? to->type : 0;
    long end = parent ? (long)parent->offset + parent->size : 0x7fffffff;
    for (;;) {
        long at = ftell(f);
        uint32_t head[2], type = 0;
        if (at < 0 || at + 8 > end || fread(head, 4, 2, f) != 2) return 265;
        bool list = head[0] == FOURCC('R', 'I', 'F', 'F') || head[0] == FOURCC('L', 'I', 'S', 'T');
        if (list && fread(&type, 4, 1, f) != 1) return 265;
        if ((!wanted_id || head[0] == wanted_id) && (!wanted_type || type == wanted_type)) {
            *to = (struct chunk){head[0], head[1], type, at + 8, 0};
            return 0;
        }
        if (fseek(f, at + 8 + head[1] + (head[1] & 1), SEEK_SET)) return 265;
    }
}
//= i32 mmioAscend(i32, ptr, i32)
int x_mmioAscend(uint32_t h, struct chunk *c, uint32_t flags) {
    FILE *f = file(h);
    if (!f) return 5;
    // A chunk that was written gets its size.
    if (c->flags & 0x10000000) {
        long end = ftell(f);
        c->size = end - c->offset;
        fseek(f, (long)c->offset - 4, SEEK_SET);
        fwrite(&c->size, 4, 1, f);
        if (c->size & 1) fseek(f, end, SEEK_SET), fputc(0, f);
    }
    return fseek(f, (long)c->offset + c->size + (c->size & 1), SEEK_SET) ? 263 : 0;
}
//= i32 mmioCreateChunk(i32, ptr, i32)
int x_mmioCreateChunk(uint32_t h, struct chunk *c, uint32_t flags) {
    FILE *f = file(h);
    if (!f) return 5;
    if (flags & 0x20) c->id = FOURCC('R', 'I', 'F', 'F');
    if (flags & 0x40) c->id = FOURCC('L', 'I', 'S', 'T');
    fwrite(c, 4, 2, f);
    c->offset = ftell(f), c->flags = 0x10000000;
    if (flags & 0x60) fwrite(&c->type, 4, 1, f);
    return 0;
}
//= i32 mmioStringToFOURCCA(ptr, i32)
int x_mmioStringToFOURCCA(const char *s, uint32_t flags) {
    char c[4] = {' ', ' ', ' ', ' '};
    for (int i = 0; i < 4 && s[i]; i++) c[i] = flags & 0x10 ? toupper((uint8_t)s[i]) : s[i];
    return FOURCC((uint8_t)c[0], (uint8_t)c[1], (uint8_t)c[2], (uint8_t)c[3]);
}

// ---- Timers ---------------------------------------------------------------------

static dispatch_source_t timers[16];
struct time_capabilities { uint32_t lowest, highest; };
//= i32 timeGetDevCaps(ptr, i32)
int x_timeGetDevCaps(struct time_capabilities *to, uint32_t size) { return *to = (struct time_capabilities){1, 1000000}, 0; }
//= i32 timeSetEvent(i32, i32, i64, i64, i32)
int x_timeSetEvent(uint32_t delay, uint32_t resolution, guest function, guest user, uint32_t how) {
    int i = 0;
    while (i < 16 && timers[i]) i++;
    if (i == 16) return 0;
    dispatch_source_t t = dispatch_source_create(DISPATCH_SOURCE_TYPE_TIMER, 0, 0, dispatch_get_global_queue(QOS_CLASS_USER_INTERACTIVE, 0));
    uint64_t period = (delay ? delay : 1) * NSEC_PER_MSEC;
    dispatch_source_set_timer(t, dispatch_time(DISPATCH_TIME_NOW, period), how & 1 ? period : DISPATCH_TIME_FOREVER, NSEC_PER_MSEC / 2);
    uint32_t id = i + 1;
    dispatch_source_set_event_handler(t, ^{
        if (how & 0x30) x_SetEvent(function);
        else call_later((struct notice){function, id, 0, user, 0, 0});
    });
    timers[i] = t;
    dispatch_resume(t);
    return id;
}
//= i32 timeKillEvent(i32)
int x_timeKillEvent(uint32_t id) {
    if (id - 1 >= 16 || !timers[id - 1]) return 97;
    dispatch_source_cancel(timers[id - 1]);
    dispatch_release(timers[id - 1]);
    timers[id - 1] = NULL;
    return 0;
}
