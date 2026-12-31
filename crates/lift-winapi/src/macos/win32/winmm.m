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
// A stream is in a file, in memory, or behind a procedure of the program's.
#define STREAM_COUNT 32
#define MMIO 0x4d000000
// MMIOINFO, as 32-bit programs have it.
struct open_information {
    uint32_t flags, procedure_type;
    guest procedure;
    uint32_t error, task, size;
    guest buffer, next, end_read, end_write;
    uint32_t buffer_offset, disk_offset, more[5], self;
};
struct stream {
    bool used, own;
    FILE *file;
    // In memory: the bytes, how many are written, and what there is room for.
    guest memory;
    uint32_t filled, room, grow;
    bool own_memory;
    // Of a procedure: it, and the MMIOINFO that it is given.
    guest procedure;
    struct open_information *info;
    uint32_t position, flags, type;
    // What a program sees of a file by `mmioGetInfo`.
    guest buffer;
    uint32_t buffer_size, buffer_start, buffer_filled;
};
static struct stream streams[STREAM_COUNT];
static struct { uint32_t type; guest procedure; } procedures[16];
extern _Thread_local void *bl_cpu __asm("_bl.cpu");
static struct stream *stream_of(uint32_t h) { return h - MMIO < STREAM_COUNT && streams[h - MMIO].used ? &streams[h - MMIO] : NULL; }
static uint32_t tell_procedure(struct stream *s, uint32_t message, uint32_t a, uint32_t b) {
    return bl_callback(bl_cpu, s->procedure, bl_guest(s->info), message, a, b);
}
static int take(struct stream *s, void *to, uint32_t length) {
    int done;
    if (s->file) {
        fseek(s->file, s->position, SEEK_SET);
        done = fread(to, 1, length, s->file);
    } else if (s->procedure) {
        done = tell_procedure(s, 0, bl_guest(to), length);
    } else {
        uint32_t left = s->filled > s->position ? s->filled - s->position : 0;
        done = length < left ? length : left;
        memcpy(to, (uint8_t *)H(s->memory) + s->position, done);
    }
    if (done > 0) s->position += done;
    return done;
}
static int give(struct stream *s, const void *from, uint32_t length) {
    int done = length;
    if (s->file) {
        fseek(s->file, s->position, SEEK_SET);
        done = fwrite(from, 1, length, s->file);
    } else if (s->procedure) {
        done = tell_procedure(s, 1, bl_guest(from), length);
    } else {
        uint32_t end = s->position + length;
        if (end > s->room) {
            if (!s->grow || !s->own_memory) return -1;
            s->room += (end - s->room + s->grow - 1) / s->grow * s->grow;
            s->memory = bl_guest(guest_realloc(H(s->memory), s->room));
        }
        if (end > s->filled) s->filled = end;
        memcpy((uint8_t *)H(s->memory) + s->position, from, length);
    }
    if (done > 0) s->position += done;
    return done;
}
static int seek(struct stream *s, int by, int from) {
    int64_t end = s->filled;
    if (s->file) {
        fseek(s->file, 0, SEEK_END);
        end = ftell(s->file);
    } else if (s->procedure) {
        // Where it is, it knows without the procedure.
        if (!by && from == 1) return s->position;
        // From the place that this knows, as the program may have read ahead.
        if (from == 1) by += s->position, from = 0;
        else if (from == 2) by = tell_procedure(s, 2, 0, 2) - by, from = 0;
        int at = tell_procedure(s, 2, by, from);
        if (at >= 0) s->position = at;
        return at;
    }
    // Windows takes the distance from the end away, whatever is written of it.
    int64_t to = from == 0 ? by : from == 1 ? (int64_t)s->position + by : from == 2 ? end - by : -1;
    if (to < 0 || (!s->file && to > end)) return -1;
    return s->position = to;
}
//= i32 mmioSetBuffer(i32, ptr, i32, i32)
int x_mmioSetBuffer(uint32_t h, void *at, uint32_t size, uint32_t flags) {
    struct stream *s = stream_of(h);
    if (!s) return 5;
    if (s->own) guest_free(H(s->buffer));
    s->own = !at && size;
    s->buffer = s->own ? bl_guest(guest_malloc(size)) : bl_guest(at);
    s->buffer_size = size, s->buffer_start = s->position, s->buffer_filled = 0;
    return 0;
}
//= i64 mmioOpenA(ptr, ptr, i32)
int64_t x_mmioOpenA(const char *name, struct open_information *info, uint32_t flags) {
    uint32_t type = info ? info->procedure_type : 0, error = 257;
    guest procedure = info ? info->procedure : 0;
    for (int i = 0; !procedure && type && i < 16; i++)
        if (procedures[i].type == type) procedure = procedures[i].procedure;
    char *path = name && !procedure ? bl_path(name) : NULL;
    // To ask whether there is such a file, or to delete it.
    if (path && flags & 0x4200) {
        int64_t found = flags & 0x4000 ? access(path, F_OK) == 0 : unlink(path) == 0;
        guest_free(path);
        return found;
    }
    int i = 0;
    while (i < STREAM_COUNT && streams[i].used) i++;
    struct stream *s = i < STREAM_COUNT ? &streams[i] : NULL;
    if (s) {
        *s = (struct stream){.used = true, .flags = flags, .type = type};
        if (procedure) {
            s->procedure = procedure;
            s->info = guest_calloc(1, sizeof *s->info);
            if (info) *s->info = *info;
            s->info->flags = flags, s->info->procedure = procedure, s->info->disk_offset = 0;
            error = tell_procedure(s, 3, name ? bl_guest(name) : 0, 0);
            if (error) guest_free(s->info);
            s->used = !error;
        } else if (type == 0x204d454d || (!name && info && type != 0x20534f44)) {
            // "MEM ", or "DOS " for a file.
            s->room = info->size, s->grow = info->more[0];
            s->memory = info->buffer;
            s->filled = flags & 0x1000 ? 0 : info->size;
            if (!s->memory) s->memory = bl_guest(guest_calloc(s->room ?: 1, 1)), s->own_memory = true, s->filled = 0;
            else s->grow = 0;
        } else if (path) {
            if (!(flags & 0x1003)) s->file = beside_program(name);
            if (!s->file) s->file = fopen(path, flags & 0x1000 ? "w+b" : flags & 3 ? "r+b" : "rb");
            s->used = s->file != NULL;
        } else s->used = false;
    }
    guest_free(path);
    if (!s || !s->used) {
        if (info) info->error = error;
        return 0;
    }
    if (info) info->error = 0;
    if (flags & 0x10000 || (info && info->size && s->file))
        x_mmioSetBuffer(MMIO + i, info && info->buffer ? H(info->buffer) : NULL, info && info->size ? info->size : 8192, 0);
    return MMIO + i;
}
//= i32 mmioClose(i32, i32)
int x_mmioClose(uint32_t h, uint32_t flags) {
    struct stream *s = stream_of(h);
    if (!s) return 5;
    int result = 0;
    if (s->own) guest_free(H(s->buffer));
    if (s->file) fclose(s->file);
    else if (s->procedure) {
        result = tell_procedure(s, 4, flags, 0);
        guest_free(s->info);
    } else if (s->own_memory) guest_free(H(s->memory));
    s->used = false;
    return result;
}
//= i32 mmioRead(i32, ptr, i32)
int x_mmioRead(uint32_t h, void *to, int n) { return stream_of(h) && n >= 0 ? take(stream_of(h), to, n) : -1; }
//= i32 mmioWrite(i32, ptr, i32)
int x_mmioWrite(uint32_t h, const void *from, int n) { return stream_of(h) && n >= 0 ? give(stream_of(h), from, n) : -1; }
//= i32 mmioSeek(i32, i32, i32)
int x_mmioSeek(uint32_t h, int to, int how) { return stream_of(h) ? seek(stream_of(h), to, how) : -1; }
//= i32 mmioFlush(i32, i32)
int x_mmioFlush(uint32_t h, uint32_t flags) {
    struct stream *s = stream_of(h);
    if (!s) return 5;
    if (s->file) fflush(s->file);
    return 0;
}

#define DIRTY 0x10000000
//= i32 mmioGetInfo(i32, ptr, i32)
int x_mmioGetInfo(uint32_t h, struct open_information *to, uint32_t flags) {
    struct stream *s = stream_of(h);
    if (!s) return 5;
    guest at = s->memory;
    uint32_t size = s->room, start = 0, filled = s->filled;
    if (s->file || s->procedure) {
        // A place that is not in the buffer is one before it is filled.
        if (s->position < s->buffer_start || s->position > s->buffer_start + s->buffer_filled)
            s->buffer_start = s->position, s->buffer_filled = 0;
        at = s->buffer, size = s->buffer_size, start = s->buffer_start, filled = s->buffer_filled;
    }
    *to = (struct open_information){.flags = s->flags, .procedure_type = s->type, .procedure = s->procedure, .size = size, .buffer = at,
        .next = at ? at + s->position - start : 0, .end_read = at + filled, .end_write = s->flags & 3 ? at + size : at,
        .buffer_offset = start, .disk_offset = s->position, .self = h};
    return 0;
}
//= i32 mmioSetInfo(i32, ptr, i32)
int x_mmioSetInfo(uint32_t h, const struct open_information *from, uint32_t flags) {
    struct stream *s = stream_of(h);
    if (!s) return 5;
    uint32_t start = s->file || s->procedure ? s->buffer_start : 0;
    if (from->buffer) {
        // What the program wrote into it goes to the file.
        if (from->flags & DIRTY && (s->file || s->procedure)) {
            s->position = start;
            give(s, H(from->buffer), from->next - from->buffer);
        }
        s->position = start + (from->next - from->buffer);
    }
    return 0;
}
//= i32 mmioAdvance(i32, ptr, i32)
int x_mmioAdvance(uint32_t h, struct open_information *info, uint32_t flags) {
    struct stream *s = stream_of(h);
    if (!s) return 5;
    if (info) x_mmioSetInfo(h, info, 0);
    if (s->file || s->procedure) {
        if (!s->buffer) return 266;
        uint32_t start = s->position;
        // One that is written begins empty.
        int filled = flags & 1 ? 0 : take(s, H(s->buffer), s->buffer_size);
        if (filled < 0) return 261;
        s->position = start, s->buffer_start = start, s->buffer_filled = filled;
    }
    if (info) x_mmioGetInfo(h, info, 0);
    return 0;
}
//= i32 mmioInstallIOProcA(i32, ptr, i32) = x_mmioInstallIOProcA
int x_mmioInstallIOProcA(uint32_t type, void *procedure, uint32_t flags) {
    int i = 0, free_one = -1;
    for (; i < 16 && procedures[i].type != type; i++)
        if (!procedures[i].type && free_one < 0) free_one = i;
    switch (flags & 0xf0000) {
    case 0x10000:
        if (i == 16) i = free_one;
        if (i < 0 || i == 16) return 0;
        procedures[i].type = type, procedures[i].procedure = bl_guest(procedure);
        return bl_guest(procedure);
    case 0x20000: {
        if (i == 16) return 0;
        guest old = procedures[i].procedure;
        procedures[i].type = 0, procedures[i].procedure = 0;
        return old;
    }
    default: return i == 16 ? 0 : procedures[i].procedure;
    }
}

struct chunk { uint32_t id, size, type, offset, flags; };
#define FOURCC(a, b, c, d) ((uint32_t)(a) | (b) << 8 | (c) << 16 | (uint32_t)(d) << 24)
//= i32 mmioDescend(i32, ptr, ptr, i32)
int x_mmioDescend(uint32_t h, struct chunk *to, const struct chunk *parent, uint32_t flags) {
    struct stream *s = stream_of(h);
    if (!s) return 5;
    uint32_t wanted_id = flags & 0x10 ? to->id : flags & 0x20 ? FOURCC('R', 'I', 'F', 'F') : flags & 0x40 ? FOURCC('L', 'I', 'S', 'T') : 0;
    uint32_t wanted_type = flags & 0x60 ? to->type : 0;
    uint64_t end = parent ? (uint64_t)parent->offset + parent->size : UINT64_MAX;
    uint32_t *head = guest_calloc(3, 4);
    int result = 265;
    for (;;) {
        uint32_t at = s->position;
        if (at >= end || take(s, head, 8) != 8) break;
        head[2] = 0;
        bool list = head[0] == FOURCC('R', 'I', 'F', 'F') || head[0] == FOURCC('L', 'I', 'S', 'T');
        if (list && take(s, head + 2, 4) != 4) head[2] = 0;
        *to = (struct chunk){head[0], head[1], head[2], at + 8, 0};
        if ((!wanted_id || head[0] == wanted_id) && (!wanted_type || head[2] == wanted_type)) {
            result = 0;
            break;
        }
        uint64_t next = (uint64_t)at + 8 + head[1] + (head[1] & 1);
        if (next > INT32_MAX || seek(s, next, 0) == -1) break;
    }
    guest_free(head);
    return result;
}
//= i32 mmioAscend(i32, ptr, i32)
int x_mmioAscend(uint32_t h, struct chunk *c, uint32_t flags) {
    struct stream *s = stream_of(h);
    if (!s) return 5;
    uint32_t size = c->size;
    if (c->flags & DIRTY) {
        // Its size is known now.
        uint32_t now = s->position - c->offset;
        uint32_t *word = guest_calloc(1, 4);
        bool failed = now & 1 && give(s, word, 1) != 1;
        if (!failed && now != size) {
            size = c->size = *word = now;
            seek(s, c->offset - 4, 0);
            failed = give(s, word, 4) != 4;
        }
        guest_free(word);
        if (failed) return 262;
        c->flags &= ~DIRTY;
    }
    uint64_t end = (uint64_t)c->offset + size + (size & 1);
    return end > INT32_MAX || seek(s, end, 0) == -1 ? 263 : 0;
}
//= i32 mmioCreateChunk(i32, ptr, i32)
int x_mmioCreateChunk(uint32_t h, struct chunk *c, uint32_t flags) {
    struct stream *s = stream_of(h);
    if (!s) return 5;
    if (flags & 0x20) c->id = FOURCC('R', 'I', 'F', 'F');
    if (flags & 0x40) c->id = FOURCC('L', 'I', 'S', 'T');
    c->offset = s->position + 8, c->flags = DIRTY;
    int length = flags & 0x60 ? 12 : 8;
    uint32_t *head = guest_calloc(3, 4);
    memcpy(head, c, 12);
    int r = give(s, head, length) == length ? 0 : 262;
    guest_free(head);
    return r;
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
    // Delays of a millisecond up to 1000000.
    if (i == 16 || !delay || delay > 1000000) return 0;
    dispatch_source_t t = dispatch_source_create(DISPATCH_SOURCE_TYPE_TIMER, 0, 0, dispatch_get_global_queue(QOS_CLASS_USER_INTERACTIVE, 0));
    uint64_t period = delay * NSEC_PER_MSEC;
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
