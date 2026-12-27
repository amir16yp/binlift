; Message boxes. With $BINLIFT_DIALOGS set to `text` they are printed to the
; standard error and answered with their first button, for running without a
; screen.
;
;= i32 MessageBoxA(ptr, ptr, ptr, i32) = dialogs.message blocks
;= i32 MessageBoxW(ptr, wstr, wstr, i32) = dialogs.message blocks
;= i32 MessageBoxExA(ptr, ptr, ptr, i32) = dialogs.message blocks
;= i32 MessageBoxExW(ptr, wstr, wstr, i32) = dialogs.message blocks
;= i32 MessageBeep(i32) = dialogs.beep

@variable = private constant [16 x i8] c"BINLIFT_DIALOGS\00"
@text = private constant [5 x i8] c"text\00"
@format = private constant [9 x i8] c"[%s] %s\0A\00"
@error = private constant [6 x i8] c"Error\00"
@empty = private constant [1 x i8] zeroinitializer
@ok = private constant [3 x i8] c"OK\00"
@cancel = private constant [7 x i8] c"Cancel\00"
@yes = private constant [4 x i8] c"Yes\00"
@no = private constant [3 x i8] c"No\00"
@retry = private constant [6 x i8] c"Retry\00"
@abort = private constant [6 x i8] c"Abort\00"
@ignore = private constant [7 x i8] c"Ignore\00"
@bell = private constant [1 x i8] c"\07"

; For each kind of box its buttons, and what choosing them returns.
%box = type { ptr, ptr, ptr, i32, i32, i32 }
@boxes = private constant [6 x %box] [
  %box { ptr @ok, ptr null, ptr null, i32 1, i32 1, i32 1 },
  %box { ptr @ok, ptr @cancel, ptr null, i32 1, i32 2, i32 2 },
  %box { ptr @abort, ptr @retry, ptr @ignore, i32 3, i32 4, i32 5 },
  %box { ptr @yes, ptr @no, ptr @cancel, i32 6, i32 7, i32 2 },
  %box { ptr @yes, ptr @no, ptr null, i32 6, i32 7, i32 7 },
  %box { ptr @retry, ptr @cancel, ptr null, i32 4, i32 2, i32 2 }
]

declare ptr @getenv(ptr)
declare i32 @strcmp(ptr, ptr)
declare i32 @dprintf(i32, ptr, ...)
declare i64 @write(i32, ptr, i64)
declare ptr @CFStringCreateWithCString(ptr, ptr, i32)
declare void @CFRelease(ptr)
declare i32 @CFUserNotificationDisplayAlert(double, i64, ptr, ptr, ptr, ptr, ptr, ptr, ptr, ptr, ptr)

define internal ptr @string(ptr %s) {
  %none = icmp eq ptr %s, null
  br i1 %none, label %no, label %yes
no:
  ret ptr null
yes:
  ; kCFStringEncodingUTF8.
  %c = call ptr @CFStringCreateWithCString(ptr null, ptr %s, i32 134217984)
  ret ptr %c
}
define internal void @release(ptr %c) {
  %none = icmp eq ptr %c, null
  br i1 %none, label %done, label %some
some:
  call void @CFRelease(ptr %c)
  br label %done
done:
  ret void
}

define i32 @dialogs.message(ptr %window, ptr %message, ptr %caption, i32 %type) {
  %chosen = alloca i64
  store i64 0, ptr %chosen
  %no_caption = icmp eq ptr %caption, null
  %title = select i1 %no_caption, ptr @error, ptr %caption
  %no_message = icmp eq ptr %message, null
  %body = select i1 %no_message, ptr @empty, ptr %message
  %kind = and i32 %type, 15
  %known = icmp ult i32 %kind, 6
  %kind.s = select i1 %known, i32 %kind, i32 0
  %kind.w = zext i32 %kind.s to i64
  %box = getelementptr %box, ptr @boxes, i64 %kind.w
  %first.r = getelementptr %box, ptr %box, i64 0, i32 3
  %first = load i32, ptr %first.r

  %how = call ptr @getenv(ptr @variable)
  %unset = icmp eq ptr %how, null
  br i1 %unset, label %show, label %which
which:
  %c = call i32 @strcmp(ptr %how, ptr @text)
  %is_text = icmp eq i32 %c, 0
  br i1 %is_text, label %print, label %show
print:
  %p = call i32 (i32, ptr, ...) @dprintf(i32 2, ptr @format, ptr %title, ptr %body)
  ret i32 %first

show:
  %b1 = load ptr, ptr %box
  %b2.p = getelementptr %box, ptr %box, i64 0, i32 1
  %b2 = load ptr, ptr %b2.p
  %b3.p = getelementptr %box, ptr %box, i64 0, i32 2
  %b3 = load ptr, ptr %b3.p
  %s0 = call ptr @string(ptr %title)
  %s1 = call ptr @string(ptr %body)
  %s2 = call ptr @string(ptr %b1)
  %s3 = call ptr @string(ptr %b2)
  %s4 = call ptr @string(ptr %b3)
  ; Stop for errors, caution for warnings, a note for the rest.
  %icon = lshr i32 %type, 4
  %icon.k = and i32 %icon, 15
  %is_stop = icmp eq i32 %icon.k, 1
  %is_warning = icmp eq i32 %icon.k, 3
  %l1 = select i1 %is_warning, i64 2, i64 1
  %level = select i1 %is_stop, i64 0, i64 %l1
  %r = call i32 @CFUserNotificationDisplayAlert(double 0.0, i64 %level, ptr null, ptr null, ptr null, ptr %s0, ptr %s1, ptr %s2, ptr %s3, ptr %s4, ptr %chosen)
  call void @release(ptr %s0)
  call void @release(ptr %s1)
  call void @release(ptr %s2)
  call void @release(ptr %s3)
  call void @release(ptr %s4)
  %button.l = load i64, ptr %chosen
  %button = and i64 %button.l, 3
  switch i64 %button, label %third [
    i64 0, label %one
    i64 1, label %two
  ]
one:
  ret i32 %first
two:
  %r2.p = getelementptr %box, ptr %box, i64 0, i32 4
  %r2 = load i32, ptr %r2.p
  ret i32 %r2
third:
  %r3.p = getelementptr %box, ptr %box, i64 0, i32 5
  %r3 = load i32, ptr %r3.p
  ret i32 %r3
}

define i32 @dialogs.beep(i32 %type) {
  %w = call i64 @write(i32 2, ptr @bell, i64 1)
  ret i32 1
}
