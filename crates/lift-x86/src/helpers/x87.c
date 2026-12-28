// The common x87 instructions, for the compiler to inline into lifted code: with
// a constant opcode, all but one case folds away.
//
// Each case does what `fpu::execute` does, bits and flags included, for the
// usual operands: zeros and normal numbers that a `double` holds, at single or
// double precision. Anything else returns 0 having changed nothing, and the
// emulator does it. A test compares the two.
//
// `x87.ll` is made from this file; after changing it, run
//   clang -S -emit-llvm -O2 -Xclang -disable-llvm-passes -ffp-contract=off x87.c -o x87.ll

typedef unsigned char u8;
typedef unsigned short u16;
typedef unsigned long long u64;

// The layout of `state::Fpu`.
typedef struct {
    u64 sig;
    u16 se;
    u16 unused[3];
} Register;
typedef struct {
    Register r[8];
    u16 control, status;
    u8 empty, unused;
    u16 opcode;
    u8 underflow;
} Fpu;

#define INLINE static inline __attribute__((always_inline))
#define C0 0x100
#define C1 0x200
#define C2 0x400
#define C3 0x4000
#define PRECISION 0x20
#define SIGN (1ull << 63)

INLINE u64 to_bits(double v) {
    u64 b;
    __builtin_memcpy(&b, &v, 8);
    return b;
}
INLINE double from_bits(u64 b) {
    double v;
    __builtin_memcpy(&v, &b, 8);
    return v;
}

INLINE unsigned top(const Fpu *f) { return f->status >> 11 & 7; }
INLINE unsigned slot(const Fpu *f, unsigned i) { return (top(f) + i) & 7; }
INLINE int is_empty(const Fpu *f, unsigned i) { return f->empty >> slot(f, i) & 1; }
INLINE void set_top(Fpu *f, unsigned t) { f->status = (f->status & ~0x3800) | (t & 7) << 11; }
INLINE void pop(Fpu *f) {
    f->empty |= 1 << slot(f, 0);
    set_top(f, top(f) + 1);
}

INLINE void raise(Fpu *f, unsigned flags) {
    f->status |= flags;
    if (f->status & ~f->control & 0x3f) f->status |= 0x8080;
}
// The flags of a result; C1 says whether it was rounded up.
INLINE void finish(Fpu *f, int inexact, int up) {
    f->status &= ~C1;
    if (inexact && up) f->status |= C1;
    // This also notes what is pending from before.
    raise(f, inexact ? PRECISION : 0);
}
INLINE void begin(Fpu *f, unsigned opcode) {
    f->underflow = 0;
    f->opcode = opcode & 0x7ff;
}

// A register that holds a zero or a normal number of at most `bits` bits, small
// enough that no operation on two such can leave the range of a `double`.
INLINE int get(const Fpu *f, unsigned i, unsigned bits, double *v) {
    if (is_empty(f, i)) return 0;
    const Register *r = &f->r[slot(f, i)];
    u64 sig = r->sig;
    unsigned se = r->se;
    int e = (int)(se & 0x7fff) - 16383;
    if (sig == 0 && (se & 0x7fff) == 0) {
        *v = from_bits((u64)(se >> 15) << 63);
        return 1;
    }
    if (!(sig >> 63) || sig << bits || e < -450 || e > 450) return 0;
    *v = from_bits((u64)(se >> 15) << 63 | (u64)(e + 1023) << 52 | (sig << 1) >> 12);
    return 1;
}

// `v` is a zero or a normal number.
INLINE void set(Fpu *f, unsigned s, double v) {
    u64 b = to_bits(v);
    unsigned sign = (b >> 63) << 15;
    Register *r = &f->r[s];
    if (b << 1 == 0) {
        r->sig = 0;
        r->se = sign;
    } else {
        r->sig = SIGN | b << 11;
        r->se = sign | ((int)(b >> 52 & 0x7ff) - 1023 + 16383);
    }
    f->empty &= ~(1 << s);
}

INLINE int room(const Fpu *f) { return is_empty(f, 7); }
INLINE void push_register(Fpu *f, u64 sig, u16 se) {
    set_top(f, top(f) + 7);
    f->status &= ~C1;
    unsigned s = slot(f, 0);
    f->r[s].sig = sig;
    f->r[s].se = se;
    f->empty &= ~(1 << s);
}
INLINE void push(Fpu *f, double v) {
    set_top(f, top(f) + 7);
    f->status &= ~C1;
    set(f, slot(f, 0), v);
}

// A zero or a normal number in the narrower formats.
INLINE int normal32(unsigned a, double *v) {
    unsigned e = a >> 23 & 0xff;
    if (e == 0xff || (e == 0 && a << 1)) return 0;
    float x;
    __builtin_memcpy(&x, &a, 4);
    *v = x;
    return 1;
}
INLINE int normal64(u64 a, double *v) {
    int e = a >> 52 & 0x7ff;
    if (a << 1 && (e < 1023 - 450 || e > 1023 + 450)) return 0;
    *v = from_bits(a);
    return 1;
}

// The precision the control word asks for, or 0 for extended.
INLINE unsigned precision(const Fpu *f) {
    unsigned pc = f->control >> 8 & 3;
    return pc == 0 ? 24 : pc == 2 ? 53 : 0;
}

enum { ADD, MUL, COM, COMP, SUB, SUBR, DIV, DIVR, ROOT };

// `x op y` rounded once to `bits` bits as the control word says. `inexact` and
// `up` receive the flags.
INLINE int operate(const Fpu *f, unsigned op, double x, double y, unsigned bits, double *result, int *inexact, int *up) {
    double r, rest;
    if (op == ADD || op == SUB || op == SUBR) {
        double z = op == ADD ? y : -y;
        r = x + z;
        double back = r - x;
        rest = (x - (r - back)) + (z - back);
    } else if (op == MUL) {
        r = x * y;
        rest = __builtin_fma(x, y, -r);
    } else if (op == ROOT) {
        if (!(x >= 0)) return 0;
        r = __builtin_sqrt(x);
        rest = __builtin_fma(-r, r, x);
    } else {
        if (y == 0) return 0;
        r = x / y;
        rest = __builtin_fma(-r, y, x) * (to_bits(y) >> 63 ? -1.0 : 1.0);
    }
    unsigned rc = f->control >> 10 & 3; // nearest, down, up, zero
    u64 unit = 1ull << (53 - bits), b = to_bits(r), tail = b & (unit - 1);
    int negative = b >> 63;
    int beyond = rest != 0 && (rest < 0) == negative;
    double v;
    if (r == 0) {
        // Opposite numbers add to a negative zero when rounding down.
        int opposite = op == ADD   ? (to_bits(x) ^ to_bits(y)) >> 63
                       : op == SUB || op == SUBR ? !((to_bits(x) ^ to_bits(y)) >> 63)
                                                 : 0;
        v = opposite && rc == 1 ? -0.0 : r;
    } else if (tail == 0 && rest == 0) {
        v = r;
    } else {
        // The magnitudes on either side of the exact result.
        u64 below = tail ? b - tail : beyond ? b : b - unit, above = below + unit;
        int away;
        if (rc == 0) {
            if (tail) {
                u64 half = unit / 2;
                away = tail > half || (tail == half && (beyond || (rest == 0 && (below & unit))));
            } else {
                away = above == b;
            }
        } else {
            away = rc == 1 ? negative : rc == 2 ? !negative : 0;
        }
        v = from_bits(away ? above : below);
    }
    *inexact = v != r || rest != 0;
    *up = *inexact && (v != r ? __builtin_fabs(v) > __builtin_fabs(r) : rest != 0 && !beyond);
    *result = v;
    return 1;
}

// `ST(dest) = ST(dest) op source`, popping afterwards if asked to.
INLINE int arithmetic(Fpu *f, unsigned opcode, unsigned op, unsigned dest, double source, unsigned bits, int popping) {
    double d, v;
    int inexact, up;
    if (!get(f, dest, bits, &d)) return 0;
    int reversed = op == SUBR || op == DIVR;
    if (!operate(f, op, reversed ? source : d, reversed ? d : source, bits, &v, &inexact, &up)) return 0;
    begin(f, opcode);
    finish(f, inexact, up);
    set(f, slot(f, dest), v);
    if (popping) pop(f);
    return 1;
}

INLINE void compare(Fpu *f, double a, double b) {
    unsigned c = a == b ? C3 : a < b ? C0 : 0;
    f->status = (f->status & ~(C0 | C1 | C2 | C3)) | c;
}

// The conversion of `FIST`, if the result is in range.
INLINE int to_integer(const Fpu *f, double x, unsigned width, int truncate, u64 *out, int *inexact, int *up) {
    unsigned rc = truncate ? 3 : f->control >> 10 & 3;
    double v = rc == 0   ? __builtin_roundeven(x)
               : rc == 1 ? __builtin_floor(x)
               : rc == 2 ? __builtin_ceil(x)
                         : __builtin_trunc(x);
    double limit = from_bits((u64)(1023 + width - 1) << 52);
    if (!(v >= -limit && v < limit)) return 0;
    *out = (u64)(long long)v;
    *inexact = v != x;
    *up = v != x && __builtin_fabs(v) > __builtin_fabs(x);
    return 1;
}

// One instruction, `opcode` being its escape and second byte. `a` is the memory
// operand; `out` receives the result.
__attribute__((always_inline)) int x87_fast(Fpu *f, unsigned opcode, u64 a, u64 *out) {
    unsigned escape = opcode >> 8, modrm = opcode & 0xff;
    unsigned reg = modrm >> 3 & 7, i = modrm & 7;
    unsigned bits = precision(f);
    double x, y;
    int inexact, up;
    *out = 0;

    if (opcode == 0xdfe0) { // FNSTSW AX
        f->underflow = 0;
        *out = f->status;
        return 1;
    }

    if (modrm < 0xc0) {
        if (escape == 0xd8 || escape == 0xda || escape == 0xdc || escape == 0xde) {
            if (!bits) return 0;
            if (escape == 0xd8) {
                if (!normal32(a, &y)) return 0;
            } else if (escape == 0xdc) {
                if (!normal64(a, &y)) return 0;
            } else {
                y = escape == 0xda ? (double)(int)a : (double)(short)a;
            }
            if (reg == 2 || reg == 3) {
                if (!get(f, 0, 53, &x)) return 0;
                begin(f, opcode);
                compare(f, x, y);
                if (reg == 3) pop(f);
                return 1;
            }
            // The operand too has to be of the precision wanted.
            if (to_bits(y) & ((1ull << (53 - bits)) - 1)) return 0;
            return arithmetic(f, opcode, reg, 0, y, bits, 0);
        }
        if ((escape == 0xd9 && reg == 0) || (escape == 0xdd && reg == 0)) { // FLD
            if (!room(f) || !(escape == 0xd9 ? normal32(a, &x) : normal64(a, &x))) return 0;
            begin(f, opcode);
            push(f, x);
            return 1;
        }
        if ((escape == 0xdb && reg == 0) || (escape == 0xdf && (reg == 0 || reg == 5))) { // FILD
            long long n = escape == 0xdb ? (long long)(int)a : reg == 0 ? (long long)(short)a : (long long)a;
            if (!room(f) || n > 1ll << 53 || n < -(1ll << 53)) return 0;
            begin(f, opcode);
            push(f, (double)n);
            return 1;
        }
        if ((escape == 0xd9 && (reg == 2 || reg == 3))) { // FST m32
            if (!get(f, 0, 24, &x)) return 0;
            float s = (float)x;
            // Only what a float holds exactly, denormals left to the emulator.
            if ((double)s != x || (x != 0 && __builtin_fabs(x) < 0x1p-126)) return 0;
            begin(f, opcode);
            if (x != 0) finish(f, 0, 0);
            unsigned u;
            __builtin_memcpy(&u, &s, 4);
            *out = u;
            if (reg == 3) pop(f);
            return 1;
        }
        if (escape == 0xdd && (reg == 2 || reg == 3)) { // FST m64
            if (!get(f, 0, 53, &x)) return 0;
            begin(f, opcode);
            if (x != 0) finish(f, 0, 0);
            *out = to_bits(x);
            if (reg == 3) pop(f);
            return 1;
        }
        if (((escape == 0xdb || escape == 0xdd || escape == 0xdf) && reg >= 1 && reg <= 3) ||
            (escape == 0xdf && reg == 7)) { // FIST
            unsigned width = reg == 7 ? 64 : escape == 0xdb ? 32 : escape == 0xdd ? 64 : 16;
            if (!get(f, 0, 53, &x) || !to_integer(f, x, width, reg == 1, out, &inexact, &up)) return 0;
            begin(f, opcode);
            finish(f, inexact, up);
            if (reg != 2) pop(f);
            return 1;
        }
        return 0;
    }

    if (escape == 0xd8 && reg != 2 && reg != 3) {
        if (!bits || !get(f, i, bits, &y)) return 0;
        return arithmetic(f, opcode, reg, 0, y, bits, 0);
    }
    if ((escape == 0xdc || escape == 0xde) && reg != 2 && reg != 3) {
        // In these forms the reversed operations are encoded the other way
        // round.
        unsigned op = reg == SUB ? SUBR : reg == SUBR ? SUB : reg == DIV ? DIVR : reg == DIVR ? DIV : reg;
        if (!bits || !get(f, 0, bits, &y)) return 0;
        return arithmetic(f, opcode, op, i, y, bits, escape == 0xde);
    }
    if ((escape == 0xd8 && (reg == 2 || reg == 3)) || (escape == 0xdd && (reg == 4 || reg == 5))) { // FCOM, FUCOM
        if (!get(f, 0, 53, &x) || !get(f, i, 53, &y)) return 0;
        begin(f, opcode);
        compare(f, x, y);
        if (reg == 3 || reg == 5) pop(f);
        return 1;
    }
    if (opcode == 0xded9 || opcode == 0xdae9) { // FCOMPP, FUCOMPP
        if (!get(f, 0, 53, &x) || !get(f, 1, 53, &y)) return 0;
        begin(f, opcode);
        compare(f, x, y);
        pop(f);
        pop(f);
        return 1;
    }
    if (escape == 0xd9 && reg == 0) { // FLD ST(i)
        if (!room(f) || is_empty(f, i)) return 0;
        Register r = f->r[slot(f, i)];
        begin(f, opcode);
        push_register(f, r.sig, r.se);
        return 1;
    }
    if (escape == 0xd9 && reg == 1) { // FXCH
        if (is_empty(f, 0) || is_empty(f, i)) return 0;
        unsigned s = slot(f, 0), t = slot(f, i);
        Register r = f->r[s];
        begin(f, opcode);
        f->r[s].sig = f->r[t].sig;
        f->r[s].se = f->r[t].se;
        f->r[t].sig = r.sig;
        f->r[t].se = r.se;
        f->status &= ~C1;
        return 1;
    }
    if (escape == 0xdd && (reg == 2 || reg == 3)) { // FST ST(i)
        if (is_empty(f, 0)) return 0;
        Register r = f->r[slot(f, 0)];
        unsigned t = slot(f, i);
        begin(f, opcode);
        f->r[t].sig = r.sig;
        f->r[t].se = r.se;
        f->empty &= ~(1 << t);
        if (reg == 3) pop(f);
        return 1;
    }
    if (opcode == 0xd9e0 || opcode == 0xd9e1) { // FCHS, FABS
        if (is_empty(f, 0)) return 0;
        unsigned s = slot(f, 0);
        begin(f, opcode);
        f->r[s].se = opcode == 0xd9e0 ? f->r[s].se ^ 0x8000 : f->r[s].se & 0x7fff;
        f->status &= ~C1;
        return 1;
    }
    if (opcode == 0xd9e8 || opcode == 0xd9ee) { // FLD1, FLDZ
        if (!room(f)) return 0;
        begin(f, opcode);
        push(f, opcode == 0xd9e8 ? 1.0 : 0.0);
        return 1;
    }
    if (opcode == 0xd9fa) { // FSQRT
        if (!bits || !get(f, 0, bits, &x)) return 0;
        double v;
        if (!operate(f, ROOT, x, x, bits, &v, &inexact, &up)) return 0;
        begin(f, opcode);
        finish(f, inexact, up);
        set(f, slot(f, 0), v);
        return 1;
    }
    return 0;
}
