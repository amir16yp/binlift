// Portable workload. Built for the GBA and for the host; both must print the
// same lines. Avoids anything the C standard leaves open.
typedef unsigned char u8;
typedef unsigned short u16;
typedef unsigned int u32;
typedef signed int s32;
typedef unsigned long long u64;
typedef signed long long s64;

void emit(const char *name, u32 value);

#define NOINLINE __attribute__((noinline))

static u32 seed = 0x12345678;
static u32 rnd(void) {
    seed ^= seed << 13;
    seed ^= seed >> 17;
    seed ^= seed << 5;
    return seed;
}
static NOINLINE u32 fold(u32 h, u32 v) { return (h ^ v) * 16777619u; }

static NOINLINE u32 arithmetic(void) {
    u32 h = 0;
    for (int i = 0; i < 500; i++) {
        u32 a = rnd(), b = rnd();
        s32 sa = (s32)a, sb = (s32)b;
        h = fold(h, a + b);
        h = fold(h, a - b);
        h = fold(h, a * b);
        h = fold(h, a << (b & 31));
        h = fold(h, a >> (b & 31));
        h = fold(h, (u32)(sa >> (b & 31)));
        h = fold(h, a >> (b & 31) | a << (-b & 31));
        h = fold(h, (u32)(sa < sb) | (u32)(a < b) << 1 | (u32)(sa <= sb) << 2 | (u32)(a <= b) << 3);
        h = fold(h, (u32)(s32)(signed char)a);
        h = fold(h, (u32)(s32)(short)b);
    }
    return h;
}

static NOINLINE u32 wide(void) {
    u32 h = 0;
    for (int i = 0; i < 300; i++) {
        u64 a = (u64)rnd() << 32 | rnd(), b = (u64)rnd() << 32 | rnd();
        u64 s = a + b, d = a - b, m = a * b;
        s64 sm = (s64)(s32)a * (s32)b;
        u64 r = a << (b & 63) ^ b >> (a & 63) ^ (u64)((s64)a >> (b & 63));
        u64 all[] = {s, d, m, (u64)sm, r, (u64)((s64)a < (s64)b), a / (b >> 40 | 1), a % (b >> 20 | 1)};
        for (int k = 0; k < 8; k++) h = fold(fold(h, (u32)all[k]), (u32)(all[k] >> 32));
    }
    return h;
}

static NOINLINE u32 division(void) {
    u32 h = 0;
    for (int i = 0; i < 300; i++) {
        s32 a = (s32)rnd(), b = (s32)rnd() >> (rnd() & 31);
        if (b == 0 || b == -1) b = 7;
        h = fold(h, (u32)(a / b));
        h = fold(h, (u32)(a % b));
        h = fold(h, (u32)a / (u32)b);
        h = fold(h, (u32)(a / 10));
    }
    return h;
}

static NOINLINE u32 step(u32 op, u32 x) {
    switch (op) {
    case 0: return x + 1;
    case 1: return x * 3;
    case 2: return x ^ 0xff00ff;
    case 3: return x >> 3;
    case 4: return ~x;
    case 5: return x - 77;
    case 6: return x << 2 | 1;
    case 7: x += 9; // fall through
    case 8: return x ^ x >> 5;
    case 11: return x % 1000;
    default: return x + op;
    }
}
static NOINLINE u32 switches(void) {
    u32 x = 1;
    for (u32 i = 0; i < 400; i++) x = fold(x, step(i % 14, x));
    return x;
}

static u32 add(u32 a, u32 b) { return a + b; }
static u32 sub(u32 a, u32 b) { return a - b; }
static u32 mul(u32 a, u32 b) { return a * b; }
static u32 (*const table[])(u32, u32) = {add, sub, mul};
static NOINLINE u32 pointers(void) {
    u32 x = 5;
    for (u32 i = 0; i < 100; i++) x = table[i % 3](x, i + 1);
    return x;
}

static NOINLINE u32 ackermann(u32 m, u32 n) {
    if (m == 0) return n + 1;
    if (n == 0) return ackermann(m - 1, 1);
    return ackermann(m - 1, ackermann(m, n - 1));
}

struct item {
    u8 a;
    u16 b;
    signed char c;
    short d;
    u32 e;
};
static struct item items[64];
static NOINLINE void sort(int lo, int hi) {
    if (lo >= hi) return;
    u32 pivot = items[(lo + hi) / 2].e;
    int i = lo, j = hi;
    while (i <= j) {
        while (items[i].e < pivot) i++;
        while (items[j].e > pivot) j--;
        if (i <= j) {
            struct item t = items[i];
            items[i++] = items[j];
            items[j--] = t;
        }
    }
    sort(lo, j);
    sort(i, hi);
}
static NOINLINE u32 memory(void) {
    for (int i = 0; i < 64; i++) {
        u32 r = rnd();
        items[i] = (struct item){(u8)r, (u16)(r >> 3), (signed char)(r >> 7), (short)(r >> 11), rnd()};
    }
    sort(0, 63);
    u32 h = 0;
    for (int i = 0; i < 64; i++) {
        h = fold(h, items[i].a);
        h = fold(h, items[i].b);
        h = fold(h, (u32)items[i].c);
        h = fold(h, (u32)items[i].d);
        h = fold(h, items[i].e);
    }
    return h;
}

void workload(void) {
    emit("arithmetic", arithmetic());
    emit("wide", wide());
    emit("division", division());
    emit("switches", switches());
    emit("pointers", pointers());
    emit("recursion", ackermann(2, 60));
    emit("memory", memory());
}
