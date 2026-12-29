; The process: modules, environment, errors, handles.
;
; Handles of files are small numbers made from the descriptor, see files.ll;
; all others are the address of an object: kind, references, and what the kind
; needs. Kinds: 1 event, 2 mutex, 3 semaphore, 4 thread, 5 file search.
;
;= i32 CloseHandle(ptr) = process.close
;= i32 DuplicateHandle(ptr, ptr, ptr, ptr) = process.duplicate
;= void ExitProcess(i32) = exit
;= i32 TerminateProcess(ptr, i32) = process.terminate
;= i64 GetCurrentProcess() => -1
;= i32 GetCurrentProcessId() = getpid
;= i32 GetLastError() = process.last_error
;= void SetLastError(i32) = bl.error
;= i32 SetErrorMode(i32) => 0
;= ptr GetCommandLineA() = process.command_line
;= ptr GetCommandLineW() = process.command_line_w
;= ptr GetModuleHandleA(ptr) = process.module
;= ptr GetModuleHandleW(wstr) = process.module
;= i32 GetModuleHandleExW(i32, wstr, ptr) = process.module_ex
;= i32 GetModuleHandleExA(i32, ptr, ptr) = process.module_ex
;= ptr LoadLibraryA(ptr) = process.module
;= ptr LoadLibraryW(wstr) = process.module
;= ptr LoadLibraryExA(ptr) = process.module
;= ptr LoadLibraryExW(wstr) = process.module
;= i32 FreeLibrary(ptr) => 1
;= i32 DisableThreadLibraryCalls(ptr) => 1
;= ptr GetProcAddress(ptr, ptr) = process.address
;= i32 GetModuleFileNameA(ptr, ptr, i32) = process.file_name
;= i32 GetModuleFileNameW(ptr, ptr, i32) = process.file_name_w
;= i32 GetEnvironmentVariableA(ptr, ptr, i32) = process.variable
;= i32 GetEnvironmentVariableW(wstr, ptr, i32) = process.variable_w
;= i32 SetEnvironmentVariableA(ptr, ptr) = process.set_variable
;= i32 SetEnvironmentVariableW(wstr, wstr) = process.set_variable
;= ptr GetEnvironmentStringsW() = process.environment_w
;= i32 FreeEnvironmentStringsW(ptr) = process.free
;= void GetStartupInfoA|GetStartupInfoW(ptr) = process.startup_info
;= void GetSystemInfo|GetNativeSystemInfo(ptr) = process.system_info
;= i32 IsProcessorFeaturePresent(i32) = process.feature
;= i32 IsDebuggerPresent() => 0
;= ptr SetUnhandledExceptionFilter(ptr) => 0
;= i32 UnhandledExceptionFilter(ptr) => 1
;= ptr AddVectoredExceptionHandler(i32, ptr) => 0
;= void RaiseException(i32) = process.raise
;= i8 RtlAddFunctionTable|RtlDeleteFunctionTable(ptr) => 1
;= ptr RtlVirtualUnwind(i32) => 0
;= i32 vDbgPrintExWithPrefix(ptr) => 0
;= i32 WSAStartup#115(i16, ptr) => 0
;= i32 WSACleanup#116() => 0
;= i32 WSAGetLastError#111() = process.last_error
;= i32 GetHostNameW(ptr, i32) = process.host_name
;= i32 MulDiv(i32, i32, i32) = process.scale
;= void RtlCaptureContext(ptr) = process.nothing
;= ptr RtlLookupFunctionEntry(i64, ptr, ptr) => 0
;= ptr EncodePointer|DecodePointer(ptr) = process.same
;= i32 GetVersion() => 1710489610
;= i32 GetVersionExA|GetVersionExW|RtlGetVersion(ptr) = process.version
;= ok GetComputerNameA(ptr, ptr) = process.computer
;= i32 GetHandleInformation(ptr, ptr) => 0

@bl.apis = external constant [0 x { ptr, ptr }]
@bl.api_count = external constant i64
@bl.image = external constant { i64, i64, i64 }
@bl.argc = external global i32
@bl.argv = external global ptr
@bl.teb = external thread_local global ptr
@environ = external global ptr
@line = internal global ptr null
@line.w = internal global ptr null
; Where the handles of Windows's own DLLs point: they are all the same one.
@process.library = global i64 0
declare i64 @bl.find_library(ptr)
declare i64 @bl.find_export(i64, ptr)
@raised = private constant [58 x i8] c"binlift: exception %#x, which nothing can handle, raised\0A\00"

declare ptr @strrchr(ptr, i32)
declare void @bl.error(i32)
declare void @bl.die() noreturn
declare i32 @bl.result(i32)
declare i32 @bl.give(ptr, ptr, i32, i1)
declare ptr @bl.widen(ptr)
declare i64 @bl.to_utf16(ptr, i64, ptr, i64)
declare ptr @bl.windows_path(ptr)
declare i32 @dprintf(i32, ptr, ...)
declare void @_exit(i32) noreturn
declare i32 @close(i32)
declare i32 @dup(i32)
declare void @free(ptr)
declare ptr @malloc(i64)
declare i64 @strlen(ptr)
declare i32 @strcmp(ptr, ptr)
declare i32 @strncasecmp(ptr, ptr, i64)
declare ptr @strpbrk(ptr, ptr)
declare ptr @realpath$DARWIN_EXTSN(ptr, ptr)
declare i32 @_NSGetExecutablePath(ptr, ptr)
declare ptr @getenv(ptr)
declare i32 @setenv(ptr, ptr, i32)
declare i32 @unsetenv(ptr)
declare i64 @sysconf(i32)
declare i32 @gethostname(ptr, i64)
declare void @llvm.memset.p0.i64(ptr, i8, i64, i1)
declare void @llvm.memcpy.p0.p0.i64(ptr, ptr, i64, i1)

define void @process.nothing(ptr %p) {
  ret void
}
define ptr @process.same(ptr %p) {
  ret ptr %p
}
define i32 @process.free(ptr %p) {
  call void @free(ptr %p)
  ret i32 1
}

define i32 @process.close(ptr %h) {
  %v = ptrtoint ptr %h to i64
  ; Zero, and the pseudo handles just below it.
  %up = add i64 %v, 16
  %invalid = icmp ule i64 %up, 16
  br i1 %invalid, label %bad, label %good
bad:
  call void @bl.error(i32 6)
  ret i32 0
good:
  %file = icmp ult i64 %v, 1048576
  br i1 %file, label %descriptor, label %object
descriptor:
  %n = lshr i64 %v, 2
  %fd.w = sub i64 %n, 1
  %fd = trunc i64 %fd.w to i32
  %c = call i32 @close(i32 %fd)
  %r = call i32 @bl.result(i32 %c)
  ret i32 %r
object:
  call void @process.release(ptr %h)
  ret i32 1
}

; Give up a reference to an object.
define void @process.release(ptr %h) {
  %refs.p = getelementptr i32, ptr %h, i64 1
  %refs = load i32, ptr %refs.p
  %left = sub i32 %refs, 1
  store i32 %left, ptr %refs.p
  %gone = icmp eq i32 %left, 0
  br i1 %gone, label %destroy, label %done
destroy:
  call void @free(ptr %h)
  br label %done
done:
  ret void
}

define i32 @process.duplicate(ptr %from, ptr %h, ptr %to, ptr %result) {
  %v = ptrtoint ptr %h to i64
  %file = icmp ult i64 %v, 1048576
  br i1 %file, label %descriptor, label %object
descriptor:
  %n = lshr i64 %v, 2
  %fd.w = sub i64 %n, 1
  %fd = trunc i64 %fd.w to i32
  %new = call i32 @dup(i32 %fd)
  %bad = icmp slt i32 %new, 0
  br i1 %bad, label %failed, label %good
failed:
  %r = call i32 @bl.result(i32 -1)
  ret i32 %r
good:
  %up = add i32 %new, 1
  %h.n = shl i32 %up, 2
  %h.w = zext i32 %h.n to i64
  store i64 %h.w, ptr %result
  ret i32 1
object:
  %pseudo = icmp sgt i64 %v, 0
  br i1 %pseudo, label %count, label %copy
count:
  %refs.p = getelementptr i32, ptr %h, i64 1
  %refs = load i32, ptr %refs.p
  %more = add i32 %refs, 1
  store i32 %more, ptr %refs.p
  br label %copy
copy:
  store ptr %h, ptr %result
  ret i32 1
}

define i32 @process.terminate(ptr %h, i32 %code) {
  call void @_exit(i32 %code)
  unreachable
}

define i32 @process.last_error() {
  %teb = load ptr, ptr @bl.teb
  %p = getelementptr i8, ptr %teb, i64 104
  %e = load i32, ptr %p
  ret i32 %e
}

define void @process.raise(i32 %code) {
  ; The exception that names a thread for debuggers is no error.
  %name = icmp eq i32 %code, 1080890248
  br i1 %name, label %fine, label %die
fine:
  ret void
die:
  %p = call i32 (i32, ptr, ...) @dprintf(i32 2, ptr @raised, i32 %code)
  call void @bl.die()
  unreachable
}

; The arguments as one line, quoted the way that Windows programs take apart:
; quotes around what has spaces, a backslash before a quote.
define ptr @process.command_line() {
entry:
  %old = load ptr, ptr @line
  %have = icmp ne ptr %old, null
  br i1 %have, label %done, label %make
done:
  ret ptr %old
make:
  %argc = load i32, ptr @bl.argc
  %argc.w = zext i32 %argc to i64
  %argv = load ptr, ptr @bl.argv
  br label %measure
measure:
  %m = phi i64 [ 0, %make ], [ %m.next, %add ]
  %size = phi i64 [ 1, %make ], [ %size.next, %add ]
  %measured = icmp eq i64 %m, %argc.w
  br i1 %measured, label %allocate, label %add
add:
  %a.p = getelementptr ptr, ptr %argv, i64 %m
  %a = load ptr, ptr %a.p
  %l = call i64 @strlen(ptr %a)
  %l2 = shl i64 %l, 1
  %l3 = add i64 %l2, 3
  %size.next = add i64 %size, %l3
  %m.next = add i64 %m, 1
  br label %measure
allocate:
  %to = call ptr @malloc(i64 %size)
  br label %argument
argument:
  %n = phi i64 [ 0, %allocate ], [ %n.next, %closed ]
  %at = phi i64 [ 0, %allocate ], [ %at.closed, %closed ]
  %end = icmp eq i64 %n, %argc.w
  br i1 %end, label %finish, label %open
finish:
  ; In place of the last space.
  %last = sub i64 %at, 1
  %last.p = getelementptr i8, ptr %to, i64 %last
  store i8 0, ptr %last.p
  store ptr %to, ptr @line
  ret ptr %to
open:
  %s.p = getelementptr ptr, ptr %argv, i64 %n
  %s = load ptr, ptr %s.p
  %first = load i8, ptr %s
  %empty = icmp eq i8 %first, 0
  %space = call ptr @strpbrk(ptr %s, ptr @blank)
  %spaced = icmp ne ptr %space, null
  %quote = or i1 %empty, %spaced
  ; An argument that comes with its own quotes stays as it is: some programs
  ; read the line themselves, and want them.
  %s.n = call i64 @strlen(ptr %s)
  %s.last = sub i64 %s.n, 1
  %last.quote = call ptr @strrchr(ptr %s, i32 34)
  %last.at = getelementptr i8, ptr %s, i64 %s.last
  %opens = icmp eq i8 %first, 34
  %closes = icmp eq ptr %last.quote, %last.at
  %long = icmp ugt i64 %s.n, 1
  %pair = and i1 %opens, %closes
  %verbatim = and i1 %pair, %long
  %plain = xor i1 %verbatim, true
  %quoted = and i1 %quote, %plain
  %q = select i1 %quoted, i64 1, i64 0
  %open.p = getelementptr i8, ptr %to, i64 %at
  store i8 34, ptr %open.p
  %at.open = add i64 %at, %q
  br label %character
character:
  %i = phi i64 [ 0, %open ], [ %i.next, %put ]
  %o = phi i64 [ %at.open, %open ], [ %o.next, %put ]
  %c.p = getelementptr i8, ptr %s, i64 %i
  %c = load i8, ptr %c.p
  %over = icmp eq i8 %c, 0
  br i1 %over, label %closed, label %put
put:
  %is_q = icmp eq i8 %c, 34
  %is_quote = and i1 %is_q, %plain
  %e = select i1 %is_quote, i64 1, i64 0
  %escape.p = getelementptr i8, ptr %to, i64 %o
  store i8 92, ptr %escape.p
  %o.c = add i64 %o, %e
  %o.p = getelementptr i8, ptr %to, i64 %o.c
  store i8 %c, ptr %o.p
  %o.next = add i64 %o.c, 1
  %i.next = add i64 %i, 1
  br label %character
closed:
  %close.p = getelementptr i8, ptr %to, i64 %o
  store i8 34, ptr %close.p
  %at.quote = add i64 %o, %q
  %sep.p = getelementptr i8, ptr %to, i64 %at.quote
  store i8 32, ptr %sep.p
  %at.closed = add i64 %at.quote, 1
  %n.next = add i64 %n, 1
  br label %argument
}
@blank = private constant [3 x i8] c" \09\00"

define ptr @process.command_line_w() {
  %old = load ptr, ptr @line.w
  %have = icmp ne ptr %old, null
  br i1 %have, label %done, label %make
done:
  ret ptr %old
make:
  %s = call ptr @process.command_line()
  %w = call ptr @bl.widen(ptr %s)
  store ptr %w, ptr @line.w
  ret ptr %w
}

; The program itself without a name, and one handle for all of Windows's DLLs.
; Others would have to be loaded, which cannot be done.
@dlls = private constant [17 x ptr] [ptr @d11, ptr @d0, ptr @d1, ptr @d2, ptr @d3, ptr @d4, ptr @d5, ptr @d6, ptr @d7, ptr @d8, ptr @d9, ptr @d10, ptr @d12, ptr @d13, ptr @d14, ptr @d15, ptr @d16]
@d0 = private constant [9 x i8] c"kernel32\00"
@d1 = private constant [11 x i8] c"kernelbase\00"
@d2 = private constant [6 x i8] c"ntdll\00"
@d3 = private constant [7 x i8] c"user32\00"
@d4 = private constant [9 x i8] c"advapi32\00"
@d5 = private constant [9 x i8] c"ucrtbase\00"
@d6 = private constant [7 x i8] c"msvcrt\00"
@d7 = private constant [12 x i8] c"api-ms-win-\00"
@d8 = private constant [12 x i8] c"ext-ms-win-\00"
@d11 = private constant [9 x i8] c"opengl32\00"
@d9 = private constant [7 x i8] c"bcrypt\00"
@d10 = private constant [6 x i8] c"winmm\00"
@d12 = private constant [5 x i8] c"d3d9\00"
@d13 = private constant [6 x i8] c"ddraw\00"
@d14 = private constant [7 x i8] c"dsound\00"
@d15 = private constant [8 x i8] c"dinput8\00"
; DirectPlay's, which installers of DirectX are checked for by.
@d16 = private constant [9 x i8] c"dpnhpast\00"

define ptr @process.module(ptr %name) {
entry:
  %none = icmp eq ptr %name, null
  br i1 %none, label %self, label %shipped
self:
  %base = load ptr, ptr @bl.image
  ret ptr %base
shipped:
  ; A DLL that came with the program.
  %own = call i64 @bl.find_library(ptr %name)
  %theirs = icmp eq i64 %own, 0
  br i1 %theirs, label %loop, label %library
library:
  %own.p = inttoptr i64 %own to ptr
  ret ptr %own.p
loop:
  %n = phi i64 [ 0, %shipped ], [ %n.next, %next ]
  %end = icmp eq i64 %n, 17
  br i1 %end, label %unknown, label %compare
compare:
  %d.p = getelementptr ptr, ptr @dlls, i64 %n
  %d = load ptr, ptr %d.p
  %l = call i64 @strlen(ptr %d)
  %c = call i32 @strncasecmp(ptr %name, ptr %d, i64 %l)
  %same = icmp eq i32 %c, 0
  br i1 %same, label %found, label %next
next:
  %n.next = add i64 %n, 1
  br label %loop
found:
  ret ptr @process.library
unknown:
  ; ERROR_MOD_NOT_FOUND.
  call void @bl.error(i32 126)
  ret ptr null
}

define i32 @process.module_ex(i32 %flags, ptr %name, ptr %result) {
  ; With flag 4 the name is an address inside the module.
  %f = and i32 %flags, 4
  %address = icmp ne i32 %f, 0
  %name.s = select i1 %address, ptr null, ptr %name
  %m = call ptr @process.module(ptr %name.s)
  store ptr %m, ptr %result
  %ok = icmp ne ptr %m, null
  %r = zext i1 %ok to i32
  ret i32 %r
}

define ptr @process.address(ptr %module, ptr %name) {
start:
  %m = ptrtoint ptr %module to i64
  %found.own = call i64 @bl.find_export(i64 %m, ptr %name)
  %not.own = icmp eq i64 %found.own, 0
  br i1 %not.own, label %entry, label %own
own:
  %own.p = inttoptr i64 %found.own to ptr
  ret ptr %own.p
entry:
  %v = ptrtoint ptr %name to i64
  %ordinal = icmp ult i64 %v, 65536
  %library = icmp eq ptr %module, @process.library
  %not = xor i1 %library, true
  %no = or i1 %ordinal, %not
  %count = load i64, ptr @bl.api_count
  br i1 %no, label %unknown, label %loop
loop:
  %n = phi i64 [ 0, %entry ], [ %n.next, %next ]
  %end = icmp eq i64 %n, %count
  br i1 %end, label %unknown, label %look
look:
  %row = getelementptr { ptr, ptr }, ptr @bl.apis, i64 %n
  %f = load ptr, ptr %row
  %s.p = getelementptr { ptr, ptr }, ptr %row, i64 0, i32 1
  %s = load ptr, ptr %s.p
  %c = call i32 @strcmp(ptr %s, ptr %name)
  %same = icmp eq i32 %c, 0
  %mapped = icmp ne ptr %f, null
  %found = and i1 %same, %mapped
  br i1 %found, label %yes, label %next
next:
  %n.next = add i64 %n, 1
  br label %loop
yes:
  ret ptr %row
unknown:
  ; ERROR_PROC_NOT_FOUND.
  call void @bl.error(i32 127)
  ret ptr null
}

define internal ptr @program_path() {
  %buffer = alloca [4096 x i8]
  %size = alloca i32
  store i32 4096, ptr %size
  %r = call i32 @_NSGetExecutablePath(ptr %buffer, ptr %size)
  %real = call ptr @realpath$DARWIN_EXTSN(ptr %buffer, ptr null)
  %none = icmp eq ptr %real, null
  %path = select i1 %none, ptr %buffer, ptr %real
  %w = call ptr @bl.windows_path(ptr %path)
  call void @free(ptr %real)
  ret ptr %w
}
define i32 @process.file_name(ptr %module, ptr %to, i32 %room) {
  %p = call ptr @program_path()
  %n = call i32 @bl.give(ptr %p, ptr %to, i32 %room, i1 false)
  call void @free(ptr %p)
  %r = call i32 @llvm.umin.i32(i32 %n, i32 %room)
  ret i32 %r
}
define i32 @process.file_name_w(ptr %module, ptr %to, i32 %room) {
  %p = call ptr @program_path()
  %n = call i32 @bl.give(ptr %p, ptr %to, i32 %room, i1 true)
  call void @free(ptr %p)
  %r = call i32 @llvm.umin.i32(i32 %n, i32 %room)
  ret i32 %r
}
declare i32 @llvm.umin.i32(i32, i32)

define internal i32 @variable(ptr %name, ptr %to, i32 %room, i1 %wide) {
  %v = call ptr @getenv(ptr %name)
  %none = icmp eq ptr %v, null
  br i1 %none, label %no, label %yes
no:
  ; ERROR_ENVVAR_NOT_FOUND.
  call void @bl.error(i32 203)
  ret i32 0
yes:
  %r = call i32 @bl.give(ptr %v, ptr %to, i32 %room, i1 %wide)
  ret i32 %r
}
define i32 @process.variable(ptr %name, ptr %to, i32 %room) {
  %r = call i32 @variable(ptr %name, ptr %to, i32 %room, i1 false)
  ret i32 %r
}
define i32 @process.variable_w(ptr %name, ptr %to, i32 %room) {
  %r = call i32 @variable(ptr %name, ptr %to, i32 %room, i1 true)
  ret i32 %r
}
define i32 @process.set_variable(ptr %name, ptr %value) {
  %none = icmp eq ptr %value, null
  br i1 %none, label %remove, label %set
remove:
  %u = call i32 @unsetenv(ptr %name)
  %r1 = call i32 @bl.result(i32 %u)
  ret i32 %r1
set:
  %s = call i32 @setenv(ptr %name, ptr %value, i32 1)
  %r2 = call i32 @bl.result(i32 %s)
  ret i32 %r2
}

; All variables one after the other, with an empty one at the end.
define ptr @process.environment_w() {
entry:
  %all = load ptr, ptr @environ
  br label %measure
measure:
  %m = phi i64 [ 0, %entry ], [ %m.next, %add ]
  %size = phi i64 [ 2, %entry ], [ %size.next, %add ]
  %v.p = getelementptr ptr, ptr %all, i64 %m
  %v = load ptr, ptr %v.p
  %end = icmp eq ptr %v, null
  br i1 %end, label %allocate, label %add
add:
  %l = call i64 @strlen(ptr %v)
  %l.z = add i64 %l, 1
  %size.next = add i64 %size, %l.z
  %m.next = add i64 %m, 1
  br label %measure
allocate:
  %bytes = shl i64 %size, 1
  %to = call ptr @malloc(i64 %bytes)
  br label %convert
convert:
  %n = phi i64 [ 0, %allocate ], [ %n.next, %one ]
  %at = phi i64 [ 0, %allocate ], [ %at.next, %one ]
  %done = icmp eq i64 %n, %m
  br i1 %done, label %finish, label %one
one:
  %s.p = getelementptr ptr, ptr %all, i64 %n
  %s = load ptr, ptr %s.p
  %sl = call i64 @strlen(ptr %s)
  %sl.z = add i64 %sl, 1
  %o = getelementptr i16, ptr %to, i64 %at
  %u = call i64 @bl.to_utf16(ptr %s, i64 %sl.z, ptr %o, i64 %sl.z)
  %at.next = add i64 %at, %u
  %n.next = add i64 %n, 1
  br label %convert
finish:
  %e = getelementptr i16, ptr %to, i64 %at
  store i16 0, ptr %e
  ret ptr %to
}

define void @process.startup_info(ptr %p) {
  call void @llvm.memset.p0.i64(ptr %p, i8 0, i64 104, i1 false)
  store i32 104, ptr %p
  ret void
}

define void @process.system_info(ptr %p) {
  call void @llvm.memset.p0.i64(ptr %p, i8 0, i64 48, i1 false)
  ; An AMD64 with pages of 4 KB.
  store i32 9, ptr %p
  %page = getelementptr i8, ptr %p, i64 4
  store i32 4096, ptr %page
  %low = getelementptr i8, ptr %p, i64 8
  store i64 65536, ptr %low
  %high = getelementptr i8, ptr %p, i64 16
  store i64 140737488289791, ptr %high
  ; _SC_NPROCESSORS_ONLN.
  %cpus = call i64 @sysconf(i32 58)
  %cpus.n = trunc i64 %cpus to i32
  %mask = getelementptr i8, ptr %p, i64 24
  %up = shl i64 1, %cpus
  %bits = sub i64 %up, 1
  store i64 %bits, ptr %mask
  %count = getelementptr i8, ptr %p, i64 32
  store i32 %cpus.n, ptr %count
  %type = getelementptr i8, ptr %p, i64 36
  store i32 8664, ptr %type
  %granularity = getelementptr i8, ptr %p, i64 40
  store i32 65536, ptr %granularity
  ret void
}

; What the lifter's CPU has: CMPXCHG8B, MMX, SSE, RDTSC, NX, SSE2, SSE3,
; CMPXCHG16B, but not fast failing (23), which would be `INT 29h`.
define i32 @process.feature(i32 %n) {
  %small = icmp ult i32 %n, 32
  %n.s = select i1 %small, i32 %n, i32 31
  %bit = lshr i32 30028, %n.s
  %r = and i32 %bit, 1
  ret i32 %r
}

; Windows 10.
define i32 @process.version(ptr %p) {
  %major = getelementptr i32, ptr %p, i64 1
  store i32 10, ptr %major
  %minor = getelementptr i32, ptr %p, i64 2
  store i32 0, ptr %minor
  %build = getelementptr i32, ptr %p, i64 3
  store i32 26100, ptr %build
  %platform = getelementptr i32, ptr %p, i64 4
  store i32 2, ptr %platform
  %pack = getelementptr i32, ptr %p, i64 5
  store i16 0, ptr %pack
  ret i32 1
}

define i32 @process.computer(ptr %to, ptr %size) {
  %room = load i32, ptr %size
  %room.w = zext i32 %room to i64
  %r = call i32 @gethostname(ptr %to, i64 %room.w)
  %bad = icmp ne i32 %r, 0
  br i1 %bad, label %done, label %good
good:
  %n = call i64 @strlen(ptr %to)
  %n.n = trunc i64 %n to i32
  store i32 %n.n, ptr %size
  br label %done
done:
  ret i32 %r
}

; a * b / c, rounded, or -1 if there is no such number.
define i32 @process.scale(i32 %a, i32 %b, i32 %c) {
  %none = icmp eq i32 %c, 0
  br i1 %none, label %bad, label %go
bad:
  ret i32 -1
go:
  %a.w = sext i32 %a to i64
  %b.w = sext i32 %b to i64
  %c.w = sext i32 %c to i64
  %p = mul i64 %a.w, %b.w
  %x = xor i64 %p, %c.w
  %negative = icmp slt i64 %x, 0
  %p.a = call i64 @llvm.abs.i64(i64 %p, i1 false)
  %c.a = call i64 @llvm.abs.i64(i64 %c.w, i1 false)
  %half = lshr i64 %c.a, 1
  %sum = add i64 %p.a, %half
  %q = udiv i64 %sum, %c.a
  %n = sub i64 0, %q
  %r = select i1 %negative, i64 %n, i64 %q
  %big = icmp ugt i64 %q, 2147483647
  br i1 %big, label %bad, label %good
good:
  %r.n = trunc i64 %r to i32
  ret i32 %r.n
}
declare i64 @llvm.abs.i64(i64, i1)

define i32 @process.host_name(ptr %to, i32 %room) {
  %buffer = alloca [256 x i8]
  %r = call i32 @gethostname(ptr %buffer, i64 256)
  %ok = icmp eq i32 %r, 0
  br i1 %ok, label %give, label %bad
give:
  %n = call i32 @bl.give(ptr %buffer, ptr %to, i32 %room, i1 true)
  %fits = icmp slt i32 %n, %room
  %result = select i1 %fits, i32 0, i32 -1
  ret i32 %result
bad:
  ret i32 -1
}

; For wglGetProcAddress, which has no module.
define ptr @process.gl_function(ptr %name) {
  %f = call ptr @process.address(ptr @process.library, ptr %name)
  ret ptr %f
}
