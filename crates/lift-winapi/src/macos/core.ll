; What every Windows program needs on macOS: its image in memory, a CPU state
; and a stack per thread, computed calls, and conversions of text and paths.
;
; One thread at a time runs lifted code: it holds @bl.lock. That makes LOCK
; prefixes and the memory model of x86 hold without further effort. The lock is
; passed on by blrt_tick and while a call blocks.

%program = type { i32, i32, i64, ptr, i64, ptr }

@bl_program = external constant %program
@bl.apis = external constant [0 x { ptr, ptr }]
@bl.api_count = external constant i64
@bl.imports = external constant [0 x { i64, ptr }]
@bl.import_count = external constant i64
@bl.code = external constant [0 x [2 x i64]]
@bl.code_count = external constant i64
@bl.image = external constant { i64, i64, i64 }
@bl.loader = external global i8

; PTHREAD_MUTEX_INITIALIZER and PTHREAD_COND_INITIALIZER.
@bl.libs = external constant [0 x { ptr, ptr, i64, i64, i64 }]
@bl.lib_count = external constant i64
@bl.exports = external constant [0 x { i64, ptr, i64, i64 }]
@bl.export_count = external constant i64
; The function tables of the libraries, which each gives when it is loaded.
@bl.modules = global [128 x ptr] zeroinitializer
@bl.module_count = global i64 0
@m.library = private constant [26 x i8] c"binlift: cannot load: %s\0A\00"
@m.path = private constant [11 x i8] c"%s.libs/%s\00"

declare i32 @_NSGetExecutablePath(ptr, ptr)
declare i32 @snprintf(ptr, i64, ptr, ...)
declare ptr @dlopen(ptr, i32)
declare ptr @dlerror()
declare i32 @strcmp(ptr, ptr)
declare i32 @strcasecmp(ptr, ptr)
declare i32 @strncasecmp(ptr, ptr, i64)
declare ptr @strrchr(ptr, i32)
declare ptr @strchr(ptr, i32)

@bl.lock = global { i64, [56 x i8] } { i64 850045863, [56 x i8] zeroinitializer }
; Signalled whenever something that a thread may wait for changes.
@bl.changed = global { i64, [40 x i8] } { i64 1018212795, [40 x i8] zeroinitializer }
@bl.threads = global i32 1
@bl.next_id = global i32 4
@bl.argc = global i32 0
@bl.argv = global ptr null
; Its address is what callbacks return to.
@bl.return = constant i64 0
; The thread's Windows thread block.
@bl.teb = thread_local global ptr null
; The thread's CPU state.
@bl.cpu = thread_local global ptr null

@no_room = private constant [69 x i8] c"binlift: the address %#llx, which the program needs, is in use (%p)\0A\00"
@nowhere = private constant [56 x i8] c"binlift: the program jumped to %#llx, where nothing is\0A\00"
@trap = private constant [26 x i8] c"binlift: %s %#x at %#llx\0A\00"
@t.int = private constant [20 x i8] c"unhandled interrupt\00"
@t.fault = private constant [20 x i8] c"unhandled CPU fault\00"
@t.undefined = private constant [22 x i8] c"undefined instruction\00"
@t.halt = private constant [4 x i8] c"HLT\00"
@t.syscall = private constant [19 x i8] c"direct system call\00"
@t.vmx = private constant [27 x i8] c"virtualization instruction\00"
@t.port = private constant [12 x i8] c"port access\00"
@m.missed = private constant [46 x i8] c"binlift: the lifter missed the code at %#llx\0A\00"
@m.unmapped = private constant [68 x i8] c"binlift: the program called %s, which is not mapped to this system\0A\00"

declare i32 @dprintf(i32, ptr, ...)
declare void @exit(i32) noreturn
declare void @_exit(i32) noreturn
declare i32 @fflush(ptr)
declare ptr @malloc(i64)
declare ptr @calloc(i64, i64)
declare void @free(ptr)
declare ptr @mmap(ptr, i64, i32, i32, i32, i64)
declare i32 @munmap(ptr, i64)
declare ptr @__error()
declare i64 @strlen(ptr)
declare ptr @strdup(ptr)
declare i32 @pthread_mutex_lock(ptr)
declare i32 @pthread_mutex_unlock(ptr)
declare i32 @sched_yield()
declare void @llvm.memcpy.p0.p0.i64(ptr, ptr, i64, i1)
declare ptr @x86_state_new(i8)
declare void @x86_state_free(ptr)

; ---- The end ---------------------------------------------------------------

define void @bl.die() noreturn {
  %f = call i32 @fflush(ptr null)
  call void @_exit(i32 70)
  unreachable
}

define internal void @trapped(ptr %cpu, ptr %what, i32 %n) noreturn {
  %rip.p = getelementptr i8, ptr %cpu, i64 ${rip}
  %rip = load i64, ptr %rip.p
  %p = call i32 (i32, ptr, ...) @dprintf(i32 2, ptr @trap, ptr %what, i32 %n, i64 %rip)
  call void @bl.die()
  unreachable
}

define void @x86_int(ptr %cpu, i32 %n) {
  call void @trapped(ptr %cpu, ptr @t.int, i32 %n)
  unreachable
}
define void @x86_fault(ptr %cpu, i32 %n) {
  call void @trapped(ptr %cpu, ptr @t.fault, i32 %n)
  unreachable
}
define void @x86_undefined(ptr %cpu, i32 %n) {
  call void @trapped(ptr %cpu, ptr @t.undefined, i32 %n)
  unreachable
}
define void @x86_halt(ptr %cpu, i32 %n) {
  call void @trapped(ptr %cpu, ptr @t.halt, i32 %n)
  unreachable
}
define void @x86_syscall(ptr %cpu, i32 %n) {
  call void @trapped(ptr %cpu, ptr @t.syscall, i32 %n)
  unreachable
}
define void @x86_vmx(ptr %cpu, i32 %n) {
  call void @trapped(ptr %cpu, ptr @t.vmx, i32 %n)
  unreachable
}
define i64 @x86_in(ptr %cpu, i32 %port, i32 %bytes) {
  call void @trapped(ptr %cpu, ptr @t.port, i32 %port)
  unreachable
}
define void @x86_out(ptr %cpu, i32 %port, i32 %bytes, i32 %value) {
  call void @trapped(ptr %cpu, ptr @t.port, i32 %port)
  unreachable
}

; ---- Threads ---------------------------------------------------------------

; Hold the lock, or let other threads have it while this one waits.
define void @bl.enter() {
  %r = call i32 @pthread_mutex_lock(ptr @bl.lock)
  ret void
}
define void @bl.leave() {
  %r = call i32 @pthread_mutex_unlock(ptr @bl.lock)
  ret void
}

; Lifted code calls this from time to time.
define void @blrt_tick(ptr %cpu) {
  %budget = getelementptr i8, ptr %cpu, i64 ${budget}
  store i32 200000, ptr %budget
  %threads = load i32, ptr @bl.threads
  %alone = icmp ule i32 %threads, 1
  br i1 %alone, label %done, label %share
share:
  call void @bl.leave()
  %y = call i32 @sched_yield()
  call void @bl.enter()
  br label %done
done:
  ret void
}

define i32 @bl.new_id() {
  %id = atomicrmw add ptr @bl.next_id, i32 4 seq_cst
  ret i32 %id
}

@bl.stack_size = constant i64 8388608

; The state of a new thread, with its stack, thread block and thread-local
; variables. To be called by the thread itself.
define ptr @bl.thread_start(i32 %id) {
  %cpu = call ptr @x86_state_new(i8 2)
  %size = load i64, ptr @bl.stack_size
  %stack = call ptr @mmap(ptr null, i64 %size, i32 3, i32 4098, i32 -1, i64 0)
  %base = ptrtoint ptr %stack to i64
  %top = add i64 %base, %size
  %rsp = sub i64 %top, 256
  %rsp.p = getelementptr i8, ptr %cpu, i64 ${rsp}
  store i64 %rsp, ptr %rsp.p
  %budget = getelementptr i8, ptr %cpu, i64 ${budget}
  store i32 200000, ptr %budget

  %teb = call ptr @calloc(i64 1, i64 16384)
  store ptr %teb, ptr @bl.teb
  %gs = getelementptr i8, ptr %cpu, i64 ${gs_base}
  store ptr %teb, ptr %gs
  %t.base = getelementptr i8, ptr %teb, i64 8
  store i64 %top, ptr %t.base
  %t.limit = getelementptr i8, ptr %teb, i64 16
  store i64 %base, ptr %t.limit
  %t.self = getelementptr i8, ptr %teb, i64 48
  store ptr %teb, ptr %t.self
  %t.pid = getelementptr i8, ptr %teb, i64 64
  store i64 4, ptr %t.pid
  %t.id = getelementptr i8, ptr %teb, i64 72
  %id.w = zext i32 %id to i64
  store i64 %id.w, ptr %t.id
  ; The process block is only good for the image's address and the modules.
  %peb = getelementptr i8, ptr %teb, i64 12288
  %t.peb = getelementptr i8, ptr %teb, i64 96
  store ptr %peb, ptr %t.peb
  %p.image = getelementptr i8, ptr %peb, i64 16
  %image = load i64, ptr @bl.image
  store i64 %image, ptr %p.image
  %p.loader = getelementptr i8, ptr %peb, i64 24
  store ptr @bl.loader, ptr %p.loader
  store ptr %cpu, ptr @bl.cpu

  %tls = load i64, ptr getelementptr ({ i64, i64, i64 }, ptr @bl.image, i64 0, i32 2)
  %none = icmp eq i64 %tls, 0
  br i1 %none, label %done, label %variables
variables:
  ; IMAGE_TLS_DIRECTORY64: start, end, index, callbacks, zeroes.
  %d = inttoptr i64 %tls to ptr
  %from = load i64, ptr %d
  %end.p = getelementptr i8, ptr %d, i64 8
  %end = load i64, ptr %end.p
  %index.p = getelementptr i8, ptr %d, i64 16
  %index = load ptr, ptr %index.p
  store i32 0, ptr %index
  %zeroes.p = getelementptr i8, ptr %d, i64 32
  %zeroes = load i32, ptr %zeroes.p
  %zeroes.w = zext i32 %zeroes to i64
  %length = sub i64 %end, %from
  %room = add i64 %length, %zeroes.w
  %room.s = add i64 %room, 16
  %block = call ptr @calloc(i64 1, i64 %room.s)
  %from.p = inttoptr i64 %from to ptr
  call void @llvm.memcpy.p0.p0.i64(ptr %block, ptr %from.p, i64 %length, i1 false)
  %array = getelementptr i8, ptr %teb, i64 14336
  store ptr %block, ptr %array
  %t.tls = getelementptr i8, ptr %teb, i64 88
  store ptr %array, ptr %t.tls
  br label %done
done:
  ret ptr %cpu
}

; Tell the program's TLS callbacks: 1 process start, 2 thread start, 3 its end.
define void @bl.tls_callbacks(ptr %cpu, i64 %reason) {
  %tls = load i64, ptr getelementptr ({ i64, i64, i64 }, ptr @bl.image, i64 0, i32 2)
  %none = icmp eq i64 %tls, 0
  br i1 %none, label %done, label %some
some:
  %list.i = add i64 %tls, 24
  %list.p = inttoptr i64 %list.i to ptr
  %list = load ptr, ptr %list.p
  %empty = icmp eq ptr %list, null
  br i1 %empty, label %done, label %loop
loop:
  %n = phi i64 [ 0, %some ], [ %n.next, %call ]
  %f.p = getelementptr i64, ptr %list, i64 %n
  %f = load i64, ptr %f.p
  %last = icmp eq i64 %f, 0
  br i1 %last, label %done, label %call
call:
  %image = load i64, ptr @bl.image
  %r = call i64 @bl.callback(ptr %cpu, i64 %f, i64 %image, i64 %reason, i64 0, i64 0)
  %n.next = add i64 %n, 1
  br label %loop
done:
  ret void
}

define void @bl.thread_end(ptr %cpu) {
  call void @bl.tls_callbacks(ptr %cpu, i64 3)
  %teb = load ptr, ptr @bl.teb
  %limit.p = getelementptr i8, ptr %teb, i64 16
  %stack = load ptr, ptr %limit.p
  %size = load i64, ptr @bl.stack_size
  %u = call i32 @munmap(ptr %stack, i64 %size)
  %variables.p = getelementptr i8, ptr %teb, i64 14336
  %variables = load ptr, ptr %variables.p
  call void @free(ptr %variables)
  call void @free(ptr %teb)
  call void @x86_state_free(ptr %cpu)
  ret void
}

; ---- Running ---------------------------------------------------------------

; Run from the program counter until it is `until`, which has the mode in its
; top bits. The dispatcher of the lifted code calls this for computed calls.
define void @blrt_call_indirect(ptr %cpu, i64 %until) {
entry:
  %rip.p = getelementptr i8, ptr %cpu, i64 ${rip}
  %first = ptrtoint ptr @bl.apis to i64
  %apis = load i64, ptr @bl.api_count
  br label %loop
loop:
  %rip = load i64, ptr %rip.p
  ; Only 64-bit code runs here: mode 2 at bit 61.
  %key = or i64 %rip, 4611686018427387904
  %there = icmp eq i64 %key, %until
  br i1 %there, label %done, label %which
done:
  ret void
which:
  %offset = sub i64 %rip, %first
  %n = lshr i64 %offset, 4
  %api = icmp ult i64 %n, %apis
  br i1 %api, label %outside, label %search
outside:
  %f.p = getelementptr { ptr, ptr }, ptr @bl.apis, i64 %n
  %f = load ptr, ptr %f.p
  %unmapped = icmp eq ptr %f, null
  br i1 %unmapped, label %no_api, label %call_api
call_api:
  call void %f(ptr %cpu)
  br label %loop
no_api:
  %name.p = getelementptr { ptr, ptr }, ptr @bl.apis, i64 %n, i32 1
  %name = load ptr, ptr %name.p
  %p1 = call i32 (i32, ptr, ...) @dprintf(i32 2, ptr @m.unmapped, ptr %name)
  call void @bl.die()
  unreachable
search:
  %lifted = call ptr @bl.find(i64 %key)
  %none = icmp eq ptr %lifted, null
  br i1 %none, label %lost, label %run
run:
  call void %lifted(ptr %cpu)
  br label %loop
lost:
  %code = call i1 @is_code(i64 %rip)
  br i1 %code, label %report, label %maybe_thunk
  ; ATL writes a window procedure while it runs: load rcx, load rax, jump.
maybe_thunk:
  %at = inttoptr i64 %rip to ptr
  %first.op = load i16, ptr %at, align 1
  %is.first = icmp eq i16 %first.op, -18104
  br i1 %is.first, label %second, label %report
second:
  %at.10 = getelementptr i8, ptr %at, i64 10
  %second.op = load i16, ptr %at.10, align 1
  %is.second = icmp eq i16 %second.op, -18360
  br i1 %is.second, label %third, label %report
third:
  %at.20 = getelementptr i8, ptr %at, i64 20
  %third.op = load i16, ptr %at.20, align 1
  %is.third = icmp eq i16 %third.op, -7937
  br i1 %is.third, label %thunk, label %report
thunk:
  %first.value = getelementptr i8, ptr %at, i64 2
  %object = load i64, ptr %first.value, align 1
  %second.value = getelementptr i8, ptr %at, i64 12
  %to = load i64, ptr %second.value, align 1
  %rcx.p = getelementptr i8, ptr %cpu, i64 ${rcx}
  store i64 %object, ptr %rcx.p
  store i64 %to, ptr %rip.p
  br label %loop
report:
  %text = select i1 %code, ptr @m.missed, ptr @nowhere
  %p2 = call i32 (i32, ptr, ...) @dprintf(i32 2, ptr %text, i64 %rip)
  call void @bl.die()
  unreachable
}

; The lifted function at an address, of the program or of one of its libraries.
define internal ptr @bl.find(i64 %key) {
entry:
  %libraries = load i64, ptr @bl.module_count
  br label %module
module:
  %m = phi i64 [ -1, %entry ], [ %m.next, %next ]
  %own = icmp slt i64 %m, 0
  br i1 %own, label %program, label %library
library:
  %end = icmp eq i64 %m, %libraries
  br i1 %end, label %no, label %load
load:
  %slot = getelementptr ptr, ptr @bl.modules, i64 %m
  %loaded = load ptr, ptr %slot
  br label %program
program:
  %p = phi ptr [ @bl_program, %module ], [ %loaded, %load ]
  %table.p = getelementptr %program, ptr %p, i64 0, i32 3
  %table = load ptr, ptr %table.p
  %count.p = getelementptr %program, ptr %p, i64 0, i32 4
  %count = load i64, ptr %count.p
  br label %search
search:
  %low = phi i64 [ 0, %program ], [ %low.n, %step ]
  %high = phi i64 [ %count, %program ], [ %high.n, %step ]
  %empty = icmp uge i64 %low, %high
  br i1 %empty, label %next, label %look
look:
  %sum = add i64 %low, %high
  %mid = lshr i64 %sum, 1
  %row = getelementptr { i64, ptr }, ptr %table, i64 %mid
  %row.key = load i64, ptr %row
  %found = icmp eq i64 %row.key, %key
  br i1 %found, label %yes, label %step
step:
  %below = icmp ult i64 %row.key, %key
  %mid.1 = add i64 %mid, 1
  %low.n = select i1 %below, i64 %mid.1, i64 %low
  %high.n = select i1 %below, i64 %high, i64 %mid
  br label %search
next:
  %m.next = add i64 %m, 1
  br label %module
yes:
  %f.p = getelementptr { i64, ptr }, ptr %table, i64 %mid, i32 1
  %f = load ptr, ptr %f.p
  ret ptr %f
no:
  ret ptr null
}

define internal i1 @is_code(i64 %a) {
entry:
  %count = load i64, ptr @bl.code_count
  br label %loop
loop:
  %n = phi i64 [ 0, %entry ], [ %n.next, %next ]
  %end = icmp eq i64 %n, %count
  br i1 %end, label %no, label %look
look:
  %from.p = getelementptr [2 x i64], ptr @bl.code, i64 %n
  %to.p = getelementptr [2 x i64], ptr @bl.code, i64 %n, i64 1
  %from = load i64, ptr %from.p
  %to = load i64, ptr %to.p
  %after = icmp uge i64 %a, %from
  %before = icmp ult i64 %a, %to
  %in = and i1 %after, %before
  %n.next = add i64 %n, 1
  br i1 %in, label %yes, label %next
next:
  br label %loop
yes:
  ret i1 true
no:
  ret i1 false
}

; Call a function of the program with up to four arguments.
define i64 @bl.callback(ptr %cpu, i64 %f, i64 %a, i64 %b, i64 %c, i64 %d) {
  %rsp.p = getelementptr i8, ptr %cpu, i64 ${rsp}
  %rsp = load i64, ptr %rsp.p
  %depth.p = getelementptr i8, ptr %cpu, i64 ${depth}
  %depth = load i32, ptr %depth.p
  store i32 0, ptr %depth.p
  ; The return address below 32 bytes for the callee, on a multiple of 16.
  %aligned = and i64 %rsp, -16
  %new = sub i64 %aligned, 40
  store i64 %new, ptr %rsp.p
  %new.p = inttoptr i64 %new to ptr
  store ptr @bl.return, ptr %new.p
  %rcx.p = getelementptr i8, ptr %cpu, i64 ${rcx}
  store i64 %a, ptr %rcx.p
  %rdx.p = getelementptr i8, ptr %cpu, i64 ${rdx}
  store i64 %b, ptr %rdx.p
  %r8.p = getelementptr i8, ptr %cpu, i64 ${r8}
  store i64 %c, ptr %r8.p
  %r9.p = getelementptr i8, ptr %cpu, i64 ${r9}
  store i64 %d, ptr %r9.p
  %rip.p = getelementptr i8, ptr %cpu, i64 ${rip}
  store i64 %f, ptr %rip.p
  %return = ptrtoint ptr @bl.return to i64
  %until = or i64 %return, 4611686018427387904
  call void @blrt_call_indirect(ptr %cpu, i64 %until)
  store i64 %rsp, ptr %rsp.p
  store i32 %depth, ptr %depth.p
  %rax.p = getelementptr i8, ptr %cpu, i64 ${rax}
  %r = load i64, ptr %rax.p
  ret i64 %r
}

; ---- Libraries -------------------------------------------------------------

; The constructor of a library calls this with what it holds.
define void @blrt_register(ptr %program) {
  %n = load i64, ptr @bl.module_count
  %slot = getelementptr ptr, ptr @bl.modules, i64 %n
  store ptr %program, ptr %slot
  %more = add i64 %n, 1
  store i64 %more, ptr @bl.module_count
  ret void
}

; Memory for an image, where it was linked for.
define internal void @bl.map(i64 %base, i64 %size) {
  %base.p = inttoptr i64 %base to ptr
  %got = call ptr @mmap(ptr %base.p, i64 %size, i32 3, i32 4098, i32 -1, i64 0)
  %placed = icmp eq ptr %got, %base.p
  br i1 %placed, label %done, label %taken
taken:
  %p = call i32 (i32, ptr, ...) @dprintf(i32 2, ptr @no_room, i64 %base, ptr %got)
  call void @bl.die()
  unreachable
done:
  ret void
}

; Copy into it the pieces that data.c embeds: address, length, bytes.
define internal void @bl.fill(ptr %program) {
entry:
  %data.p = getelementptr %program, ptr %program, i64 0, i32 5
  %data = load ptr, ptr %data.p
  %pieces = load i64, ptr %data
  %rows.p = getelementptr { i64, ptr }, ptr %data, i64 0, i32 1
  %rows = load ptr, ptr %rows.p
  br label %piece
piece:
  %n = phi i64 [ 0, %entry ], [ %n.next, %copy ]
  %filled = icmp eq i64 %n, %pieces
  br i1 %filled, label %done, label %copy
copy:
  %row = getelementptr { i64, i64, ptr }, ptr %rows, i64 %n
  %to = load ptr, ptr %row
  %length.p = getelementptr { i64, i64, ptr }, ptr %row, i64 0, i32 1
  %length = load i64, ptr %length.p
  %bytes.p = getelementptr { i64, i64, ptr }, ptr %row, i64 0, i32 2
  %bytes = load ptr, ptr %bytes.p
  call void @llvm.memcpy.p0.p0.i64(ptr %to, ptr %bytes, i64 %length, i1 false)
  %n.next = add i64 %n, 1
  br label %piece
done:
  ret void
}

; Load the libraries from the folder beside this program, which is named after
; it with `.libs`.
define internal void @bl.load_libraries() {
entry:
  %self = alloca [4096 x i8]
  %room = alloca i32
  %path = alloca [4608 x i8]
  store i32 4096, ptr %room
  %g = call i32 @_NSGetExecutablePath(ptr %self, ptr %room)
  %count = load i64, ptr @bl.lib_count
  br label %loop
loop:
  %n = phi i64 [ 0, %entry ], [ %n.next, %loaded ]
  %end = icmp eq i64 %n, %count
  br i1 %end, label %done, label %load
load:
  %row = getelementptr { ptr, ptr, i64, i64, i64 }, ptr @bl.libs, i64 %n
  %file.p = getelementptr { ptr, ptr, i64, i64, i64 }, ptr %row, i64 0, i32 1
  %file = load ptr, ptr %file.p
  %w = call i32 (ptr, i64, ptr, ...) @snprintf(ptr %path, i64 4608, ptr @m.path, ptr %self, ptr %file)
  %base.p = getelementptr { ptr, ptr, i64, i64, i64 }, ptr %row, i64 0, i32 2
  %base = load i64, ptr %base.p
  %size.p = getelementptr { ptr, ptr, i64, i64, i64 }, ptr %row, i64 0, i32 3
  %size = load i64, ptr %size.p
  call void @bl.map(i64 %base, i64 %size)
  ; RTLD_NOW: a function that is not there is better found out now.
  %h = call ptr @dlopen(ptr %path, i32 2)
  %failed = icmp eq ptr %h, null
  br i1 %failed, label %cannot, label %loaded
cannot:
  %why = call ptr @dlerror()
  %p = call i32 (i32, ptr, ...) @dprintf(i32 2, ptr @m.library, ptr %why)
  call void @bl.die()
  unreachable
loaded:
  %slot = getelementptr ptr, ptr @bl.modules, i64 %n
  %program = load ptr, ptr %slot
  call void @bl.fill(ptr %program)
  %n.next = add i64 %n, 1
  br label %loop
done:
  ret void
}

; Call each library's `DllMain` for the start of the process.
define internal void @bl.start_libraries(ptr %cpu) {
entry:
  %count = load i64, ptr @bl.lib_count
  br label %loop
loop:
  %n = phi i64 [ 0, %entry ], [ %n.next, %next ]
  %end = icmp eq i64 %n, %count
  br i1 %end, label %done, label %look
look:
  %row = getelementptr { ptr, ptr, i64, i64, i64 }, ptr @bl.libs, i64 %n
  %entry.p = getelementptr { ptr, ptr, i64, i64, i64 }, ptr %row, i64 0, i32 4
  %main = load i64, ptr %entry.p
  %none = icmp eq i64 %main, 0
  br i1 %none, label %next, label %call
call:
  %base.p = getelementptr { ptr, ptr, i64, i64, i64 }, ptr %row, i64 0, i32 2
  %base = load i64, ptr %base.p
  %r = call i64 @bl.callback(ptr %cpu, i64 %main, i64 %base, i64 1, i64 0, i64 0)
  br label %next
next:
  %n.next = add i64 %n, 1
  br label %loop
done:
  ret void
}

; The base of the library of that name or path, with or without `.dll`, or 0.
define i64 @bl.find_library(ptr %name) {
entry:
  %back = call ptr @strrchr(ptr %name, i32 92)
  %no.back = icmp eq ptr %back, null
  %after.back = getelementptr i8, ptr %back, i64 1
  %a = select i1 %no.back, ptr %name, ptr %after.back
  %slash = call ptr @strrchr(ptr %a, i32 47)
  %no.slash = icmp eq ptr %slash, null
  %after.slash = getelementptr i8, ptr %slash, i64 1
  %file = select i1 %no.slash, ptr %a, ptr %after.slash
  %dot = call ptr @strchr(ptr %file, i32 46)
  %bare = icmp eq ptr %dot, null
  %length = call i64 @strlen(ptr %file)
  %count = load i64, ptr @bl.lib_count
  br label %loop
loop:
  %n = phi i64 [ 0, %entry ], [ %n.next, %next ]
  %end = icmp eq i64 %n, %count
  br i1 %end, label %no, label %look
look:
  %row = getelementptr { ptr, ptr, i64, i64, i64 }, ptr @bl.libs, i64 %n
  %full = load ptr, ptr %row
  %c = call i32 @strcasecmp(ptr %file, ptr %full)
  %same = icmp eq i32 %c, 0
  br i1 %same, label %yes, label %start
start:
  br i1 %bare, label %prefix, label %next
prefix:
  %s = call i32 @strncasecmp(ptr %file, ptr %full, i64 %length)
  %starts = icmp eq i32 %s, 0
  br i1 %starts, label %rest, label %next
rest:
  %at = getelementptr i8, ptr %full, i64 %length
  %following = load i8, ptr %at
  %ends = icmp eq i8 %following, 46
  br i1 %ends, label %yes, label %next
next:
  %n.next = add i64 %n, 1
  br label %loop
yes:
  %base.p = getelementptr { ptr, ptr, i64, i64, i64 }, ptr %row, i64 0, i32 2
  %base = load i64, ptr %base.p
  ret i64 %base
no:
  ret i64 0
}

; The address of what a library exports, by name or by ordinal, or 0.
define i64 @bl.find_export(i64 %module, ptr %name) {
entry:
  %v = ptrtoint ptr %name to i64
  %by.ordinal = icmp ult i64 %v, 65536
  %count = load i64, ptr @bl.export_count
  br label %loop
loop:
  %n = phi i64 [ 0, %entry ], [ %n.next, %next ]
  %end = icmp eq i64 %n, %count
  br i1 %end, label %no, label %look
look:
  %row = getelementptr { i64, ptr, i64, i64 }, ptr @bl.exports, i64 %n
  %base = load i64, ptr %row
  %ours = icmp eq i64 %base, %module
  br i1 %ours, label %which, label %next
which:
  br i1 %by.ordinal, label %ordinal, label %named
ordinal:
  %o.p = getelementptr { i64, ptr, i64, i64 }, ptr %row, i64 0, i32 2
  %o = load i64, ptr %o.p
  %same.o = icmp eq i64 %o, %v
  br i1 %same.o, label %yes, label %next
named:
  %s.p = getelementptr { i64, ptr, i64, i64 }, ptr %row, i64 0, i32 1
  %s = load ptr, ptr %s.p
  %unnamed = icmp eq ptr %s, null
  br i1 %unnamed, label %next, label %compare
compare:
  %c = call i32 @strcmp(ptr %s, ptr %name)
  %same.s = icmp eq i32 %c, 0
  br i1 %same.s, label %yes, label %next
next:
  %n.next = add i64 %n, 1
  br label %loop
yes:
  %at.p = getelementptr { i64, ptr, i64, i64 }, ptr %row, i64 0, i32 3
  %at = load i64, ptr %at.p
  ret i64 %at
no:
  ret i64 0
}

; `main` calls this with the program.
define i32 @blrt_main(ptr %program, i32 %argc, ptr %argv) {
entry:
  store i32 %argc, ptr @bl.argc
  store ptr %argv, ptr @bl.argv
  ; Programs that read their command line take a slash in their own name for
  ; the start of an option.
  %self = load ptr, ptr %argv
  %self.w = call ptr @bl.windows_path(ptr %self)
  store ptr %self.w, ptr %argv
  call void @bl.enter()
  %base = load i64, ptr @bl.image
  %size = load i64, ptr getelementptr ({ i64, i64, i64 }, ptr @bl.image, i64 0, i32 1)
  call void @bl.map(i64 %base, i64 %size)
  call void @bl.fill(ptr %program)
  call void @bl.load_libraries()
  br label %bind

bind:
  %imports = load i64, ptr @bl.import_count
  br label %import
import:
  %i = phi i64 [ 0, %bind ], [ %i.next, %fix ]
  %bound = icmp eq i64 %i, %imports
  br i1 %bound, label %start, label %fix
fix:
  %slot.p = getelementptr { i64, ptr }, ptr @bl.imports, i64 %i
  %slot = load ptr, ptr %slot.p
  %value.p = getelementptr { i64, ptr }, ptr @bl.imports, i64 %i, i32 1
  %value = load ptr, ptr %value.p
  store ptr %value, ptr %slot, align 1
  %i.next = add i64 %i, 1
  br label %import

start:
  %id = call i32 @bl.new_id()
  %cpu = call ptr @bl.thread_start(i32 %id)
  call void @bl.start_libraries(ptr %cpu)
  call void @bl.tls_callbacks(ptr %cpu, i64 1)
  %entry.p = getelementptr %program, ptr %program, i64 0, i32 2
  %entry.key = load i64, ptr %entry.p
  %main = and i64 %entry.key, 2305843009213693951
  %r = call i64 @bl.callback(ptr %cpu, i64 %main, i64 0, i64 0, i64 0, i64 0)
  %status = trunc i64 %r to i32
  call void @exit(i32 %status)
  unreachable
}

; ---- Errors ----------------------------------------------------------------

; Set what GetLastError returns.
define void @bl.error(i32 %code) {
  %teb = load ptr, ptr @bl.teb
  %p = getelementptr i8, ptr %teb, i64 104
  store i32 %code, ptr %p
  ret void
}

; Set it from `errno`.
define void @bl.fail() {
  %errno.p = call ptr @__error()
  %errno = load i32, ptr %errno.p
  switch i32 %errno, label %other [
    i32 1, label %access
    i32 2, label %not_found
    i32 9, label %handle
    i32 12, label %memory
    i32 13, label %access
    i32 17, label %exists
    i32 18, label %device
    i32 20, label %path
    i32 21, label %access
    i32 22, label %invalid
    i32 24, label %too_many
    i32 28, label %full
    i32 32, label %pipe
    i32 63, label %long
    i32 66, label %not_empty
  ]
access:
  br label %set
not_found:
  br label %set
handle:
  br label %set
memory:
  br label %set
exists:
  br label %set
device:
  br label %set
path:
  br label %set
invalid:
  br label %set
too_many:
  br label %set
full:
  br label %set
pipe:
  br label %set
long:
  br label %set
not_empty:
  br label %set
other:
  br label %set
set:
  %code = phi i32 [ 5, %access ], [ 2, %not_found ], [ 6, %handle ], [ 8, %memory ], [ 183, %exists ], [ 17, %device ], [ 3, %path ], [ 87, %invalid ], [ 4, %too_many ], [ 112, %full ], [ 109, %pipe ], [ 206, %long ], [ 145, %not_empty ], [ 31, %other ]
  call void @bl.error(i32 %code)
  ret void
}

; A BOOL from a result that is zero for success.
define i32 @bl.result(i32 %r) {
  %ok = icmp eq i32 %r, 0
  br i1 %ok, label %yes, label %no
yes:
  ret i32 1
no:
  call void @bl.fail()
  ret i32 0
}

; ---- Text ------------------------------------------------------------------

define void @bl.free(ptr %p) {
  call void @free(ptr %p)
  ret void
}

define i64 @bl.wcslen(ptr %s) {
entry:
  br label %loop
loop:
  %n = phi i64 [ 0, %entry ], [ %n.next, %loop ]
  %p = getelementptr i16, ptr %s, i64 %n
  %c = load i16, ptr %p, align 1
  %n.next = add i64 %n, 1
  %end = icmp eq i16 %c, 0
  br i1 %end, label %done, label %loop
done:
  ret i64 %n
}

; Append a byte or a unit if there is room, and count it in any case.
define internal void @put8(ptr %to, i64 %room, ptr %used, i32 %v) alwaysinline {
  %n = load i64, ptr %used
  %n.next = add i64 %n, 1
  store i64 %n.next, ptr %used
  %fits = icmp ult i64 %n, %room
  br i1 %fits, label %write, label %done
write:
  %p = getelementptr i8, ptr %to, i64 %n
  %b = trunc i32 %v to i8
  store i8 %b, ptr %p
  br label %done
done:
  ret void
}
define internal void @put16(ptr %to, i64 %room, ptr %used, i32 %v) alwaysinline {
  %n = load i64, ptr %used
  %n.next = add i64 %n, 1
  store i64 %n.next, ptr %used
  %fits = icmp ult i64 %n, %room
  br i1 %fits, label %write, label %done
write:
  %p = getelementptr i16, ptr %to, i64 %n
  %b = trunc i32 %v to i16
  store i16 %b, ptr %p, align 1
  br label %done
done:
  ret void
}

; Convert `count` units of UTF-16. Returns the bytes needed; writes no more than
; `room`.
define i64 @bl.to_utf8(ptr %from, i64 %count, ptr %to, i64 %room) {
entry:
  %used = alloca i64
  store i64 0, ptr %used
  br label %loop
loop:
  %n = phi i64 [ 0, %entry ], [ %n.1, %encoded ]
  %end = icmp uge i64 %n, %count
  br i1 %end, label %done, label %unit
done:
  %total = load i64, ptr %used
  ret i64 %total
unit:
  %p = getelementptr i16, ptr %from, i64 %n
  %u.n = load i16, ptr %p, align 1
  %u = zext i16 %u.n to i32
  %n.after = add i64 %n, 1
  %kind = and i32 %u, 64512
  %is_high = icmp eq i32 %kind, 55296
  %more = icmp ult i64 %n.after, %count
  %try = and i1 %is_high, %more
  br i1 %try, label %pair, label %single
pair:
  %q = getelementptr i16, ptr %from, i64 %n.after
  %l.n = load i16, ptr %q, align 1
  %l = zext i16 %l.n to i32
  %l.kind = and i32 %l, 64512
  %is_low = icmp eq i32 %l.kind, 56320
  br i1 %is_low, label %both, label %single
both:
  %h.bits = and i32 %u, 1023
  %h.up = shl i32 %h.bits, 10
  %l.bits = and i32 %l, 1023
  %joined = or i32 %h.up, %l.bits
  %point = add i32 %joined, 65536
  %n.both = add i64 %n, 2
  br label %encode
single:
  ; Half a pair becomes the replacement character.
  %s.kind = and i32 %u, 63488
  %half = icmp eq i32 %s.kind, 55296
  %alone = select i1 %half, i32 65533, i32 %u
  br label %encode
encode:
  %c = phi i32 [ %point, %both ], [ %alone, %single ]
  %n.1 = phi i64 [ %n.both, %both ], [ %n.after, %single ]
  %c.6 = lshr i32 %c, 6
  %c.12 = lshr i32 %c, 12
  %c.18 = lshr i32 %c, 18
  %t0.b = and i32 %c, 63
  %t0 = or i32 %t0.b, 128
  %t1.b = and i32 %c.6, 63
  %t1 = or i32 %t1.b, 128
  %t2.b = and i32 %c.12, 63
  %t2 = or i32 %t2.b, 128
  %one = icmp ult i32 %c, 128
  br i1 %one, label %e1, label %not1
not1:
  %two = icmp ult i32 %c, 2048
  br i1 %two, label %e2, label %not2
not2:
  %three = icmp ult i32 %c, 65536
  br i1 %three, label %e3, label %e4
e1:
  call void @put8(ptr %to, i64 %room, ptr %used, i32 %c)
  br label %encoded
e2:
  %b2 = or i32 %c.6, 192
  call void @put8(ptr %to, i64 %room, ptr %used, i32 %b2)
  call void @put8(ptr %to, i64 %room, ptr %used, i32 %t0)
  br label %encoded
e3:
  %b3 = or i32 %c.12, 224
  call void @put8(ptr %to, i64 %room, ptr %used, i32 %b3)
  call void @put8(ptr %to, i64 %room, ptr %used, i32 %t1)
  call void @put8(ptr %to, i64 %room, ptr %used, i32 %t0)
  br label %encoded
e4:
  %b4 = or i32 %c.18, 240
  call void @put8(ptr %to, i64 %room, ptr %used, i32 %b4)
  call void @put8(ptr %to, i64 %room, ptr %used, i32 %t2)
  call void @put8(ptr %to, i64 %room, ptr %used, i32 %t1)
  call void @put8(ptr %to, i64 %room, ptr %used, i32 %t0)
  br label %encoded
encoded:
  br label %loop
}

; Convert `count` bytes of UTF-8. Returns the units needed.
define i64 @bl.to_utf16(ptr %from, i64 %count, ptr %to, i64 %room) {
entry:
  %used = alloca i64
  store i64 0, ptr %used
  br label %loop
loop:
  %n = phi i64 [ 0, %entry ], [ %n.1, %encoded ]
  %end = icmp uge i64 %n, %count
  br i1 %end, label %done, label %lead
done:
  %total = load i64, ptr %used
  ret i64 %total
lead:
  %p = getelementptr i8, ptr %from, i64 %n
  %b.n = load i8, ptr %p
  %b = zext i8 %b.n to i32
  %n.after = add i64 %n, 1
  %ascii = icmp ult i32 %b, 128
  br i1 %ascii, label %encode, label %long
long:
  ; How many bytes follow, and the bits that the first one has.
  %ge2 = icmp uge i32 %b, 194
  %ge3 = icmp uge i32 %b, 224
  %ge4 = icmp uge i32 %b, 240
  %gt = icmp ugt i32 %b, 244
  %f2 = select i1 %ge2, i64 1, i64 0
  %f3 = select i1 %ge3, i64 2, i64 %f2
  %f4 = select i1 %ge4, i64 3, i64 %f3
  %follow = select i1 %gt, i64 0, i64 %f4
  %m3 = select i1 %ge3, i32 15, i32 31
  %mask = select i1 %ge4, i32 7, i32 %m3
  %first = and i32 %b, %mask
  %none = icmp eq i64 %follow, 0
  br i1 %none, label %bad, label %tail
tail:
  %k = phi i64 [ 0, %long ], [ %k.1, %good ]
  %v = phi i32 [ %first, %long ], [ %v.1, %good ]
  %whole = icmp eq i64 %k, %follow
  br i1 %whole, label %joined, label %next
next:
  %at = add i64 %n.after, %k
  %inside = icmp ult i64 %at, %count
  br i1 %inside, label %read, label %bad
read:
  %q = getelementptr i8, ptr %from, i64 %at
  %t.n = load i8, ptr %q
  %t = zext i8 %t.n to i32
  %t.kind = and i32 %t, 192
  %is_tail = icmp eq i32 %t.kind, 128
  br i1 %is_tail, label %good, label %bad
good:
  %v.up = shl i32 %v, 6
  %t.bits = and i32 %t, 63
  %v.1 = or i32 %v.up, %t.bits
  %k.1 = add i64 %k, 1
  br label %tail
joined:
  %n.whole = add i64 %n.after, %follow
  br label %encode
bad:
  br label %encode
encode:
  %c = phi i32 [ %b, %lead ], [ %v, %joined ], [ 65533, %bad ]
  %n.1 = phi i64 [ %n.after, %lead ], [ %n.whole, %joined ], [ %n.after, %bad ]
  %small = icmp ult i32 %c, 65536
  br i1 %small, label %one, label %pair
one:
  call void @put16(ptr %to, i64 %room, ptr %used, i32 %c)
  br label %encoded
pair:
  %off = sub i32 %c, 65536
  %high.b = lshr i32 %off, 10
  %high = or i32 %high.b, 55296
  %low.b = and i32 %off, 1023
  %low = or i32 %low.b, 56320
  call void @put16(ptr %to, i64 %room, ptr %used, i32 %high)
  call void @put16(ptr %to, i64 %room, ptr %used, i32 %low)
  br label %encoded
encoded:
  br label %loop
}

; New copies of zero-terminated text. Null stays null.
define ptr @bl.narrow(ptr %w) {
  %null = icmp eq ptr %w, null
  br i1 %null, label %none, label %some
none:
  ret ptr null
some:
  %n = call i64 @bl.wcslen(ptr %w)
  %n.z = add i64 %n, 1
  %size = call i64 @bl.to_utf8(ptr %w, i64 %n.z, ptr null, i64 0)
  %to = call ptr @malloc(i64 %size)
  %r = call i64 @bl.to_utf8(ptr %w, i64 %n.z, ptr %to, i64 %size)
  ret ptr %to
}
define ptr @bl.widen(ptr %s) {
  %null = icmp eq ptr %s, null
  br i1 %null, label %none, label %some
none:
  ret ptr null
some:
  %n = call i64 @strlen(ptr %s)
  %n.z = add i64 %n, 1
  %units = call i64 @bl.to_utf16(ptr %s, i64 %n.z, ptr null, i64 0)
  %size = shl i64 %units, 1
  %to = call ptr @malloc(i64 %size)
  %r = call i64 @bl.to_utf16(ptr %s, i64 %n.z, ptr %to, i64 %units)
  ret ptr %to
}

; Give a string to a caller with room for `room` characters, the way most
; Windows functions do: the length without the end if it fits, else the room
; that it needs. %wide says which characters.
define i32 @bl.give(ptr %s, ptr %to, i32 %room, i1 %wide) {
  %n = call i64 @strlen(ptr %s)
  %n.z = add i64 %n, 1
  %units = call i64 @bl.to_utf16(ptr %s, i64 %n.z, ptr null, i64 0)
  %need = select i1 %wide, i64 %units, i64 %n.z
  %room.w = zext i32 %room to i64
  %fits = icmp ule i64 %need, %room.w
  %need.n = trunc i64 %need to i32
  br i1 %fits, label %write, label %small
small:
  call void @bl.error(i32 122)
  ret i32 %need.n
write:
  br i1 %wide, label %w, label %a
w:
  %r = call i64 @bl.to_utf16(ptr %s, i64 %n.z, ptr %to, i64 %units)
  br label %done
a:
  call void @llvm.memcpy.p0.p0.i64(ptr %to, ptr %s, i64 %n.z, i1 false)
  br label %done
done:
  %length = sub i32 %need.n, 1
  ret i32 %length
}

; ---- Paths -----------------------------------------------------------------
;
; Every drive is the whole file system: C:\Users\me is /Users/me, and the other
; way round.

@nul = private constant [4 x i8] c"NUL\00"
@conin = private constant [7 x i8] c"CONIN$\00"
@conout = private constant [8 x i8] c"CONOUT$\00"
@dev.null = private constant [10 x i8] c"/dev/null\00"
@dev.tty = private constant [9 x i8] c"/dev/tty\00"

define ptr @bl.path(ptr %s) {
  %null = icmp eq ptr %s, null
  br i1 %null, label %none, label %some
none:
  ret ptr null
some:
  %c1 = call i32 @strcasecmp(ptr %s, ptr @nul)
  %is_nul = icmp eq i32 %c1, 0
  br i1 %is_nul, label %nothing, label %not_nul
nothing:
  %d1 = call ptr @strdup(ptr @dev.null)
  ret ptr %d1
not_nul:
  %c2 = call i32 @strcasecmp(ptr %s, ptr @conin)
  %c3 = call i32 @strcasecmp(ptr %s, ptr @conout)
  %is_in = icmp eq i32 %c2, 0
  %is_out = icmp eq i32 %c3, 0
  %is_console = or i1 %is_in, %is_out
  br i1 %is_console, label %console, label %file
console:
  %d2 = call ptr @strdup(ptr @dev.tty)
  ret ptr %d2
file:
  %to = call ptr @strdup(ptr %s)
  br label %slash
slash:
  %n = phi i64 [ 0, %file ], [ %n.next, %put ]
  %p = getelementptr i8, ptr %to, i64 %n
  %c = load i8, ptr %p
  %n.next = add i64 %n, 1
  %end = icmp eq i8 %c, 0
  br i1 %end, label %trim, label %put
put:
  %back = icmp eq i8 %c, 92
  %c.new = select i1 %back, i8 47, i8 %c
  store i8 %c.new, ptr %p
  br label %slash
trim:
  ; As Windows does, take no notice of spaces and dots at the end of a name.
  ; The names `.` and `..` stay.
  %m = phi i64 [ %n, %slash ], [ %m.less, %cut ]
  %tiny = icmp ule i64 %m, 1
  br i1 %tiny, label %prefix, label %last
last:
  %m.less = sub i64 %m, 1
  %last.p = getelementptr i8, ptr %to, i64 %m.less
  %last.c = load i8, ptr %last.p
  switch i8 %last.c, label %prefix [ i8 32, label %cut
                                     i8 46, label %dot ]
dot:
  %m.two = sub i64 %m, 2
  %prev.p = getelementptr i8, ptr %to, i64 %m.two
  %prev.c = load i8, ptr %prev.p
  switch i8 %prev.c, label %cut [ i8 46, label %prefix
                                  i8 47, label %prefix ]
cut:
  store i8 0, ptr %last.p
  br label %trim
prefix:
  ; `\\?\` and `\\.\` in front.
  %long = icmp uge i64 %m, 4
  br i1 %long, label %look, label %drive
look:
  %head = load i32, ptr %to, align 1
  %q = icmp eq i32 %head, 792669999
  %d = icmp eq i32 %head, 791555887
  %device = or i1 %q, %d
  br label %drive
drive:
  %skip = phi i1 [ false, %prefix ], [ %device, %look ]
  %skip.n = select i1 %skip, i64 4, i64 0
  %body = getelementptr i8, ptr %to, i64 %skip.n
  %letter = load i8, ptr %body
  %has = icmp ne i8 %letter, 0
  br i1 %has, label %colon, label %done
colon:
  %colon.p = getelementptr i8, ptr %body, i64 1
  %colon.c = load i8, ptr %colon.p
  %is_drive = icmp eq i8 %colon.c, 58
  %past = getelementptr i8, ptr %body, i64 2
  %start = select i1 %is_drive, ptr %past, ptr %body
  %r = call ptr @strdup(ptr %start)
  call void @free(ptr %to)
  ret ptr %r
done:
  %r.same = call ptr @strdup(ptr %body)
  call void @free(ptr %to)
  ret ptr %r.same
}

define ptr @bl.wpath(ptr %w) {
  %s = call ptr @bl.narrow(ptr %w)
  %p = call ptr @bl.path(ptr %s)
  call void @free(ptr %s)
  ret ptr %p
}

; A new string with the Windows form of an absolute path.
define ptr @bl.windows_path(ptr %path) {
entry:
  %n = call i64 @strlen(ptr %path)
  %size = add i64 %n, 3
  %to = call ptr @malloc(i64 %size)
  store i8 67, ptr %to
  %c.p = getelementptr i8, ptr %to, i64 1
  store i8 58, ptr %c.p
  %body = getelementptr i8, ptr %to, i64 2
  br label %loop
loop:
  %i = phi i64 [ 0, %entry ], [ %i.next, %loop ]
  %p = getelementptr i8, ptr %path, i64 %i
  %c = load i8, ptr %p
  %slash = icmp eq i8 %c, 47
  %c.new = select i1 %slash, i8 92, i8 %c
  %q = getelementptr i8, ptr %body, i64 %i
  store i8 %c.new, ptr %q
  %i.next = add i64 %i, 1
  %end = icmp eq i8 %c, 0
  br i1 %end, label %done, label %loop
done:
  ret ptr %to
}

; ---- C library streams -----------------------------------------------------

; Old programs take the standard streams from an array of 48-byte structures;
; all others have the pointers that the C library gave them.
@bl.iob = global [3 x [48 x i8]] zeroinitializer
@__stdinp = external global ptr
@__stdoutp = external global ptr
@__stderrp = external global ptr

define ptr @bl.stream(i32 %n) {
  switch i32 %n, label %err [
    i32 0, label %in
    i32 1, label %out
  ]
in:
  %r0 = load ptr, ptr @__stdinp
  ret ptr %r0
out:
  %r1 = load ptr, ptr @__stdoutp
  ret ptr %r1
err:
  %r2 = load ptr, ptr @__stderrp
  ret ptr %r2
}

define ptr @bl.file(ptr %f) {
  %a = ptrtoint ptr %f to i64
  %b = ptrtoint ptr @bl.iob to i64
  %off = sub i64 %a, %b
  %standard = icmp ult i64 %off, 144
  br i1 %standard, label %old, label %own
own:
  ret ptr %f
old:
  %n = udiv i64 %off, 48
  %n.n = trunc i64 %n to i32
  %r = call ptr @bl.stream(i32 %n.n)
  ret ptr %r
}
