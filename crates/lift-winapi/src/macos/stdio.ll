; Streams and formatted text.
;
; Text files are not translated: lines end as the file has them.
;
;= ptr __acrt_iob_func(i32) = bl.stream
;= ptr __iob_func() = stdio.streams
;= data _iob = bl.iob
;= ptr fopen(path, ptr) = stdio.open
;= ptr _wfopen(wpath, wstr) = stdio.open
;= i32 fopen_s(ptr, path, ptr) = stdio.open_to
;= i32 _wfopen_s(ptr, wpath, wstr) = stdio.open_to
;= ptr freopen(path, ptr, file) = stdio.reopen
;= ptr _wfreopen(wpath, wstr, file) = stdio.reopen
;= ptr _fdopen(i32, ptr) = stdio.adopt
;= ptr _popen(ptr, ptr) = popen
;= ptr _wpopen(wstr, wstr) = popen
;= i32 _pclose(file) = pclose blocks
;= ptr tmpfile()
;= i32 fclose(file)
;= i32 fflush(file)
;= i64 fread(ptr, i64, i64, file) blocks
;= i64 fwrite(ptr, i64, i64, file)
;= i64 _fread_nolock(ptr, i64, i64, file) = fread blocks
;= i64 _fwrite_nolock(ptr, i64, i64, file) = fwrite
;= i32 fgetc|getc|_getc_nolock|_fgetc_nolock(file) = getc blocks
;= i32 getchar() blocks
;= i32 ungetc(i32, file)
;= ptr fgets(ptr, i32, file) blocks
;= i32 fputc|putc|_putc_nolock|_fputc_nolock(i32, file) = putc
;= i32 putchar(i32)
;= i32 fputs(ptr, file)
;= i32 puts(ptr)
;= i32 fgetwc|getwc(file) = stdio.get_w blocks
;= ptr fgetws(ptr, i32, file) = stdio.gets_w blocks
;= i32 fputwc|putwc(i32, file) = stdio.put_w
;= i32 putwchar(i32) = stdio.put_out_w
;= i32 fputws(wstr, file) = fputs
;= i32 _putws(wstr) = puts
;= i32 feof(file)
;= i32 ferror(file)
;= void clearerr(file)
;= void rewind(file)
;= i32 ftell(file)
;= i64 _ftelli64(file) = ftello
;= i32 fseek(file, i32, i32) = stdio.seek
;= i32 _fseeki64(file, i64, i32) = fseeko
;= i32 fgetpos(file, ptr)
;= i32 fsetpos(file, ptr)
;= i32 setvbuf(file, ptr, i32, i64) = stdio.buffer
;= void setbuf(file, ptr)
;= i32 _fileno(file) = fileno
;= i32 _isatty(i32) = isatty
;= i32 _setmode(i32, i32) => 16384
;= i64 _get_osfhandle(i32) = stdio.handle
;= i32 _close(i32) = close
;= i32 _read(i32, ptr, i32) = stdio.read blocks
;= i32 _write(i32, ptr, i32) = stdio.write
;= void _lock_file|_unlock_file(file) = stdio.nothing
;= i32 remove(path)
;= i32 _wremove(wpath) = remove
;= i32 _unlink(path) = unlink
;= i32 _wunlink(wpath) = unlink
;= i32 rename(path, path)
;= i32 _wrename(wpath, wpath) = rename
;= i32 _mkdir(path) = stdio.make_directory
;= i32 _wmkdir(wpath) = stdio.make_directory
;= i32 _rmdir(path) = rmdir
;= i32 _wrmdir(wpath) = rmdir
;= i32 _chdir(path) = chdir
;= i32 _wchdir(wpath) = chdir
;= i32 _access(path, i32) = access
;= i32 _waccess(wpath, i32) = access
;= void perror(ptr)
;
; Formatted output. The first group is what a universal C runtime exports.
;= i32 __stdio_common_vfprintf|__stdio_common_vfprintf_s(i64, file, ptr, ptr, ptr) = stdio.common_file
;= i32 __stdio_common_vfwprintf|__stdio_common_vfwprintf_s(i64, file, wstr, ptr, ptr) = stdio.common_file_w
;= i32 __stdio_common_vsprintf(i64, ptr, i64, ptr, ptr, ptr) = stdio.common
;= i32 __stdio_common_vswprintf(i64, ptr, i64, wstr, ptr, ptr) = stdio.common_w
;= i32 __stdio_common_vsprintf_s(i64, ptr, i64, ptr, ptr, ptr) = stdio.common_safe
;= i32 __stdio_common_vswprintf_s(i64, ptr, i64, wstr, ptr, ptr) = stdio.common_safe_w
;= i32 __stdio_common_vsnprintf_s(i64, ptr, i64, i64, ptr, ptr, ptr) = stdio.common_most
;= i32 __stdio_common_vsnwprintf_s(i64, ptr, i64, i64, wstr, ptr, ptr) = stdio.common_most_w
;= i32 __stdio_common_vsscanf(i64, ptr, i64, ptr, ptr, ptr) = stdio.common_scan
;= i32 __stdio_common_vfscanf(i64, file, ptr, ptr, ptr) = stdio.common_scan_file blocks
;= i32 printf|printf_s(ptr, va) = stdio.print
;= i32 vprintf|vprintf_s(ptr, ptr) = stdio.print
;= i32 fprintf|fprintf_s(file, ptr, va) = stdio.print_file
;= i32 vfprintf|vfprintf_s(file, ptr, ptr) = stdio.print_file
;= i32 wprintf|wprintf_s(wstr, va) = stdio.print_w
;= i32 vwprintf|vwprintf_s(wstr, ptr) = stdio.print_w
;= i32 fwprintf|fwprintf_s(file, wstr, va) = stdio.print_file_w
;= i32 vfwprintf|vfwprintf_s(file, wstr, ptr) = stdio.print_file_w
;= i32 sprintf|wsprintfA(ptr, ptr, va) = stdio.format
;= i32 vsprintf|wvsprintfA(ptr, ptr, ptr) = stdio.format
;= i32 swprintf|_swprintf|wsprintfW(ptr, wstr, va) = stdio.format_w
;= i32 vswprintf|_vswprintf|wvsprintfW(ptr, wstr, ptr) = stdio.format_w
;= i32 _snprintf(ptr, i64, ptr, va) = stdio.format_old
;= i32 _vsnprintf(ptr, i64, ptr, ptr) = stdio.format_old
;= i32 _snwprintf(ptr, i64, wstr, va) = stdio.format_old_w
;= i32 _vsnwprintf(ptr, i64, wstr, ptr) = stdio.format_old_w
;= i32 snprintf(ptr, i64, ptr, va) = stdio.format_new
;= i32 vsnprintf(ptr, i64, ptr, ptr) = stdio.format_new
;= i32 sprintf_s(ptr, i64, ptr, va) = stdio.format_safe
;= i32 vsprintf_s(ptr, i64, ptr, ptr) = stdio.format_safe
;= i32 swprintf_s(ptr, i64, wstr, va) = stdio.format_safe_w
;= i32 vswprintf_s(ptr, i64, wstr, ptr) = stdio.format_safe_w
;= i32 _snprintf_s(ptr, i64, i64, ptr, va) = stdio.format_most
;= i32 _vsnprintf_s(ptr, i64, i64, ptr, ptr) = stdio.format_most
;= i32 _snwprintf_s(ptr, i64, i64, wstr, va) = stdio.format_most_w
;= i32 _vsnwprintf_s(ptr, i64, i64, wstr, ptr) = stdio.format_most_w
;= i32 _scprintf(ptr, va) = stdio.length
;= i32 _vscprintf(ptr, ptr) = stdio.length
;= i32 _scwprintf(wstr, va) = stdio.length_w
;= i32 _vscwprintf(wstr, ptr) = stdio.length_w
;= i32 sscanf(ptr, ptr, va) = stdio.scan
;= i32 fscanf(file, ptr, va) = stdio.scan_file blocks
;= i32 scanf(ptr, va) = stdio.scan_in blocks

@bl.iob = external global [3 x [48 x i8]]
@__stdoutp = external global ptr
@__stdinp = external global ptr
@hex = private constant [7 x i8] c"016llX\00"
@decimal = private constant [3 x i8] c"%u\00"

declare i64 @bl.to_utf8(ptr, i64, ptr, i64)
declare i64 @bl.to_utf16(ptr, i64, ptr, i64)
declare i64 @bl.wcslen(ptr)
declare ptr @bl.widen(ptr)
declare ptr @fopen(ptr, ptr)
declare ptr @freopen(ptr, ptr, ptr)
declare ptr @fdopen(i32, ptr)
declare i32 @mkdir(ptr, i32, ...)
declare i32 @fseek(ptr, i64, i32)
declare i32 @setvbuf(ptr, ptr, i32, i64)
declare i32 @getc(ptr)
declare i32 @putc(i32, ptr)
declare ptr @fgets(ptr, i32, ptr)
declare i64 @fwrite(ptr, i64, i64, ptr)
declare i64 @read(i32, ptr, i64)
declare i64 @write(i32, ptr, i64)
declare ptr @__error()
declare ptr @malloc(i64)
declare ptr @calloc(i64, i64)
declare void @free(ptr)
declare i64 @strlen(ptr)
declare i32 @snprintf(ptr, i64, ptr, ...)
declare i32 @vasprintf(ptr, ptr, ptr)
declare i32 @vsscanf(ptr, ptr, ptr)
declare i32 @vfscanf(ptr, ptr, ptr)
declare void @llvm.memcpy.p0.p0.i64(ptr, ptr, i64, i1)
declare i64 @llvm.umin.i64(i64, i64)

define void @stdio.nothing(ptr %f) {
  ret void
}
define ptr @stdio.streams() {
  ret ptr @bl.iob
}

; ---- Files -----------------------------------------------------------------

; A mode without `t` and `, ccs=UTF-8`, which are only known to Windows.
define internal void @mode(ptr %from, ptr %to) {
entry:
  br label %loop
loop:
  %n = phi i64 [ 0, %entry ], [ %n.1, %next ]
  %m = phi i64 [ 0, %entry ], [ %m.1, %next ]
  %p = getelementptr i8, ptr %from, i64 %n
  %c = load i8, ptr %p
  %n.1 = add i64 %n, 1
  %full = icmp uge i64 %m, 6
  br i1 %full, label %end, label %look
look:
  switch i8 %c, label %next.skip [
    i8 0, label %end
    i8 44, label %end
    i8 114, label %keep
    i8 119, label %keep
    i8 97, label %keep
    i8 43, label %keep
    i8 98, label %keep
    i8 120, label %keep
  ]
next.skip:
  br label %next
keep:
  %q = getelementptr i8, ptr %to, i64 %m
  store i8 %c, ptr %q
  %m.kept = add i64 %m, 1
  br label %next
next:
  %m.1 = phi i64 [ %m, %next.skip ], [ %m.kept, %keep ]
  br label %loop
end:
  %z = getelementptr i8, ptr %to, i64 %m
  store i8 0, ptr %z
  ret void
}

define ptr @stdio.open(ptr %path, ptr %mode) {
  %m = alloca [8 x i8]
  call void @mode(ptr %mode, ptr %m)
  %f = call ptr @fopen(ptr %path, ptr %m)
  ret ptr %f
}
define i32 @stdio.open_to(ptr %to, ptr %path, ptr %mode) {
  %f = call ptr @stdio.open(ptr %path, ptr %mode)
  store ptr %f, ptr %to
  %bad = icmp eq ptr %f, null
  br i1 %bad, label %no, label %yes
yes:
  ret i32 0
no:
  %e.p = call ptr @__error()
  %e = load i32, ptr %e.p
  ret i32 %e
}
define ptr @stdio.reopen(ptr %path, ptr %mode, ptr %f) {
  %m = alloca [8 x i8]
  call void @mode(ptr %mode, ptr %m)
  %r = call ptr @freopen(ptr %path, ptr %m, ptr %f)
  ret ptr %r
}
define ptr @stdio.adopt(i32 %fd, ptr %mode) {
  %m = alloca [8 x i8]
  call void @mode(ptr %mode, ptr %m)
  %r = call ptr @fdopen(i32 %fd, ptr %m)
  ret ptr %r
}
define i32 @stdio.make_directory(ptr %path) {
  %r = call i32 (ptr, i32, ...) @mkdir(ptr %path, i32 511)
  ret i32 %r
}
define i32 @stdio.seek(ptr %f, i32 %by, i32 %from) {
  %by.w = sext i32 %by to i64
  %r = call i32 @fseek(ptr %f, i64 %by.w, i32 %from)
  ret i32 %r
}
; Whole blocks are 0 in both; lines are 64 and nothing is 4 in Windows.
define i32 @stdio.buffer(ptr %f, ptr %buffer, i32 %kind, i64 %size) {
  %line = icmp eq i32 %kind, 64
  %none = icmp eq i32 %kind, 4
  %a = select i1 %line, i32 1, i32 0
  %b = select i1 %none, i32 2, i32 %a
  %r = call i32 @setvbuf(ptr %f, ptr %buffer, i32 %b, i64 %size)
  ret i32 %r
}
; Handles are descriptors, counted from one, times four.
define i64 @stdio.handle(i32 %fd) {
  %w = sext i32 %fd to i64
  %n = add i64 %w, 1
  %h = shl i64 %n, 2
  ret i64 %h
}
define i32 @stdio.read(i32 %fd, ptr %to, i32 %n) {
  %w = zext i32 %n to i64
  %r = call i64 @read(i32 %fd, ptr %to, i64 %w)
  %r.n = trunc i64 %r to i32
  ret i32 %r.n
}
define i32 @stdio.write(i32 %fd, ptr %from, i32 %n) {
  %w = zext i32 %n to i64
  %r = call i64 @write(i32 %fd, ptr %from, i64 %w)
  %r.n = trunc i64 %r to i32
  ret i32 %r.n
}

; ---- Wide characters -------------------------------------------------------

; The second half of a pair that was read, for the next call.
@pending = internal global i32 0

define i32 @stdio.get_w(ptr %f) {
entry:
  %bytes = alloca [4 x i8]
  %units = alloca [2 x i16]
  %kept = load i32, ptr @pending
  store i32 0, ptr @pending
  %have = icmp ne i32 %kept, 0
  br i1 %have, label %old, label %read
old:
  ret i32 %kept
read:
  %c = call i32 @getc(ptr %f)
  %end = icmp slt i32 %c, 0
  br i1 %end, label %eof, label %some
eof:
  ret i32 65535
some:
  %b = trunc i32 %c to i8
  store i8 %b, ptr %bytes
  %ge2 = icmp uge i32 %c, 192
  %ge3 = icmp uge i32 %c, 224
  %ge4 = icmp uge i32 %c, 240
  %n2 = select i1 %ge2, i64 2, i64 1
  %n3 = select i1 %ge3, i64 3, i64 %n2
  %n = select i1 %ge4, i64 4, i64 %n3
  br label %more
more:
  %i = phi i64 [ 1, %some ], [ %i.1, %next ]
  %all = icmp eq i64 %i, %n
  br i1 %all, label %convert, label %next
next:
  %d = call i32 @getc(ptr %f)
  %d.b = trunc i32 %d to i8
  %p = getelementptr i8, ptr %bytes, i64 %i
  store i8 %d.b, ptr %p
  %i.1 = add i64 %i, 1
  %cut = icmp slt i32 %d, 0
  br i1 %cut, label %eof, label %more
convert:
  %got = call i64 @bl.to_utf16(ptr %bytes, i64 %n, ptr %units, i64 2)
  %u = load i16, ptr %units
  %u.w = zext i16 %u to i32
  %two = icmp eq i64 %got, 2
  br i1 %two, label %pair, label %done
pair:
  %v.p = getelementptr i16, ptr %units, i64 1
  %v = load i16, ptr %v.p
  %v.w = zext i16 %v to i32
  store i32 %v.w, ptr @pending
  br label %done
done:
  ret i32 %u.w
}

define ptr @stdio.gets_w(ptr %to, i32 %room, ptr %f) {
entry:
  %last = sub i32 %room, 1
  br label %loop
loop:
  %n = phi i32 [ 0, %entry ], [ %n.1, %put ]
  %full = icmp sge i32 %n, %last
  br i1 %full, label %done, label %next
next:
  %c = call i32 @stdio.get_w(ptr %f)
  %eof = icmp eq i32 %c, 65535
  br i1 %eof, label %ended, label %put
put:
  %n.w = zext i32 %n to i64
  %p = getelementptr i16, ptr %to, i64 %n.w
  %u = trunc i32 %c to i16
  store i16 %u, ptr %p, align 1
  %n.1 = add i32 %n, 1
  %line = icmp eq i32 %c, 10
  br i1 %line, label %done, label %loop
ended:
  %none = icmp eq i32 %n, 0
  br i1 %none, label %nothing, label %done
nothing:
  ret ptr null
done:
  %m = phi i32 [ %n, %loop ], [ %n.1, %put ], [ %n, %ended ]
  %m.w = zext i32 %m to i64
  %z = getelementptr i16, ptr %to, i64 %m.w
  store i16 0, ptr %z, align 1
  ret ptr %to
}

@half = internal global i16 0

define i32 @stdio.put_w(i32 %c, ptr %f) {
  %units = alloca [2 x i16]
  %bytes = alloca [8 x i8]
  %u = trunc i32 %c to i16
  %kind = and i16 %u, -1024
  %high = icmp eq i16 %kind, -10240
  br i1 %high, label %keep, label %write
keep:
  store i16 %u, ptr @half
  ret i32 %c
write:
  %h = load i16, ptr @half
  store i16 0, ptr @half
  %low = icmp eq i16 %kind, -9216
  store i16 %h, ptr %units
  %second = getelementptr i16, ptr %units, i64 1
  store i16 %u, ptr %second
  %from = select i1 %low, ptr %units, ptr %second
  %count = select i1 %low, i64 2, i64 1
  %n = call i64 @bl.to_utf8(ptr %from, i64 %count, ptr %bytes, i64 8)
  %r = call i64 @fwrite(ptr %bytes, i64 1, i64 %n, ptr %f)
  %c.w = and i32 %c, 65535
  ret i32 %c.w
}
define i32 @stdio.put_out_w(i32 %c) {
  %f = load ptr, ptr @__stdoutp
  %r = call i32 @stdio.put_w(i32 %c, ptr %f)
  ret i32 %r
}

; ---- Formats ---------------------------------------------------------------
;
; Windows and macOS differ in the size of `long`, the names of 64-bit sizes,
; what %S and %ls are, and how %p looks. So the format is rewritten, and wide
; strings among the arguments are converted. The arguments are slots of 8
; bytes in both.

; What a rewritten format needs: its text, the slots, strings to be freed, and
; how many there are of each.
%format = type { ptr, ptr, ptr, i64, i64 }

; Make a `va_list` of slots.
define internal ptr @arguments(ptr %slots, ptr %room) {
  ${va_list}
}

define internal void @append(ptr %f, ptr %length, i8 %c) alwaysinline {
  %text = load ptr, ptr %f
  %n = load i64, ptr %length
  %p = getelementptr i8, ptr %text, i64 %n
  store i8 %c, ptr %p
  %n.1 = add i64 %n, 1
  store i64 %n.1, ptr %length
  ret void
}

define internal void @append_slot(ptr %f, i64 %v) alwaysinline {
  %slots.p = getelementptr %format, ptr %f, i64 0, i32 1
  %slots = load ptr, ptr %slots.p
  %count.p = getelementptr %format, ptr %f, i64 0, i32 3
  %n = load i64, ptr %count.p
  %p = getelementptr i64, ptr %slots, i64 %n
  store i64 %v, ptr %p
  %n.1 = add i64 %n, 1
  store i64 %n.1, ptr %count.p
  ret void
}

define internal i64 @take(ptr %next) alwaysinline {
  %p = load ptr, ptr %next
  %v = load i64, ptr %p
  %q = getelementptr i64, ptr %p, i64 1
  store ptr %q, ptr %next
  ret i64 %v
}

; At most `limit` units of a wide string as UTF-8, noted for being freed.
define internal ptr @converted(ptr %f, ptr %s, i64 %limit) {
entry:
  %null = icmp eq ptr %s, null
  br i1 %null, label %none, label %loop
none:
  ret ptr null
loop:
  %n = phi i64 [ 0, %entry ], [ %n.1, %next ]
  %full = icmp eq i64 %n, %limit
  br i1 %full, label %measured, label %look
look:
  %p = getelementptr i16, ptr %s, i64 %n
  %c = load i16, ptr %p, align 1
  %end = icmp eq i16 %c, 0
  br i1 %end, label %measured, label %next
next:
  %n.1 = add i64 %n, 1
  br label %loop
measured:
  %size = call i64 @bl.to_utf8(ptr %s, i64 %n, ptr null, i64 0)
  %size.z = add i64 %size, 1
  %to = call ptr @malloc(i64 %size.z)
  %r = call i64 @bl.to_utf8(ptr %s, i64 %n, ptr %to, i64 %size)
  %z = getelementptr i8, ptr %to, i64 %size
  store i8 0, ptr %z
  %owned.p = getelementptr %format, ptr %f, i64 0, i32 2
  %owned = load ptr, ptr %owned.p
  %count.p = getelementptr %format, ptr %f, i64 0, i32 4
  %count = load i64, ptr %count.p
  %o.p = getelementptr ptr, ptr %owned, i64 %count
  store ptr %to, ptr %o.p
  %count.1 = add i64 %count, 1
  store i64 %count.1, ptr %count.p
  ret ptr %to
}

; Kinds: 1 if a plain %s is wide, 2 for input, 4 if input has buffer sizes.
define internal void @rewrite(ptr %f, ptr %from, ptr %arguments, i32 %kind) {
entry:
  %length = alloca i64
  %at = alloca i64
  %next = alloca ptr
  %start = alloca i64
  %slots.start = alloca i64
  %dot = alloca i64
  %slots.dot = alloca i64
  %limit = alloca i64
  ; 0 int, 1 64 bits, 2 long, 3 short, 4 char, 5 wide
  %size = alloca i32
  %has_width = alloca i1
  %unit = alloca i16
  %star = alloca i1
  store ptr %arguments, ptr %next
  store i64 0, ptr %length
  store i64 0, ptr %at
  %n = call i64 @strlen(ptr %from)
  ; The longest replacement is that of `%p`; a size adds up to 20 digits.
  %n.24 = mul i64 %n, 24
  %text.size = add i64 %n.24, 16
  %text = call ptr @malloc(i64 %text.size)
  store ptr %text, ptr %f
  %count = add i64 %n, 1
  %slots = call ptr @calloc(i64 %count, i64 8)
  %slots.p = getelementptr %format, ptr %f, i64 0, i32 1
  store ptr %slots, ptr %slots.p
  %owned = call ptr @calloc(i64 %count, i64 8)
  %owned.p = getelementptr %format, ptr %f, i64 0, i32 2
  store ptr %owned, ptr %owned.p
  %used.p = getelementptr %format, ptr %f, i64 0, i32 3
  store i64 0, ptr %used.p
  %owned.n = getelementptr %format, ptr %f, i64 0, i32 4
  store i64 0, ptr %owned.n
  %wide.b = and i32 %kind, 1
  %plain_wide = icmp ne i32 %wide.b, 0
  %scan.b = and i32 %kind, 2
  %scan = icmp ne i32 %scan.b, 0
  %safe.b = and i32 %kind, 4
  %safe = icmp ne i32 %safe.b, 0
  br label %loop

loop:
  %i = load i64, ptr %at
  %p = getelementptr i8, ptr %from, i64 %i
  %c = load i8, ptr %p
  %i.1 = add i64 %i, 1
  store i64 %i.1, ptr %at
  switch i8 %c, label %literal [
    i8 0, label %finish
    i8 37, label %percent
  ]
finish:
  call void @append(ptr %f, ptr %length, i8 0)
  ret void
literal:
  call void @append(ptr %f, ptr %length, i8 %c)
  br label %loop
percent:
  %here = load i64, ptr %length
  store i64 %here, ptr %start
  store i64 -1, ptr %dot
  store i64 -1, ptr %limit
  store i32 0, ptr %size
  store i1 false, ptr %has_width
  store i1 false, ptr %star
  %used.now = load i64, ptr %used.p
  store i64 %used.now, ptr %slots.start
  call void @append(ptr %f, ptr %length, i8 37)
  br label %part

; Flags, width and precision, up to a size or the conversion.
part:
  %j = load i64, ptr %at
  %q = getelementptr i8, ptr %from, i64 %j
  %d = load i8, ptr %q
  %j.1 = add i64 %j, 1
  switch i8 %d, label %sized [
    i8 0, label %loop
    i8 45, label %flag
    i8 43, label %flag
    i8 32, label %flag
    i8 35, label %flag
    i8 48, label %digit
    i8 49, label %digit
    i8 50, label %digit
    i8 51, label %digit
    i8 52, label %digit
    i8 53, label %digit
    i8 54, label %digit
    i8 55, label %digit
    i8 56, label %digit
    i8 57, label %digit
    i8 46, label %point
    i8 42, label %from_argument
  ]
flag:
  store i64 %j.1, ptr %at
  call void @append(ptr %f, ptr %length, i8 %d)
  br label %part
digit:
  store i64 %j.1, ptr %at
  store i1 true, ptr %has_width
  call void @append(ptr %f, ptr %length, i8 %d)
  %limit.d = load i64, ptr %limit
  %is_limit = icmp sge i64 %limit.d, 0
  br i1 %is_limit, label %limit_digit, label %part
limit_digit:
  %ten = mul i64 %limit.d, 10
  %value.b = sub i8 %d, 48
  %value = zext i8 %value.b to i64
  %limit.1 = add i64 %ten, %value
  store i64 %limit.1, ptr %limit
  br label %part
point:
  store i64 %j.1, ptr %at
  %dot.now = load i64, ptr %length
  store i64 %dot.now, ptr %dot
  %slots.now = load i64, ptr %used.p
  store i64 %slots.now, ptr %slots.dot
  store i64 0, ptr %limit
  call void @append(ptr %f, ptr %length, i8 46)
  br label %part
from_argument:
  store i64 %j.1, ptr %at
  call void @append(ptr %f, ptr %length, i8 42)
  store i1 true, ptr %star
  br i1 %scan, label %part, label %star_slot
star_slot:
  %w = call i64 @take(ptr %next)
  call void @append_slot(ptr %f, i64 %w)
  %limit.s = load i64, ptr %limit
  %is_limit.s = icmp sge i64 %limit.s, 0
  br i1 %is_limit.s, label %limit_argument, label %part
limit_argument:
  %w.n = trunc i64 %w to i32
  %w.s = sext i32 %w.n to i64
  store i64 %w.s, ptr %limit
  br label %part

sized:
  %k = load i64, ptr %at
  %r = getelementptr i8, ptr %from, i64 %k
  %e = load i8, ptr %r
  %k.1 = add i64 %k, 1
  %r1 = getelementptr i8, ptr %from, i64 %k.1
  %e1 = load i8, ptr %r1
  switch i8 %e, label %conversion [
    i8 104, label %s.h
    i8 108, label %s.l
    i8 76, label %s.cap
    i8 113, label %s.64
    i8 106, label %s.64
    i8 122, label %s.64
    i8 116, label %s.64
    i8 119, label %s.w
    i8 73, label %s.i
  ]
s.h:
  %old.h = load i32, ptr %size
  %twice.h = icmp eq i32 %old.h, 3
  %new.h = select i1 %twice.h, i32 4, i32 3
  store i32 %new.h, ptr %size
  store i64 %k.1, ptr %at
  br label %sized
s.l:
  %old.l = load i32, ptr %size
  %twice.l = icmp eq i32 %old.l, 2
  %new.l = select i1 %twice.l, i32 1, i32 2
  store i32 %new.l, ptr %size
  store i64 %k.1, ptr %at
  br label %sized
s.cap:
  ; `long double` is `double`.
  store i32 2, ptr %size
  store i64 %k.1, ptr %at
  br label %sized
s.64:
  store i32 1, ptr %size
  store i64 %k.1, ptr %at
  br label %sized
s.w:
  store i32 5, ptr %size
  store i64 %k.1, ptr %at
  br label %sized
s.i:
  ; I64, I32, or I alone for the size of a pointer.
  switch i8 %e1, label %s.64 [
    i8 54, label %s.i64
    i8 51, label %s.i32
  ]
s.i64:
  %k.3 = add i64 %k, 3
  store i32 1, ptr %size
  store i64 %k.3, ptr %at
  br label %conversion.next
s.i32:
  %k.32 = add i64 %k, 3
  store i64 %k.32, ptr %at
  br label %conversion.next
conversion.next:
  br label %conversion

conversion:
  %m = load i64, ptr %at
  %t = getelementptr i8, ptr %from, i64 %m
  %g = load i8, ptr %t
  %m.1 = add i64 %m, 1
  store i64 %m.1, ptr %at
  %z = load i32, ptr %size
  switch i8 %g, label %unknown [
    i8 0, label %cut
    i8 37, label %double_percent
    i8 100, label %integer
    i8 105, label %integer
    i8 111, label %integer
    i8 117, label %integer
    i8 120, label %integer
    i8 88, label %integer
    i8 101, label %float
    i8 69, label %float
    i8 102, label %float
    i8 70, label %float
    i8 103, label %float
    i8 71, label %float
    i8 97, label %float
    i8 65, label %float
    i8 112, label %pointer
    i8 110, label %count_so_far
    i8 99, label %character
    i8 67, label %character
    i8 115, label %string
    i8 83, label %string
    i8 91, label %set
  ]
cut:
  store i64 %m, ptr %at
  br label %undo
undo:
  %u.length = load i64, ptr %start
  store i64 %u.length, ptr %length
  %u.slots = load i64, ptr %slots.start
  store i64 %u.slots, ptr %used.p
  br label %loop
unknown:
  %k.length = load i64, ptr %start
  store i64 %k.length, ptr %length
  %k.slots = load i64, ptr %slots.start
  store i64 %k.slots, ptr %used.p
  br label %literal.unknown
literal.unknown:
  call void @append(ptr %f, ptr %length, i8 %g)
  br label %loop
double_percent:
  %d.length = load i64, ptr %start
  store i64 %d.length, ptr %length
  %d.slots = load i64, ptr %slots.start
  store i64 %d.slots, ptr %used.p
  call void @append(ptr %f, ptr %length, i8 37)
  call void @append(ptr %f, ptr %length, i8 37)
  br label %loop

integer:
  switch i32 %z, label %argument [
    i32 1, label %i.64
    i32 3, label %i.16
    i32 4, label %i.8
  ]
i.64:
  call void @append(ptr %f, ptr %length, i8 108)
  call void @append(ptr %f, ptr %length, i8 108)
  br label %argument
i.8:
  call void @append(ptr %f, ptr %length, i8 104)
  br label %i.16
i.16:
  call void @append(ptr %f, ptr %length, i8 104)
  br label %argument
float:
  ; Only input has different sizes.
  %f.long = icmp eq i32 %z, 2
  %f.l = and i1 %f.long, %scan
  br i1 %f.l, label %f.double, label %argument
f.double:
  call void @append(ptr %f, ptr %length, i8 108)
  br label %argument

; The conversion as it is, with its argument.
argument:
  call void @append(ptr %f, ptr %length, i8 %g)
  %starred = load i1, ptr %star
  %ignored = and i1 %starred, %scan
  br i1 %ignored, label %loop, label %argument.slot
argument.slot:
  %v = call i64 @take(ptr %next)
  call void @append_slot(ptr %f, i64 %v)
  br label %loop

pointer:
  br i1 %scan, label %p.in, label %p.out
p.in:
  call void @append(ptr %f, ptr %length, i8 108)
  call void @append(ptr %f, ptr %length, i8 108)
  call void @append(ptr %f, ptr %length, i8 120)
  br label %p.slot
p.out:
  %p.start = load i64, ptr %start
  %p.after = add i64 %p.start, 1
  %p.to = getelementptr i8, ptr %text, i64 %p.after
  call void @llvm.memcpy.p0.p0.i64(ptr %p.to, ptr @hex, i64 6, i1 false)
  %p.length = add i64 %p.after, 6
  store i64 %p.length, ptr %length
  %p.slots = load i64, ptr %slots.start
  store i64 %p.slots, ptr %used.p
  br label %p.slot
p.slot:
  %p.v = call i64 @take(ptr %next)
  call void @append_slot(ptr %f, i64 %p.v)
  br label %loop

count_so_far:
  ; macOS refuses %n in a format that can be written to.
  %n.v = call i64 @take(ptr %next)
  br label %undo

character:
  %c.big = icmp eq i8 %g, 67
  %c.flip = xor i1 %c.big, %plain_wide
  %c.l = icmp eq i32 %z, 2
  %c.w = icmp eq i32 %z, 5
  %c.h = icmp eq i32 %z, 3
  %c.long = or i1 %c.l, %c.w
  %c.not_h = xor i1 %c.h, true
  %c.a = or i1 %c.flip, %c.long
  %c.wide.0 = and i1 %c.a, %c.not_h
  br i1 %scan, label %in.text, label %c.out
c.out:
  br i1 %c.wide.0, label %c.wide, label %c.narrow
c.narrow:
  call void @append(ptr %f, ptr %length, i8 99)
  %c.v = call i64 @take(ptr %next)
  call void @append_slot(ptr %f, i64 %c.v)
  br label %loop
c.wide:
  %c.vw = call i64 @take(ptr %next)
  %c.u = trunc i64 %c.vw to i16
  store i16 %c.u, ptr %unit
  %c.s = call ptr @converted(ptr %f, ptr %unit, i64 1)
  %c.i = ptrtoint ptr %c.s to i64
  call void @append(ptr %f, ptr %length, i8 115)
  call void @append_slot(ptr %f, i64 %c.i)
  br label %loop

string:
  %s.big = icmp eq i8 %g, 83
  %s.flip = xor i1 %s.big, %plain_wide
  %s.is_l = icmp eq i32 %z, 2
  %s.is_w = icmp eq i32 %z, 5
  %s.is_h = icmp eq i32 %z, 3
  %s.long = or i1 %s.is_l, %s.is_w
  %s.not_h = xor i1 %s.is_h, true
  %s.a = or i1 %s.flip, %s.long
  %s.wide = and i1 %s.a, %s.not_h
  br i1 %scan, label %in.text, label %s.out
s.out:
  %s.v = call i64 @take(ptr %next)
  br i1 %s.wide, label %s.convert, label %s.narrow
s.narrow:
  call void @append(ptr %f, ptr %length, i8 115)
  call void @append_slot(ptr %f, i64 %s.v)
  br label %loop
s.convert:
  %s.p = inttoptr i64 %s.v to ptr
  %s.limit = load i64, ptr %limit
  %s.to = call ptr @converted(ptr %f, ptr %s.p, i64 %s.limit)
  ; The precision was in units, and has been applied.
  %s.dot = load i64, ptr %dot
  %s.has_dot = icmp sge i64 %s.dot, 0
  br i1 %s.has_dot, label %s.undot, label %s.put
s.undot:
  store i64 %s.dot, ptr %length
  %s.dot.slots = load i64, ptr %slots.dot
  store i64 %s.dot.slots, ptr %used.p
  br label %s.put
s.put:
  %s.int = ptrtoint ptr %s.to to i64
  call void @append(ptr %f, ptr %length, i8 115)
  call void @append_slot(ptr %f, i64 %s.int)
  br label %loop

; Characters to be read: %c, %s and %[...], with the room for them if safe.
set:
  br i1 %scan, label %in.text, label %unknown
in.text:
  %in.star = load i1, ptr %star
  br i1 %in.star, label %in.copy, label %in.slot
in.slot:
  %in.v = call i64 @take(ptr %next)
  call void @append_slot(ptr %f, i64 %in.v)
  br i1 %safe, label %in.safe, label %in.copy
in.safe:
  %in.room = call i64 @take(ptr %next)
  %in.width = load i1, ptr %has_width
  %in.char = icmp eq i8 %g, 99
  %in.skip = or i1 %in.width, %in.char
  br i1 %in.skip, label %in.copy, label %in.limit
in.limit:
  %in.room.n = trunc i64 %in.room to i32
  %in.most = sub i32 %in.room.n, 1
  %in.length = load i64, ptr %length
  %in.to = getelementptr i8, ptr %text, i64 %in.length
  %in.digits = call i32 (ptr, i64, ptr, ...) @snprintf(ptr %in.to, i64 16, ptr @decimal, i32 %in.most)
  %in.digits.w = zext i32 %in.digits to i64
  %in.after = add i64 %in.length, %in.digits.w
  store i64 %in.after, ptr %length
  br label %in.copy
in.copy:
  call void @append(ptr %f, ptr %length, i8 %g)
  %is_set = icmp eq i8 %g, 91
  br i1 %is_set, label %set.first, label %loop
set.first:
  ; `]` is part of the set if it comes first, or after `^`.
  %sf = load i64, ptr %at
  %sf.p = getelementptr i8, ptr %from, i64 %sf
  %sf.c = load i8, ptr %sf.p
  %sf.not = icmp eq i8 %sf.c, 94
  %sf.1 = add i64 %sf, 1
  br i1 %sf.not, label %set.not, label %set.bracket
set.not:
  store i64 %sf.1, ptr %at
  call void @append(ptr %f, ptr %length, i8 94)
  br label %set.bracket
set.bracket:
  %sb = load i64, ptr %at
  %sb.p = getelementptr i8, ptr %from, i64 %sb
  %sb.c = load i8, ptr %sb.p
  %sb.1 = add i64 %sb, 1
  %sb.is = icmp eq i8 %sb.c, 93
  br i1 %sb.is, label %set.keep, label %set.rest
set.keep:
  store i64 %sb.1, ptr %at
  call void @append(ptr %f, ptr %length, i8 93)
  br label %set.rest
set.rest:
  %sr = load i64, ptr %at
  %sr.p = getelementptr i8, ptr %from, i64 %sr
  %sr.c = load i8, ptr %sr.p
  %sr.1 = add i64 %sr, 1
  %sr.end = icmp eq i8 %sr.c, 0
  br i1 %sr.end, label %loop, label %set.put
set.put:
  store i64 %sr.1, ptr %at
  call void @append(ptr %f, ptr %length, i8 %sr.c)
  %sr.close = icmp eq i8 %sr.c, 93
  br i1 %sr.close, label %loop, label %set.rest
}

define internal void @discard(ptr %f) {
entry:
  %text = load ptr, ptr %f
  call void @free(ptr %text)
  %slots.p = getelementptr %format, ptr %f, i64 0, i32 1
  %slots = load ptr, ptr %slots.p
  call void @free(ptr %slots)
  %owned.p = getelementptr %format, ptr %f, i64 0, i32 2
  %owned = load ptr, ptr %owned.p
  %count.p = getelementptr %format, ptr %f, i64 0, i32 4
  %count = load i64, ptr %count.p
  br label %loop
loop:
  %n = phi i64 [ 0, %entry ], [ %n.1, %one ]
  %end = icmp eq i64 %n, %count
  br i1 %end, label %done, label %one
one:
  %p = getelementptr ptr, ptr %owned, i64 %n
  %s = load ptr, ptr %p
  call void @free(ptr %s)
  %n.1 = add i64 %n, 1
  br label %loop
done:
  call void @free(ptr %owned)
  ret void
}

; ---- Output ----------------------------------------------------------------

; The formatted text, to be freed, and its length. Null if it is impossible.
define internal ptr @render(ptr %format, ptr %slots, i32 %kind, ptr %length) {
  %f = alloca %format
  %room = alloca [32 x i8], align 8
  %result = alloca ptr
  store ptr null, ptr %result
  call void @rewrite(ptr %f, ptr %format, ptr %slots, i32 %kind)
  %text = load ptr, ptr %f
  %new.p = getelementptr %format, ptr %f, i64 0, i32 1
  %new = load ptr, ptr %new.p
  %va = call ptr @arguments(ptr %new, ptr %room)
  %n = call i32 @vasprintf(ptr %result, ptr %text, ptr %va)
  call void @discard(ptr %f)
  %bad = icmp slt i32 %n, 0
  %n.w = sext i32 %n to i64
  store i64 %n.w, ptr %length
  %r = load ptr, ptr %result
  %s = select i1 %bad, ptr null, ptr %r
  ret ptr %s
}

define internal i32 @to_file(ptr %file, ptr %format, ptr %slots, i32 %kind) {
  %length = alloca i64
  %s = call ptr @render(ptr %format, ptr %slots, i32 %kind, ptr %length)
  %bad = icmp eq ptr %s, null
  br i1 %bad, label %no, label %yes
no:
  ret i32 -1
yes:
  %n = load i64, ptr %length
  %w = call i64 @fwrite(ptr %s, i64 1, i64 %n, ptr %file)
  call void @free(ptr %s)
  %r = trunc i64 %n to i32
  ret i32 %r
}

; What happens to text that does not fit:
;   0  it is cut, without an end; the result is -1
;   1  it is cut; the result is the length it would have
;   2  nothing is written; the result is -1
;   3  it is cut; the result is -1
define internal i32 @to_buffer(ptr %to, i64 %room, i32 %style, i1 %wide, ptr %format, ptr %slots, i32 %kind) {
  %length = alloca i64
  %s = call ptr @render(ptr %format, ptr %slots, i32 %kind, ptr %length)
  %bad = icmp eq ptr %s, null
  br i1 %bad, label %no, label %yes
no:
  ret i32 -1
yes:
  %bytes = load i64, ptr %length
  %units = call i64 @bl.to_utf16(ptr %s, i64 %bytes, ptr null, i64 0)
  %n = select i1 %wide, i64 %units, i64 %bytes
  %n.r = trunc i64 %n to i32
  %nowhere = icmp eq ptr %to, null
  %no_room = icmp eq i64 %room, 0
  %nothing = or i1 %nowhere, %no_room
  br i1 %nothing, label %only_length, label %some
only_length:
  call void @free(ptr %s)
  %old = icmp eq i32 %style, 0
  %cut0 = and i1 %no_room, %old
  %keep = xor i1 %nowhere, true
  %short0 = and i1 %cut0, %keep
  %r0 = select i1 %short0, i32 -1, i32 %n.r
  ret i32 %r0
some:
  %last = sub i64 %room, 1
  %fits = icmp ult i64 %n, %room
  %exact = icmp eq i64 %n, %room
  %style.0 = icmp eq i32 %style, 0
  %style.1 = icmp eq i32 %style, 1
  %style.2 = icmp eq i32 %style, 2
  ; How much goes there if it is cut, and what the result is then.
  %cut.0 = select i1 %style.0, i64 %room, i64 %last
  %cut = select i1 %style.2, i64 0, i64 %cut.0
  %m = select i1 %fits, i64 %n, i64 %cut
  %exact.0 = and i1 %exact, %style.0
  %good.0 = or i1 %fits, %exact.0
  %good = or i1 %good.0, %style.1
  %r = select i1 %good, i32 %n.r, i32 -1
  br i1 %wide, label %w, label %a
w:
  %c = call i64 @bl.to_utf16(ptr %s, i64 %bytes, ptr %to, i64 %m)
  %w.end = getelementptr i16, ptr %to, i64 %m
  %w.room = icmp ult i64 %m, %room
  br i1 %w.room, label %w.close, label %done
w.close:
  store i16 0, ptr %w.end, align 1
  br label %done
a:
  call void @llvm.memcpy.p0.p0.i64(ptr %to, ptr %s, i64 %m, i1 false)
  %a.end = getelementptr i8, ptr %to, i64 %m
  %a.room = icmp ult i64 %m, %room
  br i1 %a.room, label %a.close, label %done
a.close:
  store i8 0, ptr %a.end
  br label %done
done:
  call void @free(ptr %s)
  ret i32 %r
}

define i32 @stdio.print(ptr %format, ptr %slots) {
  %f = load ptr, ptr @__stdoutp
  %r = call i32 @to_file(ptr %f, ptr %format, ptr %slots, i32 0)
  ret i32 %r
}
define i32 @stdio.print_w(ptr %format, ptr %slots) {
  %f = load ptr, ptr @__stdoutp
  %r = call i32 @to_file(ptr %f, ptr %format, ptr %slots, i32 1)
  ret i32 %r
}
define i32 @stdio.print_file(ptr %f, ptr %format, ptr %slots) {
  %r = call i32 @to_file(ptr %f, ptr %format, ptr %slots, i32 0)
  ret i32 %r
}
define i32 @stdio.print_file_w(ptr %f, ptr %format, ptr %slots) {
  %r = call i32 @to_file(ptr %f, ptr %format, ptr %slots, i32 1)
  ret i32 %r
}
define i32 @stdio.length(ptr %format, ptr %slots) {
  %r = call i32 @to_buffer(ptr null, i64 0, i32 1, i1 false, ptr %format, ptr %slots, i32 0)
  ret i32 %r
}
define i32 @stdio.length_w(ptr %format, ptr %slots) {
  %r = call i32 @to_buffer(ptr null, i64 0, i32 1, i1 true, ptr %format, ptr %slots, i32 1)
  ret i32 %r
}
define i32 @stdio.format(ptr %to, ptr %format, ptr %slots) {
  %r = call i32 @to_buffer(ptr %to, i64 -1, i32 1, i1 false, ptr %format, ptr %slots, i32 0)
  ret i32 %r
}
define i32 @stdio.format_old(ptr %to, i64 %room, ptr %format, ptr %slots) {
  %r = call i32 @to_buffer(ptr %to, i64 %room, i32 0, i1 false, ptr %format, ptr %slots, i32 0)
  ret i32 %r
}
define i32 @stdio.format_new(ptr %to, i64 %room, ptr %format, ptr %slots) {
  %r = call i32 @to_buffer(ptr %to, i64 %room, i32 1, i1 false, ptr %format, ptr %slots, i32 0)
  ret i32 %r
}
define i32 @stdio.format_safe(ptr %to, i64 %room, ptr %format, ptr %slots) {
  %r = call i32 @to_buffer(ptr %to, i64 %room, i32 2, i1 false, ptr %format, ptr %slots, i32 0)
  ret i32 %r
}
; At most `most` characters; more than fit is an error, unless `most` is -1.
define i32 @stdio.format_most(ptr %to, i64 %room, i64 %most, ptr %format, ptr %slots) {
  %most.z = add i64 %most, 1
  %cuts = icmp ult i64 %most, %room
  %all = icmp eq i64 %most, -1
  %size = select i1 %cuts, i64 %most.z, i64 %room
  %may = or i1 %cuts, %all
  %style = select i1 %may, i32 3, i32 2
  %r = call i32 @to_buffer(ptr %to, i64 %size, i32 %style, i1 false, ptr %format, ptr %slots, i32 0)
  ret i32 %r
}
define i32 @stdio.format_w(ptr %to, ptr %format, ptr %slots) {
  %r = call i32 @to_buffer(ptr %to, i64 -1, i32 1, i1 true, ptr %format, ptr %slots, i32 1)
  ret i32 %r
}
define i32 @stdio.format_old_w(ptr %to, i64 %room, ptr %format, ptr %slots) {
  %r = call i32 @to_buffer(ptr %to, i64 %room, i32 0, i1 true, ptr %format, ptr %slots, i32 1)
  ret i32 %r
}
define i32 @stdio.format_safe_w(ptr %to, i64 %room, ptr %format, ptr %slots) {
  %r = call i32 @to_buffer(ptr %to, i64 %room, i32 2, i1 true, ptr %format, ptr %slots, i32 1)
  ret i32 %r
}
; At most `most` characters; more than fit is an error, unless `most` is -1.
define i32 @stdio.format_most_w(ptr %to, i64 %room, i64 %most, ptr %format, ptr %slots) {
  %most.z = add i64 %most, 1
  %cuts = icmp ult i64 %most, %room
  %all = icmp eq i64 %most, -1
  %size = select i1 %cuts, i64 %most.z, i64 %room
  %may = or i1 %cuts, %all
  %style = select i1 %may, i32 3, i32 2
  %r = call i32 @to_buffer(ptr %to, i64 %size, i32 %style, i1 true, ptr %format, ptr %slots, i32 1)
  ret i32 %r
}

; Options of the universal C runtime: 1 is the style of _vsnprintf, 2 that of
; vsnprintf, and 4 makes %s wide in wide formats.
define internal i32 @common(i64 %options, ptr %to, i64 %room, i1 %wide, ptr %format, ptr %slots) {
  %b0 = and i64 %options, 1
  %b1 = and i64 %options, 2
  %is0 = icmp ne i64 %b0, 0
  %is1 = icmp ne i64 %b1, 0
  %s1 = select i1 %is1, i32 1, i32 3
  %style = select i1 %is0, i32 0, i32 %s1
  %kind = call i32 @wide_kind(i64 %options, i1 %wide)
  %r = call i32 @to_buffer(ptr %to, i64 %room, i32 %style, i1 %wide, ptr %format, ptr %slots, i32 %kind)
  ret i32 %r
}
define internal i32 @wide_kind(i64 %options, i1 %wide) {
  %b = and i64 %options, 4
  %legacy = icmp ne i64 %b, 0
  %is = and i1 %legacy, %wide
  %kind = zext i1 %is to i32
  ret i32 %kind
}
define i32 @stdio.common(i64 %options, ptr %to, i64 %room, ptr %format, ptr %locale, ptr %slots) {
  %r = call i32 @common(i64 %options, ptr %to, i64 %room, i1 false, ptr %format, ptr %slots)
  ret i32 %r
}
define i32 @stdio.common_w(i64 %options, ptr %to, i64 %room, ptr %format, ptr %locale, ptr %slots) {
  %r = call i32 @common(i64 %options, ptr %to, i64 %room, i1 true, ptr %format, ptr %slots)
  ret i32 %r
}
define i32 @stdio.common_safe(i64 %options, ptr %to, i64 %room, ptr %format, ptr %locale, ptr %slots) {
  %r = call i32 @stdio.format_safe(ptr %to, i64 %room, ptr %format, ptr %slots)
  ret i32 %r
}
define i32 @stdio.common_safe_w(i64 %options, ptr %to, i64 %room, ptr %format, ptr %locale, ptr %slots) {
  %kind = call i32 @wide_kind(i64 %options, i1 true)
  %r = call i32 @to_buffer(ptr %to, i64 %room, i32 2, i1 true, ptr %format, ptr %slots, i32 %kind)
  ret i32 %r
}
define i32 @stdio.common_most(i64 %options, ptr %to, i64 %room, i64 %most, ptr %format, ptr %locale, ptr %slots) {
  %r = call i32 @stdio.format_most(ptr %to, i64 %room, i64 %most, ptr %format, ptr %slots)
  ret i32 %r
}
define i32 @stdio.common_most_w(i64 %options, ptr %to, i64 %room, i64 %most, ptr %format, ptr %locale, ptr %slots) {
  %r = call i32 @stdio.format_most_w(ptr %to, i64 %room, i64 %most, ptr %format, ptr %slots)
  ret i32 %r
}
define i32 @stdio.common_file(i64 %options, ptr %f, ptr %format, ptr %locale, ptr %slots) {
  %r = call i32 @to_file(ptr %f, ptr %format, ptr %slots, i32 0)
  ret i32 %r
}
define i32 @stdio.common_file_w(i64 %options, ptr %f, ptr %format, ptr %locale, ptr %slots) {
  %kind = call i32 @wide_kind(i64 %options, i1 true)
  %r = call i32 @to_file(ptr %f, ptr %format, ptr %slots, i32 %kind)
  ret i32 %r
}

; ---- Input -----------------------------------------------------------------

; From text, or from a file if there is one.
define internal i32 @scan(ptr %file, ptr %from, ptr %format, ptr %slots, i32 %kind) {
  %f = alloca %format
  %room = alloca [32 x i8], align 8
  call void @rewrite(ptr %f, ptr %format, ptr %slots, i32 %kind)
  %text = load ptr, ptr %f
  %new.p = getelementptr %format, ptr %f, i64 0, i32 1
  %new = load ptr, ptr %new.p
  %va = call ptr @arguments(ptr %new, ptr %room)
  %is_text = icmp eq ptr %file, null
  br i1 %is_text, label %t, label %s
t:
  %r.t = call i32 @vsscanf(ptr %from, ptr %text, ptr %va)
  br label %done
s:
  %r.s = call i32 @vfscanf(ptr %file, ptr %text, ptr %va)
  br label %done
done:
  %r = phi i32 [ %r.t, %t ], [ %r.s, %s ]
  call void @discard(ptr %f)
  ret i32 %r
}
define i32 @stdio.scan(ptr %from, ptr %format, ptr %slots) {
  %r = call i32 @scan(ptr null, ptr %from, ptr %format, ptr %slots, i32 2)
  ret i32 %r
}
define i32 @stdio.scan_file(ptr %f, ptr %format, ptr %slots) {
  %r = call i32 @scan(ptr %f, ptr null, ptr %format, ptr %slots, i32 2)
  ret i32 %r
}
define i32 @stdio.scan_in(ptr %format, ptr %slots) {
  %f = load ptr, ptr @__stdinp
  %r = call i32 @scan(ptr %f, ptr null, ptr %format, ptr %slots, i32 2)
  ret i32 %r
}
; Option 1 asks for buffer sizes.
define internal i32 @scan_kind(i64 %options) {
  %b = and i64 %options, 1
  %safe = icmp ne i64 %b, 0
  %kind = select i1 %safe, i32 6, i32 2
  ret i32 %kind
}
define i32 @stdio.common_scan(i64 %options, ptr %from, i64 %length, ptr %format, ptr %locale, ptr %slots) {
  %kind = call i32 @scan_kind(i64 %options)
  %r = call i32 @scan(ptr null, ptr %from, ptr %format, ptr %slots, i32 %kind)
  ret i32 %r
}
define i32 @stdio.common_scan_file(i64 %options, ptr %f, ptr %format, ptr %locale, ptr %slots) {
  %kind = call i32 @scan_kind(i64 %options)
  %r = call i32 @scan(ptr %f, ptr null, ptr %format, ptr %slots, i32 %kind)
  ret i32 %r
}
