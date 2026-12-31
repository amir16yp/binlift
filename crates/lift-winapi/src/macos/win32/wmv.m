// The reader of the Windows Media Format SDK, `IWMSyncReader`. macOS does not
// decode Windows Media, so each sound is converted with `ffmpeg` when it is
// first opened, and kept in the caches under a name made from what is in it. A
// `binlift/wma/<name>.wav` beside the program is used in its place.
//
//= i32 WMCreateSyncReader(ptr, i32, ptr)
//= i32 IWMSyncReader_Open(ptr, wpath)
//= i32 IWMSyncReader_OpenStream(ptr, ptr)
//= i32 IWMSyncReader_Close(ptr)
//= i32 IWMSyncReader_SetRange(ptr, q64, q64)
//= i32 IWMSyncReader_GetNextSample(ptr, i32, ptr, ptr, ptr, ptr, ptr, ptr)
//= i32 IWMSyncReader_GetOutputCount(ptr, ptr)
//= i32 IWMSyncReader_GetOutputFormatCount(ptr, i32, ptr)
//= i32 IWMSyncReader_GetOutputProps(ptr, i32, ptr)
//= i32 IWMSyncReader_GetOutputFormat(ptr, i32, i32, ptr)
//= i32 IWMSyncReader_GetMaxOutputSampleSize|IWMSyncReader_GetMaxStreamSampleSize(ptr, i32, ptr) = x_IWMSyncReader_GetMaxSampleSize
//= i32 IWMOutputMediaProps_GetMediaType(ptr, ptr, ptr)
//= i32 IWMHeaderInfo_GetAttributeByName(ptr, ptr, wstr, ptr, ptr, ptr)
//= i32 INSSBuffer_GetBufferAndLength(ptr, ptr, ptr)
//= i32 INSSBuffer_GetBuffer(ptr, ptr)
//= i32 INSSBuffer_GetLength(ptr, ptr)

#import <Foundation/Foundation.h>
#include <mach-o/dyld.h>
#include <spawn.h>
#include <sys/wait.h>
#include "guest.h"

extern _Thread_local void *bl_cpu __asm("_bl.cpu");
extern uint64_t bl_callback(void *cpu, uint64_t f, uint64_t a, uint64_t b, uint64_t c, uint64_t d) __asm("_bl.callback");
extern char **environ;

// As many bytes as one sample has at most.
#define SAMPLE 0x4000
#define FAIL ((int)0x80004005)

enum { READER, HEADER, PROPERTIES, BUFFER, PARTS };
// What the program holds is one of the parts: its table of functions comes first.
struct part { guest table; struct reader *of; };
struct reader {
    struct part parts[PARTS];
    uint32_t refs;
    uint8_t *pcm;
    size_t size, at, end;
    uint32_t channels, rate, length;
    uint8_t sample[SAMPLE];
};

static const char *const reader_names[] = {"QueryInterface", "AddRef", "Release", "Open", "Close", "SetRange", "SetRangeByFrame", "GetNextSample", "SetStreamsSelected", "GetStreamSelected", "SetReadStreamSamples", "GetReadStreamSamples", "GetOutputSetting", "SetOutputSetting", "GetOutputCount", "GetOutputProps", "SetOutputProps", "GetOutputFormatCount", "GetOutputFormat", "GetOutputNumberForStream", "GetStreamNumberForOutput", "GetMaxOutputSampleSize", "GetMaxStreamSampleSize", "OpenStream"};
static const char *const header_names[] = {"QueryInterface", "AddRef", "Release", "GetAttributeCount", "GetAttributeByIndex", "GetAttributeByName"};
static const char *const properties_names[] = {"QueryInterface", "AddRef", "Release", "GetType", "GetMediaType", "SetMediaType"};
static const char *const buffer_names[] = {"QueryInterface", "AddRef", "Release", "GetLength", "SetLength", "GetMaxLength", "GetBuffer", "GetBufferAndLength"};
static const struct { const char *name; const char *const *methods; int count; } kinds[PARTS] = {
    {"IWMSyncReader", reader_names, 24},
    {"IWMHeaderInfo", header_names, 6},
    {"IWMOutputMediaProps", properties_names, 6},
    {"INSSBuffer", buffer_names, 8},
};

static guest table_of(int kind) {
    static guest tables[PARTS];
    if (tables[kind]) return tables[kind];
    guest *t = guest_calloc(kinds[kind].count, sizeof *t);
    for (int i = 0; i < kinds[kind].count; i++) {
        char name[128];
        // The first three are the same for all.
        snprintf(name, sizeof name, "%s_%s", i < 3 ? "IWMObject" : kinds[kind].name, kinds[kind].methods[i]);
        t[i] = bl_named(name);
    }
    return tables[kind] = bl_guest(t);
}
static guest give(struct reader *r, int kind) {
    r->refs++;
    return bl_guest(&r->parts[kind]);
}

//= i32 IWMObject_QueryInterface(ptr, ptr, ptr) = x_IWMObject_QueryInterface
int x_IWMObject_QueryInterface(struct part *p, const uint32_t *iid, guest *to) {
    int kind = p - p->of->parts;
    if (iid[0] == 0x96406bda && kind == READER) kind = HEADER;
    else if (iid[0] != 0 && iid[0] != 0x9397f121) return *to = 0, (int)0x80004002;
    *to = give(p->of, kind);
    return 0;
}
//= i32 IWMObject_AddRef(ptr) = x_IWMObject_AddRef
int x_IWMObject_AddRef(struct part *p) { return ++p->of->refs; }
//= i32 IWMObject_Release(ptr) = x_IWMObject_Release
int x_IWMObject_Release(struct part *p) {
    struct reader *r = p->of;
    uint32_t left = --r->refs;
    if (!left) guest_free(r->pcm), guest_free(r);
    return left;
}

int x_WMCreateSyncReader(const void *certificate, uint32_t rights, guest *to) {
    struct reader *r = guest_calloc(1, sizeof *r);
    for (int i = 0; i < PARTS; i++) r->parts[i] = (struct part){table_of(i), r};
    if (to) *to = give(r, READER);
    return 0;
}

// The 16-bit samples of a `.wav` file.
static int load(struct reader *r, NSData *wav) {
    const uint8_t *b = wav.bytes;
    size_t n = wav.length;
    for (size_t at = 12; at + 8 <= n;) {
        uint32_t length;
        memcpy(&length, b + at + 4, 4);
        size_t held = MIN((size_t)length, n - at - 8);
        if (!memcmp(b + at, "fmt ", 4) && held >= 16) {
            r->channels = b[at + 10];
            memcpy(&r->rate, b + at + 12, 4);
        } else if (!memcmp(b + at, "data", 4) && r->channels && r->rate) {
            guest_free(r->pcm);
            r->size = held - held % (2 * r->channels);
            r->pcm = guest_malloc(r->size ?: 1);
            memcpy(r->pcm, b + at + 8, r->size);
            r->at = 0, r->end = r->size;
            return 0;
        }
        at += 8 + length + (length & 1);
    }
    return FAIL;
}
static NSData *converted(NSData *asf) {
    uint64_t hash = 0xcbf29ce484222325u;
    const uint8_t *b = asf.bytes;
    for (size_t i = 0; i < asf.length; i++) hash = (hash ^ b[i]) * 0x100000001b3u;
    NSString *name = [NSString stringWithFormat:@"%016llx.wav", hash];
    char program[4096];
    uint32_t room = sizeof program;
    if (!_NSGetExecutablePath(program, &room)) {
        NSString *beside = [[[NSString stringWithUTF8String:program] stringByDeletingLastPathComponent]
            stringByAppendingPathComponent:[@"binlift/wma" stringByAppendingPathComponent:name]];
        NSData *found = [NSData dataWithContentsOfFile:beside];
        if (found) return found;
    }
    NSString *caches = NSSearchPathForDirectoriesInDomains(NSCachesDirectory, NSUserDomainMask, YES).firstObject ?: NSTemporaryDirectory();
    NSString *folder = [caches stringByAppendingPathComponent:@"binlift/wma"];
    NSString *to = [folder stringByAppendingPathComponent:name];
    NSData *found = [NSData dataWithContentsOfFile:to];
    if (found) return found;
    [NSFileManager.defaultManager createDirectoryAtPath:folder withIntermediateDirectories:YES attributes:nil error:nil];
    NSString *source = [to stringByAppendingPathExtension:@"wma"], *part = [to stringByAppendingPathExtension:@"part"];
    [asf writeToFile:source atomically:NO];
    const char *arguments[] = {"ffmpeg", "-nostdin", "-v", "error", "-y", "-f", "asf", "-i", source.fileSystemRepresentation,
                               "-vn", "-c:a", "pcm_s16le", "-f", "wav", part.fileSystemRepresentation, NULL};
    // A program that is opened from the Finder has few folders to search.
    const char *places[] = {"ffmpeg", "/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg"};
    pid_t pid = 0;
    int status = -1;
    for (int i = 0; i < 3 && !pid; i++)
        if (posix_spawnp(&pid, places[i], NULL, NULL, (char *const *)arguments, environ)) pid = 0;
    if (pid) waitpid(pid, &status, 0);
    [NSFileManager.defaultManager removeItemAtPath:source error:nil];
    if (!status && !rename(part.fileSystemRepresentation, to.fileSystemRepresentation)) return [NSData dataWithContentsOfFile:to];
    static bool said;
    if (!said) said = true, fprintf(stderr, "binlift: Windows Media sounds need ffmpeg to be installed, so they are silent\n");
    return nil;
}
static int open_data(struct reader *r, NSData *data) {
    // The file's own length, since a stream may hold more than the file.
    static const uint8_t properties[] = {0xa1, 0xdc, 0xab, 0x8c, 0x47, 0xa9, 0xcf, 0x11, 0x8e, 0xe4, 0, 0xc0, 0x0c, 0x20, 0x53, 0x65};
    const uint8_t *found = memmem(data.bytes, data.length, properties, 16);
    if (found && found + 48 <= (const uint8_t *)data.bytes + data.length) {
        uint64_t length;
        memcpy(&length, found + 40, 8);
        if (length < data.length) data = [data subdataWithRange:NSMakeRange(0, length)];
    }
    NSData *wav = converted(data);
    return wav ? load(r, wav) : FAIL;
}
int x_IWMSyncReader_Open(struct part *p, const char *path) {
    @autoreleasepool {
        NSData *data = [NSData dataWithContentsOfFile:[NSString stringWithUTF8String:path]];
        return data ? open_data(p->of, data) : FAIL;
    }
}
// All of an `IStream` of the program's, from its beginning.
int x_IWMSyncReader_OpenStream(struct part *p, const guest *stream) {
    @autoreleasepool {
        const guest *table = H(*stream);
        guest self = bl_guest(stream);
        // `Seek(0, STREAM_SEEK_SET, NULL)`, then `Read` to the end.
        bl_callback6(bl_cpu, table[5], self, 0, 0, 0, 0, 0);
        uint8_t *memory = guest_malloc(SAMPLE + 4);
        NSMutableData *all = [NSMutableData data];
        for (;;) {
            uint32_t *got = (uint32_t *)(memory + SAMPLE);
            *got = 0;
            int result = bl_callback(bl_cpu, table[3], self, bl_guest(memory), SAMPLE, bl_guest(got));
            uint32_t n = MIN(*got, SAMPLE);
            [all appendBytes:memory length:n];
            if (result < 0 || !n || all.length > 1 << 26) break;
        }
        guest_free(memory);
        return open_data(p->of, all);
    }
}
int x_IWMSyncReader_Close(struct part *p) {
    struct reader *r = p->of;
    guest_free(r->pcm);
    r->pcm = NULL, r->size = r->at = r->end = 0;
    return 0;
}
// How many bytes a time, in units of 100 ns, is of a reader's samples.
static size_t bytes_of(struct reader *r, uint64_t time) {
    size_t n = time * r->rate / 10000000 * 2 * r->channels;
    return MIN(n, r->size);
}
static uint64_t time_of(struct reader *r, size_t bytes) { return r->rate ? (uint64_t)bytes * 10000000 / (r->rate * 2 * r->channels) : 0; }
int x_IWMSyncReader_SetRange(struct part *p, int64_t start, int64_t duration) {
    struct reader *r = p->of;
    r->at = bytes_of(r, MAX(start, 0));
    r->end = duration > 0 ? bytes_of(r, MAX(start, 0) + duration) : r->size;
    return 0;
}
int x_IWMSyncReader_GetNextSample(struct part *p, uint32_t stream, guest *sample, uint64_t *time, uint64_t *duration,
                                  uint32_t *flags, uint32_t *output, uint16_t *number) {
    struct reader *r = p->of;
    if (sample) *sample = 0;
    size_t n = r->end > r->at ? MIN(r->end - r->at, SAMPLE) : 0;
    if (!n) return (int)0xc00d0bcf;     // NS_E_NO_MORE_SAMPLES
    // Programs copy from a sample and release it before the next, so one
    // buffer serves.
    memcpy(r->sample, r->pcm + r->at, n);
    r->length = n;
    if (time) *time = time_of(r, r->at);
    if (duration) *duration = time_of(r, n);
    if (flags) *flags = 0;
    if (output) *output = 0;
    if (number) *number = 1;
    if (sample) *sample = give(r, BUFFER);
    r->at += n;
    return 0;
}
int x_IWMSyncReader_GetOutputCount(struct part *p, uint32_t *to) { return *to = 1, 0; }
int x_IWMSyncReader_GetOutputFormatCount(struct part *p, uint32_t output, uint32_t *to) { return *to = 1, 0; }
int x_IWMSyncReader_GetOutputProps(struct part *p, uint32_t output, guest *to) { return *to = give(p->of, PROPERTIES), 0; }
int x_IWMSyncReader_GetOutputFormat(struct part *p, uint32_t output, uint32_t format, guest *to) { return *to = give(p->of, PROPERTIES), 0; }
int x_IWMSyncReader_GetMaxSampleSize(struct part *p, uint32_t output, uint32_t *to) { return *to = SAMPLE, 0; }

// A `WM_MEDIA_TYPE`, and after it the `WAVEFORMATEX` it points to.
int x_IWMOutputMediaProps_GetMediaType(struct part *p, uint8_t *to, uint32_t *size) {
    struct reader *r = p->of;
    if (size) *size = 72 + 18;
    if (!to) return 0;
    static const uint32_t audio[4] = {0x73647561, 0x00100000, 0xaa000080, 0x719b3800}, pcm[4] = {1, 0x00100000, 0xaa000080, 0x719b3800},
                          wave[4] = {0x05589f81, 0x11cec356, 0xaa0001bf, 0x5a595500};
    memset(to, 0, 72 + 18);
    memcpy(to, audio, 16), memcpy(to + 16, pcm, 16), memcpy(to + 44, wave, 16);
    uint32_t align = 2 * r->channels, one = 1, format_size = 18, format = bl_guest(to + 72);
    memcpy(to + 32, &one, 4), memcpy(to + 40, &align, 4), memcpy(to + 64, &format_size, 4), memcpy(to + 68, &format, 4);
    struct __attribute__((packed)) { uint16_t tag, channels; uint32_t rate, bytes; uint16_t align, bits, extra; } wfx =
        {1, r->channels, r->rate, r->rate * align, align, 16, 0};
    memcpy(to + 72, &wfx, 18);
    return 0;
}
int x_IWMHeaderInfo_GetAttributeByName(struct part *p, const void *stream, const char *name, uint32_t *type, uint64_t *value, uint16_t *length) {
    if (strcasecmp(name, "Duration")) return (int)0xc00d07f0;
    if (type) *type = 4;                // WMT_TYPE_QWORD
    if (value) *value = time_of(p->of, p->of->size);
    if (length) *length = 8;
    return 0;
}
int x_INSSBuffer_GetBufferAndLength(struct part *p, guest *to, uint32_t *length) {
    if (to) *to = bl_guest(p->of->sample);
    if (length) *length = p->of->length;
    return 0;
}
int x_INSSBuffer_GetBuffer(struct part *p, guest *to) { return x_INSSBuffer_GetBufferAndLength(p, to, NULL); }
int x_INSSBuffer_GetLength(struct part *p, uint32_t *length) { return x_INSSBuffer_GetBufferAndLength(p, NULL, length); }
