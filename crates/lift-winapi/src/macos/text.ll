; Text: UTF-16 and what Windows calls code pages, of which there is one here,
; UTF-8, whatever a program asks for.
;
;= i32 MultiByteToWideChar(i32, i32, ptr, i32, ptr, i32) = text.widen
;= i32 CharToOemA|OemToCharA(ptr, ptr) = text.copy
;= i32 WideCharToMultiByte(i32, i32, ptr, i32, ptr, i32, ptr, ptr) = text.narrow
;= i32 GetACP|GetOEMCP() => 65001
;= i32 IsValidCodePage(i32) = text.valid
;= i32 GetCPInfo(i32, ptr) = text.information
;= i32 IsDBCSLeadByte|IsDBCSLeadByteEx(i32) => 0
;= i32 lstrlenA(ptr) = text.length
;= i32 lstrlenW(ptr) = text.length_w
;= ptr lstrcpyA|lstrcpy(ptr, ptr) = strcpy
;= ptr lstrcatA(ptr, ptr) = strcat
;= ptr lstrcpyW(ptr, ptr) = text.copy_w
;= ptr lstrcatW(ptr, ptr) = text.append_w
;= i32 lstrcmpA(ptr, ptr) = strcmp
;= i32 lstrcmpiA(ptr, ptr) = strcasecmp
;= i32 lstrcmpW(ptr, ptr) = text.compare_w
;= i32 lstrcmpiW(ptr, ptr) = text.compare_folded_w
;= i32 GetStringTypeW(i32, ptr, i32, ptr) = text.types
;= i32 LCMapStringW(i32, i32, ptr, i32, ptr, i32) = text.map
;= i32 LCMapStringEx(ptr, i32, ptr, i32, ptr, i32) = text.map_ex
;= i32 CompareStringW(i32, i32, ptr, i32, ptr, i32) = text.order
;= i32 CompareStringEx(ptr, i32, ptr, i32, ptr, i32) = text.order_ex
;= i32 CompareStringOrdinal(ptr, i32, ptr, i32, i32) = text.order_ordinal
;= i32 CharUpperBuffW(ptr, i32) = text.upper_some
;= i32 CharLowerBuffW(ptr, i32) = text.lower_some
;= i32 IsTextUnicode(ptr, i32, ptr) = text.is_wide
;= ptr CharUpperW(ptr) = text.upper
;= ptr CharLowerW(ptr) = text.lower
;= i32 GetUserDefaultLCID|GetSystemDefaultLCID|GetThreadLocale() => 1033
;= i32 GetUserDefaultLangID|GetUserDefaultUILanguage|GetSystemDefaultLangID() => 1033
;= i32 IsValidLocale(i32, i32) => 1
;= i32 GetUserDefaultLocaleName(ptr, i32) = text.locale

declare void @bl.error(i32)
declare i64 @bl.to_utf8(ptr, i64, ptr, i64)
declare i64 @bl.to_utf16(ptr, i64, ptr, i64)
declare i64 @bl.wcslen(ptr)
declare i64 @strlen(ptr)
declare ptr @newlocale(i32, ptr, ptr)
declare i32 @towupper_l(i32, ptr)
declare i32 @towlower_l(i32, ptr)
declare i32 @iswupper_l(i32, ptr)
declare i32 @iswlower_l(i32, ptr)
declare i32 @iswalpha_l(i32, ptr)
declare i32 @iswspace_l(i32, ptr)
declare i32 @iswpunct_l(i32, ptr)
declare void @llvm.memset.p0.i64(ptr, i8, i64, i1)

@unicode = internal global ptr null
@name = private constant [6 x i8] c"UTF-8\00"
@english = private constant [6 x i16] [i16 101, i16 110, i16 45, i16 85, i16 83, i16 0]

; The C library only knows ASCII unless told otherwise. LC_CTYPE_MASK is 2.
define internal ptr @locale() {
  %old = load ptr, ptr @unicode
  %have = icmp ne ptr %old, null
  br i1 %have, label %done, label %make
done:
  ret ptr %old
make:
  %new = call ptr @newlocale(i32 2, ptr @name, ptr null)
  store ptr %new, ptr @unicode
  ret ptr %new
}

define i16 @text.upper_unit(i16 %c) {
  %l = call ptr @locale()
  %w = zext i16 %c to i32
  %u = call i32 @towupper_l(i32 %w, ptr %l)
  %r = trunc i32 %u to i16
  ret i16 %r
}
define i16 @text.lower_unit(i16 %c) {
  %l = call ptr @locale()
  %w = zext i16 %c to i32
  %u = call i32 @towlower_l(i32 %w, ptr %l)
  %r = trunc i32 %u to i16
  ret i16 %r
}

; The end of a conversion: what is needed, unless it did not fit.
define internal i32 @converted(i64 %need, i32 %room) {
  %n = trunc i64 %need to i32
  %asked = icmp eq i32 %room, 0
  %fits = icmp ule i32 %n, %room
  %ok = or i1 %asked, %fits
  br i1 %ok, label %yes, label %no
yes:
  ret i32 %n
no:
  call void @bl.error(i32 122)
  ret i32 0
}
define i32 @text.widen(i32 %page, i32 %flags, ptr %from, i32 %count, ptr %to, i32 %room) {
  %given.0 = zext i32 %count to i64
  %whole = icmp slt i32 %count, 0
  br i1 %whole, label %measure, label %go
measure:
  %l = call i64 @strlen(ptr %from)
  %l.z = add i64 %l, 1
  br label %go
go:
  %n = phi i64 [ %l.z, %measure ], [ %given.0, %0 ]
  %room.w = zext i32 %room to i64
  %need = call i64 @bl.to_utf16(ptr %from, i64 %n, ptr %to, i64 %room.w)
  %r = call i32 @converted(i64 %need, i32 %room)
  ret i32 %r
}
define i32 @text.narrow(i32 %page, i32 %flags, ptr %from, i32 %count, ptr %to, i32 %room, ptr %default, ptr %used) {
  %given.0 = zext i32 %count to i64
  %whole = icmp slt i32 %count, 0
  br i1 %whole, label %measure, label %go
measure:
  %l = call i64 @bl.wcslen(ptr %from)
  %l.z = add i64 %l, 1
  br label %go
go:
  %n = phi i64 [ %l.z, %measure ], [ %given.0, %0 ]
  %room.w = zext i32 %room to i64
  %need = call i64 @bl.to_utf8(ptr %from, i64 %n, ptr %to, i64 %room.w)
  %tell = icmp ne ptr %used, null
  br i1 %tell, label %store, label %done
store:
  store i32 0, ptr %used
  br label %done
done:
  %r = call i32 @converted(i64 %need, i32 %room)
  ret i32 %r
}

define i32 @text.valid(i32 %page) {
  %utf8 = icmp eq i32 %page, 65001
  %r = zext i1 %utf8 to i32
  ret i32 %r
}
; Up to four bytes a character, `?` for what is unknown, no lead bytes.
define i32 @text.information(i32 %page, ptr %to) {
  call void @llvm.memset.p0.i64(ptr %to, i8 0, i64 20, i1 false)
  store i32 4, ptr %to
  %d = getelementptr i8, ptr %to, i64 4
  store i8 63, ptr %d
  ret i32 1
}

define i32 @text.length(ptr %s) {
  %none = icmp eq ptr %s, null
  br i1 %none, label %zero, label %some
zero:
  ret i32 0
some:
  %n = call i64 @strlen(ptr %s)
  %r = trunc i64 %n to i32
  ret i32 %r
}
define i32 @text.length_w(ptr %s) {
  %none = icmp eq ptr %s, null
  br i1 %none, label %zero, label %some
zero:
  ret i32 0
some:
  %n = call i64 @bl.wcslen(ptr %s)
  %r = trunc i64 %n to i32
  ret i32 %r
}

define ptr @text.copy_w(ptr %to, ptr %from) {
entry:
  br label %loop
loop:
  %n = phi i64 [ 0, %entry ], [ %n.1, %loop ]
  %p = getelementptr i16, ptr %from, i64 %n
  %c = load i16, ptr %p, align 1
  %q = getelementptr i16, ptr %to, i64 %n
  store i16 %c, ptr %q, align 1
  %n.1 = add i64 %n, 1
  %end = icmp eq i16 %c, 0
  br i1 %end, label %done, label %loop
done:
  ret ptr %to
}
define ptr @text.append_w(ptr %to, ptr %from) {
  %n = call i64 @bl.wcslen(ptr %to)
  %end = getelementptr i16, ptr %to, i64 %n
  %r = call ptr @text.copy_w(ptr %end, ptr %from)
  ret ptr %to
}

; The difference of the first units that differ, of at most %count.
define i32 @text.difference(ptr %a, ptr %b, i64 %count, i1 %fold) {
entry:
  br label %loop
loop:
  %n = phi i64 [ 0, %entry ], [ %n.1, %next ]
  %over = icmp eq i64 %n, %count
  br i1 %over, label %same, label %look
look:
  %p = getelementptr i16, ptr %a, i64 %n
  %x.0 = load i16, ptr %p, align 1
  %q = getelementptr i16, ptr %b, i64 %n
  %y.0 = load i16, ptr %q, align 1
  br i1 %fold, label %folded, label %compare
folded:
  %x.f = call i16 @text.lower_unit(i16 zeroext %x.0)
  %y.f = call i16 @text.lower_unit(i16 zeroext %y.0)
  br label %compare
compare:
  %x = phi i16 [ %x.0, %look ], [ %x.f, %folded ]
  %y = phi i16 [ %y.0, %look ], [ %y.f, %folded ]
  %equal = icmp eq i16 %x, %y
  br i1 %equal, label %end, label %differ
differ:
  %x.w = zext i16 %x to i32
  %y.w = zext i16 %y to i32
  %d = sub i32 %x.w, %y.w
  ret i32 %d
end:
  %z = icmp eq i16 %x, 0
  br i1 %z, label %same, label %next
next:
  %n.1 = add i64 %n, 1
  br label %loop
same:
  ret i32 0
}
define i32 @text.compare_w(ptr %a, ptr %b) {
  %r = call i32 @text.difference(ptr %a, ptr %b, i64 -1, i1 false)
  ret i32 %r
}
define i32 @text.compare_folded_w(ptr %a, ptr %b) {
  %r = call i32 @text.difference(ptr %a, ptr %b, i64 -1, i1 true)
  ret i32 %r
}

; CSTR_LESS_THAN, _EQUAL and _GREATER_THAN are 1, 2 and 3.
define internal i32 @order(ptr %a, i32 %an, ptr %b, i32 %bn, i1 %fold) {
  %an.0 = sext i32 %an to i64
  %bn.0 = sext i32 %bn to i64
  %a.whole = icmp slt i32 %an, 0
  br i1 %a.whole, label %a.measure, label %a.known
a.measure:
  %al = call i64 @bl.wcslen(ptr %a)
  br label %a.known
a.known:
  %a.n = phi i64 [ %al, %a.measure ], [ %an.0, %0 ]
  %b.whole = icmp slt i32 %bn, 0
  br i1 %b.whole, label %b.measure, label %b.known
b.measure:
  %bl = call i64 @bl.wcslen(ptr %b)
  br label %b.known
b.known:
  %b.n = phi i64 [ %bl, %b.measure ], [ %bn.0, %a.known ]
  %least = call i64 @llvm.umin.i64(i64 %a.n, i64 %b.n)
  %d = call i32 @text.difference(ptr %a, ptr %b, i64 %least, i1 %fold)
  %differ = icmp ne i32 %d, 0
  %d.less = icmp slt i32 %d, 0
  %n.less = icmp ult i64 %a.n, %b.n
  %n.same = icmp eq i64 %a.n, %b.n
  %less = select i1 %differ, i1 %d.less, i1 %n.less
  %differs = xor i1 %differ, true
  %same = and i1 %differs, %n.same
  %r1 = select i1 %less, i32 1, i32 3
  %r = select i1 %same, i32 2, i32 %r1
  ret i32 %r
}
declare i64 @llvm.umin.i64(i64, i64)

; Flags that ignore case: 1, 0x10 and 0x08000000.
define i32 @text.order(i32 %locale, i32 %flags, ptr %a, i32 %an, ptr %b, i32 %bn) {
  %f = and i32 %flags, 134217745
  %fold = icmp ne i32 %f, 0
  %r = call i32 @order(ptr %a, i32 %an, ptr %b, i32 %bn, i1 %fold)
  ret i32 %r
}
define i32 @text.order_ex(ptr %locale, i32 %flags, ptr %a, i32 %an, ptr %b, i32 %bn) {
  %r = call i32 @text.order(i32 0, i32 %flags, ptr %a, i32 %an, ptr %b, i32 %bn)
  ret i32 %r
}
define i32 @text.order_ordinal(ptr %a, i32 %an, ptr %b, i32 %bn, i32 %ignore) {
  %fold = icmp ne i32 %ignore, 0
  %r = call i32 @order(ptr %a, i32 %an, ptr %b, i32 %bn, i1 %fold)
  ret i32 %r
}

; CT_CTYPE1: upper 1, lower 2, digit 4, space 8, punctuation 0x10, control
; 0x20, blank 0x40, hexadecimal 0x80, letter 0x100, defined 0x200. Other kinds
; are left at zero.
define i32 @text.types(i32 %kind, ptr %from, i32 %count, ptr %to) {
entry:
  %l = call ptr @locale()
  %count.w = sext i32 %count to i64
  %whole = icmp slt i32 %count, 0
  br i1 %whole, label %measure, label %go
measure:
  %ml = call i64 @bl.wcslen(ptr %from)
  %ml.z = add i64 %ml, 1
  br label %go
go:
  %n = phi i64 [ %ml.z, %measure ], [ %count.w, %entry ]
  br label %loop
loop:
  %i = phi i64 [ 0, %go ], [ %i.1, %unit ]
  %done = icmp eq i64 %i, %n
  br i1 %done, label %end, label %unit
end:
  ret i32 1
unit:
  %p = getelementptr i16, ptr %from, i64 %i
  %c.n = load i16, ptr %p, align 1
  %c = zext i16 %c.n to i32
  %r1 = call i32 @iswupper_l(i32 %c, ptr %l)
  %r2 = call i32 @iswlower_l(i32 %c, ptr %l)
  %r3 = call i32 @iswalpha_l(i32 %c, ptr %l)
  %r4 = call i32 @iswspace_l(i32 %c, ptr %l)
  %r5 = call i32 @iswpunct_l(i32 %c, ptr %l)
  %b1 = icmp ne i32 %r1, 0
  %b2 = icmp ne i32 %r2, 0
  %b3 = icmp ne i32 %r3, 0
  %b4 = icmp ne i32 %r4, 0
  %b5 = icmp ne i32 %r5, 0
  %v1 = select i1 %b1, i32 513, i32 512
  %v2 = select i1 %b2, i32 2, i32 0
  %v3 = select i1 %b3, i32 256, i32 0
  %v4 = select i1 %b4, i32 8, i32 0
  %v5 = select i1 %b5, i32 16, i32 0
  %digit.o = sub i32 %c, 48
  %digit = icmp ult i32 %digit.o, 10
  %v6 = select i1 %digit, i32 132, i32 0
  %fold = or i32 %c, 32
  %hex.o = sub i32 %fold, 97
  %hex = icmp ult i32 %hex.o, 6
  %v7 = select i1 %hex, i32 128, i32 0
  %low = icmp ult i32 %c, 32
  %del = icmp eq i32 %c, 127
  %control = or i1 %low, %del
  %v8 = select i1 %control, i32 32, i32 0
  %space = icmp eq i32 %c, 32
  %tab = icmp eq i32 %c, 9
  %blank = or i1 %space, %tab
  %v9 = select i1 %blank, i32 64, i32 0
  %o1 = or i32 %v1, %v2
  %o2 = or i32 %o1, %v3
  %o3 = or i32 %o2, %v4
  %o4 = or i32 %o3, %v5
  %o5 = or i32 %o4, %v6
  %o6 = or i32 %o5, %v7
  %o7 = or i32 %o6, %v8
  %o8 = or i32 %o7, %v9
  %first = icmp eq i32 %kind, 1
  %v = select i1 %first, i32 %o8, i32 0
  %v.n = trunc i32 %v to i16
  %q = getelementptr i16, ptr %to, i64 %i
  store i16 %v.n, ptr %q, align 1
  %i.1 = add i64 %i, 1
  br label %loop
}

; Flags: 0x100 lower case, 0x200 upper case.
define i32 @text.map(i32 %locale, i32 %flags, ptr %from, i32 %count, ptr %to, i32 %room) {
entry:
  %lo = and i32 %flags, 256
  %lower = icmp ne i32 %lo, 0
  %up = and i32 %flags, 512
  %upper = icmp ne i32 %up, 0
  %count.w = sext i32 %count to i64
  %whole = icmp slt i32 %count, 0
  br i1 %whole, label %measure, label %go
measure:
  %l = call i64 @bl.wcslen(ptr %from)
  %l.z = add i64 %l, 1
  br label %go
go:
  %n = phi i64 [ %l.z, %measure ], [ %count.w, %entry ]
  %room.w = zext i32 %room to i64
  %asked = icmp eq i32 %room, 0
  %short = icmp ugt i64 %n, %room.w
  %stop = or i1 %asked, %short
  br i1 %stop, label %end, label %loop
loop:
  %i = phi i64 [ 0, %go ], [ %i.1, %put ]
  %done = icmp eq i64 %i, %n
  br i1 %done, label %end, label %unit
unit:
  %p = getelementptr i16, ptr %from, i64 %i
  %c = load i16, ptr %p, align 1
  br i1 %lower, label %to_lower, label %not_lower
to_lower:
  %c.l = call i16 @text.lower_unit(i16 zeroext %c)
  br label %put
not_lower:
  br i1 %upper, label %to_upper, label %put
to_upper:
  %c.u = call i16 @text.upper_unit(i16 zeroext %c)
  br label %put
put:
  %v = phi i16 [ %c.l, %to_lower ], [ %c, %not_lower ], [ %c.u, %to_upper ]
  %q = getelementptr i16, ptr %to, i64 %i
  store i16 %v, ptr %q, align 1
  %i.1 = add i64 %i, 1
  br label %loop
end:
  %r = call i32 @converted(i64 %n, i32 %room)
  ret i32 %r
}
define i32 @text.map_ex(ptr %locale, i32 %flags, ptr %from, i32 %count, ptr %to, i32 %room) {
  %r = call i32 @text.map(i32 0, i32 %flags, ptr %from, i32 %count, ptr %to, i32 %room)
  ret i32 %r
}

; In place, or for a single character in place of the pointer.
define internal ptr @case(ptr %s, i32 %flags) {
  %one = alloca [2 x i16]
  %v = ptrtoint ptr %s to i64
  %single = icmp ult i64 %v, 65536
  br i1 %single, label %character, label %string
character:
  %c = trunc i64 %v to i16
  store i16 %c, ptr %one
  %r1 = call i32 @text.map(i32 0, i32 %flags, ptr %one, i32 1, ptr %one, i32 1)
  %u = load i16, ptr %one
  %u.w = zext i16 %u to i64
  %u.p = inttoptr i64 %u.w to ptr
  ret ptr %u.p
string:
  %n = call i64 @bl.wcslen(ptr %s)
  %n.n = trunc i64 %n to i32
  %r2 = call i32 @text.map(i32 0, i32 %flags, ptr %s, i32 %n.n, ptr %s, i32 %n.n)
  ret ptr %s
}
define ptr @text.upper(ptr %s) {
  %r = call ptr @case(ptr %s, i32 512)
  ret ptr %r
}
define ptr @text.lower(ptr %s) {
  %r = call ptr @case(ptr %s, i32 256)
  ret ptr %r
}

define i32 @text.locale(ptr %to, i32 %room) {
  %fits = icmp uge i32 %room, 6
  br i1 %fits, label %yes, label %no
yes:
  %r = call ptr @text.copy_w(ptr %to, ptr @english)
  ret i32 6
no:
  call void @bl.error(i32 122)
  ret i32 0
}

define i32 @text.upper_some(ptr %s, i32 %n) {
entry:
  br label %loop
loop:
  %i = phi i32 [ 0, %entry ], [ %i.1, %one ]
  %end = icmp eq i32 %i, %n
  br i1 %end, label %done, label %one
one:
  %i.w = zext i32 %i to i64
  %p = getelementptr i16, ptr %s, i64 %i.w
  %c = load i16, ptr %p, align 1
  %u = call i16 @text.upper_unit(i16 zeroext %c)
  store i16 %u, ptr %p, align 1
  %i.1 = add i32 %i, 1
  br label %loop
done:
  ret i32 %n
}

define i32 @text.lower_some(ptr %s, i32 %n) {
entry:
  br label %loop
loop:
  %i = phi i32 [ 0, %entry ], [ %i.1, %one ]
  %end = icmp eq i32 %i, %n
  br i1 %end, label %done, label %one
one:
  %i.w = zext i32 %i to i64
  %p = getelementptr i16, ptr %s, i64 %i.w
  %c = load i16, ptr %p, align 1
  %u = call i16 @text.lower_unit(i16 zeroext %c)
  store i16 %u, ptr %p, align 1
  %i.1 = add i32 %i, 1
  br label %loop
done:
  ret i32 %n
}

; A guess: a byte order mark, or more than a quarter of the high bytes are zero
; and hardly any of the low ones.
define i32 @text.is_wide(ptr %s, i32 %size, ptr %flags) {
entry:
  %skip = icmp eq ptr %flags, null
  br i1 %skip, label %start, label %clear
clear:
  store i32 0, ptr %flags
  br label %start
start:
  %n = lshr i32 %size, 1
  %none = icmp eq i32 %n, 0
  br i1 %none, label %no, label %mark
no:
  ret i32 0
mark:
  %first = load i16, ptr %s, align 1
  %bom = icmp eq i16 %first, -257
  br i1 %bom, label %yes, label %loop
yes:
  ret i32 1
loop:
  %i = phi i32 [ 0, %mark ], [ %i.1, %loop ]
  %high = phi i32 [ 0, %mark ], [ %high.1, %loop ]
  %low = phi i32 [ 0, %mark ], [ %low.1, %loop ]
  %i.w = zext i32 %i to i64
  %p = getelementptr i16, ptr %s, i64 %i.w
  %c = load i16, ptr %p, align 1
  %c.high = lshr i16 %c, 8
  %c.low = and i16 %c, 255
  %z.high = icmp eq i16 %c.high, 0
  %z.low = icmp eq i16 %c.low, 0
  %h = zext i1 %z.high to i32
  %l = zext i1 %z.low to i32
  %high.1 = add i32 %high, %h
  %low.1 = add i32 %low, %l
  %i.1 = add i32 %i, 1
  %end = icmp eq i32 %i.1, %n
  br i1 %end, label %judge, label %loop
judge:
  %quarter = lshr i32 %n, 2
  %tenth = udiv i32 %n, 10
  %many = icmp ugt i32 %high.1, %quarter
  %few = icmp ule i32 %low.1, %tenth
  %is = and i1 %many, %few
  %r = zext i1 %is to i32
  ret i32 %r
}
declare ptr @memmove(ptr, ptr, i64)

; Every code page is UTF-8, so this is a copy.
define i32 @text.copy(ptr %from, ptr %to) {
  %n = call i64 @strlen(ptr %from)
  %all = add i64 %n, 1
  %r = call ptr @memmove(ptr %to, ptr %from, i64 %all)
  ret i32 1
}
