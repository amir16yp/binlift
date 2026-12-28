// DirectSound 8 for 32-bit programs: buffers of samples in the program's memory,
// mixed to the default output. A sound placed in space fades with its distance
// and leans to its side; there is no doppler shift and no cones.
//
// BINLIFT_MUTE plays nothing, and BINLIFT_AUDIO names a file to write what was
// mixed to, as two 32-bit floats a frame.
#import <AudioToolbox/AudioToolbox.h>
#include <math.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "guest.h"

extern int x_SetEvent(int64_t);

#define RATE 44100
#define FRAMES 1024

struct samples { uint32_t users, size; uint8_t *bytes; };
struct notify { uint32_t offset, event; };
// The first member of what the program holds is its table of functions.
struct device { uint32_t table, refs; };
struct part { uint32_t table; struct buffer *of; };
struct buffer {
    uint32_t table, refs, flags;
    struct samples *data;   // none for the primary buffer
    uint16_t channels, bits;
    uint32_t rate, frequency;
    int volume, pan;
    bool playing, looping;
    double at;              // the frame being played
    float position[3], nearest, farthest;
    uint32_t mode;          // 1 the position is from the listener, 2 not placed
    struct part *notify, *space, *listener;
    struct notify *notes;
    uint32_t notes_count;
    struct buffer *next;
};

static pthread_mutex_t mixing = PTHREAD_MUTEX_INITIALIZER;
static struct buffer *buffers;
static struct { float position[3], front[3], top[3], rolloff; } listener = {{0}, {0, 0, 1}, {0, 1, 0}, 1};

// What a placed sound is heard at on each side.
static void place(const struct buffer *b, float side[2]) {
    float to[3], far = 0, right[3], across = 0;
    for (int i = 0; i < 3; i++) {
        to[i] = b->position[i] - (b->mode == 1 ? 0 : listener.position[i]);
        far += to[i] * to[i];
    }
    far = sqrtf(far);
    // Left-handed: right is top cross front.
    for (int i = 0; i < 3; i++) {
        int j = (i + 1) % 3, k = (i + 2) % 3;
        right[i] = listener.top[j] * listener.front[k] - listener.top[k] * listener.front[j];
        across += right[i] * to[i];
    }
    float heard = fminf(far, b->farthest);
    float gain = heard > b->nearest ? b->nearest / (b->nearest + listener.rolloff * (heard - b->nearest)) : 1;
    float lean = far > 0 ? fminf(1, fmaxf(-1, across / far)) : 0;
    side[0] *= gain * (lean > 0 ? 1 - lean : 1);
    side[1] *= gain * (lean < 0 ? 1 + lean : 1);
}

// ---- The mixer ------------------------------------------------------------------

static float sample(const struct buffer *b, uint32_t frame, int channel) {
    uint32_t i = frame * b->channels + (channel < b->channels ? channel : 0);
    return b->bits == 8 ? (b->data->bytes[i] - 128) / 128.f : ((const int16_t *)b->data->bytes)[i] / 32768.f;
}
// Signal what was passed going from byte `from` up to byte `to`.
static void passed(const struct buffer *b, uint32_t from, uint32_t to) {
    for (uint32_t i = 0; i < b->notes_count; i++)
        if (b->notes[i].offset >= from && b->notes[i].offset < to) x_SetEvent(b->notes[i].event);
}
static void mix_one(struct buffer *b, float *to, int count) {
    uint32_t align = b->channels * b->bits / 8, frames = b->data->size / align;
    if (!frames) return;
    double step = (double)(b->frequency ?: b->rate) / RATE, at = b->at;
    float gain = powf(10, b->volume / 2000.f), side[2] = {gain, gain};
    if (b->pan > 0) side[0] *= powf(10, -b->pan / 2000.f);
    if (b->pan < 0) side[1] *= powf(10, b->pan / 2000.f);
    if (b->flags & 0x10 && b->mode != 2) place(b, side);
    uint32_t before = (uint32_t)at * align;
    for (int i = 0; i < count; i++) {
        uint32_t f = at, n = f + 1 < frames ? f + 1 : b->looping ? 0 : f;
        float part = at - f;
        for (int c = 0; c < 2; c++) to[2 * i + c] += side[c] * (sample(b, f, c) * (1 - part) + sample(b, n, c) * part);
        at += step;
        if (at < frames) continue;
        passed(b, before, b->data->size);
        before = 0;
        if (!b->looping) {
            b->playing = false, at = 0;
            for (uint32_t k = 0; k < b->notes_count; k++)
                if (b->notes[k].offset == 0xffffffff) x_SetEvent(b->notes[k].event);
            break;
        }
        at = fmod(at, frames);
    }
    if (b->playing) passed(b, before, (uint32_t)at * align);
    b->at = at;
}
static void mix(void *context, AudioQueueRef queue, AudioQueueBufferRef out) {
    float *to = out->mAudioData;
    memset(to, 0, FRAMES * 8);
    pthread_mutex_lock(&mixing);
    for (struct buffer *b = buffers; b; b = b->next)
        if (b->playing && b->data) mix_one(b, to, FRAMES);
    pthread_mutex_unlock(&mixing);
    for (int i = 0; i < 2 * FRAMES; i++) to[i] = fminf(1, fmaxf(-1, to[i]));
    static FILE *file;
    static bool asked;
    if (!asked) {
        asked = true;
        const char *name = getenv("BINLIFT_AUDIO");
        if (name) file = fopen(name, "wb");
    }
    if (file) fwrite(to, 8, FRAMES, file), fflush(file);
    out->mAudioDataByteSize = FRAMES * 8;
    AudioQueueEnqueueBuffer(queue, out, 0, NULL);
}
static void start_output(void) {
    static AudioQueueRef queue;
    if (queue) return;
    AudioStreamBasicDescription f = {RATE, kAudioFormatLinearPCM, kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked, 8, 1, 8, 2, 32};
    OSStatus error = AudioQueueNewOutput(&f, mix, NULL, NULL, NULL, 0, &queue);
    if (error) {
        fprintf(stderr, "dsound: no audio output (%d)\n", (int)error);
        return;
    }
    if (getenv("BINLIFT_MUTE")) AudioQueueSetParameter(queue, kAudioQueueParam_Volume, 0);
    for (int i = 0; i < 3; i++) {
        AudioQueueBufferRef b;
        AudioQueueAllocateBuffer(queue, FRAMES * 8, &b);
        mix(NULL, queue, b);
    }
    AudioQueueStart(queue, NULL);
}

// ---- Objects --------------------------------------------------------------------

static uint32_t table_of(const char *interface, const char *const *names, int count) {
    uint32_t *t = guest_calloc(count, 4);
    for (int i = 0; i < count; i++) {
        char name[128];
        snprintf(name, sizeof name, "%s_%s", interface, names[i]);
        t[i] = bl_named(name);
        if (!t[i]) fprintf(stderr, "dsound: no entry for %s\n", name);
    }
    return bl_guest(t);
}
static struct buffer *buffer_new(void) {
    static const char *const names[] = {"QueryInterface", "AddRef", "Release", "GetCaps", "GetCurrentPosition", "GetFormat",
        "GetVolume", "GetPan", "GetFrequency", "GetStatus", "Initialize", "Lock", "Play", "SetCurrentPosition", "SetFormat",
        "SetVolume", "SetPan", "SetFrequency", "Stop", "Unlock", "Restore", "SetFX", "AcquireResources", "GetObjectInPath"};
    static uint32_t table;
    if (!table) table = table_of("IDirectSoundBuffer8", names, 24);
    struct buffer *b = guest_calloc(1, sizeof *b);
    b->table = table, b->refs = 1, b->channels = 2, b->bits = 16, b->rate = RATE;
    b->nearest = 1, b->farthest = 1e9f;
    return b;
}
static void add(struct buffer *b) {
    pthread_mutex_lock(&mixing);
    b->next = buffers, buffers = b;
    pthread_mutex_unlock(&mixing);
}

//= i32 DirectSoundCreate8|DirectSoundCreate(ptr, ptr, ptr)
int x_DirectSoundCreate8(const void *which, uint32_t *to, void *outer) {
    static const char *const names[] = {"QueryInterface", "AddRef", "Release", "CreateSoundBuffer", "GetCaps",
        "DuplicateSoundBuffer", "SetCooperativeLevel", "Compact", "GetSpeakerConfig", "SetSpeakerConfig", "Initialize", "VerifyCertification"};
    static uint32_t table;
    if (!table) table = table_of("IDirectSound8", names, 12);
    struct device *d = guest_calloc(1, sizeof *d);
    d->table = table, d->refs = 1;
    start_output();
    *to = bl_guest(d);
    return 0;
}
int x_DirectSoundCreate(const void *which, uint32_t *to, void *outer) { return x_DirectSoundCreate8(which, to, outer); }

//= i32 IDirectSound8_QueryInterface(ptr, ptr, ptr)
int x_IDirectSound8_QueryInterface(struct device *d, const void *iid, uint32_t *to) {
    d->refs++;
    *to = bl_guest(d);
    return 0;
}
//= i32 IDirectSound8_AddRef(ptr)
int x_IDirectSound8_AddRef(struct device *d) { return ++d->refs; }
//= i32 IDirectSound8_Release(ptr)
int x_IDirectSound8_Release(struct device *d) {
    int left = --d->refs;
    if (!left) guest_free(d);
    return left;
}

// DSBUFFERDESC and WAVEFORMATEX.
struct description { uint32_t size, flags, bytes, reserved, format; };
struct format { uint16_t tag, channels; uint32_t rate, bytes_a_second; uint16_t align, bits, extra; } __attribute__((packed));
static bool take_format(struct buffer *b, const struct format *f) {
    if ((f->tag != 1 && f->tag != 0xfffe) || (f->bits != 8 && f->bits != 16) || f->channels < 1 || f->channels > 2) {
        fprintf(stderr, "dsound: samples of format %u, %u bits, %u channels are not implemented\n", f->tag, f->bits, f->channels);
        return false;
    }
    b->channels = f->channels, b->bits = f->bits, b->rate = f->rate;
    return true;
}
//= i32 IDirectSound8_CreateSoundBuffer(ptr, ptr, ptr, ptr)
int x_IDirectSound8_CreateSoundBuffer(struct device *d, const struct description *what, uint32_t *to, void *outer) {
    struct buffer *b = buffer_new();
    b->flags = what->flags;
    *to = 0;
    if (!(what->flags & 1)) {   // not the primary buffer
        if (!what->format || !take_format(b, H(what->format))) {
            guest_free(b);
            return 0x88780064;
        }
        b->data = guest_calloc(1, sizeof *b->data);
        b->data->users = 1, b->data->size = what->bytes;
        b->data->bytes = guest_malloc(what->bytes ?: 1);
        memset(b->data->bytes, b->bits == 8 ? 128 : 0, what->bytes);
    }
    add(b);
    *to = bl_guest(b);
    return 0;
}
//= i32 IDirectSound8_DuplicateSoundBuffer(ptr, ptr, ptr)
int x_IDirectSound8_DuplicateSoundBuffer(struct device *d, struct buffer *from, uint32_t *to) {
    if (!from || !from->data) return 0x80070057;
    struct buffer *b = buffer_new();
    b->flags = from->flags, b->channels = from->channels, b->bits = from->bits, b->rate = from->rate;
    b->frequency = from->frequency, b->volume = from->volume, b->pan = from->pan;
    b->data = from->data, b->data->users++;
    memcpy(b->position, from->position, sizeof b->position);
    b->nearest = from->nearest, b->farthest = from->farthest, b->mode = from->mode;
    add(b);
    *to = bl_guest(b);
    return 0;
}
// DSCAPS
//= i32 IDirectSound8_GetCaps(ptr, ptr)
int x_IDirectSound8_GetCaps(struct device *d, uint32_t *c) {
    memset(c + 1, 0, c[0] - 4);
    c[1] = 0xf5f, c[2] = 100, c[3] = 200000;
    return 0;
}
//= i32 IDirectSound8_SetCooperativeLevel(ptr, i32, i32)
int x_IDirectSound8_SetCooperativeLevel(struct device *d, uint32_t window, uint32_t level) { return 0; }
//= i32 IDirectSound8_Compact(ptr)
int x_IDirectSound8_Compact(struct device *d) { return 0; }
//= i32 IDirectSound8_GetSpeakerConfig(ptr, ptr)
int x_IDirectSound8_GetSpeakerConfig(struct device *d, uint32_t *to) {
    *to = 4;   // stereo
    return 0;
}
//= i32 IDirectSound8_SetSpeakerConfig|IDirectSound8_Initialize(ptr, i32)
int x_IDirectSound8_SetSpeakerConfig(struct device *d, uint32_t v) { return 0; }
int x_IDirectSound8_Initialize(struct device *d, uint32_t v) { return 0; }
//= i32 IDirectSound8_VerifyCertification(ptr, ptr)
int x_IDirectSound8_VerifyCertification(struct device *d, uint32_t *to) {
    *to = 1;
    return 0;
}

// ---- Buffers --------------------------------------------------------------------

// Another interface of a buffer: a table and the way back to it.
static int give_part(struct buffer *b, struct part **part, const char *interface, const char *const *names, int count,
                     uint32_t *table, uint32_t *to) {
    if (!*table) *table = table_of(interface, names, count);
    if (!*part) {
        *part = guest_calloc(1, sizeof **part);
        (*part)->table = *table, (*part)->of = b;
    }
    b->refs++;
    *to = bl_guest(*part);
    return 0;
}
//= i32 IDirectSoundBuffer8_QueryInterface(ptr, ptr, ptr)
int x_IDirectSoundBuffer8_QueryInterface(struct buffer *b, const uint32_t *iid, uint32_t *to) {
    *to = 0;
    static const char *const notify[] = {"QueryInterface", "AddRef", "Release", "SetNotificationPositions"};
    static const char *const space[] = {"QueryInterface", "AddRef", "Release", "GetAllParameters", "GetConeAngles", "GetConeOrientation",
        "GetConeOutsideVolume", "GetMaxDistance", "GetMinDistance", "GetMode", "GetPosition", "GetVelocity", "SetAllParameters",
        "SetConeAngles", "SetConeOrientation", "SetConeOutsideVolume", "SetMaxDistance", "SetMinDistance", "SetMode", "SetPosition", "SetVelocity"};
    static const char *const listener[] = {"QueryInterface", "AddRef", "Release", "GetAllParameters", "GetDistanceFactor", "GetDopplerFactor",
        "GetOrientation", "GetPosition", "GetRolloffFactor", "GetVelocity", "SetAllParameters", "SetDistanceFactor", "SetDopplerFactor",
        "SetOrientation", "SetPosition", "SetRolloffFactor", "SetVelocity", "CommitDeferredSettings"};
    static uint32_t tables[3];
    // IDirectSoundNotify, IDirectSound3DBuffer, IDirectSound3DListener
    if (iid[0] == 0xb0210783) return give_part(b, &b->notify, "IDirectSoundNotify", notify, 4, &tables[0], to);
    if (iid[0] == 0x279afa86) return give_part(b, &b->space, "IDirectSound3DBuffer", space, 21, &tables[1], to);
    if (iid[0] == 0x279afa84) return give_part(b, &b->listener, "IDirectSound3DListener", listener, 18, &tables[2], to);
    if (iid[0] == 0x6825a449 || iid[0] == 0x279afa85 || iid[0] == 0) {   // the buffer itself
        b->refs++;
        *to = bl_guest(b);
        return 0;
    }
    // Programs ask for IKsPropertySet to see whether there are effects such as
    // EAX. There are none, which needs no message.
    if (iid[0] != 0x31efac30) fprintf(stderr, "dsound: interface %08x of a buffer is not implemented\n", iid[0]);
    return 0x80004002;
}
//= i32 IDirectSoundBuffer8_AddRef(ptr)
int x_IDirectSoundBuffer8_AddRef(struct buffer *b) { return ++b->refs; }
//= i32 IDirectSoundBuffer8_Release(ptr)
int x_IDirectSoundBuffer8_Release(struct buffer *b) {
    int left = --b->refs;
    if (left) return left;
    pthread_mutex_lock(&mixing);
    for (struct buffer **p = &buffers; *p; p = &(*p)->next)
        if (*p == b) {
            *p = b->next;
            break;
        }
    pthread_mutex_unlock(&mixing);
    if (b->data && !--b->data->users) guest_free(b->data->bytes), guest_free(b->data);
    if (b->notify) guest_free(b->notify);
    if (b->space) guest_free(b->space);
    if (b->listener) guest_free(b->listener);
    free(b->notes);
    guest_free(b);
    return 0;
}
//= i32 IDirectSoundNotify_QueryInterface(ptr, ptr, ptr)
int x_IDirectSoundNotify_QueryInterface(struct part *n, const uint32_t *iid, uint32_t *to) {
    return x_IDirectSoundBuffer8_QueryInterface(n->of, iid, to);
}
//= i32 IDirectSoundNotify_AddRef(ptr)
int x_IDirectSoundNotify_AddRef(struct part *n) { return ++n->of->refs; }
//= i32 IDirectSoundNotify_Release(ptr)
int x_IDirectSoundNotify_Release(struct part *n) { return x_IDirectSoundBuffer8_Release(n->of); }
//= i32 IDirectSoundNotify_SetNotificationPositions(ptr, i32, ptr)
int x_IDirectSoundNotify_SetNotificationPositions(struct part *n, uint32_t count, const struct notify *notes) {
    struct notify *copy = malloc(count * sizeof *copy);
    memcpy(copy, notes, count * sizeof *copy);
    pthread_mutex_lock(&mixing);
    free(n->of->notes);
    n->of->notes = copy, n->of->notes_count = count;
    pthread_mutex_unlock(&mixing);
    return 0;
}

//= i32 IDirectSoundBuffer8_GetCaps(ptr, ptr)
int x_IDirectSoundBuffer8_GetCaps(struct buffer *b, uint32_t *c) {
    c[1] = b->flags, c[2] = b->data ? b->data->size : 0, c[3] = 0, c[4] = 0;
    return 0;
}
// Where writing is safe: ahead of what is already mixed.
static uint32_t write_cursor(const struct buffer *b, uint32_t play) {
    uint32_t ahead = (uint64_t)(b->frequency ?: b->rate) * FRAMES / RATE * b->channels * b->bits / 8;
    return b->playing && b->data ? (play + ahead) % b->data->size : play;
}
static uint32_t play_cursor(const struct buffer *b) { return (uint32_t)b->at * b->channels * b->bits / 8; }
//= i32 IDirectSoundBuffer8_GetCurrentPosition(ptr, ptr, ptr)
int x_IDirectSoundBuffer8_GetCurrentPosition(struct buffer *b, uint32_t *play, uint32_t *write) {
    pthread_mutex_lock(&mixing);
    uint32_t p = play_cursor(b);
    if (play) *play = p;
    if (write) *write = write_cursor(b, p);
    pthread_mutex_unlock(&mixing);
    return 0;
}
//= i32 IDirectSoundBuffer8_GetFormat(ptr, ptr, i32, ptr)
int x_IDirectSoundBuffer8_GetFormat(struct buffer *b, struct format *to, uint32_t room, uint32_t *written) {
    struct format f = {1, b->channels, b->rate, b->rate * b->channels * b->bits / 8, b->channels * b->bits / 8, b->bits, 0};
    if (to) memcpy(to, &f, room < sizeof f ? room : sizeof f);
    if (written) *written = sizeof f;
    return 0;
}
//= i32 IDirectSoundBuffer8_SetFormat(ptr, ptr)
int x_IDirectSoundBuffer8_SetFormat(struct buffer *b, const struct format *f) {
    // Only the primary buffer's can be set, and it has no samples.
    return 0;
}
//= i32 IDirectSoundBuffer8_GetVolume(ptr, ptr)
int x_IDirectSoundBuffer8_GetVolume(struct buffer *b, int *to) {
    *to = b->volume;
    return 0;
}
//= i32 IDirectSoundBuffer8_GetPan(ptr, ptr)
int x_IDirectSoundBuffer8_GetPan(struct buffer *b, int *to) {
    *to = b->pan;
    return 0;
}
//= i32 IDirectSoundBuffer8_GetFrequency(ptr, ptr)
int x_IDirectSoundBuffer8_GetFrequency(struct buffer *b, uint32_t *to) {
    *to = b->frequency ?: b->rate;
    return 0;
}
//= i32 IDirectSoundBuffer8_SetVolume(ptr, i32)
int x_IDirectSoundBuffer8_SetVolume(struct buffer *b, int v) {
    b->volume = v > 0 ? 0 : v < -10000 ? -10000 : v;
    return 0;
}
//= i32 IDirectSoundBuffer8_SetPan(ptr, i32)
int x_IDirectSoundBuffer8_SetPan(struct buffer *b, int v) {
    b->pan = v > 10000 ? 10000 : v < -10000 ? -10000 : v;
    return 0;
}
//= i32 IDirectSoundBuffer8_SetFrequency(ptr, i32)
int x_IDirectSoundBuffer8_SetFrequency(struct buffer *b, uint32_t v) {
    b->frequency = v;
    return 0;
}
//= i32 IDirectSoundBuffer8_GetStatus(ptr, ptr)
int x_IDirectSoundBuffer8_GetStatus(struct buffer *b, uint32_t *to) {
    *to = b->playing ? 1 | (b->looping ? 4 : 0) : 0;
    return 0;
}
//= i32 IDirectSoundBuffer8_Play(ptr, i32, i32, i32)
int x_IDirectSoundBuffer8_Play(struct buffer *b, uint32_t reserved, uint32_t priority, uint32_t flags) {
    pthread_mutex_lock(&mixing);
    b->playing = true, b->looping = flags & 1;
    pthread_mutex_unlock(&mixing);
    return 0;
}
//= i32 IDirectSoundBuffer8_Stop(ptr)
int x_IDirectSoundBuffer8_Stop(struct buffer *b) {
    pthread_mutex_lock(&mixing);
    b->playing = false;
    for (uint32_t i = 0; i < b->notes_count; i++)
        if (b->notes[i].offset == 0xffffffff) x_SetEvent(b->notes[i].event);
    pthread_mutex_unlock(&mixing);
    return 0;
}
//= i32 IDirectSoundBuffer8_SetCurrentPosition(ptr, i32)
int x_IDirectSoundBuffer8_SetCurrentPosition(struct buffer *b, uint32_t at) {
    if (!b->data) return 0;
    pthread_mutex_lock(&mixing);
    b->at = at < b->data->size ? at / (b->channels * b->bits / 8) : 0;
    pthread_mutex_unlock(&mixing);
    return 0;
}
// The program writes into the samples themselves, in up to two pieces where
// they go past the end.
//= i32 IDirectSoundBuffer8_Lock(ptr, i32, i32, ptr, ptr, ptr, ptr, i32)
int x_IDirectSoundBuffer8_Lock(struct buffer *b, uint32_t offset, uint32_t count, uint32_t *first, uint32_t *first_count,
                              uint32_t *second, uint32_t *second_count, uint32_t flags) {
    if (!b->data) return 0x80070057;
    uint32_t size = b->data->size;
    if (flags & 1) offset = write_cursor(b, play_cursor(b));
    if (flags & 2) count = size;
    if (offset >= size || count > size) return 0x80070057;
    uint32_t here = count < size - offset ? count : size - offset;
    *first = bl_guest(b->data->bytes + offset), *first_count = here;
    if (second) *second = count > here ? bl_guest(b->data->bytes) : 0;
    if (second_count) *second_count = second ? count - here : 0;
    return 0;
}
//= i32 IDirectSoundBuffer8_Unlock(ptr, ptr, i32, ptr, i32)
int x_IDirectSoundBuffer8_Unlock(struct buffer *b, const void *first, uint32_t first_count, const void *second, uint32_t second_count) { return 0; }
//= i32 IDirectSoundBuffer8_Restore(ptr)
int x_IDirectSoundBuffer8_Restore(struct buffer *b) { return 0; }
//= i32 IDirectSoundBuffer8_Initialize(ptr, ptr, ptr)
int x_IDirectSoundBuffer8_Initialize(struct buffer *b, void *device, const void *what) { return 0; }
// Effects are refused.
//= i32 IDirectSoundBuffer8_SetFX(ptr, i32, ptr, ptr)
int x_IDirectSoundBuffer8_SetFX(struct buffer *b, uint32_t count, const void *effects, uint32_t *results) { return count ? 0x80004001 : 0; }
//= i32 IDirectSoundBuffer8_AcquireResources(ptr, i32, i32, ptr)
int x_IDirectSoundBuffer8_AcquireResources(struct buffer *b, uint32_t flags, uint32_t count, uint32_t *results) { return 0; }
//= i32 IDirectSoundBuffer8_GetObjectInPath(ptr, ptr, i32, ptr, ptr)
int x_IDirectSoundBuffer8_GetObjectInPath(struct buffer *b, const void *class, uint32_t index, const void *iid, uint32_t *to) { return 0x80004002; }

// ---- Sound in space ---------------------------------------------------------------

// Velocities, cones and the doppler shift are taken and not used.
//= i32 IDirectSound3DBuffer_QueryInterface(ptr, ptr, ptr) = x_IDirectSoundNotify_QueryInterface
//= i32 IDirectSound3DBuffer_AddRef(ptr) = x_IDirectSoundNotify_AddRef
//= i32 IDirectSound3DBuffer_Release(ptr) = x_IDirectSoundNotify_Release
//= i32 IDirectSound3DListener_QueryInterface(ptr, ptr, ptr) = x_IDirectSoundNotify_QueryInterface
//= i32 IDirectSound3DListener_AddRef(ptr) = x_IDirectSoundNotify_AddRef
//= i32 IDirectSound3DListener_Release(ptr) = x_IDirectSoundNotify_Release
//= i32 IDirectSound3DBuffer_SetConeAngles(ptr, i32, i32, i32) = x_dsound_three
//= i32 IDirectSound3DBuffer_SetConeOrientation(ptr, float, float, float, i32) = x_dsound_vector
//= i32 IDirectSound3DBuffer_SetVelocity(ptr, float, float, float, i32) = x_dsound_vector
//= i32 IDirectSound3DBuffer_SetConeOutsideVolume(ptr, i32, i32) = x_dsound_two_numbers
//= i32 IDirectSound3DListener_SetDistanceFactor(ptr, float, i32) = x_dsound_amount
//= i32 IDirectSound3DListener_SetDopplerFactor(ptr, float, i32) = x_dsound_amount
//= i32 IDirectSound3DListener_SetVelocity(ptr, float, float, float, i32) = x_dsound_vector
//= i32 IDirectSound3DListener_CommitDeferredSettings(ptr) = x_dsound_one
int x_dsound_one(void *o) { return 0; }
int x_dsound_two(void *o, const void *p, uint32_t apply) { return 0; }
int x_dsound_three(void *o, uint32_t a, uint32_t b, uint32_t apply) { return 0; }
int x_dsound_two_numbers(void *o, uint32_t a, uint32_t apply) { return 0; }
int x_dsound_amount(void *o, float a, uint32_t apply) { return 0; }
int x_dsound_vector(void *o, float x, float y, float z, uint32_t apply) { return 0; }
//= i32 IDirectSound3DBuffer_GetAllParameters(ptr, ptr)
int x_IDirectSound3DBuffer_GetAllParameters(void *o, uint32_t *to0) { memset(to0 + 1, 0, to0[0] > 4 ? to0[0] - 4 : 0); return 0; }
//= i32 IDirectSound3DBuffer_GetConeAngles(ptr, ptr, ptr)
int x_IDirectSound3DBuffer_GetConeAngles(void *o, uint32_t *to0, uint32_t *to1) { memset(to0, 0, 4); memset(to1, 0, 4); return 0; }
//= i32 IDirectSound3DBuffer_GetConeOrientation(ptr, ptr)
int x_IDirectSound3DBuffer_GetConeOrientation(void *o, uint32_t *to0) { memset(to0, 0, 12); return 0; }
//= i32 IDirectSound3DBuffer_GetConeOutsideVolume(ptr, ptr)
int x_IDirectSound3DBuffer_GetConeOutsideVolume(void *o, uint32_t *to0) { memset(to0, 0, 4); return 0; }
//= i32 IDirectSound3DBuffer_GetMaxDistance(ptr, ptr)
int x_IDirectSound3DBuffer_GetMaxDistance(void *o, uint32_t *to0) { memset(to0, 0, 4); return 0; }
//= i32 IDirectSound3DBuffer_GetMinDistance(ptr, ptr)
int x_IDirectSound3DBuffer_GetMinDistance(void *o, uint32_t *to0) { memset(to0, 0, 4); return 0; }
//= i32 IDirectSound3DBuffer_GetMode(ptr, ptr)
int x_IDirectSound3DBuffer_GetMode(void *o, uint32_t *to0) { memset(to0, 0, 4); return 0; }
//= i32 IDirectSound3DBuffer_GetPosition(ptr, ptr)
int x_IDirectSound3DBuffer_GetPosition(void *o, uint32_t *to0) { memset(to0, 0, 12); return 0; }
//= i32 IDirectSound3DBuffer_GetVelocity(ptr, ptr)
int x_IDirectSound3DBuffer_GetVelocity(void *o, uint32_t *to0) { memset(to0, 0, 12); return 0; }
//= i32 IDirectSound3DListener_GetAllParameters(ptr, ptr)
int x_IDirectSound3DListener_GetAllParameters(void *o, uint32_t *to0) { memset(to0 + 1, 0, to0[0] > 4 ? to0[0] - 4 : 0); return 0; }
//= i32 IDirectSound3DListener_GetDistanceFactor(ptr, ptr)
int x_IDirectSound3DListener_GetDistanceFactor(void *o, uint32_t *to0) { memset(to0, 0, 4); return 0; }
//= i32 IDirectSound3DListener_GetDopplerFactor(ptr, ptr)
int x_IDirectSound3DListener_GetDopplerFactor(void *o, uint32_t *to0) { memset(to0, 0, 4); return 0; }
//= i32 IDirectSound3DListener_GetOrientation(ptr, ptr, ptr)
int x_IDirectSound3DListener_GetOrientation(void *o, uint32_t *to0, uint32_t *to1) { memset(to0, 0, 12); memset(to1, 0, 12); return 0; }
//= i32 IDirectSound3DListener_GetPosition(ptr, ptr)
int x_IDirectSound3DListener_GetPosition(void *o, uint32_t *to0) { memset(to0, 0, 12); return 0; }
//= i32 IDirectSound3DListener_GetRolloffFactor(ptr, ptr)
int x_IDirectSound3DListener_GetRolloffFactor(void *o, uint32_t *to0) { memset(to0, 0, 4); return 0; }
//= i32 IDirectSound3DListener_GetVelocity(ptr, ptr)
int x_IDirectSound3DListener_GetVelocity(void *o, uint32_t *to0) { memset(to0, 0, 12); return 0; }
//= i32 IDirectSound3DBuffer_SetPosition(ptr, float, float, float, i32)
int x_IDirectSound3DBuffer_SetPosition(struct part *p, float x, float y, float z, uint32_t apply) {
    float *to = p->of->position;
    to[0] = x, to[1] = y, to[2] = z;
    return 0;
}
//= i32 IDirectSound3DBuffer_SetMinDistance(ptr, float, i32)
int x_IDirectSound3DBuffer_SetMinDistance(struct part *p, float d, uint32_t apply) {
    p->of->nearest = d;
    return 0;
}
//= i32 IDirectSound3DBuffer_SetMaxDistance(ptr, float, i32)
int x_IDirectSound3DBuffer_SetMaxDistance(struct part *p, float d, uint32_t apply) {
    p->of->farthest = d;
    return 0;
}
//= i32 IDirectSound3DBuffer_SetMode(ptr, i32, i32)
int x_IDirectSound3DBuffer_SetMode(struct part *p, uint32_t mode, uint32_t apply) {
    p->of->mode = mode;
    return 0;
}
//= i32 IDirectSound3DBuffer_SetAllParameters(ptr, ptr, i32)
int x_IDirectSound3DBuffer_SetAllParameters(struct part *p, const float *all, uint32_t apply) {
    memcpy(p->of->position, all + 1, 12);
    p->of->nearest = all[13], p->of->farthest = all[14];
    memcpy(&p->of->mode, all + 15, 4);
    return 0;
}
//= i32 IDirectSound3DListener_SetPosition(ptr, float, float, float, i32)
int x_IDirectSound3DListener_SetPosition(void *o, float x, float y, float z, uint32_t apply) {
    listener.position[0] = x, listener.position[1] = y, listener.position[2] = z;
    return 0;
}
//= i32 IDirectSound3DListener_SetOrientation(ptr, float, float, float, float, float, float, i32)
int x_IDirectSound3DListener_SetOrientation(void *o, float a, float b, float c, float d, float e, float f, uint32_t apply) {
    float front[3] = {a, b, c}, top[3] = {d, e, f};
    memcpy(listener.front, front, 12), memcpy(listener.top, top, 12);
    return 0;
}
//= i32 IDirectSound3DListener_SetRolloffFactor(ptr, float, i32)
int x_IDirectSound3DListener_SetRolloffFactor(void *o, float factor, uint32_t apply) {
    listener.rolloff = factor;
    return 0;
}
//= i32 IDirectSound3DListener_SetAllParameters(ptr, ptr, i32)
int x_IDirectSound3DListener_SetAllParameters(void *o, const float *all, uint32_t apply) {
    memcpy(listener.position, all + 1, 12), memcpy(listener.front, all + 7, 12), memcpy(listener.top, all + 10, 12);
    listener.rolloff = all[14];
    return 0;
}
