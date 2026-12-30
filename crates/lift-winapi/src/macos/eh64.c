// Exceptions of 64-bit programs: the part of Windows.
//
// Every image has a table of its functions that tells what each does to the
// stack and which handles exceptions in it. To raise an exception, the stack is
// walked with those tables and the handlers are called; the one that takes it
// has `RtlUnwindEx` clean up and go there. The handlers are the compiler's own,
// in the program or its libraries (Microsoft's, GCC's, Clang's), except
// `__C_specific_handler`, which is Windows'. Lifted code keeps the program's
// stack and return addresses as they were, so the tables still hold.
//
//= jump RaiseException(cpu, i32, i32, i32, ptr)
//= jump binlift_eh_dispatched(cpu)
//= void RtlCaptureContext(cpu, ptr)
//= ptr RtlLookupFunctionEntry(i64, ptr, ptr)
//= ptr RtlPcToFileHeader(i64, ptr)
//= ptr RtlVirtualUnwind(i32, i64, i64, ptr, ptr, ptr, ptr, ptr)
//= jump RtlUnwindEx(cpu, ptr, i64, ptr, i64, ptr, ptr)
//= jump RtlUnwind(cpu, ptr, i64, ptr, i64)
//= jump RtlRestoreContext(cpu, ptr, ptr)
//= jump binlift_eh_consolidated(cpu)
//= jump __C_specific_handler(cpu, ptr, i64, ptr, ptr)
//= jump _CxxThrowException(cpu, i64, i64)

#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

extern uint64_t bl_callback(void *cpu, uint64_t f, uint64_t a, uint64_t b, uint64_t c, uint64_t d) __asm("_bl.callback");
extern uint64_t bl_named(const char *) __asm("_bl64.named");
extern const uint64_t bl_image[3] __asm("_bl.image");
extern const struct { const char *name, *file; uint64_t base, size, entry; } bl_libs[] __asm("_bl.libs");
extern const uint64_t bl_lib_count __asm("_bl.lib_count");

#define CPU(cpu, at) (*(uint64_t *)((char *)(cpu) + (at)))
#define RSP(cpu) CPU(cpu, ${rsp})
#define RAX(cpu) CPU(cpu, ${rax})
#define RIP(cpu) CPU(cpu, ${rip})
#define U16(a) (*(uint16_t *)(a))
#define U32(a) (*(uint32_t *)(a))
#define U64(a) (*(uint64_t *)(a))

// `CONTEXT`: the registers in the order of their numbers.
#define CONTEXT 0x4d0
#define REG(c, n) U64((c) + 0x78 + 8 * (n))
#define XMM(c, n) ((uint8_t *)(c) + 0x1a0 + 16 * (n))
#define PC(c) U64((c) + 0xf8)
// `EXCEPTION_RECORD` and `DISPATCHER_CONTEXT`.
#define RECORD 0x98
#define DISPATCHER 80
enum { CONTROL_PC, IMAGE_BASE, ENTRY, FRAME, TARGET_IP, CONTEXT_RECORD, HANDLER, DATA };
#define UNWINDING 2
#define EXIT_UNWIND 4
#define TARGET_UNWIND 0x20
#define CONSOLIDATE 0x80000029u
#define CPLUSPLUS 0xe06d7363u

static const int registers[16] = {${rax}, ${rcx}, ${rdx}, ${rbx}, ${rsp}, ${rbp}, ${rsi}, ${rdi},
    ${r8}, ${r9}, ${r10}, ${r11}, ${r12}, ${r13}, ${r14}, ${r15}};

static _Noreturn void stop(const char *what, uint32_t n) {
    fprintf(stderr, what, n);
    fflush(NULL);
    _exit(70);
}

// The registers as the caller of the function that runs has them.
static void capture(void *cpu, uint8_t *c) {
    memset(c, 0, CONTEXT);
    U32(c + 0x30) = 0x10000b;     // the control, integer and vector registers
    for (int n = 0; n < 16; n++) REG(c, n) = CPU(cpu, registers[n]);
    for (int n = 0; n < 16; n++) memcpy(XMM(c, n), (char *)cpu + ${xmm0} + 32 * n, 16);
    PC(c) = U64(RSP(cpu));
    REG(c, 4) = RSP(cpu) + 8;
}
static void restore(void *cpu, const uint8_t *c) {
    for (int n = 0; n < 16; n++) CPU(cpu, registers[n]) = REG(c, n);
    for (int n = 0; n < 16; n++) memcpy((char *)cpu + ${xmm0} + 32 * n, XMM(c, n), 16);
    RIP(cpu) = PC(c);
}
// Call a function of the program that returns, leaving the registers as they were.
static uint64_t call(void *cpu, uint64_t f, uint64_t a, uint64_t b, uint64_t c, uint64_t d) {
    uint64_t was[16];
    for (int n = 0; n < 16; n++) was[n] = CPU(cpu, registers[n]);
    uint64_t r = bl_callback(cpu, f, a, b, c, d);
    for (int n = 0; n < 16; n++) CPU(cpu, registers[n]) = was[n];
    return r;
}

// ---- The tables ----------------------------------------------------------------

static uint64_t image_of(uint64_t pc) {
    if (pc - bl_image[0] < bl_image[1]) return bl_image[0];
    for (uint64_t i = 0; i < bl_lib_count; i++)
        if (pc - bl_libs[i].base < bl_libs[i].size) return bl_libs[i].base;
    return 0;
}

// The entry of the function around `pc`: its start, end and unwind information.
static const uint32_t *lookup(uint64_t pc, uint64_t *base) {
    uint64_t image = image_of(pc);
    if (base) *base = image;
    if (!image) return NULL;
    // The exception table is the fourth directory of the headers.
    const uint8_t *headers = (const uint8_t *)image + U32(image + 0x3c);
    uint32_t at = U32(headers + 24 + 112 + 8 * 3), size = U32(headers + 24 + 112 + 8 * 3 + 4);
    const uint32_t *table = (const uint32_t *)(image + at);
    uint32_t low = 0, high = at ? size / 12 : 0, rva = (uint32_t)(pc - image);
    while (low < high) {
        uint32_t mid = (low + high) / 2;
        const uint32_t *entry = table + 3 * mid;
        if (rva < entry[0]) high = mid;
        else if (rva >= entry[1]) low = mid + 1;
        else return entry;
    }
    return NULL;
}

// Undo in `c` what the function at its program counter has done, so that it
// holds what the caller had. Gives the handler the function has for `kind`.
static uint64_t unwind_frame(uint64_t base, const uint32_t *entry, uint8_t *c, int kind, uint64_t *data, uint64_t *frame) {
    uint64_t pc = PC(c), handler = 0;
    *frame = REG(c, 4);
    if (!entry) {     // a leaf: it has only the address to return to
        PC(c) = U64(REG(c, 4));
        REG(c, 4) += 8;
        return 0;
    }
    uint32_t offset = (uint32_t)(pc - base) - entry[0];
    int first = 1;
    for (;;) {
        const uint8_t *info = (const uint8_t *)(base + entry[2]);
        int flags = info[0] >> 3, prolog = info[1], count = info[2], reg = info[3] & 15, shift = info[3] >> 4;
        const uint16_t *codes = (const uint16_t *)(info + 4);
        uint32_t done = first && offset < (uint32_t)prolog ? offset : 0x100;
        uint64_t fixed = reg ? REG(c, reg) - 16 * shift : REG(c, 4);
        if (reg && done != 0x100)     // has the frame register been set yet?
            for (int i = 0; i < count; i++)
                if ((codes[i] >> 8 & 15) == 3 && (codes[i] & 255) > done) fixed = REG(c, 4);
        if (first) *frame = fixed;
        for (int i = 0; i < count;) {
            int at = codes[i] & 255, op = codes[i] >> 8 & 15, value = codes[i] >> 12;
            int slots = op == 1 ? 2 + (value != 0) : op == 4 || op == 6 || op == 8 ? 2 : op == 5 || op == 7 || op == 9 ? 3 : 1;
            if ((uint32_t)at <= done) switch (op) {
                case 0: REG(c, value) = U64(REG(c, 4)), REG(c, 4) += 8; break;
                case 1: REG(c, 4) += value ? U32(codes + i + 1) : 8u * codes[i + 1]; break;
                case 2: REG(c, 4) += 8 * value + 8; break;
                case 3: REG(c, 4) = REG(c, reg) - 16 * shift; break;
                case 4: REG(c, value) = U64(fixed + 8u * codes[i + 1]); break;
                case 5: REG(c, value) = U64(fixed + U32(codes + i + 1)); break;
                case 8: memcpy(XMM(c, value), (void *)(fixed + 16u * codes[i + 1]), 16); break;
                case 9: memcpy(XMM(c, value), (void *)(fixed + U32(codes + i + 1)), 16); break;
                case 10: {     // an interrupt's frame
                    uint64_t sp = REG(c, 4) + 8 * value;
                    PC(c) = U64(sp), REG(c, 4) = U64(sp + 24);
                    return 0;
                }
            }
            i += slots;
        }
        const uint8_t *after = info + 4 + 2 * ((count + 1) & ~1);
        if (flags & 4) {     // more of the same function
            entry = (const uint32_t *)after;
            first = 0;
            continue;
        }
        if (flags & kind && done == 0x100) {
            handler = base + U32(after);
            *data = (uint64_t)(after + 4);
        }
        break;
    }
    PC(c) = U64(REG(c, 4));
    REG(c, 4) += 8;
    return handler;
}

// ---- Dispatch -------------------------------------------------------------------

// What is kept on the program's stack while the handlers are asked: the context
// where it was raised, the record, the context of the frame that is asked, the
// one of its caller, and what the handler is told.
struct dispatch { uint8_t context[CONTEXT], record[RECORD + 8], at[CONTEXT], caller[CONTEXT]; uint64_t told[DISPATCHER / 8]; };

static void offer(void *cpu, struct dispatch *d) {
    uint32_t code = U32(d->record);
    for (;;) {
        uint64_t base, data = 0, frame;
        if (!PC(d->at) || !image_of(PC(d->at))) break;
        const uint32_t *entry = lookup(PC(d->at), &base);
        memcpy(d->caller, d->at, CONTEXT);
        uint64_t handler = unwind_frame(base, entry, d->caller, 1, &data, &frame);
        if (!handler) {
            memcpy(d->at, d->caller, CONTEXT);
            continue;
        }
        memset(d->told, 0, sizeof d->told);
        d->told[CONTROL_PC] = PC(d->at), d->told[IMAGE_BASE] = base, d->told[ENTRY] = (uint64_t)entry;
        d->told[FRAME] = frame, d->told[CONTEXT_RECORD] = (uint64_t)d->context;
        d->told[HANDLER] = handler, d->told[DATA] = data;
        // Called like any function: the return address below 32 bytes of room.
        uint64_t sp = (((uint64_t)d - 64) & ~15ull) - 40;
        U64(sp) = bl_named("binlift_eh_dispatched");
        U64(sp + 40) = (uint64_t)d;     // where the next function finds it
        CPU(cpu, ${rcx}) = (uint64_t)d->record, CPU(cpu, ${rdx}) = frame;
        CPU(cpu, ${r8}) = (uint64_t)d->context, CPU(cpu, ${r9}) = (uint64_t)d->told;
        RSP(cpu) = sp, RIP(cpu) = handler;
        return;
    }
    // A thread's name, told to a debugger.
    if (code == 0x406d1388 || code == 0x40010006) {
        restore(cpu, d->context);
        return;
    }
    stop(code == CPLUSPLUS ? "binlift: the program threw a C++ exception (%#x), which nothing catches\n"
                           : "binlift: nothing catches the exception %#x of the program\n", code);
}

void w_binlift_eh_dispatched(void *cpu) {
    struct dispatch *d = (struct dispatch *)U64(RSP(cpu) + 32);
    if ((uint32_t)RAX(cpu)) {
        memcpy(d->at, d->caller, CONTEXT);
        offer(cpu, d);
    } else if (U32(d->record + 4) & 1) {
        stop("binlift: the program went on after the exception %#x, which does not allow it\n", U32(d->record));
    } else {
        restore(cpu, d->context);
    }
}

// Raise, from the function that has just been called.
static void raise_from(void *cpu, uint32_t code, uint32_t flags, uint32_t count, const uint64_t *arguments) {
    struct dispatch *d = (struct dispatch *)((RSP(cpu) - sizeof(struct dispatch) - 256) & ~15ull);
    capture(cpu, d->context);
    memcpy(d->at, d->context, CONTEXT);
    memset(d->record, 0, sizeof d->record);
    U32(d->record) = code, U32(d->record + 4) = flags & 1, U64(d->record + 16) = PC(d->context);
    U32(d->record + 24) = count;
    for (uint32_t i = 0; i < count; i++) U64(d->record + 32 + 8 * i) = arguments[i];
    offer(cpu, d);
}

void w_RaiseException(void *cpu, uint32_t code, uint32_t flags, uint32_t count, const uint64_t *arguments) {
    count = !arguments ? 0 : count > 15 ? 15 : count;
    uint64_t copy[15];
    if (count) memcpy(copy, arguments, 8 * count);
    raise_from(cpu, code, flags, count, copy);
}

// `throw`, for programs that have it from the system's C library.
void w__CxxThrowException(void *cpu, uint64_t object, uint64_t info) {
    uint64_t arguments[] = {0x19930520, object, info, info ? image_of(info) : 0};
    raise_from(cpu, CPLUSPLUS, 1, 4, arguments);
}

// ---- Unwinding ---------------------------------------------------------------

// Go to `c`. An unwind that "consolidates" first runs a function of the
// program, such as a `catch` block, which returns where to go on.
static void go_to(void *cpu, const uint8_t *c, uint8_t *record) {
    restore(cpu, c);
    if (!record || U32(record) != CONSOLIDATE || !U32(record + 24)) return;
    uint64_t sp = ((RSP(cpu) - CONTEXT - 0x2000) & ~15ull) - 40;
    U64(sp) = bl_named("binlift_eh_consolidated");
    U64(sp + 40) = (uint64_t)(uintptr_t)(sp + 64);
    memcpy((void *)(sp + 64), c, CONTEXT);
    CPU(cpu, ${rcx}) = (uint64_t)record;
    RSP(cpu) = sp, RIP(cpu) = U64(record + 32);
}

void w_binlift_eh_consolidated(void *cpu) {
    uint8_t *c = (uint8_t *)U64(RSP(cpu) + 32);
    uint64_t to = RAX(cpu);
    restore(cpu, c);
    RIP(cpu) = to;
}

// Have the handlers of the frames inside `target` clean up, then go on at `ip`
// in it, with `value` in RAX.
static void unwind(void *cpu, uint64_t target, uint64_t ip, uint8_t *record, uint64_t value) {
    // Everything here goes below what the program has on its stack.
    uint64_t was = RSP(cpu), sp = was;
    uint8_t *c = (uint8_t *)((sp -= CONTEXT + 64) & ~15ull);
    uint8_t *caller = (uint8_t *)((sp = (uint64_t)c - CONTEXT) & ~15ull);
    uint64_t *told = (uint64_t *)(((uint64_t)caller - DISPATCHER - 16) & ~15ull);
    capture(cpu, c);
    if (!record) {
        record = (uint8_t *)told - RECORD - 8;
        memset(record, 0, RECORD);
        U32(record) = 0xc0000027;     // STATUS_UNWIND
    }
    U32(record + 4) |= UNWINDING | (target ? 0 : EXIT_UNWIND);
    RSP(cpu) = ((uint64_t)told - RECORD - 64) & ~15ull;
    while (PC(c) && image_of(PC(c))) {
        uint64_t base, data = 0, frame;
        const uint32_t *entry = lookup(PC(c), &base);
        memcpy(caller, c, CONTEXT);
        uint64_t handler = unwind_frame(base, entry, caller, 2, &data, &frame);
        int here = frame == target;
        if (handler) {
            memset(told, 0, DISPATCHER);
            told[CONTROL_PC] = PC(c), told[IMAGE_BASE] = base, told[ENTRY] = (uint64_t)entry;
            told[FRAME] = frame, told[TARGET_IP] = ip, told[CONTEXT_RECORD] = (uint64_t)c;
            told[HANDLER] = handler, told[DATA] = data;
            if (here) U32(record + 4) |= TARGET_UNWIND;
            call(cpu, handler, (uint64_t)record, frame, (uint64_t)c, (uint64_t)told);
        }
        if (here) {
            PC(c) = ip;
            REG(c, 0) = value;
            go_to(cpu, c, record);
            return;
        }
        memcpy(c, caller, CONTEXT);
    }
    stop("binlift: the program unwinds to a frame that is not there (%#x)\n", (uint32_t)target);
}

void w_RtlUnwindEx(void *cpu, void *target, uint64_t ip, uint8_t *record, uint64_t value, void *context, void *history) {
    unwind(cpu, (uint64_t)target, ip, record, value);
}
void w_RtlUnwind(void *cpu, void *target, uint64_t ip, uint8_t *record, uint64_t value) {
    unwind(cpu, (uint64_t)target, ip, record, value);
}
void w_RtlRestoreContext(void *cpu, uint8_t *context, uint8_t *record) { go_to(cpu, context, record); }

// ---- What programs ask of the tables -------------------------------------------

void w_RtlCaptureContext(void *cpu, uint8_t *to) { capture(cpu, to); }
void *w_RtlLookupFunctionEntry(uint64_t pc, uint64_t *base, void *history) { return (void *)lookup(pc, base); }
void *w_RtlPcToFileHeader(uint64_t pc, uint64_t *base) { return (void *)(*base = image_of(pc)); }
void *w_RtlVirtualUnwind(uint32_t kind, uint64_t base, uint64_t pc, const uint32_t *entry, uint8_t *context, uint64_t *data,
                         uint64_t *frame, void *pointers) {
    uint64_t found = 0;
    PC(context) = pc;
    uint64_t handler = unwind_frame(base, entry, context, (int)kind, &found, frame);
    if (handler && data) *data = found;
    return (void *)handler;
}

// ---- __try ---------------------------------------------------------------------

void w___C_specific_handler(void *cpu, uint8_t *record, uint64_t frame, void *context, uint64_t *told) {
    uint64_t base = told[IMAGE_BASE];
    const uint32_t *table = (const uint32_t *)told[DATA];
    uint32_t pc = (uint32_t)(told[CONTROL_PC] - base), to = (uint32_t)(told[TARGET_IP] - base);
    uint32_t flags = U32(record + 4), result = 1;
    for (uint32_t i = 0; i < table[0]; i++) {
        const uint32_t *scope = table + 1 + 4 * i;     // start, end, filter, `__except` block
        if (pc < scope[0] || pc >= scope[1]) continue;
        if (flags & (UNWINDING | EXIT_UNWIND)) {
            // Stop at the block that is gone to.
            if (flags & TARGET_UNWIND && (scope[3] ? to == scope[3] : to >= scope[0] && to < scope[1])) break;
            if (!scope[3]) call(cpu, base + scope[2], 1, frame, 0, 0);
        } else if (scope[3]) {
            int wants = 1;
            if (scope[2] != 1) {
                uint64_t was = RSP(cpu);
                RSP(cpu) = was - 64;
                uint64_t *pointers = (uint64_t *)(was - 32);
                pointers[0] = (uint64_t)record, pointers[1] = (uint64_t)context;
                wants = (int)call(cpu, base + scope[2], (uint64_t)pointers, frame, 0, 0);
                RSP(cpu) = was;
            }
            if (wants < 0) {
                result = 0;
                break;
            }
            if (wants) {
                unwind(cpu, frame, base + scope[3], record, U32(record));
                return;
            }
        }
    }
    RAX(cpu) = result;
    RIP(cpu) = U64(RSP(cpu));
    RSP(cpu) += 8;
}
