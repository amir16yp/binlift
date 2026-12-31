// The rest of winmm for 32-bit programs, and msacm32: MIDI out through the
// synthesizer of macOS and in through CoreMIDI, recording, joysticks by way of
// GameController, and the audio codecs.
#import <AudioToolbox/AudioToolbox.h>
#import <CoreMIDI/CoreMIDI.h>
#import <GameController/GameController.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include "guest.h"

// In winmm.m: tells the program what became of a device, the way it asked to be
// told when it opened it.
extern void bl_sound_tell(uint32_t how, guest callback, uint32_t handle, guest instance, uint32_t message, guest one, guest two);

enum { BADDEVICE = 2, ALLOCATED = 4, BADHANDLE = 5, NOMEMORY_ = 7, BADPARAMETER = 11, UNPREPARED = 34, PLAYING = 33 };
// The flags of headers are those of wave output, in winmm.m.

struct midi_header { guest data; uint32_t length, recorded; guest user; uint32_t flags; guest next, reserved; uint32_t offset; guest more[8]; };

// ---- MIDI out -----------------------------------------------------------------

struct midi_out {
    uint32_t handle, how;
    guest callback, instance;
    uint32_t volume;
    bool open, stream, running, quit;
    pthread_t player;
    // Of a stream: the buffers to be played, ticks per quarter note,
    // microseconds per quarter note, and how far it is.
    struct midi_header *queue[64];
    unsigned first, last, at;
    uint32_t division, tempo, ticks, bytes;
    uint64_t microseconds;
};
#define MIDIS 4
#define MIDI_OUT 0x59000000
static struct midi_out midis[MIDIS];
static AUGraph graph;
static AudioUnit synthesizer, speaker;
static pthread_mutex_t midi_lock = PTHREAD_MUTEX_INITIALIZER;

// MHDR_*: not the bits that the headers of sounds have.
enum { MIDI_DONE = 1, MIDI_PREPARED = 2, MIDI_QUEUED = 4, MIDI_STREAM = 8 };
enum { MIDI_UNPREPARED = 64, MIDI_PLAYING = 65 };
extern _Thread_local void *bl_cpu __asm("_bl.cpu");
extern void bl_enter(void) __asm("_bl.enter");
extern void bl_leave(void) __asm("_bl.leave");
// The processor of a thread that plays a stream.
static _Thread_local void *player_cpu;
// A function of the program's is called before this returns; other ways of
// telling are as for sounds.
static void midi_tell(uint32_t how, guest callback, uint32_t handle, guest instance, uint32_t message, guest one) {
    if (how != 0x30000 || !callback) return bl_sound_tell(how, callback, handle, instance, message, one, 0);
    if (player_cpu) {
        bl_enter();
        bl_callback(player_cpu, callback, handle, message, instance, one);
        bl_leave();
    } else bl_callback(bl_cpu, callback, handle, message, instance, one);
}
static struct midi_out *midi(uint32_t h) { return h - MIDI_OUT < MIDIS && midis[h - MIDI_OUT].open ? &midis[h - MIDI_OUT] : NULL; }

static bool synthesize(void) {
    if (graph) return true;
    AudioComponentDescription synth = {kAudioUnitType_MusicDevice, kAudioUnitSubType_DLSSynth, kAudioUnitManufacturer_Apple, 0, 0};
    AudioComponentDescription out = {kAudioUnitType_Output, kAudioUnitSubType_DefaultOutput, kAudioUnitManufacturer_Apple, 0, 0};
    AUNode a, b;
    if (NewAUGraph(&graph) || AUGraphAddNode(graph, &synth, &a) || AUGraphAddNode(graph, &out, &b) || AUGraphOpen(graph)
        || AUGraphConnectNodeInput(graph, a, 0, b, 0) || AUGraphNodeInfo(graph, a, NULL, &synthesizer)
        || AUGraphNodeInfo(graph, b, NULL, &speaker) || AUGraphInitialize(graph) || AUGraphStart(graph)) {
        graph = NULL;
        return false;
    }
    if (getenv("BINLIFT_MUTE")) AudioUnitSetParameter(speaker, kHALOutputParam_Volume, kAudioUnitScope_Global, 0, 0, 0);
    return true;
}
static void send_short(uint32_t m) {
    if (synthesizer) MusicDeviceMIDIEvent(synthesizer, m & 0xff, m >> 8 & 0x7f, m >> 16 & 0x7f, 0);
}
static void silence(void) {
    for (uint32_t c = 0; c < 16; c++) send_short(0x7bb0 | c), send_short(0x40b0 | c);
}
static int open_midi(guest *to, guest callback, guest instance, uint32_t flags, bool stream) {
    int i = 0;
    while (i < MIDIS && midis[i].open) i++;
    if (i == MIDIS) return ALLOCATED;
    if (!synthesize()) return NOMEMORY_;
    midis[i] = (struct midi_out){.handle = MIDI_OUT + i, .how = flags & 0x70000, .callback = callback, .instance = instance,
                                 .volume = 0xffffffff, .open = true, .stream = stream, .division = 96, .tempo = 500000};
    *to = midis[i].handle;
    midi_tell(midis[i].how, callback, midis[i].handle, instance, 0x3c7, 0);
    return 0;
}

//= i32 midiOutGetNumDevs() => 1
struct midi_capabilities { uint16_t maker, product; uint32_t version; char name[32]; uint16_t technology, voices, notes, channels; uint32_t support; };
//= i32 midiOutGetDevCapsA(i32, ptr, i32)
int x_midiOutGetDevCapsA(uint32_t device, void *to, uint32_t size) {
    if (device != 0 && device != 0xffffffff && !midi(device)) return BADDEVICE;
    struct midi_capabilities c = {1, 2, 0x100, "macOS Synthesizer", 7, 64, 64, 0xffff, 1 | 8};
    memcpy(to, &c, size < sizeof c ? size : sizeof c);
    return 0;
}
//= i32 midiOutOpen(ptr, i32, i64, i64, i32)
int x_midiOutOpen(guest *to, uint32_t device, guest callback, guest instance, uint32_t flags) {
    if (device != 0 && device != 0xffffffff) return BADDEVICE;
    return open_midi(to, callback, instance, flags, false);
}
//= i32 midiOutShortMsg(i32, i32)
int x_midiOutShortMsg(uint32_t h, uint32_t message) {
    if (!midi(h)) return BADHANDLE;
    send_short(message);
    return 0;
}
//= i32 midiOutPrepareHeader|midiInPrepareHeader(i32, ptr, i32) = x_midiPrepare
int x_midiPrepare(uint32_t h, struct midi_header *header, uint32_t size) {
    header->flags = (header->flags | MIDI_PREPARED) & ~MIDI_DONE;
    return 0;
}
//= i32 midiOutUnprepareHeader|midiInUnprepareHeader(i32, ptr, i32) = x_midiUnprepare
int x_midiUnprepare(uint32_t h, struct midi_header *header, uint32_t size) {
    if (header->flags & MIDI_QUEUED) return MIDI_PLAYING;
    header->flags &= ~MIDI_PREPARED;
    return 0;
}
//= i32 midiOutLongMsg(i32, ptr, i32)
int x_midiOutLongMsg(uint32_t h, struct midi_header *header, uint32_t size) {
    struct midi_out *m = midi(h);
    if (!m) return BADHANDLE;
    if (!(header->flags & MIDI_PREPARED)) return MIDI_UNPREPARED;
    if (synthesizer) MusicDeviceSysEx(synthesizer, H(header->data), header->length);
    header->flags |= MIDI_DONE;
    midi_tell(m->how, m->callback, m->handle, m->instance, 0x3c9, bl_guest(header));
    return 0;
}
static void done_with(struct midi_out *m, struct midi_header *h) {
    h->flags = (h->flags | MIDI_DONE) & ~MIDI_QUEUED;
    midi_tell(m->how, m->callback, m->handle, m->instance, 0x3c9, bl_guest(h));
}
static void drop_queue(struct midi_out *m) {
    struct midi_header *dropped[64];
    int n = 0;
    pthread_mutex_lock(&midi_lock);
    while (m->first != m->last) dropped[n++] = m->queue[m->first++ % 64];
    m->at = 0;
    pthread_mutex_unlock(&midi_lock);
    // Told without the lock, as the program may call again from there.
    for (int i = 0; i < n; i++) done_with(m, dropped[i]);
}
//= i32 midiOutReset(i32)
int x_midiOutReset(uint32_t h) {
    struct midi_out *m = midi(h);
    if (!m) return BADHANDLE;
    drop_queue(m);
    silence();
    return 0;
}
//= i32 midiOutSetVolume(i32, i32)
int x_midiOutSetVolume(uint32_t h, uint32_t volume) {
    struct midi_out *m = midi(h);
    if (m) m->volume = volume;
    if (speaker && !getenv("BINLIFT_MUTE"))
        AudioUnitSetParameter(speaker, kHALOutputParam_Volume, kAudioUnitScope_Global, 0,
                              ((volume & 0xffff) + (volume >> 16)) / 131070.0f, 0);
    return 0;
}
//= i32 midiOutGetVolume(i32, ptr)
int x_midiOutGetVolume(uint32_t h, uint32_t *to) {
    struct midi_out *m = midi(h);
    *to = m ? m->volume : 0xffffffff;
    return 0;
}
static void close_midi(struct midi_out *m) {
    if (m->stream) {
        m->quit = true;
        // It may be waiting to call the program.
        bl_leave();
        pthread_join(m->player, NULL);
        bl_enter();
    }
    drop_queue(m);
    silence();
    m->open = false;
    midi_tell(m->how, m->callback, m->handle, m->instance, 0x3c8, 0);
}
//= i32 midiOutClose|midiStreamClose(i32) = x_midiOutClose
int x_midiOutClose(uint32_t h) {
    struct midi_out *m = midi(h);
    if (!m) return BADHANDLE;
    close_midi(m);
    return 0;
}

// ---- MIDI streams -------------------------------------------------------------

// A thread plays the events of each stream at their times. An event is the
// ticks to wait, an unused number, and what it is, whose top byte says the kind.
static void *play_stream(void *arg) {
    struct midi_out *m = arg;
    bl_enter();
    player_cpu = bl_thread_start(bl_new_id(), 0);
    bl_leave();
    while (!m->quit) {
        pthread_mutex_lock(&midi_lock);
        struct midi_header *h = m->first != m->last ? m->queue[m->first % 64] : NULL;
        if (!h || !m->running) {
            pthread_mutex_unlock(&midi_lock);
            usleep(2000);
            continue;
        }
        uint32_t length = h->recorded ? h->recorded : h->length;
        if (m->at + 12 > length) {
            m->first++, m->at = 0;
            pthread_mutex_unlock(&midi_lock);
            done_with(m, h);
            continue;
        }
        const uint32_t *e = (const uint32_t *)((const uint8_t *)H(h->data) + m->at);
        uint32_t delta = e[0], event = e[2], value = event & 0xffffff, kind = event >> 24;
        uint32_t offset = m->at, long_size = kind & 0x80 ? (value + 3) & ~3u : 0;
        uint64_t wait = (uint64_t)delta * m->tempo / (m->division ? m->division : 96);
        pthread_mutex_unlock(&midi_lock);
        while (wait && !m->quit && m->running) {
            uint64_t part = wait > 5000 ? 5000 : wait;
            usleep(part);
            wait -= part;
        }
        pthread_mutex_lock(&midi_lock);
        struct midi_header *passed = NULL;
        // Unless it was dropped or stopped meanwhile.
        if (m->running && m->first != m->last && m->queue[m->first % 64] == h && m->at == offset) {
            if (!(kind & 0xbf)) send_short(value);
            if ((kind & 0xbf) == 1) m->tempo = value;
            if (kind & 0x80 && (kind & 0x3f) == 0 && synthesizer) MusicDeviceSysEx(synthesizer, (const uint8_t *)(e + 3), value);
            m->at += 12 + long_size, m->ticks += delta, m->bytes += 12 + long_size;
            m->microseconds += (uint64_t)delta * m->tempo / (m->division ? m->division : 96);
            h->offset = offset;
            if (kind & 0x40) passed = h;
        }
        pthread_mutex_unlock(&midi_lock);
        if (passed) midi_tell(m->how, m->callback, m->handle, m->instance, 0x3ca, bl_guest(passed));
    }
    return NULL;
}
//= i32 midiStreamOpen(ptr, ptr, i32, i64, i64, i32)
int x_midiStreamOpen(guest *to, uint32_t *device, uint32_t count, guest callback, guest instance, uint32_t flags) {
    int r = open_midi(to, callback, instance, flags, true);
    if (r) return r;
    if (device) *device = 0;
    struct midi_out *m = midi(*to);
    if (pthread_create(&m->player, NULL, play_stream, m)) return NOMEMORY_;
    return 0;
}
//= i32 midiStreamOut(i32, ptr, i32)
int x_midiStreamOut(uint32_t h, struct midi_header *header, uint32_t size) {
    struct midi_out *m = midi(h);
    if (!m || !m->stream) return BADHANDLE;
    if (!(header->flags & MIDI_PREPARED)) return MIDI_UNPREPARED;
    if (header->flags & MIDI_QUEUED) return MIDI_PLAYING;
    pthread_mutex_lock(&midi_lock);
    int r = m->last - m->first >= 64 ? NOMEMORY_ : 0;
    if (!r) header->flags = (header->flags & ~MIDI_DONE) | MIDI_QUEUED | MIDI_STREAM, m->queue[m->last++ % 64] = header;
    pthread_mutex_unlock(&midi_lock);
    return r;
}
// A stream stands still until it is told to go on.
//= i32 midiStreamRestart(i32)
int x_midiStreamRestart(uint32_t h) {
    struct midi_out *m = midi(h);
    if (!m) return BADHANDLE;
    // The thread was started when the stream was; this lets it play.
    m->running = true;
    return 0;
}
//= i32 midiStreamPause(i32)
int x_midiStreamPause(uint32_t h) {
    struct midi_out *m = midi(h);
    if (!m) return BADHANDLE;
    m->running = false;
    silence();
    return 0;
}
//= i32 midiStreamStop(i32)
int x_midiStreamStop(uint32_t h) {
    struct midi_out *m = midi(h);
    if (!m) return BADHANDLE;
    m->running = false;
    drop_queue(m);
    silence();
    m->ticks = m->bytes = 0, m->microseconds = 0;
    return 0;
}
// MIDIPROP: its size and the value; 1 is the division, 2 the tempo.
//= i32 midiStreamProperty(i32, ptr, i32)
int x_midiStreamProperty(uint32_t h, uint32_t *value, uint32_t what) {
    struct midi_out *m = midi(h);
    if (!m) return BADHANDLE;
    uint32_t *field = (what & 3) == 1 ? &m->division : &m->tempo;
    if (what & 0x80000000) *field = value[1];
    else value[1] = *field;
    return 0;
}
//= i32 midiStreamPosition(i32, ptr, i32)
int x_midiStreamPosition(uint32_t h, uint32_t *time, uint32_t size) {
    struct midi_out *m = midi(h);
    if (!m) return BADHANDLE;
    if (time[0] == 4) time[1] = m->bytes;
    else if (time[0] == 32) time[1] = m->ticks;
    else time[0] = 1, time[1] = m->microseconds / 1000;
    return 0;
}

// ---- MIDI in ------------------------------------------------------------------

static struct midi_in {
    bool open, started;
    uint32_t how;
    guest callback, instance;
    MIDIPortRef port;
    uint64_t since;
    struct midi_header *buffers[16];
} inputs[4];
#define MIDI_IN 0x5a000000
static struct midi_in *input(uint32_t h) { return h - MIDI_IN < 4 && inputs[h - MIDI_IN].open ? &inputs[h - MIDI_IN] : NULL; }
static MIDIClientRef client;

//= i32 midiInGetNumDevs()
int x_midiInGetNumDevs(void) { return MIDIGetNumberOfSources(); }
//= i32 midiInGetDevCapsA(i32, ptr, i32)
int x_midiInGetDevCapsA(uint32_t device, uint8_t *to, uint32_t size) {
    if (device >= MIDIGetNumberOfSources()) return BADDEVICE;
    uint8_t c[44] = {1, 0, 3, 0, 0, 1};
    CFStringRef name = NULL;
    MIDIObjectGetStringProperty(MIDIGetSource(device), kMIDIPropertyDisplayName, &name);
    if (name) CFStringGetCString(name, (char *)c + 8, 32, kCFStringEncodingWindowsLatin1), CFRelease(name);
    memcpy(to, c, size < sizeof c ? size : sizeof c);
    return 0;
}
static void received(const MIDIPacketList *list, void *context, void *source) {
    struct midi_in *m = context;
    if (!m->started) return;
    uint32_t time = (AudioConvertHostTimeToNanos(AudioGetCurrentHostTime()) - m->since) / 1000000;
    const MIDIPacket *p = &list->packet[0];
    for (uint32_t n = 0; n < list->numPackets; n++, p = MIDIPacketNext(p))
        for (int i = 0; i < p->length;) {
            uint8_t status = p->data[i];
            if (status < 0x80 || status == 0xf0) break;
            int length = status >= 0xf8 || status == 0xf6 ? 1 : (status & 0xe0) == 0xc0 || status == 0xf1 || status == 0xf3 ? 2 : 3;
            uint32_t message = 0;
            for (int k = 0; k < length && i + k < p->length; k++) message |= (uint32_t)p->data[i + k] << (8 * k);
            bl_sound_tell(m->how, m->callback, MIDI_IN + (m - inputs), m->instance, 0x3c3, message, time);
            i += length;
        }
}
//= i32 midiInOpen(ptr, i32, i64, i64, i32)
int x_midiInOpen(guest *to, uint32_t device, guest callback, guest instance, uint32_t flags) {
    if (device >= MIDIGetNumberOfSources()) return BADDEVICE;
    int i = 0;
    while (i < 4 && inputs[i].open) i++;
    if (i == 4) return ALLOCATED;
    if (!client && MIDIClientCreate(CFSTR("binlift"), NULL, NULL, &client)) return NOMEMORY_;
    struct midi_in *m = &inputs[i];
    *m = (struct midi_in){.open = true, .how = flags & 0x70000, .callback = callback, .instance = instance};
    #pragma clang diagnostic ignored "-Wdeprecated-declarations"
    if (MIDIInputPortCreate(client, CFSTR("in"), received, m, &m->port) || MIDIPortConnectSource(m->port, MIDIGetSource(device), NULL)) {
        m->open = false;
        return NOMEMORY_;
    }
    *to = MIDI_IN + i;
    bl_sound_tell(m->how, callback, MIDI_IN + i, instance, 0x3c1, 0, 0);
    return 0;
}
//= i32 midiInStart(i32)
int x_midiInStart(uint32_t h) {
    struct midi_in *m = input(h);
    if (!m) return BADHANDLE;
    m->since = AudioConvertHostTimeToNanos(AudioGetCurrentHostTime()), m->started = true;
    return 0;
}
//= i32 midiInStop(i32)
int x_midiInStop(uint32_t h) {
    struct midi_in *m = input(h);
    if (!m) return BADHANDLE;
    m->started = false;
    return 0;
}
//= i32 midiInAddBuffer(i32, ptr, i32)
int x_midiInAddBuffer(uint32_t h, struct midi_header *header, uint32_t size) {
    struct midi_in *m = input(h);
    if (!m) return BADHANDLE;
    for (int i = 0; i < 16; i++)
        if (!m->buffers[i]) {
            m->buffers[i] = header, header->flags = (header->flags | MIDI_QUEUED) & ~MIDI_DONE;
            return 0;
        }
    return NOMEMORY_;
}
//= i32 midiInReset(i32)
int x_midiInReset(uint32_t h) {
    struct midi_in *m = input(h);
    if (!m) return BADHANDLE;
    m->started = false;
    for (int i = 0; i < 16; i++)
        if (m->buffers[i]) {
            struct midi_header *b = m->buffers[i];
            m->buffers[i] = NULL, b->recorded = 0, b->flags = (b->flags | MIDI_DONE) & ~MIDI_QUEUED;
            bl_sound_tell(m->how, m->callback, h, m->instance, 0x3c4, bl_guest(b), 0);
        }
    return 0;
}
//= i32 midiInClose(i32)
int x_midiInClose(uint32_t h) {
    struct midi_in *m = input(h);
    if (!m) return BADHANDLE;
    MIDIPortDispose(m->port);
    m->open = false;
    bl_sound_tell(m->how, m->callback, h, m->instance, 0x3c2, 0, 0);
    return 0;
}

// ---- Recording ----------------------------------------------------------------

struct wave_header { guest data; uint32_t length, recorded; guest user; uint32_t flags, loops; guest next, reserved; };
struct wave_format { uint16_t tag, channels; uint32_t rate, bytes; uint16_t align, bits; };
static struct recorder {
    AudioQueueRef queue;
    uint32_t how;
    guest callback, instance;
    struct { struct wave_header *header; AudioQueueBufferRef buffer; } pending[64];
    uint64_t recorded;
} *recorder;
#define WAVE_IN 0x5b000000
static pthread_mutex_t record_lock = PTHREAD_MUTEX_INITIALIZER;

static void recorded(void *context, AudioQueueRef queue, AudioQueueBufferRef buffer, const AudioTimeStamp *at, UInt32 packets,
                     const AudioStreamPacketDescription *descriptions) {
    struct recorder *r = context;
    pthread_mutex_lock(&record_lock);
    for (int i = 0; i < 64; i++) {
        if (r->pending[i].buffer != buffer || !r->pending[i].header) continue;
        struct wave_header *h = r->pending[i].header;
        r->pending[i].header = NULL;
        uint32_t n = buffer->mAudioDataByteSize < h->length ? buffer->mAudioDataByteSize : h->length;
        memcpy(H(h->data), buffer->mAudioData, n);
        h->recorded = n, r->recorded += n;
        h->flags = (h->flags | DONE) & ~QUEUED;
        bl_sound_tell(r->how, r->callback, WAVE_IN, r->instance, 0x3c0, bl_guest(h), 0);
        AudioQueueFreeBuffer(queue, buffer);
        break;
    }
    pthread_mutex_unlock(&record_lock);
}
//= i32 waveInGetNumDevs() => 1
//= i32 waveInGetDevCapsA(i32, ptr, i32)
int x_waveInGetDevCapsA(uint32_t device, void *to, uint32_t size) {
    struct { uint16_t maker, product; uint32_t version; char name[32]; uint32_t formats; uint16_t channels, reserved; } c
        = {1, 4, 0x100, "macOS Microphone", 0xfff, 2, 0};
    memcpy(to, &c, size < sizeof c ? size : sizeof c);
    return 0;
}
//= i32 waveInOpen(ptr, i32, ptr, i64, i64, i32)
int x_waveInOpen(guest *to, uint32_t device, const struct wave_format *f, guest callback, guest instance, uint32_t flags) {
    if (!f || f->tag != 1 || !f->rate || f->channels < 1 || f->channels > 2 || (f->bits != 8 && f->bits != 16)) return 32;
    if (flags & 1) return 0;
    if (recorder) return ALLOCATED;
    struct recorder *r = calloc(1, sizeof *r);
    r->how = flags & 0x70000, r->callback = callback, r->instance = instance;
    uint32_t frame = f->channels * f->bits / 8;
    AudioStreamBasicDescription d = {f->rate, kAudioFormatLinearPCM,
        (f->bits == 16 ? kLinearPCMFormatFlagIsSignedInteger : 0) | kAudioFormatFlagIsPacked, frame, 1, frame, f->channels, f->bits, 0};
    if (AudioQueueNewInput(&d, recorded, r, NULL, NULL, 0, &r->queue)) {
        free(r);
        return ALLOCATED;
    }
    recorder = r;
    *to = WAVE_IN;
    bl_sound_tell(r->how, callback, WAVE_IN, instance, 0x3be, 0, 0);
    return 0;
}
//= i32 waveInPrepareHeader(i32, ptr, i32)
int x_waveInPrepareHeader(uint32_t h, struct wave_header *header, uint32_t size) {
    header->flags = (header->flags | PREPARED) & ~(DONE | QUEUED);
    return 0;
}
//= i32 waveInUnprepareHeader(i32, ptr, i32)
int x_waveInUnprepareHeader(uint32_t h, struct wave_header *header, uint32_t size) {
    if (header->flags & QUEUED) return PLAYING;
    header->flags &= ~PREPARED;
    return 0;
}
//= i32 waveInAddBuffer(i32, ptr, i32)
int x_waveInAddBuffer(uint32_t h, struct wave_header *header, uint32_t size) {
    struct recorder *r = recorder;
    if (h != WAVE_IN || !r) return BADHANDLE;
    if (!(header->flags & PREPARED)) return UNPREPARED;
    pthread_mutex_lock(&record_lock);
    int i = 0;
    while (i < 64 && r->pending[i].header) i++;
    AudioQueueBufferRef b = NULL;
    int result = i < 64 && header->length && !AudioQueueAllocateBuffer(r->queue, header->length, &b) ? 0 : NOMEMORY_;
    if (!result) {
        r->pending[i].header = header, r->pending[i].buffer = b;
        header->flags = (header->flags | QUEUED) & ~DONE;
        AudioQueueEnqueueBuffer(r->queue, b, 0, NULL);
    }
    pthread_mutex_unlock(&record_lock);
    return result;
}
//= i32 waveInStart(i32)
int x_waveInStart(uint32_t h) {
    if (h != WAVE_IN || !recorder) return BADHANDLE;
    return AudioQueueStart(recorder->queue, NULL) ? NOMEMORY_ : 0;
}
//= i32 waveInStop(i32)
int x_waveInStop(uint32_t h) {
    if (h != WAVE_IN || !recorder) return BADHANDLE;
    AudioQueuePause(recorder->queue);
    return 0;
}
//= i32 waveInReset(i32)
int x_waveInReset(uint32_t h) {
    struct recorder *r = recorder;
    if (h != WAVE_IN || !r) return BADHANDLE;
    AudioQueueStop(r->queue, true);
    pthread_mutex_lock(&record_lock);
    for (int i = 0; i < 64; i++)
        if (r->pending[i].header) {
            struct wave_header *b = r->pending[i].header;
            r->pending[i].header = NULL, b->recorded = 0, b->flags = (b->flags | DONE) & ~QUEUED;
            bl_sound_tell(r->how, r->callback, WAVE_IN, r->instance, 0x3c0, bl_guest(b), 0);
        }
    pthread_mutex_unlock(&record_lock);
    return 0;
}
//= i32 waveInClose(i32)
int x_waveInClose(uint32_t h) {
    struct recorder *r = recorder;
    if (h != WAVE_IN || !r) return BADHANDLE;
    for (int i = 0; i < 64; i++)
        if (r->pending[i].header) return PLAYING;
    AudioQueueDispose(r->queue, true);
    bl_sound_tell(r->how, r->callback, WAVE_IN, r->instance, 0x3bf, 0, 0);
    recorder = NULL;
    free(r);
    return 0;
}
//= i32 waveInGetPosition(i32, ptr, i32)
int x_waveInGetPosition(uint32_t h, uint32_t *time, uint32_t size) {
    if (h != WAVE_IN || !recorder) return BADHANDLE;
    time[0] = 4, time[1] = recorder->recorded;
    return 0;
}

// ---- Joysticks ----------------------------------------------------------------

static GCExtendedGamepad *pad(uint32_t n) {
    NSArray<GCController *> *all = GCController.controllers;
    return n < all.count ? all[n].extendedGamepad : nil;
}
static uint32_t axis(float v) { return (uint32_t)((v + 1) * 32767.5f); }
static uint32_t buttons_of(GCExtendedGamepad *p) {
    GCControllerButtonInput *b[] = {p.buttonA, p.buttonB, p.buttonX, p.buttonY, p.leftShoulder, p.rightShoulder, p.buttonOptions,
                                    p.buttonMenu, p.leftThumbstickButton, p.rightThumbstickButton, p.leftTrigger, p.rightTrigger};
    uint32_t held = 0;
    for (int i = 0; i < 12; i++) held |= (b[i].isPressed ? 1u : 0) << i;
    return held;
}
//= i32 joyGetNumDevs() => 16
//= i32 joyGetDevCapsA(i32, ptr, i32)
int x_joyGetDevCapsA(uint32_t n, uint8_t *to, uint32_t size) {
    @autoreleasepool {
        if (!pad(n)) return 165;
        uint32_t c[101] = {0x00020001};
        snprintf((char *)c + 4, 32, "Game Controller");
        for (int i = 0; i < 3; i++) c[10 + 2 * i] = 65535;   // X, Y and Z
        c[15] = 12, c[16] = 10, c[17] = 1000;
        for (int i = 0; i < 3; i++) c[19 + 2 * i] = 65535;   // R, U and V
        c[24] = 1 | 2 | 16 | 32, c[25] = 6, c[26] = 4, c[27] = 32;
        memcpy(to, c, size < 404 ? size : 404);
        return 0;
    }
}
//= i32 joyGetPos(i32, ptr)
int x_joyGetPos(uint32_t n, uint32_t *to) {
    @autoreleasepool {
        GCExtendedGamepad *p = pad(n);
        if (!p) return 167;
        to[0] = axis(p.leftThumbstick.xAxis.value), to[1] = axis(-p.leftThumbstick.yAxis.value);
        to[2] = axis(p.leftTrigger.value - p.rightTrigger.value), to[3] = buttons_of(p) & 15;
        return 0;
    }
}
// JOYINFOEX: size, flags, six axes, buttons, how many, and the hat in
// hundredths of a degree.
//= i32 joyGetPosEx(i32, ptr)
int x_joyGetPosEx(uint32_t n, uint32_t *to) {
    @autoreleasepool {
        GCExtendedGamepad *p = pad(n);
        if (!p) return 167;
        to[2] = axis(p.leftThumbstick.xAxis.value), to[3] = axis(-p.leftThumbstick.yAxis.value);
        to[4] = axis(p.rightThumbstick.xAxis.value), to[5] = axis(-p.rightThumbstick.yAxis.value);
        to[6] = axis(p.leftTrigger.value), to[7] = axis(p.rightTrigger.value);
        to[8] = buttons_of(p), to[9] = __builtin_popcount(to[8]);
        int x = p.dpad.right.isPressed - p.dpad.left.isPressed, y = p.dpad.up.isPressed - p.dpad.down.isPressed;
        static const int hat[3][3] = {{22500, 27000, 31500}, {18000, 65535, 0}, {13500, 9000, 4500}};
        to[10] = hat[x + 1][y + 1];
        return 0;
    }
}

// ---- Audio codecs (msacm32) ---------------------------------------------------

struct __attribute__((packed)) format_ex { uint16_t tag, channels; uint32_t rate, bytes; uint16_t align, bits, extra; };
enum { PCM = 1, ADPCM = 2, A_LAW = 6, MU_LAW = 7, IMA = 0x11, MP3 = 0x55, NOTPOSSIBLE = 512 };
// What is known of a format: `samples` is how many a block has of each channel,
// 1 without blocks.
struct form { int tag, channels, rate, align, bits, samples; };
#define BLOCK 8192
struct codec {
    struct format_ex from, to;
    // Decoded, and not yet given out: frames of the source's channels and rate.
    int16_t *pending;
    int count, room;
    double at;
    AudioConverterRef mp3;
    // Of all but MP3, and where IMA's steps are, which go on from one buffer to
    // the next.
    struct form in, out;
    int indices[2];
};
#define CODECS 64
static struct codec *codecs[CODECS];
#define ACM 0x5c000000
static struct codec *codec(uint32_t h) { return h - ACM < CODECS ? codecs[h - ACM] : NULL; }

static int clamp16(int v) { return v < -32768 ? -32768 : v > 32767 ? 32767 : v; }

// The length of the MP3 frame that begins here, or 0 if none does.
static int mp3_frame(const uint8_t *p, int size) {
    static const int rates[2][16] = {{0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0},
                                     {0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0}};
    static const int frequencies[4] = {44100, 48000, 32000, 0};
    if (size < 4 || p[0] != 0xff || (p[1] & 0xe0) != 0xe0 || (p[1] >> 1 & 3) != 1) return 0;
    int version = p[1] >> 3 & 3, low = version != 3;
    int bits = rates[low][p[2] >> 4] * 1000, hz = frequencies[p[2] >> 2 & 3] >> (version == 3 ? 0 : version == 2 ? 1 : 2);
    if (version == 1 || !bits || !hz) return 0;
    return (low ? 72 : 144) * bits / hz + (p[2] >> 1 & 1);
}
struct packet { const uint8_t *bytes; int size; bool given; AudioStreamPacketDescription description; uint32_t channels; };
static OSStatus give_packet(AudioConverterRef converter, UInt32 *count, AudioBufferList *data, AudioStreamPacketDescription **described,
                            void *context) {
    struct packet *p = context;
    if (p->given) {
        *count = 0;
        return 'more';
    }
    p->given = true, *count = 1;
    data->mBuffers[0] = (AudioBuffer){p->channels, p->size, (void *)p->bytes};
    p->description = (AudioStreamPacketDescription){0, 0, p->size};
    if (described) *described = &p->description;
    return 0;
}
// Decodes the next block of the source into what is pending; returns how many
// bytes of the source that took, or 0 if no whole block is left.
static int decode(struct codec *c, const uint8_t *from, int size, bool end) {
    int channels = c->from.channels;
    c->count = 0;
    int skipped = 0, length = 0;
    while (skipped + 4 <= size && !(length = mp3_frame(from + skipped, size - skipped))) skipped++;
    if (!length || skipped + length > size) return skipped;
    struct packet p = {from + skipped, length, false, {0}, channels};
    UInt32 frames = 2304;
    AudioBufferList out = {1, {{channels, frames * channels * 2, c->pending}}};
    AudioConverterFillComplexBuffer(c->mp3, give_packet, &p, &frames, &out, NULL);
    c->count = frames;
    return skipped + length;
}

// ---- Every format but MP3, with 16 bits a sample in between -------------------

static const int coefficients[7][2] = {{256, 0}, {512, -256}, {0, 0}, {192, 64}, {240, 0}, {460, -208}, {392, -232}};

static bool read_form(struct form *f, const struct format_ex *from) {
    *f = (struct form){from->tag, from->channels, from->rate, from->align, from->bits, 1};
    int channels = f->channels, align = f->align, samples;
    if (channels < 1 || channels > 2 || !f->rate || !align) return false;
    switch (f->tag) {
    case PCM: return (f->bits == 8 || f->bits == 16) && align == channels * f->bits / 8;
    case A_LAW: case MU_LAW: return f->bits == 8 && align == channels;
    case ADPCM:
        if (f->bits != 4 || align <= 7 * channels) return false;
        samples = (align - 7 * channels) * 2 / channels + 2;
        break;
    case IMA:
        if (f->bits != 4 || align <= 4 * channels || align % (4 * channels)) return false;
        samples = (align - 4 * channels) * 2 / channels + 1;
        break;
    default: return false;
    }
    // It says so itself, and may leave some of a block out.
    int said = from->extra >= 2 ? *(const uint16_t *)((const uint8_t *)from + 18) : samples;
    f->samples = said;
    return said >= 2 && said <= samples;
}
static int write_form(const struct form *f, uint8_t *to, uint32_t room) {
    int extra = f->tag == ADPCM ? 32 : f->tag == IMA ? 2 : 0;
    // PCM needs no size of what follows.
    uint32_t size = f->tag == PCM ? 16 : 18 + extra;
    if (room < size) return NOTPOSSIBLE;
    struct format_ex made = {f->tag, f->channels, f->rate, (uint64_t)f->rate * f->align / f->samples, f->align, f->bits, extra};
    memcpy(to, &made, room >= 18 ? 18 : 16);
    uint16_t *more = (uint16_t *)(to + 18);
    if (extra) more[0] = f->samples;
    if (f->tag == ADPCM) {
        more[1] = 7;
        for (int i = 0; i < 7; i++) more[2 + 2 * i] = coefficients[i][0], more[3 + 2 * i] = coefficients[i][1];
    }
    return 0;
}
// The usual form of a packed format for such a sound.
static struct form packed(int tag, int channels, int rate) {
    int times = rate / 11025;
    int align = 256 * channels * (times < 1 ? 1 : times > 8 ? 8 : times);
    if (align / channels / 256 >= 4) align = 1024 * channels;
    int samples = tag == ADPCM ? (align - 7 * channels) * 2 / channels + 2 : (align - 4 * channels) * 2 / channels + 1;
    return (struct form){tag, channels, rate, align, 4, samples};
}

static const int ima_steps[89] = {7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80,
    88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963,
    1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132,
    7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767};
// One of IMA's, which goes on with what was before it.
static int ima_step(int nibble, int *sample, int *index) {
    static const int turns[8] = {-1, -1, -1, -1, 2, 4, 6, 8};
    int step = ima_steps[*index], by = step >> 3;
    if (nibble & 4) by += step;
    if (nibble & 2) by += step >> 1;
    if (nibble & 1) by += step >> 2;
    *sample = clamp16(*sample + (nibble & 8 ? -by : by));
    *index += turns[nibble & 7];
    *index = *index < 0 ? 0 : *index > 88 ? 88 : *index;
    return *sample;
}
// One of Microsoft's.
static int ms_step(int nibble, const int *c, int *delta, int *one, int *two) {
    static const int adapt[16] = {230, 230, 230, 230, 307, 409, 512, 614, 768, 614, 512, 409, 307, 230, 230, 230};
    int next = clamp16(((*one * c[0] + *two * c[1]) >> 8) + (nibble & 8 ? nibble - 16 : nibble) * *delta);
    *two = *one, *one = next;
    *delta = adapt[nibble] * *delta >> 8;
    if (*delta < 16) *delta = 16;
    return next;
}
static int half_at(const uint8_t *p, int at) { return (int16_t)(p[at] | p[at + 1] << 8); }

// A whole block into `to`.
static void unpack(const struct form *f, const uint8_t *block, int16_t *to) {
    int n = f->channels;
    if (f->tag == IMA) {
        int sample[2], index[2];
        for (int c = 0; c < n; c++) {
            sample[c] = half_at(block, 4 * c), index[c] = block[4 * c + 2] > 88 ? 88 : block[4 * c + 2];
            to[c] = sample[c];
        }
        // Eight samples of one channel, then of the next.
        for (int i = 0; i < f->align - 4 * n; i++) {
            int c = i / 4 % n, group = i / 4 / n;
            for (int k = 0; k < 2; k++) {
                int frame = 1 + 8 * group + 2 * (i % 4) + k;
                int v = ima_step(block[4 * n + i] >> 4 * k & 15, &sample[c], &index[c]);
                if (frame < f->samples) to[frame * n + c] = v;
            }
        }
        return;
    }
    int of[2], delta[2], one[2], two[2];
    for (int c = 0; c < n; c++) {
        of[c] = block[c] > 6 ? 6 : block[c];
        delta[c] = half_at(block, n + 2 * c), one[c] = half_at(block, 3 * n + 2 * c), two[c] = half_at(block, 5 * n + 2 * c);
        to[c] = two[c], to[n + c] = one[c];
    }
    for (int i = 0; i < (f->samples - 2) * n; i++) {
        uint8_t b = block[7 * n + i / 2];
        int c = i % n;
        to[2 * n + i] = ms_step(i & 1 ? b & 15 : b >> 4, coefficients[of[c]], &delta[c], &one[c], &two[c]);
    }
}

// The error of one predictor over a block, which is written if `put` is given.
static int64_t ms_run(const struct form *f, const int16_t *samples, int count, int channel, int which, uint8_t *put) {
    int n = f->channels;
#define OF(i) ((i) * n + channel < count ? samples[(i) * n + channel] : 0)
    const int *k = coefficients[which];
    int sum = 0;
    for (int i = 2; i < (f->samples < 5 ? f->samples : 5); i++) sum += abs(OF(i) - ((OF(i - 1) * k[0] + OF(i - 2) * k[1]) >> 8));
    int delta = sum / 12 < 16 ? 16 : sum / 12, one = OF(1), two = OF(0);
    int64_t wrong = 0;
    if (put) {
        put[channel] = which;
        int head[3] = {delta, one, two};
        for (int i = 0; i < 3; i++) {
            put[n + 2 * n * i + 2 * channel] = head[i] & 255;
            put[n + 2 * n * i + 2 * channel + 1] = head[i] >> 8 & 255;
        }
    }
    for (int i = 2; i < f->samples; i++) {
        int off = OF(i) - ((one * k[0] + two * k[1]) >> 8);
        int q = (off + (off < 0 ? -delta / 2 : delta / 2)) / delta;
        int nibble = (q < -8 ? -8 : q > 7 ? 7 : q) & 15;
        int64_t miss = ms_step(nibble, k, &delta, &one, &two) - OF(i);
        wrong += miss * miss;
        if (put) {
            int at = (i - 2) * n + channel;
            put[7 * n + at / 2] |= at & 1 ? nibble : nibble << 4;
        }
    }
    return wrong;
}
#undef OF
#define OF(i) ((i) * n + c < count ? samples[(i) * n + c] : 0)
// Pack one block of `f->align` bytes from `count` samples of all channels, past
// which there is silence.
static void pack(const struct form *f, const int16_t *samples, int count, int *indices, uint8_t *block) {
    int n = f->channels;
    memset(block, 0, f->align);
    for (int c = 0; c < n; c++) {
        if (f->tag == IMA) {
            int sample = c < count ? samples[c] : 0, index = indices[c];
            block[4 * c] = sample & 255, block[4 * c + 1] = sample >> 8 & 255, block[4 * c + 2] = index;
            for (int i = 1; i < f->samples; i++) {
                int step = ima_steps[index], off = OF(i) - sample, left = abs(off), nibble = off < 0 ? 8 : 0;
                for (int bit = 4, part = step; bit; bit >>= 1, part >>= 1)
                    if (left >= part) nibble |= bit, left -= part;
                ima_step(nibble, &sample, &index);
                int at = i - 1;
                block[4 * n + at / 8 * 4 * n + 4 * c + at % 8 / 2] |= nibble << 4 * (at % 2);
            }
            indices[c] = index;
            continue;
        }
        // The predictor that is wrong the least for this block.
        int best = 0;
        int64_t least = INT64_MAX;
        for (int w = 0; w < 7; w++) {
            int64_t wrong = ms_run(f, samples, count, c, w, NULL);
            if (wrong < least) least = wrong, best = w;
        }
        ms_run(f, samples, count, c, best, block);
    }
#undef OF
}

static int from_law(int tag, uint8_t b) {
    if (tag == MU_LAW) {
        b = ~b;
        int v = ((b & 15) << 3 | 0x84) << (b >> 4 & 7);
        return b & 0x80 ? 0x84 - v : v - 0x84;
    }
    b ^= 0x55;
    int part = b >> 4 & 7, low = (b & 15) << 4, v = part ? (low + 0x108) << (part - 1) : low + 8;
    return b & 0x80 ? v : -v;
}
static uint8_t to_law(int tag, int v) {
    if (tag == MU_LAW) {
        int sign = v < 0 ? 0x80 : 0;
        uint32_t m = (abs(v) < 32635 ? abs(v) : 32635) + 0x84;
        int part = 24 - __builtin_clz(m);
        return ~(sign | part << 4 | (m >> (part + 3) & 15));
    }
    int sign = v >= 0 ? 0x80 : 0, m = v >= 0 ? v : -v - 1;
    int part = m < 256 ? 0 : 24 - __builtin_clz(m);
    return (sign | part << 4 | ((part ? m >> (part + 3) : m >> 4) & 15)) ^ 0x55;
}

// Whether one of the converters goes from one format to the other.
static bool possible(const struct form *from, const struct form *to) {
    bool same = from->channels == to->channels && from->rate == to->rate;
    if (from->tag == PCM && to->tag == PCM) return true;
    if (from->tag == PCM) return same && (to->tag == ADPCM || from->bits == 16);
    return to->tag == PCM && same && (from->tag == ADPCM || to->bits == 16);
}

// Converts the source into `*made`, to be freed, and returns its length.
static size_t convert(struct codec *c, const uint8_t *data, size_t length, uint8_t **made) {
    const struct form *from = &c->in, *to = &c->out;
    // Samples of all channels.
    size_t count = from->tag == PCM ? length / (from->bits / 8) : from->tag == A_LAW || from->tag == MU_LAW ? length
                   : length / from->align * from->samples * from->channels;
    int16_t *samples = malloc(count * 2 + 2);
    if (from->tag == PCM)
        for (size_t i = 0; i < count; i++) samples[i] = from->bits == 8 ? (data[i] - 128) * 256 : half_at(data, 2 * i);
    else if (from->tag == A_LAW || from->tag == MU_LAW)
        for (size_t i = 0; i < count; i++) samples[i] = from_law(from->tag, data[i]);
    else
        for (size_t i = 0; i < length / from->align; i++) unpack(from, data + i * from->align, samples + i * from->samples * from->channels);
    int n = to->channels;
    if (from->channels != n) {
        size_t all = n == 2 ? count * 2 : count / 2;
        int16_t *turned = malloc(all * 2 + 2);
        for (size_t i = 0; i < all; i++) turned[i] = n == 2 ? samples[i / 2] : clamp16(samples[2 * i] + samples[2 * i + 1]);
        free(samples), samples = turned, count = all;
    }
    // At the other rate: as Windows does it, of the samples the nearest ones,
    // anew for each buffer.
    if (from->rate != to->rate) {
        uint64_t frames = count / n, a = from->rate, b = to->rate;
        int16_t *picked = malloc((frames * b / a + 2) * n * 2);
        size_t out = 0;
        for (uint64_t k = 0;; k++) {
            uint64_t i = b > a ? (2 * k * a > b ? (2 * k * a - b + 2 * b - 1) / (2 * b) : 0) : (2 * k + 1) * a / (2 * b);
            if (i >= frames) break;
            memcpy(picked + out, samples + i * n, n * 2), out += n;
        }
        free(samples), samples = picked, count = out;
    }
    size_t size;
    if (to->tag == PCM) size = count * (to->bits / 8);
    else if (to->tag == A_LAW || to->tag == MU_LAW) size = count;
    else size = (count + to->samples * n - 1) / (to->samples * n) * to->align;
    uint8_t *out = malloc(size + 1);
    if (to->tag == PCM && to->bits == 8)
        for (size_t i = 0; i < count; i++) out[i] = (samples[i] >> 8) + 128;
    else if (to->tag == PCM) memcpy(out, samples, size);
    else if (to->tag == A_LAW || to->tag == MU_LAW)
        for (size_t i = 0; i < count; i++) out[i] = to_law(to->tag, samples[i]);
    else
        for (size_t i = 0, at = 0; i < count; i += to->samples * n, at += to->align)
            pack(to, samples + i, count - i, c->indices, out + at);
    free(samples);
    *made = out;
    return size;
}
static uint64_t scaled(uint64_t v, uint64_t times, uint64_t over) { return (v * times + over - 1) / over; }

//= i32 acmStreamOpen(ptr, i64, ptr, ptr, ptr, i64, i64, i32)
int x_acmStreamOpen(guest *to, uint32_t driver, const struct format_ex *from, const struct format_ex *into, const void *filter,
                    guest callback, guest instance, uint32_t flags) {
    if (!from || !into || (!to && !(flags & 1))) return BADPARAMETER;
    struct form in = {0}, out;
    bool mp3 = from->tag == MP3;
    if (filter || !read_form(&out, into) || (!mp3 && !read_form(&in, from))) return NOTPOSSIBLE;
    if (mp3 ? out.tag != PCM || !from->rate || from->channels < 1 || from->channels > 2 : !possible(&in, &out)) return NOTPOSSIBLE;
    // Only one that goes on by itself calls back, and none of these does.
    if (flags & 2) return NOTPOSSIBLE;
    if ((flags & 0x70000) != 0 && (flags & 0x70000) != 0x20000) return BADPARAMETER;
    if (flags & 1) return 0;   // only asked whether it can be done
    int i = 0;
    while (i < CODECS && codecs[i]) i++;
    if (i == CODECS || !to) return NOMEMORY_;
    struct codec *c = calloc(1, sizeof *c);
    memcpy(&c->from, from, from->tag == PCM ? 16 : 18);
    memcpy(&c->to, into, 16);
    c->in = in, c->out = out;
    c->pending = malloc(BLOCK * 2 * sizeof *c->pending);
    if (from->tag == MP3) {
        AudioStreamBasicDescription in = {from->rate, kAudioFormatMPEGLayer3, 0, 0, from->rate >= 32000 ? 1152 : 576, 0,
                                          from->channels, 0, 0};
        AudioStreamBasicDescription out = {from->rate, kAudioFormatLinearPCM, kLinearPCMFormatFlagIsSignedInteger | kAudioFormatFlagIsPacked,
                                           2u * from->channels, 1, 2u * from->channels, from->channels, 16, 0};
        if (AudioConverterNew(&in, &out, &c->mp3)) {
            free(c->pending), free(c);
            return NOTPOSSIBLE;
        }
    }
    codecs[i] = c;
    *to = ACM + i;
    return 0;
}
//= i32 acmStreamClose(i32, i32)
int x_acmStreamClose(uint32_t h, uint32_t flags) {
    struct codec *c = codec(h);
    if (!c) return BADHANDLE;
    if (c->mp3) AudioConverterDispose(c->mp3);
    free(c->pending), free(c);
    codecs[h - ACM] = NULL;
    return 0;
}
// ACMSTREAMHEADER.
struct stream_header { uint32_t size, status; guest user, from; uint32_t from_length, from_used; guest from_user, to; uint32_t to_length, to_used; };
// The buffers that a header was prepared with are kept after what a program sets.
//= i32 acmStreamPrepareHeader(i32, ptr, i32)
int x_acmStreamPrepareHeader(uint32_t h, struct stream_header *s, uint32_t flags) {
    if (!codec(h)) return BADHANDLE;
    if (!s || s->size < 84) return BADPARAMETER;
    s->status = (s->status & ~0x10000) | 0x20000;
    uint32_t *kept = (uint32_t *)s + 11;
    kept[0] = s->from, kept[1] = s->from_length, kept[2] = s->to, kept[3] = s->to_length;
    return 0;
}
//= i32 acmStreamUnprepareHeader(i32, ptr, i32)
int x_acmStreamUnprepareHeader(uint32_t h, struct stream_header *s, uint32_t flags) {
    if (!codec(h)) return BADHANDLE;
    if (!s || s->size < 84) return BADPARAMETER;
    if (!(s->status & 0x20000)) return 514;
    if (s->status & 0x100000) return 513;
    // They have to be the same ones.
    const uint32_t *kept = (const uint32_t *)s + 11;
    if (s->from != kept[0] || s->to != kept[2]) return BADPARAMETER;
    s->status &= ~0x20000;
    return 0;
}
//= i32 acmStreamConvert(i32, ptr, i32)
int x_acmStreamConvert(uint32_t h, struct stream_header *s, uint32_t flags) {
    struct codec *c = codec(h);
    if (!c) return BADHANDLE;
    if (!s || s->size < 84) return BADPARAMETER;
    if (!(s->status & 0x20000)) return 514;
    if (c->from.tag != MP3) {
        const struct form *from = &c->in, *to = &c->out;
        if (flags & 0x10) c->indices[0] = c->indices[1] = 0;
        // As much as there is room for, in whole blocks unless it is the end.
        uint32_t frames = s->from_length / from->align * from->samples, fits = s->to_length / to->align * to->samples;
        if (from->rate != to->rate) fits = (uint64_t)fits * from->rate / to->rate;
        if (frames > fits) frames = fits;
        if (from->samples == 1 && to->samples > 1) {
            bool ends = flags & 0x20 || !(flags & 4);
            if (!(ends && frames == s->from_length / from->align)) frames = frames / to->samples * to->samples;
        }
        uint32_t used = frames / from->samples * from->align;
        uint8_t *made;
        size_t n = convert(c, H(s->from), used, &made);
        if (n > s->to_length) n = s->to_length;
        memcpy(H(s->to), made, n);
        free(made);
        s->from_used = used, s->to_used = n;
        s->status |= 0x10000;
        return 0;
    }
    if (flags & 0x10) c->count = 0, c->at = 0;   // the start of another sound
    if (flags & 0x10 && c->mp3) AudioConverterReset(c->mp3);
    const uint8_t *from = H(s->from);
    uint8_t *into = H(s->to);
    int in_channels = c->from.channels, channels = c->to.channels, frame = channels * c->to.bits / 8;
    double step = (double)c->from.rate / c->to.rate;
    uint32_t used = 0, made = 0;
    while (made + frame <= s->to_length) {
        if ((int)c->at >= c->count) {
            c->at -= c->count;
            c->count = 0;
            int n = decode(c, from + used, s->from_length - used, flags & 0x20);
            used += n;
            if (!c->count) {
                if (!n) break;
                continue;
            }
            continue;
        }
        int i = (int)c->at, next = i + 1 < c->count ? i + 1 : i;
        double part = c->at - i;
        for (int k = 0; k < channels; k++) {
            int sk = in_channels == 1 ? 0 : k;
            double v = c->pending[i * in_channels + sk] * (1 - part) + c->pending[next * in_channels + sk] * part;
            if (in_channels == 2 && channels == 1)
                v = (v + c->pending[i * 2 + 1] * (1 - part) + c->pending[next * 2 + 1] * part) / 2;
            int sample = clamp16((int)v);
            if (c->to.bits == 8) into[made++] = (sample >> 8) + 128;
            else into[made++] = sample & 255, into[made++] = sample >> 8 & 255;
        }
        c->at += step;
    }
    s->from_used = used, s->to_used = made;
    s->status |= 0x10000;
    return 0;
}
// How large a buffer of the one side answers one of the other.
//= i32 acmStreamSize(i32, i32, ptr, i32)
int x_acmStreamSize(uint32_t h, uint32_t size, uint32_t *to, uint32_t flags) {
    struct codec *c = codec(h);
    if (!c) return BADHANDLE;
    if (flags > 1) return 10;
    if (c->from.tag != MP3) {
        // Room for all that comes of the source, or a source that leaves room.
        const struct form *from = &c->in, *other = &c->out;
        uint64_t n;
        if (!flags) {
            uint64_t frames = size / from->align * from->samples;
            if (from->rate != other->rate) frames = scaled(frames, other->rate, from->rate);
            // What does not fill a block still takes one.
            n = (frames + other->samples - 1) / other->samples * other->align;
        } else {
            uint64_t frames = size / other->align * other->samples;
            if (from->rate != other->rate) frames = scaled(frames, from->rate, other->rate);
            n = frames / from->samples * from->align;
        }
        if (!n) return NOTPOSSIBLE;
        *to = n;
        return 0;
    }
    int align = c->from.align ? c->from.align : 1, frame = c->to.channels * c->to.bits / 8;
    // Frames of the source in a byte of it.
    double per_byte = (double)c->from.rate / (c->from.bytes ? c->from.bytes : 16000);
    double out_per_byte = per_byte * c->to.rate / c->from.rate * frame;
    if (flags & 1) {
        uint32_t n = size / out_per_byte;
        n -= n % align;
        *to = n ? n : align;
    } else {
        uint32_t n = (size + align - 1) / align * align;
        uint32_t made = n * out_per_byte + frame;
        made += 2304 * frame;
        *to = made + (frame - made % frame) % frame;
    }
    return 0;
}
//= i32 acmFormatSuggest(i32, ptr, ptr, i32, i32)
int x_acmFormatSuggest(uint32_t driver, const struct format_ex *from, struct format_ex *to, uint32_t size, uint32_t flags) {
    if (!from || !to) return BADPARAMETER;
    if (flags & ~0xf0000) return 10;
    struct form f = {MP3, from->channels, from->rate, 1, 0, 1}, made;
    if (from->tag != MP3 && !read_form(&f, from)) return NOTPOSSIBLE;
    // PCM becomes what it is, and all else PCM.
    int tag = flags & 0x10000 ? to->tag : PCM, channels = flags & 0x20000 ? to->channels : f.channels;
    int rate = flags & 0x40000 ? to->rate : f.rate;
    int bits = flags & 0x80000 ? to->bits : f.tag == PCM && tag == PCM ? f.bits : 16;
    if (tag == PCM) made = (struct form){tag, channels, rate, channels * bits / 8, bits, 1};
    else if (tag == A_LAW || tag == MU_LAW) made = (struct form){tag, channels, rate, channels, 8, 1};
    else if ((tag == ADPCM || tag == IMA) && channels) made = packed(tag, channels, rate);
    else return NOTPOSSIBLE;
    bool right = channels >= 1 && channels <= 2 && rate && (made.bits == 4 || made.bits == 8 || made.bits == 16);
    if (!right || (f.tag == MP3 ? made.tag != PCM : !possible(&f, &made)) || (flags & 0x80000 && bits != made.bits)) return NOTPOSSIBLE;
    return write_form(&made, (uint8_t *)to, size);
}

// ---- The mixer ----------------------------------------------------------------

// One mixer: the speakers, fed by the wave output, each with a volume and a
// switch for silence. They act on this program's sound only.
extern void bl_wave_gain(float);
struct mixer_line {
    uint32_t size, destination, source, line, flags;
    guest user;
    uint32_t component, channels, connections, controls;
    char brief[16], name[64];
    uint32_t type, device;
    uint16_t maker, product;
    uint32_t version;
    char product_name[32];
};
struct mixer_control { uint32_t size, id, type, flags, items; char brief[16], name[64]; int32_t bounds[6]; uint32_t metrics[6]; };
struct line_controls { uint32_t size, line, what, count, each; guest to; };
// The third is a union with a window's handle, so it is as long as a pointer.
struct details { uint32_t size, id, channels; guest items; uint32_t each; guest to; };
static struct { uint32_t volume[2]; int muted; } levels[2] = {{{65535, 65535}, 0}, {{65535, 65535}, 0}};
static uint32_t mixer_how;
static guest mixer_window;
#define MIXER 0x5d000000

static void apply(void) {
    float g = 1;
    for (int i = 0; i < 2; i++)
        g *= levels[i].muted ? 0 : (levels[i].volume[0] + levels[i].volume[1]) / 131070.0f;
    bl_wave_gain(g);
}
//= i32 mixerGetNumDevs() => 1
//= i32 mixerOpen(ptr, i32, i64, i64, i32)
int x_mixerOpen(guest *to, uint32_t device, guest callback, guest instance, uint32_t flags) {
    mixer_how = flags & 0x70000, mixer_window = callback;
    if (to) *to = MIXER;
    return 0;
}
//= i32 mixerClose(i32)
int x_mixerClose(uint32_t h) { return mixer_how = 0, h == MIXER ? 0 : BADHANDLE; }
//= i32 mixerGetID(i32, ptr, i32)
int x_mixerGetID(uint32_t h, uint32_t *to, uint32_t flags) { return *to = 0, 0; }
//= i32 mixerGetDevCapsA(i32, ptr, i32)
int x_mixerGetDevCapsA(uint32_t device, void *to, uint32_t size) {
    struct { uint16_t maker, product; uint32_t version; char name[32]; uint32_t support, destinations; } c
        = {1, 5, 0x100, "macOS Mixer", 0, 1};
    memcpy(to, &c, size < sizeof c ? size : sizeof c);
    return 0;
}
static int line_info(struct mixer_line *l, int i) {
    uint32_t size = l->size;
    struct mixer_line made = {size, 0, 0, i ? 0 : 0xffff0000, 1 | (i ? 0x80000000u : 0), 0, i ? 0x1008 : 4, 2, i ? 0 : 1, 2};
    strcpy(made.brief, i ? "Wave" : "Speakers");
    strcpy(made.name, i ? "Wave Output" : "Speakers");
    made.type = 1, made.maker = 1, made.product = 1, made.version = 0x100;
    strcpy(made.product_name, "macOS");
    memcpy(l, &made, size < sizeof made ? size : sizeof made);
    return 0;
}
//= i32 mixerGetLineInfoA(i32, ptr, i32)
int x_mixerGetLineInfoA(uint32_t h, struct mixer_line *l, uint32_t flags) {
    switch (flags & 15) {
    case 0: return l->destination ? 1024 : line_info(l, 0);
    case 1: return l->destination || l->source ? 1024 : line_info(l, 1);
    case 2: return l->line == 0 ? line_info(l, 1) : l->line == 0xffff0000 ? line_info(l, 0) : 1024;
    case 3: return l->component == 4 ? line_info(l, 0) : l->component == 0x1008 ? line_info(l, 1) : 1024;
    case 4: return l->type == 1 ? line_info(l, 1) : 1024;
    default: return BADPARAMETER;
    }
}
// Controls 1 and 2 are the speakers', 3 and 4 the wave output's.
static void control_info(struct mixer_control *to, uint32_t id, uint32_t room) {
    int mute = !(id & 1);
    struct mixer_control c = {sizeof c, id, mute ? 0x20010002 : 0x50030001, mute ? 0 : 0, 0};
    strcpy(c.brief, mute ? "Mute" : "Volume");
    strcpy(c.name, mute ? "Mute" : "Volume");
    c.bounds[1] = mute ? 1 : 65535;
    c.metrics[0] = mute ? 0 : 192;
    memcpy(to, &c, room < sizeof c ? room : sizeof c);
}
//= i32 mixerGetLineControlsA(i32, ptr, i32)
int x_mixerGetLineControlsA(uint32_t h, struct line_controls *q, uint32_t flags) {
    uint8_t *to = H(q->to);
    uint32_t first = q->line == 0 ? 3 : 1;
    switch (flags & 15) {
    case 0:
        if (q->count < 2) return BADPARAMETER;
        control_info((void *)to, first, q->each), control_info((void *)(to + q->each), first + 1, q->each);
        return 0;
    case 1:
        if (q->what < 1 || q->what > 4) return 1025;
        q->line = q->what > 2 ? 0 : 0xffff0000;
        control_info((void *)to, q->what, q->each);
        return 0;
    case 2:
        if (q->what == 0x50030001) control_info((void *)to, first, q->each);
        else if (q->what == 0x20010002) control_info((void *)to, first + 1, q->each);
        else return 1025;
        return 0;
    default: return BADPARAMETER;
    }
}
//= i32 mixerGetControlDetailsA(i32, ptr, i32)
int x_mixerGetControlDetailsA(uint32_t h, struct details *d, uint32_t flags) {
    if (d->id < 1 || d->id > 4) return 1025;
    if (flags & 15) return BADPARAMETER;   // the names of items of a list
    uint32_t *to = H(d->to);
    int line = d->id > 2;
    if (!(d->id & 1)) *to = levels[line].muted;
    else if (d->channels < 2) *to = (levels[line].volume[0] + levels[line].volume[1]) / 2;
    else to[0] = levels[line].volume[0], to[1] = levels[line].volume[1];
    return 0;
}
//= i32 mixerSetControlDetails(i32, ptr, i32)
int x_mixerSetControlDetails(uint32_t h, const struct details *d, uint32_t flags) {
    if (d->id < 1 || d->id > 4) return 1025;
    const uint32_t *from = H(d->to);
    int line = d->id > 2;
    if (!(d->id & 1)) levels[line].muted = *from != 0;
    else levels[line].volume[0] = from[0], levels[line].volume[1] = d->channels < 2 ? from[0] : from[1];
    apply();
    if (mixer_how == 0x10000) bl_sound_tell(mixer_how, mixer_window, MIXER, 0, 0x3d1, d->id, 0);
    return 0;
}

// Keeps the screen and the machine awake for as long as the program asks.
//= i32 SetThreadExecutionState(i32)
int x_SetThreadExecutionState(uint32_t flags) {
    static id<NSObject> awake;
    static uint32_t state = 0x80000000;
    uint32_t before = state;
    if (flags & 0x80000000) {   // lasts until it is changed
        state = flags;
        if (awake) [NSProcessInfo.processInfo endActivity:awake], [awake release], awake = nil;
        if (flags & 3) {
            NSActivityOptions what = flags & 2 ? NSActivityUserInitiated | NSActivityIdleDisplaySleepDisabled : NSActivityUserInitiated;
            awake = [[NSProcessInfo.processInfo beginActivityWithOptions:what reason:@"The program asks to stay awake"] retain];
        }
    }
    return before;
}

// ---- What is asked about the converters and devices ----------------------------

//= i32 midiOutGetID(i32, ptr)
int x_midiOutGetID(uint32_t h, uint32_t *to) {
    if (!midi(h)) return BADHANDLE;
    *to = 0;
    return 0;
}
//= i32 midiOutCachePatches|midiOutCacheDrumPatches(i32, i32, ptr, i32) => 0
//= i32 waveInGetID(i32, ptr) => 5
//= i32 acmGetVersion() => 83890176
// How many converters there are, and the size of the largest format.
//= i32 acmMetrics(i64, i32, ptr)
int x_acmMetrics(int64_t object, uint32_t what, uint32_t *to) {
    *to = what == 1 ? 4 : what == 50 ? 50 : 0;
    return (what >= 1 && what <= 6) || what == 50 ? 0 : 8;
}
//= i32 acmStreamReset(i32, i32) => 0
