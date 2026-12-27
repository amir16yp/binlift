; Clocks and dates. A FILETIME counts 100 ns since 1601.
;
;= void Sleep(i32) = time.sleep blocks
;= i32 SleepEx(i32, i32) = time.sleep_ex blocks
;= void GetSystemTimeAsFileTime|GetSystemTimePreciseAsFileTime(ptr) = time.file_time
;= i32 QueryPerformanceCounter(ptr) = time.counter
;= i32 QueryPerformanceFrequency(ptr) = time.frequency
;= i32 GetTickCount|timeGetTime() = time.ticks
;= i64 GetTickCount64() = time.ticks_64
;= i32 timeBeginPeriod|timeEndPeriod(i32) => 0
;= void GetSystemTime(ptr) = time.system
;= void GetLocalTime(ptr) = time.local
;= i32 FileTimeToSystemTime(ptr, ptr) = time.to_system
;= i32 SystemTimeToFileTime(ptr, ptr) = time.from_system
;= i32 FileTimeToLocalFileTime(ptr, ptr) = time.to_local
;= i32 GetTimeZoneInformation(ptr) = time.zone

declare i32 @nanosleep(ptr, ptr)
declare i32 @sched_yield()
declare i64 @clock_gettime_nsec_np(i32)
declare ptr @gmtime_r(ptr, ptr)
declare ptr @localtime_r(ptr, ptr)
declare i64 @timegm(ptr)
declare i64 @time(ptr)
declare void @llvm.memset.p0.i64(ptr, i8, i64, i1)

define void @time.sleep(i32 %ms) {
  %t = alloca { i64, i64 }
  %none = icmp eq i32 %ms, 0
  br i1 %none, label %yield, label %some
yield:
  %y = call i32 @sched_yield()
  ret void
some:
  %w = zext i32 %ms to i64
  %s = udiv i64 %w, 1000
  %rest = urem i64 %w, 1000
  %ns = mul i64 %rest, 1000000
  store i64 %s, ptr %t
  %ns.p = getelementptr i64, ptr %t, i64 1
  store i64 %ns, ptr %ns.p
  br label %again
again:
  ; A signal ends it early and leaves what remains.
  %r = call i32 @nanosleep(ptr %t, ptr %t)
  %early = icmp ne i32 %r, 0
  br i1 %early, label %again, label %done
done:
  ret void
}
define i32 @time.sleep_ex(i32 %ms, i32 %alertable) {
  call void @time.sleep(i32 %ms)
  ret i32 0
}

define internal i64 @now() {
  %ns = call i64 @clock_gettime_nsec_np(i32 0)
  %t = udiv i64 %ns, 100
  %r = add i64 %t, 116444736000000000
  ret i64 %r
}
define void @time.file_time(ptr %to) {
  %t = call i64 @now()
  store i64 %t, ptr %to, align 4
  ret void
}

; 10 MHz, as on Windows.
define i32 @time.counter(ptr %to) {
  %ns = call i64 @clock_gettime_nsec_np(i32 8)
  %t = udiv i64 %ns, 100
  store i64 %t, ptr %to
  ret i32 1
}
define i32 @time.frequency(ptr %to) {
  store i64 10000000, ptr %to
  ret i32 1
}
define i64 @time.ticks_64() {
  %ns = call i64 @clock_gettime_nsec_np(i32 8)
  %ms = udiv i64 %ns, 1000000
  ret i64 %ms
}
define i32 @time.ticks() {
  %ms = call i64 @time.ticks_64()
  %r = trunc i64 %ms to i32
  ret i32 %r
}

; SYSTEMTIME from a struct tm: year, month, day of the week, day, hour, minute,
; second, millisecond.
define internal void @fill(ptr %tm, i64 %ms, ptr %to) {
  %year.p = getelementptr i32, ptr %tm, i64 5
  %year = load i32, ptr %year.p
  %year.f = add i32 %year, 1900
  %month.p = getelementptr i32, ptr %tm, i64 4
  %month = load i32, ptr %month.p
  %month.1 = add i32 %month, 1
  %weekday.p = getelementptr i32, ptr %tm, i64 6
  %weekday = load i32, ptr %weekday.p
  %day.p = getelementptr i32, ptr %tm, i64 3
  %day = load i32, ptr %day.p
  %hour.p = getelementptr i32, ptr %tm, i64 2
  %hour = load i32, ptr %hour.p
  %minute.p = getelementptr i32, ptr %tm, i64 1
  %minute = load i32, ptr %minute.p
  %second = load i32, ptr %tm
  %ms.n = trunc i64 %ms to i32
  call void @half(ptr %to, i64 0, i32 %year.f)
  call void @half(ptr %to, i64 1, i32 %month.1)
  call void @half(ptr %to, i64 2, i32 %weekday)
  call void @half(ptr %to, i64 3, i32 %day)
  call void @half(ptr %to, i64 4, i32 %hour)
  call void @half(ptr %to, i64 5, i32 %minute)
  call void @half(ptr %to, i64 6, i32 %second)
  call void @half(ptr %to, i64 7, i32 %ms.n)
  ret void
}
define internal void @half(ptr %to, i64 %n, i32 %v) alwaysinline {
  %p = getelementptr i16, ptr %to, i64 %n
  %h = trunc i32 %v to i16
  store i16 %h, ptr %p
  ret void
}
; The field %n of a SYSTEMTIME into that of a struct tm.
define internal void @field(ptr %from, i64 %n, ptr %tm, i64 %m, i32 %less) alwaysinline {
  %p = getelementptr i16, ptr %from, i64 %n
  %h = load i16, ptr %p
  %w = zext i16 %h to i32
  %v = sub i32 %w, %less
  %q = getelementptr i32, ptr %tm, i64 %m
  store i32 %v, ptr %q
  ret void
}

define internal void @split(i64 %t, ptr %to, i1 %local) {
  %tm = alloca [56 x i8], align 8
  %s.p = alloca i64
  %unix = sub i64 %t, 116444736000000000
  ; Rounded down, for times before 1970.
  %r0 = srem i64 %unix, 10000000
  %negative = icmp slt i64 %r0, 0
  %r1 = add i64 %r0, 10000000
  %rest = select i1 %negative, i64 %r1, i64 %r0
  %whole = sub i64 %unix, %rest
  %s = sdiv i64 %whole, 10000000
  store i64 %s, ptr %s.p
  %ms = udiv i64 %rest, 10000
  br i1 %local, label %l, label %g
l:
  %r.l = call ptr @localtime_r(ptr %s.p, ptr %tm)
  br label %done
g:
  %r.g = call ptr @gmtime_r(ptr %s.p, ptr %tm)
  br label %done
done:
  call void @fill(ptr %tm, i64 %ms, ptr %to)
  ret void
}

define void @time.system(ptr %to) {
  %t = call i64 @now()
  call void @split(i64 %t, ptr %to, i1 false)
  ret void
}
define void @time.local(ptr %to) {
  %t = call i64 @now()
  call void @split(i64 %t, ptr %to, i1 true)
  ret void
}
define i32 @time.to_system(ptr %from, ptr %to) {
  %t = load i64, ptr %from, align 4
  call void @split(i64 %t, ptr %to, i1 false)
  ret i32 1
}
define i32 @time.from_system(ptr %from, ptr %to) {
  %tm = alloca [56 x i8], align 8
  call void @llvm.memset.p0.i64(ptr %tm, i8 0, i64 56, i1 false)
  call void @field(ptr %from, i64 0, ptr %tm, i64 5, i32 1900)
  call void @field(ptr %from, i64 1, ptr %tm, i64 4, i32 1)
  call void @field(ptr %from, i64 3, ptr %tm, i64 3, i32 0)
  call void @field(ptr %from, i64 4, ptr %tm, i64 2, i32 0)
  call void @field(ptr %from, i64 5, ptr %tm, i64 1, i32 0)
  call void @field(ptr %from, i64 6, ptr %tm, i64 0, i32 0)
  %s = call i64 @timegm(ptr %tm)
  %ms.p = getelementptr i16, ptr %from, i64 7
  %ms = load i16, ptr %ms.p
  %ms.w = zext i16 %ms to i64
  %ms.t = mul i64 %ms.w, 10000
  %s.t = mul i64 %s, 10000000
  %u = add i64 %s.t, %ms.t
  %t = add i64 %u, 116444736000000000
  store i64 %t, ptr %to, align 4
  ret i32 1
}

; Seconds east of Greenwich now.
define internal i64 @offset() {
  %tm = alloca [56 x i8], align 8
  %s = alloca i64
  %t = call i64 @time(ptr %s)
  %r = call ptr @localtime_r(ptr %s, ptr %tm)
  %p = getelementptr i8, ptr %tm, i64 40
  %o = load i64, ptr %p
  ret i64 %o
}
define i32 @time.to_local(ptr %from, ptr %to) {
  %t = load i64, ptr %from, align 4
  %o = call i64 @offset()
  %o.t = mul i64 %o, 10000000
  %l = add i64 %t, %o.t
  store i64 %l, ptr %to, align 4
  ret i32 1
}
; Only the difference that applies today, without summer time's rules.
define i32 @time.zone(ptr %to) {
  call void @llvm.memset.p0.i64(ptr %to, i8 0, i64 172, i1 false)
  %o = call i64 @offset()
  %m = sdiv i64 %o, 60
  %west = sub i64 0, %m
  %west.n = trunc i64 %west to i32
  store i32 %west.n, ptr %to
  ret i32 0
}
