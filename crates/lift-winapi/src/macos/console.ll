; The console: the terminal, or whatever the standard streams lead to.
;
;= i64 GetStdHandle(i32) = console.handle
;= i32 SetStdHandle(i32, i64) = console.set_handle
;= i32 WriteConsoleA(i64, ptr, i32, ptr) = console.write blocks
;= i32 WriteConsoleW(i64, ptr, i32, ptr) = console.write_w blocks
;= i32 ReadConsoleA(i64, ptr, i32, ptr) = console.read blocks
;= i32 ReadConsoleW(i64, ptr, i32, ptr) = console.read_w blocks
;= i32 FillConsoleOutputCharacterW(i64, i16, i32, i32, ptr) = console.fill
;= ok ReadConsoleInputW(i64, ptr, i32, ptr) = console.read_key
;= i32 GetConsoleMode(i64, ptr) = console.mode
;= i32 SetConsoleMode(i64, i32) = console.set_mode
;= i32 GetConsoleCP|GetConsoleOutputCP() => 65001
;= i32 SetConsoleCP|SetConsoleOutputCP(i32) => 1
;= i32 SetConsoleTitleA(ptr) = console.title
;= i32 SetConsoleTitleW(wstr) = console.title
;= i32 SetConsoleCtrlHandler(ptr, i32) => 1
;= i32 GetConsoleScreenBufferInfo(i64, ptr) = console.information
;= i32 SetConsoleTextAttribute(i64, i32) = console.colour
;= i32 SetConsoleCursorPosition(i64, i32) = console.move
;= i32 FlushConsoleInputBuffer(i64) = console.flush_input
;= void OutputDebugStringA(ptr) = console.debug
;= void OutputDebugStringW(wstr) = console.debug
;= ptr GetConsoleWindow() => 0

@handles = internal global [3 x i64] [i64 4, i64 8, i64 12]
@title = private constant [8 x i8] c"\1B]0;%s\07\00"
@position = private constant [9 x i8] c"\1B[%u;%uH\00"
@colours = private constant [12 x i8] c"\1B[%u;%u;%um\00"
@debug = private constant [22 x i8] c"BINLIFT_DEBUG_STRINGS\00"
@text = private constant [3 x i8] c"%s\00"

declare void @bl.error(i32)
declare void @bl.fail()
declare i64 @bl.to_utf8(ptr, i64, ptr, i64)
declare i64 @bl.to_utf16(ptr, i64, ptr, i64)
declare i32 @isatty(i32)
declare i32 @ioctl(i32, i64, ...)
declare i32 @tcflush(i32, i32)
declare i64 @read(i32, ptr, i64)
declare i64 @write(i32, ptr, i64)
declare i32 @dprintf(i32, ptr, ...)
declare ptr @getenv(ptr)
declare ptr @malloc(i64)
declare void @free(ptr)
declare void @llvm.memset.p0.i64(ptr, i8, i64, i1)

define internal i32 @descriptor(i64 %h) alwaysinline {
  %n = lshr i64 %h, 2
  %fd = sub i64 %n, 1
  %r = trunc i64 %fd to i32
  ret i32 %r
}

; -10 is the input, -11 the output, -12 the errors.
define i64 @console.handle(i32 %which) {
  %neg = sub i32 -10, %which
  %known = icmp ult i32 %neg, 3
  br i1 %known, label %yes, label %no
yes:
  %n = zext i32 %neg to i64
  %p = getelementptr i64, ptr @handles, i64 %n
  %h = load i64, ptr %p
  ret i64 %h
no:
  call void @bl.error(i32 87)
  ret i64 -1
}
define i32 @console.set_handle(i32 %which, i64 %h) {
  %neg = sub i32 -10, %which
  %known = icmp ult i32 %neg, 3
  br i1 %known, label %yes, label %no
yes:
  %n = zext i32 %neg to i64
  %p = getelementptr i64, ptr @handles, i64 %n
  store i64 %h, ptr %p
  ret i32 1
no:
  call void @bl.error(i32 87)
  ret i32 0
}

define internal i32 @put(i32 %fd, ptr %from, i64 %size) {
entry:
  br label %loop
loop:
  %n = phi i64 [ 0, %entry ], [ %n.next, %more ]
  %left = sub i64 %size, %n
  %done = icmp eq i64 %left, 0
  br i1 %done, label %yes, label %some
some:
  %p = getelementptr i8, ptr %from, i64 %n
  %w = call i64 @write(i32 %fd, ptr %p, i64 %left)
  %bad = icmp sle i64 %w, 0
  br i1 %bad, label %no, label %more
more:
  %n.next = add i64 %n, %w
  br label %loop
yes:
  ret i32 1
no:
  call void @bl.fail()
  ret i32 0
}
define internal void @tell(ptr %count, i32 %n) {
  %wanted = icmp ne ptr %count, null
  br i1 %wanted, label %store, label %done
store:
  store i32 %n, ptr %count
  br label %done
done:
  ret void
}

define i32 @console.write(i64 %h, ptr %from, i32 %n, ptr %count) {
  %fd = call i32 @descriptor(i64 %h)
  %size = zext i32 %n to i64
  %r = call i32 @put(i32 %fd, ptr %from, i64 %size)
  call void @tell(ptr %count, i32 %n)
  ret i32 %r
}
define i32 @console.write_w(i64 %h, ptr %from, i32 %n, ptr %count) {
  %fd = call i32 @descriptor(i64 %h)
  %units = zext i32 %n to i64
  %size = call i64 @bl.to_utf8(ptr %from, i64 %units, ptr null, i64 0)
  %b = call ptr @malloc(i64 %size)
  %c = call i64 @bl.to_utf8(ptr %from, i64 %units, ptr %b, i64 %size)
  %r = call i32 @put(i32 %fd, ptr %b, i64 %size)
  call void @free(ptr %b)
  call void @tell(ptr %count, i32 %n)
  ret i32 %r
}

define i32 @console.read(i64 %h, ptr %to, i32 %room, ptr %count) {
  %fd = call i32 @descriptor(i64 %h)
  %size = zext i32 %room to i64
  %n = call i64 @read(i32 %fd, ptr %to, i64 %size)
  %bad = icmp slt i64 %n, 0
  br i1 %bad, label %failed, label %good
failed:
  call void @bl.fail()
  ret i32 0
good:
  %n.n = trunc i64 %n to i32
  call void @tell(ptr %count, i32 %n.n)
  ret i32 1
}
define i32 @console.read_w(i64 %h, ptr %to, i32 %room, ptr %count) {
  %fd = call i32 @descriptor(i64 %h)
  ; No byte becomes more than one unit.
  %size = zext i32 %room to i64
  %b = call ptr @malloc(i64 %size)
  %n = call i64 @read(i32 %fd, ptr %b, i64 %size)
  %bad = icmp slt i64 %n, 0
  br i1 %bad, label %failed, label %good
failed:
  call void @bl.fail()
  call void @free(ptr %b)
  ret i32 0
good:
  %u = call i64 @bl.to_utf16(ptr %b, i64 %n, ptr %to, i64 %size)
  call void @free(ptr %b)
  %u.n = trunc i64 %u to i32
  call void @tell(ptr %count, i32 %u.n)
  ret i32 1
}

; Fails for files and pipes, by which programs tell them from the console.
define i32 @console.mode(i64 %h, ptr %mode) {
  %fd = call i32 @descriptor(i64 %h)
  %t = call i32 @isatty(i32 %fd)
  %yes = icmp ne i32 %t, 0
  br i1 %yes, label %good, label %bad
good:
  ; Lines, echo and Control-C for the input; wrapping and escapes for output.


  store i32 7, ptr %mode
  ret i32 1
bad:
  call void @bl.error(i32 6)
  ret i32 0
}
define i32 @console.set_mode(i64 %h, i32 %mode) {
  %fd = call i32 @descriptor(i64 %h)
  %t = call i32 @isatty(i32 %fd)
  %yes = icmp ne i32 %t, 0
  br i1 %yes, label %good, label %bad
good:
  ret i32 1
bad:
  call void @bl.error(i32 6)
  ret i32 0
}

define internal i1 @terminal() {
  %t = call i32 @isatty(i32 1)
  %yes = icmp ne i32 %t, 0
  ret i1 %yes
}

define i32 @console.title(ptr %s) {
  %t = call i1 @terminal()
  br i1 %t, label %print, label %done
print:
  %p = call i32 (i32, ptr, ...) @dprintf(i32 1, ptr @title, ptr %s)
  br label %done
done:
  ret i32 1
}

; CONSOLE_SCREEN_BUFFER_INFO: size, cursor, colours, window, largest window.
define i32 @console.information(i64 %h, ptr %to) {
  %w = alloca [4 x i16]
  %fd = call i32 @descriptor(i64 %h)
  ; TIOCGWINSZ gives rows, then columns.
  %r = call i32 (i32, i64, ...) @ioctl(i32 %fd, i64 1074295912, ptr %w)
  %bad = icmp ne i32 %r, 0
  br i1 %bad, label %failed, label %good
failed:
  call void @bl.error(i32 6)
  ret i32 0
good:
  %rows = load i16, ptr %w
  %columns.p = getelementptr i16, ptr %w, i64 1
  %columns = load i16, ptr %columns.p
  call void @llvm.memset.p0.i64(ptr %to, i8 0, i64 22, i1 false)
  store i16 %columns, ptr %to
  %p1 = getelementptr i16, ptr %to, i64 1
  store i16 %rows, ptr %p1
  %p4 = getelementptr i16, ptr %to, i64 4
  store i16 7, ptr %p4
  %right = sub i16 %columns, 1
  %p7 = getelementptr i16, ptr %to, i64 7
  store i16 %right, ptr %p7
  %bottom = sub i16 %rows, 1
  %p8 = getelementptr i16, ptr %to, i64 8
  store i16 %bottom, ptr %p8
  %p9 = getelementptr i16, ptr %to, i64 9
  store i16 %columns, ptr %p9
  %p10 = getelementptr i16, ptr %to, i64 10
  store i16 %rows, ptr %p10
  ret i32 1
}

; Blue, green, red and bright are bits 0 to 3; terminals have red and blue the
; other way round.
define internal i32 @swap(i32 %c) {
  %b = and i32 %c, 1
  %b.up = shl i32 %b, 2
  %g = and i32 %c, 2
  %r = lshr i32 %c, 2
  %r.b = and i32 %r, 1
  %s = or i32 %b.up, %g
  %v = or i32 %s, %r.b
  ret i32 %v
}
define i32 @console.colour(i64 %h, i32 %a) {
  %fd = call i32 @descriptor(i64 %h)
  %t = call i32 @isatty(i32 %fd)
  %yes = icmp ne i32 %t, 0
  br i1 %yes, label %print, label %done
print:
  ; Grey on black is what terminals call the default.
  %low = and i32 %a, 255
  %usual = icmp eq i32 %low, 7
  %f = call i32 @swap(i32 %a)
  %bright = and i32 %a, 8
  %is_bright = icmp ne i32 %bright, 0
  %f.base = select i1 %is_bright, i32 90, i32 30
  %f.c = add i32 %f.base, %f
  %back = lshr i32 %a, 4
  %b = call i32 @swap(i32 %back)
  %b.bright = and i32 %back, 8
  %b.is_bright = icmp ne i32 %b.bright, 0
  %b.base = select i1 %b.is_bright, i32 100, i32 40
  %b.c = add i32 %b.base, %b
  %black = icmp eq i32 %b.c, 40
  %b.d = select i1 %black, i32 49, i32 %b.c
  %f.d = select i1 %usual, i32 39, i32 %f.c
  %p = call i32 (i32, ptr, ...) @dprintf(i32 %fd, ptr @colours, i32 0, i32 %f.d, i32 %b.d)
  br label %done
done:
  ret i32 1
}

; A COORD has the column in the low half.
define i32 @console.move(i64 %h, i32 %at) {
  %fd = call i32 @descriptor(i64 %h)
  %t = call i32 @isatty(i32 %fd)
  %yes = icmp ne i32 %t, 0
  br i1 %yes, label %print, label %done
print:
  %x = and i32 %at, 65535
  %y = lshr i32 %at, 16
  %x.1 = add i32 %x, 1
  %y.1 = add i32 %y, 1
  %p = call i32 (i32, ptr, ...) @dprintf(i32 %fd, ptr @position, i32 %y.1, i32 %x.1)
  br label %done
done:
  ret i32 1
}

define i32 @console.flush_input(i64 %h) {
  %fd = call i32 @descriptor(i64 %h)
  %r = call i32 @tcflush(i32 %fd, i32 1)
  ret i32 1
}

; Nobody listens, unless $BINLIFT_DEBUG_STRINGS is set.
define void @console.debug(ptr %s) {
  %e = call ptr @getenv(ptr @debug)
  %off = icmp eq ptr %e, null
  br i1 %off, label %done, label %print
print:
  %p = call i32 (i32, ptr, ...) @dprintf(i32 2, ptr @text, ptr %s)
  br label %done
done:
  ret void
}

; The terminal keeps its own picture; there is nothing to fill.
define i32 @console.fill(i64 %h, i16 %c, i32 %n, i32 %at, ptr %written) {
  store i32 %n, ptr %written
  ret i32 1
}

; A key press for one byte of input.
define i32 @console.read_key(i64 %h, ptr %to, i32 %room, ptr %count) {
  %c = alloca i8
  %r = call i64 @read(i32 0, ptr %c, i64 1)
  %got = icmp eq i64 %r, 1
  br i1 %got, label %key, label %end
key:
  call void @llvm.memset.p0.i64(ptr %to, i8 0, i64 20, i1 false)
  store i16 1, ptr %to
  %down = getelementptr i8, ptr %to, i64 4
  store i32 1, ptr %down
  %repeat = getelementptr i8, ptr %to, i64 8
  store i16 1, ptr %repeat
  %b = load i8, ptr %c
  %newline = icmp eq i8 %b, 10
  %b.n = select i1 %newline, i8 13, i8 %b
  %w = zext i8 %b.n to i16
  %vk = getelementptr i8, ptr %to, i64 10
  store i16 %w, ptr %vk
  %char = getelementptr i8, ptr %to, i64 14
  store i16 %w, ptr %char
  store i32 1, ptr %count
  ret i32 0
end:
  store i32 0, ptr %count
  ret i32 -1
}
