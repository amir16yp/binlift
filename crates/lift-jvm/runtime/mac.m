// macOS: AppKit for the window and its events, Metal to draw, Core Text for text.
//
// BINLIFT_SHOT=file.png draws without showing the window, writes the picture
// after BINLIFT_SHOT_FRAMES frames (30) and ends. BINLIFT_SCRIPT gives events
// as "frame:type:a:b,..." to try a program by.
#import <Cocoa/Cocoa.h>
#import <CoreText/CoreText.h>
#import <ImageIO/ImageIO.h>
#import <Metal/Metal.h>
#import <QuartzCore/CAMetalLayer.h>
#include <dirent.h>
#include <netdb.h>
#include <netinet/in.h>
#include <poll.h>
#include <sys/socket.h>
#include <sys/stat.h>
#import <AVFoundation/AVFoundation.h>
#include <pthread.h>
#include <sched.h>
#include <sys/time.h>
#include <unistd.h>
#include "host.h"

static const char *const SHADER =
    "#include <metal_stdlib>\n"
    "using namespace metal;\n"
    "struct V { packed_float2 p; packed_float2 t; uint argb; };\n"
    "struct O { float4 p [[position]]; float2 t; float4 c; };\n"
    "vertex O vs(const device V *v [[buffer(0)]], constant float2 &size [[buffer(1)]], uint i [[vertex_id]]) {\n"
    "  O o; float2 p = float2(v[i].p) / size * 2 - 1; o.p = float4(p.x, -p.y, 0, 1); o.t = v[i].t;\n"
    "  uint c = v[i].argb; o.c = float4((c >> 16) & 255, (c >> 8) & 255, c & 255, c >> 24) / 255; return o; }\n"
    "fragment float4 fs(O i [[stage_in]], texture2d<float> picture [[texture(0)]]) {\n"
    "  constexpr sampler s(filter::linear); constexpr sampler sharp(filter::nearest);\n"
    "  if (i.t.x >= 1.5) return picture.sample(sharp, float2(i.t.x - 2, i.t.y)) * i.c;\n"
    "  float a = i.t.x < 0 ? 1 : picture.sample(s, i.t).a; return float4(i.c.rgb, i.c.a * a); }\n";

static id<MTLDevice> device;
static id<MTLCommandQueue> queue;
static id<MTLRenderPipelineState> pipeline;
static CAMetalLayer *layer;
static NSWindow *window;
static int width = 300, height = 200;
static CGFloat scale = 2;
static id<MTLTexture> smooth, target;
/* By number, which images and text share. */
static NSMutableDictionary<NSNumber *, id<MTLTexture>> *textures;
static int next_texture = 1;
static NSMutableDictionary<NSString *, NSArray<NSNumber *> *> *texts;
static NSMutableData *lastVertices, *lastBatches;

static const char *shot(void) { return getenv("BINLIFT_SHOT"); }

static void setup(void) {
    if (device) return;
    device = MTLCreateSystemDefaultDevice();
    if (!device) host_fail("no Metal device");
    queue = [device newCommandQueue];
    NSError *error = nil;
    id<MTLLibrary> library = [device newLibraryWithSource:@(SHADER) options:nil error:&error];
    if (!library) host_fail(error.localizedDescription.UTF8String);
    MTLRenderPipelineDescriptor *d = [MTLRenderPipelineDescriptor new];
    d.vertexFunction = [library newFunctionWithName:@"vs"];
    d.fragmentFunction = [library newFunctionWithName:@"fs"];
    d.rasterSampleCount = 4;
    MTLRenderPipelineColorAttachmentDescriptor *c = d.colorAttachments[0];
    c.pixelFormat = MTLPixelFormatBGRA8Unorm;
    c.blendingEnabled = YES;
    c.sourceRGBBlendFactor = c.sourceAlphaBlendFactor = MTLBlendFactorSourceAlpha;
    c.destinationRGBBlendFactor = c.destinationAlphaBlendFactor = MTLBlendFactorOneMinusSourceAlpha;
    pipeline = [device newRenderPipelineStateWithDescriptor:d error:&error];
    if (!pipeline) host_fail(error.localizedDescription.UTF8String);
    texts = [NSMutableDictionary new];
    textures = [NSMutableDictionary new];
    // Number 0 is for triangles of one colour, which sample nothing.
    MTLTextureDescriptor *one = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatRGBA8Unorm width:1 height:1 mipmapped:NO];
    textures[@0] = [device newTextureWithDescriptor:one];
}

static void render(id<MTLTexture> into, id<CAMetalDrawable> drawable) {
    MTLTextureDescriptor *d = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatBGRA8Unorm width:into.width height:into.height mipmapped:NO];
    if (!smooth || smooth.width != into.width || smooth.height != into.height) {
        d.textureType = MTLTextureType2DMultisample;
        d.sampleCount = 4;
        d.usage = MTLTextureUsageRenderTarget;
        d.storageMode = MTLStorageModePrivate;
        smooth = [device newTextureWithDescriptor:d];
    }
    MTLRenderPassDescriptor *pass = [MTLRenderPassDescriptor renderPassDescriptor];
    pass.colorAttachments[0].texture = smooth;
    pass.colorAttachments[0].resolveTexture = into;
    pass.colorAttachments[0].loadAction = MTLLoadActionClear;
    pass.colorAttachments[0].storeAction = MTLStoreActionMultisampleResolve;
    pass.colorAttachments[0].clearColor = MTLClearColorMake(0.93, 0.93, 0.93, 1);
    id<MTLCommandBuffer> commands = [queue commandBuffer];
    id<MTLRenderCommandEncoder> encoder = [commands renderCommandEncoderWithDescriptor:pass];
    if (lastVertices.length) {
        [encoder setRenderPipelineState:pipeline];
        id<MTLBuffer> buffer = [device newBufferWithBytes:lastVertices.bytes length:lastVertices.length options:0];
        [encoder setVertexBuffer:buffer offset:0 atIndex:0];
        float size[2] = {width, height};
        [encoder setVertexBytes:size length:sizeof size atIndex:1];
        double sx = (double)into.width / width, sy = (double)into.height / height;
        const Batch *b = lastBatches.bytes;
        for (size_t i = 0; i < lastBatches.length / sizeof *b; i++) {
            long l = MAX(0, (long)(b[i].left * sx)), t = MAX(0, (long)(b[i].top * sy));
            long r = MIN((long)into.width, (long)(b[i].right * sx)), bottom = MIN((long)into.height, (long)(b[i].bottom * sy));
            if (r <= l || bottom <= t) continue;
            [encoder setScissorRect:(MTLScissorRect){l, t, r - l, bottom - t}];
            [encoder setFragmentTexture:textures[@(b[i].texture)] ?: textures[@0] atIndex:0];
            [encoder drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:b[i].first vertexCount:b[i].count];
        }
    }
    [encoder endEncoding];
    if (drawable) [commands presentDrawable:drawable];
    [commands commit];
    if (!drawable) [commands waitUntilCompleted];
}

static int key_code(NSEvent *e) {
    switch (e.keyCode) {
    case 123: return 37;
    case 124: return 39;
    case 125: return 40;
    case 126: return 38;
    case 36: case 76: return 10;
    case 51: return 8;
    case 53: return 27;
    case 48: return 9;
    case 116: return 33;
    case 121: return 34;
    case 115: return 36;
    case 119: return 35;
    case 117: return 127;
    }
    NSString *s = e.charactersIgnoringModifiers.uppercaseString;
    return s.length ? [s characterAtIndex:0] : 0;
}

static int key_char(NSEvent *e) {
    unichar c = e.characters.length ? [e.characters characterAtIndex:0] : 0xffff;
    if (c >= 0xf700) return 0xffff;
    return c == '\r' ? '\n' : c == 127 ? 8 : c;
}

static void lock(void), unlock(void);
static void send_event(int type, int a, int b) {
    lock();
    jrt_event(type, a, b);
    unlock();
}

/* What is held down, above the event's type. */
static int modifiers(NSEvent *e) {
    NSEventModifierFlags f = e.modifierFlags;
    return (f & NSEventModifierFlagShift ? 1 << 8 : 0) | (f & NSEventModifierFlagControl ? 2 << 8 : 0) |
           (f & NSEventModifierFlagOption ? 4 << 8 : 0) | (f & NSEventModifierFlagCommand ? 8 << 8 : 0);
}

@interface View : NSView <NSWindowDelegate>
@end
@implementation View
- (BOOL)isFlipped { return YES; }
- (BOOL)acceptsFirstResponder { return YES; }
- (BOOL)acceptsFirstMouse:(NSEvent *)e { return YES; }
- (void)mouse:(NSEvent *)e type:(int)type {
    NSPoint p = [self convertPoint:e.locationInWindow fromView:nil];
    send_event(type | modifiers(e), (int)p.x, (int)p.y);
}
- (void)mouseDown:(NSEvent *)e { [self mouse:e type:1]; }
- (void)mouseUp:(NSEvent *)e { [self mouse:e type:2]; }
- (void)mouseDragged:(NSEvent *)e { [self mouse:e type:3]; }
- (void)mouseMoved:(NSEvent *)e { [self mouse:e type:3]; }
- (void)scrollWheel:(NSEvent *)e {
    static double over;
    over -= e.hasPreciseScrollingDeltas ? e.scrollingDeltaY / 16 : e.scrollingDeltaY;
    while (fabs(over) >= 1) {
        [self mouse:e type:over < 0 ? 7 : 8];
        over += over < 0 ? 1 : -1;
    }
}
- (void)keyDown:(NSEvent *)e { send_event(4 | modifiers(e), key_code(e), key_char(e)); }
- (void)keyUp:(NSEvent *)e { send_event(5 | modifiers(e), key_code(e), key_char(e)); }
- (BOOL)windowShouldClose:(NSWindow *)w { send_event(6, 0, 0); return NO; }
@end

static void open_window(NSString *title, int w, int h) {
    [NSApplication sharedApplication];
    [NSApp setActivationPolicy:shot() ? NSApplicationActivationPolicyProhibited : NSApplicationActivationPolicyRegular];
    if (!window) {
        window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, w, h)
                                             styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable | NSWindowStyleMaskMiniaturizable
                                               backing:NSBackingStoreBuffered
                                                 defer:NO];
        View *view = [[View alloc] initWithFrame:NSMakeRect(0, 0, w, h)];
        layer = [CAMetalLayer layer];
        layer.device = device;
        layer.pixelFormat = MTLPixelFormatBGRA8Unorm;
        view.layer = layer;
        view.wantsLayer = YES;
        window.contentView = view;
        window.delegate = view;
        window.acceptsMouseMovedEvents = YES;
        [window center];
        [window makeFirstResponder:view];
        NSMenu *bar = [NSMenu new], *menu = [NSMenu new];
        NSMenuItem *item = [NSMenuItem new];
        [bar addItem:item];
        [menu addItemWithTitle:@"Quit" action:@selector(terminate:) keyEquivalent:@"q"];
        item.submenu = menu;
        NSApp.mainMenu = bar;
    } else {
        [window setContentSize:NSMakeSize(w, h)];
    }
    window.title = title;
    scale = window.backingScaleFactor;
    layer.contentsScale = scale;
    layer.drawableSize = CGSizeMake(w * scale, h * scale);
    if (!shot()) {
        [window makeKeyAndOrderFront:nil];
        [NSApp activateIgnoringOtherApps:YES];
    }
}

// AppKit wants the main thread, which may be waiting for the program's lock:
// the window is asked for and not waited on.
void host_open(const uint16_t *title, int n, int w, int h) {
    setup();
    width = w;
    height = h;
    NSString *name = [NSString stringWithCharacters:title length:n];
    dispatch_async(dispatch_get_main_queue(), ^{ open_window(name, w, h); });
}

/* One thread of the program runs at a time, in the order they ask. */
static pthread_mutex_t guard = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t turn = PTHREAD_COND_INITIALIZER;
static unsigned long next_ticket, serving;
static void lock(void) {
    pthread_mutex_lock(&guard);
    unsigned long mine = next_ticket++;
    while (mine != serving) pthread_cond_wait(&turn, &guard);
    pthread_mutex_unlock(&guard);
}
static void unlock(void) {
    pthread_mutex_lock(&guard);
    serving++;
    pthread_cond_broadcast(&turn);
    pthread_mutex_unlock(&guard);
}
void host_yield(double millis) {
    unlock();
    if (millis > 0) usleep((useconds_t)(millis * 1000));
    else sched_yield();
    lock();
}
static void spawn(void *(*body)(void *), void *argument) {
    pthread_attr_t attributes;
    pthread_attr_init(&attributes);
    pthread_attr_setstacksize(&attributes, 8 << 20);
    pthread_attr_setdetachstate(&attributes, PTHREAD_CREATE_DETACHED);
    pthread_t thread;
    if (pthread_create(&thread, &attributes, body, argument)) host_fail("cannot start a thread");
}
static void *run_thread(void *id) {
    @autoreleasepool {
        lock();
        jrt_thread_main((int)(intptr_t)id);
        unlock();
    }
    return NULL;
}
void host_thread_start(int id, void *stack) { spawn(run_thread, (void *)(intptr_t)id); }
static void *run_main(void *unused) {
    @autoreleasepool {
        lock();
        jrt_start();
        unlock();
    }
    return NULL;
}

static NSAttributedString *attributed(const uint16_t *text, int n, int size, int style, CGColorRef color) {
    NSString *family = style & 4 ? @"Menlo" : style & 8 ? @"Times New Roman" : @"Helvetica";
    CTFontRef font = CTFontCreateWithName((__bridge CFStringRef)family, size, NULL);
    CTFontSymbolicTraits traits = (style & 1 ? kCTFontBoldTrait : 0) | (style & 2 ? kCTFontItalicTrait : 0);
    CTFontRef styled = traits ? CTFontCreateCopyWithSymbolicTraits(font, size, NULL, traits, traits) : NULL;
    if (styled) { CFRelease(font); font = styled; }
    NSDictionary *attributes = @{(id)kCTFontAttributeName : (__bridge_transfer id)font,
                                 (id)kCTForegroundColorAttributeName : (__bridge id)color};
    return [[NSAttributedString alloc] initWithString:[NSString stringWithCharacters:text length:n] attributes:attributes];
}

int host_text_width(const uint16_t *text, int n, int size, int style) {
    CGColorRef white = CGColorGetConstantColor(kCGColorWhite);
    CTLineRef line = CTLineCreateWithAttributedString((__bridge CFAttributedStringRef)attributed(text, n, size, style, white));
    double w = CTLineGetTypographicBounds(line, NULL, NULL, NULL);
    CFRelease(line);
    return (int)ceil(w);
}

int host_text_image(const uint16_t *text, int n, int size, int style, int *w, int *h, int *baseline) {
    setup();
    NSString *key = [NSString stringWithFormat:@"%d %d %@", size, style, [NSString stringWithCharacters:text length:n]];
    NSArray<NSNumber *> *known = texts[key];
    if (!known) {
        // A program that draws ever new text, such as a score, would fill memory.
        if (texts.count > 2000) {
            for (NSArray<NSNumber *> *old in texts.allValues) [textures removeObjectForKey:old[0]];
            [texts removeAllObjects];
        }
        int tw = host_text_width(text, n, size, style) + 3, th = size * 3 / 2 + 2, base = size + 1;
        int pw = tw * scale, ph = th * scale;
        CGColorSpaceRef space = CGColorSpaceCreateDeviceRGB();
        uint8_t *pixels = calloc((size_t)pw * ph, 4);
        CGContextRef context = CGBitmapContextCreate(pixels, pw, ph, 8, pw * 4, space, (uint32_t)kCGImageAlphaPremultipliedLast);
        CGContextScaleCTM(context, scale, scale);
        CTLineRef line = CTLineCreateWithAttributedString((__bridge CFAttributedStringRef)attributed(text, n, size, style, CGColorGetConstantColor(kCGColorWhite)));
        CGContextSetTextPosition(context, 1, th - base);
        CTLineDraw(line, context);
        MTLTextureDescriptor *d = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatRGBA8Unorm width:pw height:ph mipmapped:NO];
        id<MTLTexture> t = [device newTextureWithDescriptor:d];
        [t replaceRegion:MTLRegionMake2D(0, 0, pw, ph) mipmapLevel:0 withBytes:pixels bytesPerRow:pw * 4];
        CFRelease(line);
        CGContextRelease(context);
        CGColorSpaceRelease(space);
        free(pixels);
        textures[@(next_texture)] = t;
        texts[key] = known = @[ @(next_texture++), @(tw), @(th), @(base) ];
    }
    *w = known[1].intValue;
    *h = known[2].intValue;
    *baseline = known[3].intValue;
    return known[0].intValue;
}

void host_text_pixels(const uint16_t *text, int n, int size, int style, uint32_t *into, int *w, int *h, int *baseline) {
    int tw = host_text_width(text, n, size, style) + 3, th = size * 3 / 2 + 2, base = size + 1;
    *w = tw, *h = th, *baseline = base;
    if (!into) return;
    CGColorSpaceRef space = CGColorSpaceCreateDeviceRGB();
    memset(into, 0, (size_t)tw * th * 4);
    CGContextRef context = CGBitmapContextCreate(into, tw, th, 8, tw * 4, space,
                                                 (uint32_t)kCGImageAlphaPremultipliedFirst | kCGBitmapByteOrder32Little);
    CTLineRef line = CTLineCreateWithAttributedString((__bridge CFAttributedStringRef)attributed(text, n, size, style, CGColorGetConstantColor(kCGColorWhite)));
    CGContextSetTextPosition(context, 1, th - base);
    CTLineDraw(line, context);
    /* White, with the coverage as its alpha. */
    for (int i = 0; i < tw * th; i++) into[i] = (into[i] & 0xff000000) | 0xffffff;
    CFRelease(line);
    CGContextRelease(context);
    CGColorSpaceRelease(space);
}

int host_image_texture(int number, const uint32_t *argb, int w, int h) {
    setup();
    if (!number) number = next_texture++;
    /* A new one each time: the last may still be on its way to the screen. */
    MTLTextureDescriptor *d = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatBGRA8Unorm width:MAX(w, 1) height:MAX(h, 1) mipmapped:NO];
    id<MTLTexture> t = [device newTextureWithDescriptor:d];
    if (w > 0 && h > 0) [t replaceRegion:MTLRegionMake2D(0, 0, w, h) mipmapLevel:0 withBytes:argb bytesPerRow:(NSUInteger)w * 4];
    textures[@(number)] = t;
    return number;
}
void host_image_free(int number) { [textures removeObjectForKey:@(number)]; }

static NSMutableDictionary<NSNumber *, NSData *> *decoded;
int host_image_decode(const uint8_t *bytes, int n, int *w, int *h) {
    static int made;
    @autoreleasepool {
        NSData *data = [NSData dataWithBytes:bytes length:n];
        CGImageSourceRef source = CGImageSourceCreateWithData((__bridge CFDataRef)data, NULL);
        CGImageRef image = source ? CGImageSourceCreateImageAtIndex(source, 0, NULL) : NULL;
        if (source) CFRelease(source);
        if (!image) return -1;
        *w = (int)CGImageGetWidth(image), *h = (int)CGImageGetHeight(image);
        NSMutableData *pixels = [NSMutableData dataWithLength:(size_t)*w * *h * 4];
        CGColorSpaceRef space = CGColorSpaceCreateDeviceRGB();
        CGContextRef context = CGBitmapContextCreate(pixels.mutableBytes, *w, *h, 8, *w * 4, space,
                                                     (uint32_t)kCGImageAlphaPremultipliedFirst | kCGBitmapByteOrder32Little);
        CGContextDrawImage(context, CGRectMake(0, 0, *w, *h), image);
        /* Java's pixels are not multiplied by their alpha. */
        uint32_t *p = pixels.mutableBytes;
        for (size_t i = 0; i < (size_t)*w * *h; i++) {
            uint32_t a = p[i] >> 24;
            if (a && a < 255)
                p[i] = a << 24 | MIN(255, ((p[i] >> 16) & 255) * 255 / a) << 16 | MIN(255, ((p[i] >> 8) & 255) * 255 / a) << 8 | MIN(255, (p[i] & 255) * 255 / a);
        }
        CGContextRelease(context);
        CGColorSpaceRelease(space);
        CGImageRelease(image);
        if (!decoded) decoded = [NSMutableDictionary new];
        decoded[@(++made)] = pixels;
        return made;
    }
}
void host_image_pixels(int request, uint32_t *argb) {
    NSData *pixels = decoded[@(request)];
    memcpy(argb, pixels.bytes, pixels.length);
    [decoded removeObjectForKey:@(request)];
}

static NSString *string(const uint16_t *text, int n) { return text ? [NSString stringWithCharacters:text length:n] : @""; }

int host_dialog(const uint16_t *title, int tn, const uint16_t *message, int mn, const uint16_t *buttons, int bn, uint16_t *input, int room) {
    NSString *t = string(title, tn), *m = string(message, mn), *b = string(buttons, bn);
    /* Without anyone to answer, the first button. */
    if (shot()) return 0;
    __block int answer = -1;
    __block BOOL done = NO;
    dispatch_async(dispatch_get_main_queue(), ^{
        NSAlert *alert = [NSAlert new];
        alert.messageText = t.length ? t : @"Message";
        alert.informativeText = m;
        for (NSString *name in [b componentsSeparatedByString:@"\n"]) [alert addButtonWithTitle:name];
        NSTextField *field = nil;
        if (input) {
            field = [[NSTextField alloc] initWithFrame:NSMakeRect(0, 0, 240, 24)];
            int length = 0;
            while (length < room && input[length]) length++;
            field.stringValue = [NSString stringWithCharacters:input length:length];
            alert.accessoryView = field;
            alert.window.initialFirstResponder = field;
        }
        answer = (int)([alert runModal] - NSAlertFirstButtonReturn);
        if (field) {
            NSUInteger length = MIN(field.stringValue.length, (NSUInteger)room);
            [field.stringValue getCharacters:input range:NSMakeRange(0, length)];
            input[length] = 0;
        }
        __atomic_store_n(&done, YES, __ATOMIC_RELEASE);
    });
    while (!__atomic_load_n(&done, __ATOMIC_ACQUIRE)) host_yield(5);
    return answer;
}

@interface Voice : NSObject {
@public
    AVAudioPlayerNode *node;
    AVAudioFormat *format;
    int channels;
    int pending;
    int generation;
}
@end
@implementation Voice
@end
static AVAudioEngine *engine;
static NSMutableArray<Voice *> *voices;

#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
int host_audio_open(int rate, int channels) {
    @autoreleasepool {
        if (!engine) engine = [AVAudioEngine new], voices = [NSMutableArray new];
        Voice *v = [Voice new];
        v->channels = channels;
        v->format = [[AVAudioFormat alloc] initStandardFormatWithSampleRate:rate > 0 ? rate : 44100 channels:channels > 1 ? 2 : 1];
        v->node = [AVAudioPlayerNode new];
        [engine attachNode:v->node];
        [engine connect:v->node to:engine.mainMixerNode format:v->format];
        NSError *error = nil;
        if (!engine.running && ![engine startAndReturnError:&error]) fprintf(stderr, "no sound: %s\n", error.localizedDescription.UTF8String);
        [voices addObject:v];
        return (int)voices.count - 1;
    }
}
int host_audio_channels(int voice) { return voice >= 0 && voice < (int)voices.count ? voices[voice]->channels : 1; }
void host_audio_queue(int voice, const int16_t *samples, int frames, int loops, float volume) {
    if (voice < 0 || voice >= (int)voices.count || !engine.running) return;
    @autoreleasepool {
        Voice *v = voices[voice];
        if (!v->node) return;
        AVAudioPCMBuffer *buffer = [[AVAudioPCMBuffer alloc] initWithPCMFormat:v->format frameCapacity:frames];
        buffer.frameLength = frames;
        int out = (int)v->format.channelCount;
        for (int c = 0; c < out; c++)
            for (int i = 0; i < frames; i++) buffer.floatChannelData[c][i] = samples[i * v->channels + c] / 32768.0f;
        v->node.volume = MIN(volume, 1.0f);
        int generation = v->generation;
        /* `loops` more times, or for ever if negative. */
        int times = loops < 0 ? 1 : loops + 1;
        for (int k = 0; k < times; k++) {
            __atomic_add_fetch(&v->pending, frames, __ATOMIC_RELAXED);
            [v->node scheduleBuffer:buffer atTime:nil options:loops < 0 ? AVAudioPlayerNodeBufferLoops : 0 completionHandler:^{
                if (v->generation == generation) __atomic_sub_fetch(&v->pending, frames, __ATOMIC_RELAXED);
            }];
        }
        [v->node play];
    }
}
#pragma clang diagnostic pop
void host_audio_stop(int voice, int close) {
    if (voice < 0 || voice >= (int)voices.count) return;
    Voice *v = voices[voice];
    v->generation++;
    v->pending = 0;
    [v->node stop];
    if (close && v->node) {
        [engine detachNode:v->node];
        v->node = nil;
    }
}
int host_audio_pending(int voice) {
    return voice >= 0 && voice < (int)voices.count && engine.running ? __atomic_load_n(&voices[voice]->pending, __ATOMIC_RELAXED) : 0;
}

static NSMutableDictionary<NSNumber *, NSData *> *sounds;
int host_sound_decode(const uint8_t *bytes, int n, int *rate, int *channels, int *frames) {
    static int made;
    @autoreleasepool {
        /* AVAudioFile reads files, and goes partly by their names. */
        NSString *kind = n > 8 && !memcmp(bytes + 4, "ftyp", 4) ? @"m4a" : n > 4 && !memcmp(bytes, "FORM", 4) ? @"aiff"
            : n > 4 && !memcmp(bytes, "fLaC", 4) ? @"flac" : n > 4 && !memcmp(bytes, "caff", 4) ? @"caf" : @"mp3";
        NSString *path = [NSTemporaryDirectory() stringByAppendingPathComponent:[[NSUUID.UUID UUIDString] stringByAppendingPathExtension:kind]];
        if (![[NSData dataWithBytes:bytes length:n] writeToFile:path atomically:NO]) return 0;
        AVAudioFile *file = [[AVAudioFile alloc] initForReading:[NSURL fileURLWithPath:path] commonFormat:AVAudioPCMFormatInt16 interleaved:YES error:nil];
        int request = 0;
        if (file && file.length > 0) {
            AVAudioPCMBuffer *buffer = [[AVAudioPCMBuffer alloc] initWithPCMFormat:file.processingFormat frameCapacity:(AVAudioFrameCount)file.length];
            if (buffer && [file readIntoBuffer:buffer error:nil]) {
                *rate = (int)file.processingFormat.sampleRate;
                *channels = (int)file.processingFormat.channelCount;
                *frames = (int)buffer.frameLength;
                if (!sounds) sounds = [NSMutableDictionary new];
                sounds[@(request = ++made)] = [NSData dataWithBytes:buffer.int16ChannelData[0] length:(size_t)*frames * *channels * 2];
            }
        }
        [NSFileManager.defaultManager removeItemAtPath:path error:nil];
        return request;
    }
}
void host_sound_samples(int request, int16_t *into) {
    @autoreleasepool {
        NSData *data = sounds[@(request)];
        memcpy(into, data.bytes, data.length);
        [sounds removeObjectForKey:@(request)];
    }
}

#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
void host_midi(int status, int first, int second) {
    static AVAudioUnitMIDIInstrument *synth;
    @autoreleasepool {
        if (!synth) {
            if (!engine) engine = [AVAudioEngine new], voices = [NSMutableArray new];
            AudioComponentDescription apple = {kAudioUnitType_MusicDevice, kAudioUnitSubType_DLSSynth, kAudioUnitManufacturer_Apple, 0, 0};
            synth = [[AVAudioUnitMIDIInstrument alloc] initWithAudioComponentDescription:apple];
            [engine attachNode:synth];
            [engine connect:synth to:engine.mainMixerNode format:nil];
        }
        NSError *error = nil;
        if (!engine.running && ![engine startAndReturnError:&error]) return;
        if ((status & 0xf0) == 0xc0 || (status & 0xf0) == 0xd0) [synth sendMIDIEvent:status data1:first];
        else [synth sendMIDIEvent:status data1:first data2:second];
    }
}
#pragma clang diagnostic pop

void host_present(const Vertex *v, int nv, const Batch *b, int nb) {
    lastVertices = [NSMutableData dataWithBytes:v length:nv * sizeof *v];
    lastBatches = [NSMutableData dataWithBytes:b length:nb * sizeof *b];
    if (shot()) return;
    @autoreleasepool {
        id<CAMetalDrawable> drawable = [layer nextDrawable];
        if (drawable) render(drawable.texture, drawable);
    }
}

static void save(const char *path) {
    MTLTextureDescriptor *d = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatBGRA8Unorm width:width height:height mipmapped:NO];
    d.usage = MTLTextureUsageRenderTarget;
    target = [device newTextureWithDescriptor:d];
    render(target, nil);
    NSMutableData *pixels = [NSMutableData dataWithLength:(size_t)width * height * 4];
    [target getBytes:pixels.mutableBytes bytesPerRow:width * 4 fromRegion:MTLRegionMake2D(0, 0, width, height) mipmapLevel:0];
    CGColorSpaceRef space = CGColorSpaceCreateDeviceRGB();
    CGContextRef context = CGBitmapContextCreate(pixels.mutableBytes, width, height, 8, width * 4, space,
                                                 (uint32_t)kCGImageAlphaNoneSkipFirst | kCGBitmapByteOrder32Little);
    CGImageRef image = CGBitmapContextCreateImage(context);
    CGImageDestinationRef file = CGImageDestinationCreateWithURL(
        (__bridge CFURLRef)[NSURL fileURLWithPath:@(path)], CFSTR("public.png"), 1, NULL);
    CGImageDestinationAddImage(file, image, NULL);
    CGImageDestinationFinalize(file);
}

void host_write(int fd, const uint16_t *text, int n) {
    NSData *bytes = [[NSString stringWithCharacters:text length:n] dataUsingEncoding:NSUTF8StringEncoding allowLossyConversion:YES];
    write(fd, bytes.bytes, bytes.length);
}
double host_millis(void) {
    struct timeval t;
    gettimeofday(&t, NULL);
    return t.tv_sec * 1000.0 + t.tv_usec / 1000;
}
void host_exit(int code) { exit(code); }
void host_fail(const char *why) {
    fprintf(stderr, "%s\n", why);
    exit(70);
}
void host_exponential(double v, int single, char *out) {
    for (int p = 0; p < 17; p++) {
        snprintf(out, 40, "%.*e", p, v);
        if (single ? strtof(out, NULL) == (float)v : strtod(out, NULL) == v) return;
    }
}
int host_parse(const uint16_t *text, int n, double *out) {
    NSString *s = [[NSString stringWithCharacters:text length:n] stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet];
    char *end;
    const char *c = s.UTF8String;
    *out = strtod(c, &end);
    return end != c && !*end;
}

int host_file_kind(const char *path) {
    struct stat s;
    return stat(path, &s) ? 0 : S_ISDIR(s.st_mode) ? 2 : 1;
}
int host_file_size(const char *path) {
    struct stat s;
    return stat(path, &s) || S_ISDIR(s.st_mode) || s.st_size > 0x7fffffff ? -1 : (int)s.st_size;
}
int host_file_read(const char *path, uint8_t *into, int n) {
    FILE *f = fopen(path, "rb");
    if (!f) return 0;
    int ok = fread(into, 1, n, f) == (size_t)n;
    fclose(f);
    return ok;
}
int host_file_write(const char *path, const uint8_t *from, int n, int append) {
    FILE *f = fopen(path, append ? "ab" : "wb");
    if (!f) return 0;
    int ok = fwrite(from, 1, n, f) == (size_t)n;
    return !fclose(f) && ok;
}
int host_file_delete(const char *path) { return !remove(path); }
int host_file_mkdir(const char *path) { return !mkdir(path, 0777); }
int host_file_list(const char *path, char *into, int room) {
    DIR *d = opendir(path);
    if (!d) return -1;
    int n = 0;
    struct dirent *e;
    while ((e = readdir(d))) {
        if (!strcmp(e->d_name, ".") || !strcmp(e->d_name, "..")) continue;
        int length = (int)strlen(e->d_name);
        if (n + length + 1 <= room) {
            memcpy(into + n, e->d_name, length);
            into[n + length] = '\n';
        }
        n += length + 1;
    }
    closedir(d);
    return n;
}
static int waiting(int fd, short events) {
    struct pollfd p = {fd, events, 0};
    return poll(&p, 1, 0) > 0;
}
int host_zone_offset(const char *zone, int n, double epoch_seconds) {
    @autoreleasepool {
        NSTimeZone *z = [NSTimeZone timeZoneWithName:[[NSString alloc] initWithBytes:zone length:n encoding:NSUTF8StringEncoding]];
        return z ? (int)[z secondsFromGMTForDate:[NSDate dateWithTimeIntervalSince1970:epoch_seconds]] : INT32_MIN;
    }
}
int host_zone_name(uint8_t *into, int room) {
    @autoreleasepool {
        const char *name = NSTimeZone.localTimeZone.name.UTF8String;
        int n = (int)strlen(name);
        if (n > room) n = room;
        memcpy(into, name, n);
        return n;
    }
}
/* A program run to take a picture has a clipboard of its own, and leaves the user's alone. */
static NSPasteboard *pasteboard(void) {
    static NSPasteboard *own;
    if (!getenv("BINLIFT_SHOT")) return NSPasteboard.generalPasteboard;
    if (!own) own = [NSPasteboard pasteboardWithUniqueName];
    return own;
}
void host_clipboard_put(const uint16_t *text, int n) {
    @autoreleasepool {
        [pasteboard() clearContents];
        [pasteboard() setString:[NSString stringWithCharacters:text length:n] forType:NSPasteboardTypeString];
    }
}
int host_clipboard_get(uint16_t *into, int room) {
    @autoreleasepool {
        NSString *s = [pasteboard() stringForType:NSPasteboardTypeString];
        if (!s) return -1;
        if (!into) return (int)s.length;
        int n = (int)s.length < room ? (int)s.length : room;
        [s getCharacters:into range:NSMakeRange(0, n)];
        return n;
    }
}
int host_stdin(uint8_t *into, int n) {
    if (!waiting(0, POLLIN)) return -2;
    ssize_t got = read(0, into, n);
    return got > 0 ? (int)got : -1;
}
int host_net_connect(const char *host, int port) {
    struct addrinfo hints = {.ai_socktype = SOCK_STREAM}, *all;
    char service[16];
    snprintf(service, sizeof service, "%d", port);
    if (getaddrinfo(host, service, &hints, &all)) return -1;
    int fd = -1;
    for (struct addrinfo *a = all; a && fd < 0; a = a->ai_next) {
        fd = socket(a->ai_family, a->ai_socktype, a->ai_protocol);
        if (fd >= 0 && connect(fd, a->ai_addr, a->ai_addrlen)) close(fd), fd = -1;
    }
    freeaddrinfo(all);
    int on = 1;
    if (fd >= 0) setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &on, sizeof on);
    return fd;
}
int host_net_listen(int port) {
    int fd = socket(AF_INET6, SOCK_STREAM, 0), on = 1, off = 0;
    struct sockaddr_in6 address = {.sin6_family = AF_INET6, .sin6_port = htons(port), .sin6_addr = in6addr_any};
    setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &on, sizeof on);
    setsockopt(fd, IPPROTO_IPV6, IPV6_V6ONLY, &off, sizeof off);
    if (bind(fd, (struct sockaddr *)&address, sizeof address) || listen(fd, 16)) {
        close(fd);
        return -1;
    }
    return fd;
}
int host_net_accept(int fd) { return waiting(fd, POLLIN) ? accept(fd, NULL, NULL) : -2; }
int host_net_receive(int fd, uint8_t *into, int n) {
    if (!waiting(fd, POLLIN)) return -2;
    ssize_t got = recv(fd, into, n, 0);
    return got > 0 ? (int)got : got == 0 ? -1 : -3;
}
int host_net_send(int fd, const uint8_t *from, int n) {
    if (!waiting(fd, POLLOUT)) return -2;
    ssize_t sent = send(fd, from, n < 4096 ? n : 4096, 0);
    return sent >= 0 ? (int)sent : -3;
}
void host_net_close(int fd) { close(fd); }

static NSMutableDictionary<NSNumber *, NSData *> *fetches;
int host_fetch(const char *url) {
    static int made;
    NSURL *address = [NSURL URLWithString:@(url)];
    if (!address) return -1;
    __block NSData *body = nil;
    __block BOOL done = NO;
    [[NSURLSession.sharedSession dataTaskWithURL:address completionHandler:^(NSData *data, NSURLResponse *response, NSError *error) {
        NSInteger status = [response isKindOfClass:NSHTTPURLResponse.class] ? ((NSHTTPURLResponse *)response).statusCode : 200;
        if (!error && status < 400) body = data;
        __atomic_store_n(&done, YES, __ATOMIC_RELEASE);
    }] resume];
    while (!__atomic_load_n(&done, __ATOMIC_ACQUIRE)) host_yield(2);
    if (!body) return -1;
    if (!fetches) fetches = [NSMutableDictionary new];
    fetches[@(++made)] = body;
    return made;
}
int host_fetched(int request, uint8_t *into) {
    NSData *body = fetches[@(request)];
    if (into) {
        memcpy(into, body.bytes, body.length);
        [fetches removeObjectForKey:@(request)];
    }
    return (int)body.length;
}

static void script(int frame) {
    const char *s = getenv("BINLIFT_SCRIPT");
    while (s && *s) {
        int at, type, a, b;
        if (sscanf(s, "%d:%d:%d:%d", &at, &type, &a, &b) == 4 && at == frame) jrt_event(type, a, b);
        s = strchr(s, ',');
        if (s) s++;
    }
}

int main(void) {
    @autoreleasepool {
        if (!jrt_graphical) {
            lock();
            jrt_start();
            return 0;
        }
        [NSApplication sharedApplication];
        spawn(run_main, NULL);
        __block int frame = 0;
        const char *frames = getenv("BINLIFT_SHOT_FRAMES");
        int last = frames ? atoi(frames) : 30;
        NSTimer *timer = [NSTimer timerWithTimeInterval:1.0 / 60 repeats:YES block:^(NSTimer *t) {
            lock();
            script(++frame);
            jrt_frame();
            int alive = jrt_alive();
            if (shot() && frame >= last) {
                if (device) save(shot());
                exit(0);
            }
            if (!alive) exit(0);
            unlock();
        }];
        [[NSRunLoop currentRunLoop] addTimer:timer forMode:NSRunLoopCommonModes];
        [NSApp run];
    }
    return 0;
}
