// GBA side of the test program: console output, then hardware checks.
typedef unsigned char u8;
typedef unsigned short u16;
typedef unsigned int u32;

#define IO16(a) (*(volatile u16 *)(0x04000000 + (a)))
#define IO32(a) (*(volatile u32 *)(0x04000000 + (a)))

void workload(void);

void *memcpy(void *d, const void *s, u32 n) {
    u8 *a = d;
    const u8 *b = s;
    while (n--) *a++ = *b++;
    return d;
}
void *memset(void *d, int c, u32 n) {
    u8 *a = d;
    while (n--) *a++ = (u8)c;
    return d;
}

void emit(const char *name, u32 v) {
    volatile char *out = (volatile char *)0x04fff600;
    while (*name) *out++ = *name++;
    *out++ = ' ';
    for (int i = 28; i >= 0; i -= 4) *out++ = "0123456789abcdef"[v >> i & 15];
    *out = 0;
    IO16(0xfff700) = 0x104;
}

static volatile u32 vblanks, timers;

// Entered from the BIOS in ARM state; see start.s.
void irq_main(void) {
    u16 flags = IO16(0x200) & IO16(0x202);
    if (flags & 1) vblanks++;
    if (flags & 8) timers++;
    IO16(0x202) = flags;
    *(volatile u16 *)0x03007ff8 |= flags;
}
void irq_entry(void);

#if defined(__thumb__)
#define SWI(n) "swi " #n
#else
#define SWI(n) "swi " #n " << 16"
#endif

static void vblank_wait(void) {
    __asm__ volatile(SWI(5) ::: "r0", "r1", "r2", "r3", "r12", "lr", "memory", "cc");
}
static u32 bios_div(int n, int d) {
    register int r0 __asm__("r0") = n;
    register int r1 __asm__("r1") = d;
    __asm__ volatile(SWI(6) : "+r"(r0), "+r"(r1)::"r2", "r3", "r12", "lr", "cc");
    return (u32)r0 ^ (u32)r1 << 16;
}
static void unlz(const void *s, void *d) {
    register const void *r0 __asm__("r0") = s;
    register void *r1 __asm__("r1") = d;
    __asm__ volatile(SWI(0x11) : "+r"(r0), "+r"(r1)::"r2", "r3", "r12", "lr", "memory", "cc");
}

// "GBA!" repeated 16 times: four literals, then copies from distance 4.
__attribute__((aligned(4))) static const u8 packed[] = {
    0x10, 64, 0, 0, 0x0f, 'G', 'B', 'A', '!', 0xf0, 3, 0xf0, 3, 0xf0, 3, 0x30, 3};

// Copied to work RAM at startup, so no static analysis sees it at the address
// where it runs.
__attribute__((section(".iwram"), long_call, noinline)) u32 in_ram(u32 x) {
    for (int i = 0; i < 100; i++) x = x * 5 + 1;
    return x;
}

int main(void) {
    IO16(0xfff780) = 0xc0de;
    workload();

    emit("in_ram", in_ram(7));
    emit("bios_div", bios_div(-1000, 7));
    u32 text[16];
    unlz(packed, text);
    emit("lz77", text[0] ^ text[15] ^ text[7]);

    *(void **)0x03007ffc = (void *)irq_entry;
    IO16(0x004) = 8;
    IO16(0x200) = 1 | 8;
    IO16(0x208) = 1;
    IO16(0x100) = (u16)-1000;
    IO16(0x102) = 0xc0;
    // A loop that only an interrupt can end.
    while (timers < 5) {}
    IO16(0x102) = 0;
    emit("timer_irq", timers >= 5);
    u32 before = vblanks;
    for (int i = 0; i < 3; i++) vblank_wait();
    emit("vblank_irq", vblanks - before);

    // Fill mode 3 with a gradient by DMA.
    IO16(0x000) = 0x0403;
    static u16 line[240];
    for (int y = 0; y < 160; y++) {
        for (int x = 0; x < 240; x++) line[x] = (u16)(x >> 3 | (y >> 3) << 5 | ((x ^ y) >> 3 & 31) << 10);
        IO32(0x0d4) = (u32)line;
        IO32(0x0d8) = 0x06000000 + 480 * (u32)y;
        IO32(0x0dc) = 0x84000000 | 120;
    }
    // One note on each side: a square wave of 439.8 Hz on the left, and on the
    // right samples at 16384 Hz with a period of four.
    static const signed char samples[4] __attribute__((aligned(4))) = {64, 64, -64, -64};
    IO16(0x084) = 0x80;
    IO16(0x080) = 0x2077;
    IO16(0x082) = 0x0d06;
    IO16(0x068) = 0xf080;
    IO16(0x06c) = 0x8000 | (2048 - 298);
    IO32(0x0bc) = (u32)samples;
    IO32(0x0c0) = 0x040000a0;
    IO32(0x0c4) = 0xb7400000;
    IO16(0x104) = (u16)-1024;
    IO16(0x106) = 0x80;
    vblank_wait();
    emit("done", 1);
    // Hold A to turn the screen red.
    for (;;) {
        vblank_wait();
        if (!(IO16(0x130) & 1)) {
            for (int i = 0; i < 240 * 160; i++) ((volatile u16 *)0x06000000)[i] = 31;
            emit("button", 1);
            for (;;) vblank_wait();
        }
    }
}
