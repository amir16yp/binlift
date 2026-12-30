// Exceptions of 32-bit programs: what Windows does, and the handlers of
// Microsoft's C library.
//
// A function that catches, or has objects to destroy, links a record with its
// handler at `fs:[0]`. To raise an exception, the handlers are called from the
// innermost on. A program or a DLL with a C library of its own brings the
// handler; without one, the handlers below are it.
//
// Handlers are jumped to while one is looked for, with a return address that
// leads back, so that one that never returns leaves nothing behind. Those that
// only clean up, filters and destructors return, and are called.
//
//= jump RaiseException(cpu, i32, i32, i32, i32)
//= jump binlift_eh_dispatched(cpu)
//= void RtlUnwind(cpu, i32, i32, i32, i32)
//= jump _except_handler3(cpu, i32, i32, i32, i32)
//= jump _except_handler4_common(cpu, i32, i32, i32, i32, i32, i32)
//= jump _CxxThrowException(cpu, i32, i32)
//= jump __CxxFrameHandler|__CxxFrameHandler2|__CxxFrameHandler3(cpu, i32, i32, i32, i32)
//= jump binlift_eh_catching(cpu, i32, i32, i32, i32)
//= jump binlift_eh_caught(cpu)

#include "guest.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define REGISTER(cpu, at) (*(uint32_t *)((char *)(cpu) + (at)))
#define EAX(cpu) REGISTER(cpu, ${rax})
#define ECX(cpu) REGISTER(cpu, ${rcx})
#define EDX(cpu) REGISTER(cpu, ${rdx})
#define EBX(cpu) REGISTER(cpu, ${rbx})
#define ESP(cpu) REGISTER(cpu, ${rsp})
#define EBP(cpu) REGISTER(cpu, ${rbp})
#define ESI(cpu) REGISTER(cpu, ${rsi})
#define EDI(cpu) REGISTER(cpu, ${rdi})
#define EIP(cpu) REGISTER(cpu, ${rip})

extern uint64_t bl_callback(void *cpu, uint64_t f, uint64_t a, uint64_t b, uint64_t c, uint64_t d) __asm("_bl.callback");

#define R(a) (*(uint32_t *)H(a))
#define END 0xffffffffu
#define UNWINDING 2
#define EXIT_UNWIND 4
#define CPLUSPLUS 0xe06d7363u
#define RECORD 0x50
#define CONTEXT 0x2cc
// The number that begins what Visual C++ says about a throw.
#define MAGIC 0x19930520u

static uint32_t chain(void) { return *(uint32_t *)bl_teb; }
static void set_chain(uint32_t frame) { *(uint32_t *)bl_teb = frame; }

static _Noreturn void stop(const char *what, uint32_t n) {
    fprintf(stderr, what, n);
    fflush(NULL);
    _exit(70);
}

// Where `CONTEXT` has EDI, ESI, EBX, EDX, ECX, EAX, EBP, EIP and ESP.
static void context_of(void *cpu, uint32_t to, uint32_t eip, uint32_t esp) {
    R(to) = 0x10007;
    R(to + 0x9c) = EDI(cpu), R(to + 0xa0) = ESI(cpu), R(to + 0xa4) = EBX(cpu), R(to + 0xa8) = EDX(cpu);
    R(to + 0xac) = ECX(cpu), R(to + 0xb0) = EAX(cpu), R(to + 0xb4) = EBP(cpu), R(to + 0xb8) = eip;
    R(to + 0xc4) = esp;
}
static void resume(void *cpu, uint32_t from) {
    EDI(cpu) = R(from + 0x9c), ESI(cpu) = R(from + 0xa0), EBX(cpu) = R(from + 0xa4), EDX(cpu) = R(from + 0xa8);
    ECX(cpu) = R(from + 0xac), EAX(cpu) = R(from + 0xb0), EBP(cpu) = R(from + 0xb4), EIP(cpu) = R(from + 0xb8);
    ESP(cpu) = R(from + 0xc4);
}

// Call a function of the program, leaving the registers as they were. `ebp` is
// that of the function a funclet is part of, `ecx` the object of a method.
static uint32_t call(void *cpu, uint32_t f, uint32_t ebp, uint32_t ecx, uint32_t a, uint32_t b, uint32_t c, uint32_t d) {
    uint32_t was[] = {EAX(cpu), ECX(cpu), EDX(cpu), EBX(cpu), EBP(cpu), ESI(cpu), EDI(cpu)};
    if (ebp) EBP(cpu) = ebp;
    ECX(cpu) = ecx;
    uint32_t r = bl_callback(cpu, f, a, b, c, d);
    EAX(cpu) = was[0], ECX(cpu) = was[1], EDX(cpu) = was[2], EBX(cpu) = was[3];
    EBP(cpu) = was[4], ESI(cpu) = was[5], EDI(cpu) = was[6];
    return r;
}

// ---- Dispatch -----------------------------------------------------------------

// Ask the handler of `frame`; below `base`, the stack is free.
static void offer(void *cpu, uint32_t frame, uint32_t record, uint32_t context, uint32_t base) {
    if (frame == END || !frame) {
        uint32_t code = R(record);
        // A thread's name, told to a debugger.
        if (code == 0x406d1388 || code == 0x40010006) {
            resume(cpu, context);
            return;
        }
        if (code == CPLUSPLUS && R(record + 16) >= 3 && R(record + 28)) {
            uint32_t types = R(R(record + 28) + 12);
            if (R(types)) {
                fprintf(stderr, "binlift: the program threw %s, which nothing catches\n", (char *)H(R(R(types + 4) + 4) + 8));
                stop("", 0);
            }
        }
        stop("binlift: nothing catches the exception %#x of the program\n", code);
    }
    // Four arguments, what is kept, and room for the frame of a nested one.
    uint32_t esp = (base - 48) & ~3u;
    uint32_t words[] = {bl_named("binlift_eh_dispatched"), record, frame, context, esp + 32, frame, record, context, 0};
    memcpy(H(esp), words, sizeof words);
    ESP(cpu) = esp;
    EIP(cpu) = R(frame + 4);
}

// The handler has returned: the stack has its arguments, and what was kept.
void x_binlift_eh_dispatched(void *cpu) {
    uint32_t esp = ESP(cpu), frame = R(esp + 16), record = R(esp + 20), context = R(esp + 24);
    if (EAX(cpu)) offer(cpu, R(frame), record, context, context);
    else if (R(record + 4) & 1) stop("binlift: the program went on after the exception %#x, which does not allow it\n", R(record));
    else resume(cpu, context);
}

// Raise, from the function that has just been called: `back` is where it would
// return to, `after` the stack pointer it would leave.
static void raise_from(void *cpu, uint32_t code, uint32_t flags, uint32_t count, const uint32_t *arguments, uint32_t back,
                       uint32_t after) {
    uint32_t context = (after - CONTEXT - RECORD - 16) & ~15u, record = context + CONTEXT;
    memset(H(context), 0, CONTEXT + RECORD);
    context_of(cpu, context, back, after);
    R(record) = code, R(record + 4) = flags & 1, R(record + 12) = back, R(record + 16) = count;
    for (uint32_t i = 0; i < count; i++) R(record + 20 + 4 * i) = arguments[i];
    offer(cpu, chain(), record, context, context);
}

void x_RaiseException(void *cpu, uint32_t code, uint32_t flags, uint32_t count, uint32_t arguments) {
    uint32_t esp = ESP(cpu);
    count = !arguments ? 0 : count > 15 ? 15 : count;
    raise_from(cpu, code, flags, count, arguments ? H(arguments) : NULL, R(esp), esp + 20);
}

// Have the handlers of the frames inside `target` clean up, and unlink them.
static void unwind(void *cpu, uint32_t target, uint32_t record) {
    // What the call below writes must not fall on a record of the caller's.
    uint32_t esp = ESP(cpu), own = 0;
    if (!record) {
        own = (esp - 128) & ~15u;
        memset(H(own), 0, RECORD);
        R(own) = 0xc0000027;     // STATUS_UNWIND
        ESP(cpu) = own - 16;
        record = own;
    }
    R(record + 4) |= UNWINDING | (target ? 0 : EXIT_UNWIND);
    for (uint32_t frame; (frame = chain()) != target && frame != END && frame;) {
        call(cpu, R(frame + 4), 0, 0, record, frame, 0, 0);
        set_chain(R(frame));
    }
    R(record + 4) &= ~(UNWINDING | EXIT_UNWIND);
    ESP(cpu) = esp;
}

void x_RtlUnwind(void *cpu, uint32_t target, uint32_t to, uint32_t record, uint32_t value) {
    unwind(cpu, target, record);
    EAX(cpu) = value;
}

// Return `value` from a handler, which is called like any function.
static void done(void *cpu, uint32_t value) {
    EAX(cpu) = value;
    EIP(cpu) = R(ESP(cpu));
    ESP(cpu) += 4;
}

// ---- __try ---------------------------------------------------------------------

// Run the `__finally` blocks from the current level out to `until`.
static void leave(void *cpu, uint32_t frame, uint32_t entries, uint32_t until, uint32_t none) {
    for (uint32_t level; (level = R(frame + 12)) != until && level != none;) {
        uint32_t entry = entries + 12 * level, filter = R(entry + 4);
        R(frame + 12) = R(entry);
        if (!filter) call(cpu, R(entry + 8), frame + 16, 0, 0, 0, 0, 0);
    }
}

static void except(void *cpu, uint32_t record, uint32_t frame, uint32_t context, uint32_t entries, uint32_t none) {
    if (R(record + 4) & (UNWINDING | EXIT_UNWIND)) {
        leave(cpu, frame, entries, none, none);
        done(cpu, 1);
        return;
    }
    // What `GetExceptionInformation` gives, where the filters look for it.
    uint32_t esp = ESP(cpu), pointers = esp - 16;
    R(pointers) = record, R(pointers + 4) = context;
    R(frame - 4) = pointers;
    ESP(cpu) = pointers - 16;
    for (uint32_t level = R(frame + 12); level != none; level = R(entries + 12 * level)) {
        uint32_t entry = entries + 12 * level, filter = R(entry + 4);
        if (!filter) continue;
        int wants = (int)call(cpu, filter, frame + 16, 0, 0, 0, 0, 0);
        if (wants < 0) {
            ESP(cpu) = esp;
            done(cpu, 0);
            return;
        }
        if (!wants) continue;
        unwind(cpu, frame, record);
        leave(cpu, frame, entries, level, none);
        R(frame + 12) = R(entry);
        set_chain(frame);
        EBP(cpu) = frame + 16;
        ESP(cpu) = R(frame - 8);
        EIP(cpu) = R(entry + 8);
        return;
    }
    ESP(cpu) = esp;
    done(cpu, 1);
}

void x__except_handler3(void *cpu, uint32_t record, uint32_t frame, uint32_t context, uint32_t dispatcher) {
    except(cpu, record, frame, context, R(frame + 8), END);
}

// The same with the address of the table hidden, and a header before it.
void x__except_handler4_common(void *cpu, uint32_t cookie, uint32_t check, uint32_t record, uint32_t frame, uint32_t context,
                               uint32_t dispatcher) {
    except(cpu, record, frame, context, (R(frame + 8) ^ R(cookie)) + 16, 0xfffffffeu);
}

// ---- C++ ----------------------------------------------------------------------

// What the innermost `catch` block that runs has caught, for `throw;`.
static _Thread_local struct { uint32_t object, info; } caught;

void x__CxxThrowException(void *cpu, uint32_t object, uint32_t info) {
    if (!object && !info) object = caught.object, info = caught.info;
    uint32_t arguments[] = {MAGIC, object, info}, esp = ESP(cpu);
    raise_from(cpu, CPLUSPLUS, 1, 3, arguments, R(esp), esp + 12);
}

// Destroy an exception that no `catch` block holds any more.
static void destroy(void *cpu, uint32_t object, uint32_t info) {
    if (object && info && R(info + 4)) call(cpu, R(info + 4), 0, object, 0, 0, 0, 0);
}

// Destroy the objects of a function, from the state it is in down to `until`.
static void destroy_to(void *cpu, uint32_t frame, uint32_t function, int until) {
    uint32_t states = R(function + 4), map = R(function + 8);
    for (int state; (state = (int)R(frame + 8)) > until && state >= 0 && (uint32_t)state < states;) {
        R(frame + 8) = R(map + 8 * state);
        uint32_t action = R(map + 8 * state + 4);
        if (action) call(cpu, action, frame + 12, 0, 0, 0, 0, 0);
    }
}

// The object as the base class that a `catch` names.
static uint32_t as_base(uint32_t object, uint32_t type) {
    int member = (int)R(type + 8), table = (int)R(type + 12), virtual_ = (int)R(type + 16);
    uint32_t p = object + member;
    if (table >= 0) p += table + R(R(object + table) + virtual_);
    return p;
}

// Which of the types that were thrown the handler at `handler` takes: its
// entry, 1 for `catch (...)`, 0 for none.
static uint32_t takes(uint32_t handler, uint32_t info) {
    uint32_t qualifiers = R(handler), wanted = R(handler + 4);
    if (!wanted || !*(char *)H(wanted + 8)) return 1;
    uint32_t types = R(info + 12);
    for (uint32_t i = 0; i < R(types); i++) {
        uint32_t type = R(types + 4 + 4 * i), described = R(type + 4);
        if (strcmp(H(described + 8), H(wanted + 8))) continue;
        // `const` and `volatile` may be added, not taken away.
        if (R(info) & ~qualifiers & 3) continue;
        return type;
    }
    return 0;
}

// Give the `catch` block its parameter.
static void give(void *cpu, uint32_t frame, uint32_t handler, uint32_t type, uint32_t object) {
    int at = (int)R(handler + 8);
    if (type == 1 || !at) return;
    uint32_t to = frame + 12 + at;
    if (R(handler) & 8) {                       // a reference
        R(to) = as_base(object, type);
    } else if (R(type) & 1) {                   // a number or a pointer
        uint32_t size = R(type + 20);
        memcpy(H(to), H(object), size);
        if (size == 4 && R(to)) R(to) = as_base(R(to), type);
    } else if (R(type + 24)) {                  // a copy constructor
        call(cpu, R(type + 24), 0, to, as_base(object, type), 1, 0, 0);
    } else {
        memcpy(H(to), H(as_base(object, type)), R(type + 20));
    }
}

// Look through the `try` blocks of a function for one that takes what was
// raised. With `guard`, only those inside the `catch` block it stands for.
static int search(void *cpu, uint32_t record, uint32_t frame, uint32_t function, uint32_t guard) {
    if (R(record) != CPLUSPLUS || R(record + 16) < 3 || (R(record + 20) & ~3u) != MAGIC) return 0;
    uint32_t object = R(record + 24), info = R(record + 28);
    if (!info) return 0;
    int state = (int)R(frame + 8);
    uint32_t tries = R(function + 12), blocks = R(function + 16);
    for (uint32_t n = 0; n < tries; n++) {
        uint32_t block = blocks + 20 * n;
        int low = R(block), high = R(block + 4);
        if (state < low || state > high) continue;
        if (guard && low <= (int)R(guard + 20)) continue;
        for (uint32_t i = 0; i < R(block + 12); i++) {
            uint32_t handler = R(block + 16) + 16 * i, type = takes(handler, info);
            if (!type) continue;
            // Below all this, what was thrown stays where it is.
            uint32_t was = ESP(cpu), reg = (was - 512) & ~15u;
            ESP(cpu) = reg - 64;
            give(cpu, frame, handler, type, object);
            unwind(cpu, guard ? guard : frame, record);
            ESP(cpu) = reg - 64;
            destroy_to(cpu, frame, function, low);
            R(frame + 8) = high + 1;
            // While the block runs, a record of its own guards it: the next
            // one, its handler, then what it was entered with.
            set_chain(guard ? guard : frame);
            uint32_t words[] = {bl_named("binlift_eh_caught"), chain(), bl_named("binlift_eh_catching"), frame, function,
                                (uint32_t)high, object, info, caught.object, caught.info, R(frame - 4)};
            memcpy(H(reg - 4), words, sizeof words);
            set_chain(reg);
            caught.object = object, caught.info = info;
            EBP(cpu) = frame + 12;
            ESP(cpu) = reg - 4;
            EIP(cpu) = R(handler + 12);
            return 1;
        }
    }
    return 0;
}

// The guard of a `catch` block: the frame of its function, what describes it,
// the last state of the `try`, what was caught, what was caught before, and the
// function's stack pointer.
void x_binlift_eh_catching(void *cpu, uint32_t record, uint32_t guard, uint32_t context, uint32_t dispatcher) {
    uint32_t object = R(guard + 20), info = R(guard + 24);
    if (R(record + 4) & (UNWINDING | EXIT_UNWIND)) {
        // Left by an exception: unless it is the same one thrown again, this is
        // the end of the one that was caught.
        if (R(record) != CPLUSPLUS || R(record + 24) != object) destroy(cpu, object, info);
        caught.object = R(guard + 28), caught.info = R(guard + 32);
        done(cpu, 1);
        return;
    }
    uint32_t frame = R(guard + 8), function = R(guard + 12);
    // `search` looks past the states of the `try` that was left.
    uint32_t view = guard - 8;
    R(view + 20) = R(guard + 16);
    if (!search(cpu, record, frame, function, view)) done(cpu, 1);
}

// The `catch` block has returned where its function goes on.
void x_binlift_eh_caught(void *cpu) {
    uint32_t guard = ESP(cpu), to = EAX(cpu);
    set_chain(R(guard));
    uint32_t frame = R(guard + 8), object = R(guard + 20), info = R(guard + 24);
    ESP(cpu) = guard - 64;
    destroy(cpu, object, info);
    caught.object = R(guard + 28), caught.info = R(guard + 32);
    EBP(cpu) = frame + 12;
    ESP(cpu) = R(guard + 36);
    EIP(cpu) = to;
}

// The stub that a function registers puts what describes it in EAX.
void x___CxxFrameHandler(void *cpu, uint32_t record, uint32_t frame, uint32_t context, uint32_t dispatcher) {
    uint32_t function = EAX(cpu);
    if (R(record + 4) & (UNWINDING | EXIT_UNWIND)) {
        destroy_to(cpu, frame, function, -1);
        done(cpu, 1);
    } else if (!search(cpu, record, frame, function, 0)) {
        done(cpu, 1);
    }
}
void x___CxxFrameHandler2(void *cpu, uint32_t record, uint32_t frame, uint32_t context, uint32_t dispatcher) {
    x___CxxFrameHandler(cpu, record, frame, context, dispatcher);
}
void x___CxxFrameHandler3(void *cpu, uint32_t record, uint32_t frame, uint32_t context, uint32_t dispatcher) {
    x___CxxFrameHandler(cpu, record, frame, context, dispatcher);
}
