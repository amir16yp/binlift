/* What the runtime needs of the system: mac.m and web.c each give it. */
#include <stdint.h>
#include <stddef.h>

/* In a browser the system's functions are those of web.js. */
#ifdef __wasm__
#define HOST(name) __attribute__((import_module("host"), import_name(#name)))
#else
#define HOST(name)
#endif

typedef struct { float x, y, u, v; uint32_t argb; } Vertex;
/* Triangles that share a picture of text and a rectangle to stay in. */
typedef struct { int32_t texture, left, top, right, bottom, first, count; } Batch;

void host_write(int fd, const uint16_t *text, int n);
HOST(millis) double host_millis(void);
/* Let the other threads run for at least this long. */
HOST(yield) void host_yield(double millis);
/* Run jrt_thread_main(id) on a thread of its own. */
HOST(threadStart) void host_thread_start(int id, void *stack);
extern const int jrt_graphical;
HOST(exit) _Noreturn void host_exit(int code);
_Noreturn void host_fail(const char *why);
/* The shortest "d.ddde+x" that reads back as v, as a float if `single`. */
HOST(exponential) void host_exponential(double v, int single, char *out);
HOST(parse) int host_parse(const uint16_t *text, int n, double *out);

HOST(open) void host_open(const uint16_t *title, int n, int width, int height);
/* A picture of the text in white, made once. `baseline` is from its top. */
HOST(textImage) int host_text_image(const uint16_t *text, int n, int size, int style, int *width, int *height, int *baseline);
HOST(textWidth) int host_text_width(const uint16_t *text, int n, int size, int style);
HOST(present) void host_present(const Vertex *v, int vertices, const Batch *b, int batches);
/* Pictures. A texture of 0xAARRGGBB pixels; `id` 0 asks for a new one. */
HOST(imageTexture) int host_image_texture(int id, const uint32_t *argb, int width, int height);
HOST(imageFree) void host_image_free(int id);
/* Decode a PNG, JPEG or GIF, letting others run; then take the pixels. */
HOST(imageDecode) int host_image_decode(const uint8_t *bytes, int n, int *width, int *height);
HOST(imagePixels) void host_image_pixels(int request, uint32_t *argb);
/* The text in white at one pixel a point; `into` null asks for the size alone. */
HOST(textPixels) void host_text_pixels(const uint16_t *text, int n, int size, int style, uint32_t *into, int *width, int *height, int *baseline);
/* The system's dialog; the button chosen or -1. `input`, if not null, is edited. */
HOST(dialog) int host_dialog(const uint16_t *title, int tn, const uint16_t *message, int mn,
                             const uint16_t *buttons, int bn, uint16_t *input, int room);
/* Sound: a voice plays what is queued on it, 16 bits signed, interleaved. */
HOST(audioOpen) int host_audio_open(int rate, int channels);
HOST(audioQueue) void host_audio_queue(int voice, const int16_t *samples, int frames, int loops, float volume);
HOST(audioStop) void host_audio_stop(int voice, int close);
/* Frames queued and not yet heard. */
HOST(audioPending) int host_audio_pending(int voice);
HOST(audioChannels) int host_audio_channels(int voice);

/* Files: 0 is none, 1 a file, 2 a folder. */
HOST(fileKind) int host_file_kind(const char *path);
HOST(fileSize) int host_file_size(const char *path);
HOST(fileRead) int host_file_read(const char *path, uint8_t *into, int n);
HOST(fileWrite) int host_file_write(const char *path, const uint8_t *from, int n, int append);
HOST(fileDelete) int host_file_delete(const char *path);
HOST(fileMkdir) int host_file_mkdir(const char *path);
/* Names with a newline between; the length, however much fitted, or -1. */
HOST(fileList) int host_file_list(const char *path, char *into, int room);
/* -1 at the end, -2 if there is nothing yet. */
HOST(stdin) int host_stdin(uint8_t *into, int n);
/* Seconds east of UTC in a named zone at a moment, or INT32_MIN if there is no such zone. */
HOST(zoneOffset) int host_zone_offset(const char *zone, int n, double epoch_seconds);
/* Decode a compressed sound: a request to read the samples of, or 0. */
HOST(soundDecode) int host_sound_decode(const uint8_t *bytes, int n, int *rate, int *channels, int *frames);
HOST(soundSamples) void host_sound_samples(int request, int16_t *into);
/* A MIDI channel message to the General MIDI synthesizer. */
HOST(midi) void host_midi(int status, int first, int second);
/* The clipboard's text. `into` may be null to ask for the length; -1 if it holds none. */
HOST(clipboardPut) void host_clipboard_put(const uint16_t *text, int n);
HOST(clipboardGet) int host_clipboard_get(uint16_t *into, int room);
/* The name of the machine's zone, into `into`; returns its length. */
HOST(zoneName) int host_zone_name(uint8_t *into, int room);
/* Sockets; -2 means try again. */
HOST(netConnect) int host_net_connect(const char *host, int port);
HOST(netListen) int host_net_listen(int port);
HOST(netAccept) int host_net_accept(int fd);
HOST(netReceive) int host_net_receive(int fd, uint8_t *into, int n);
HOST(netSend) int host_net_send(int fd, const uint8_t *from, int n);
HOST(netClose) void host_net_close(int fd);
/* Fetch a URL, letting the other threads run; then take what came. */
HOST(fetch) int host_fetch(const char *url);
HOST(fetched) int host_fetched(int request, uint8_t *into);

/* The runtime's, for the host to call. */
void jrt_start(void);
void jrt_thread_main(int id);
void jrt_frame(void);
void jrt_event(int type, int a, int b);
int jrt_alive(void);
