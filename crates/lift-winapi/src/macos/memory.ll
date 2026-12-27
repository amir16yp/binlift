; Memory: every heap is that of the C library.
;
;= i64 GetProcessHeap() => 1
;= i64 HeapCreate(i32, i64, i64) => 1
;= i32 HeapDestroy(ptr) => 1
;= ptr HeapAlloc|RtlAllocateHeap(i64, i32, i64) = memory.allocate
;= ptr HeapReAlloc|RtlReAllocateHeap(i64, i32, ptr, i64) = memory.reallocate
;= i32 HeapFree|RtlFreeHeap(i64, i32, ptr) = memory.release
;= i64 HeapSize|RtlSizeHeap(i64, i32, ptr) = memory.size
;= i32 HeapValidate(i64, i32, ptr) => 1
;= i32 HeapSetInformation(i64, i32, ptr, i64) => 1
;= i64 HeapCompact(i64, i32) => 1048576
;= ptr LocalAlloc|GlobalAlloc(i32, i64) = memory.local
;= ptr LocalFree|GlobalFree(ptr) = memory.local_free
;= ptr LocalReAlloc|GlobalReAlloc(ptr, i64) = realloc
;= ptr GlobalLock|LocalLock(ptr) = memory.same
;= i32 GlobalUnlock|LocalUnlock(ptr) => 1
;= i64 GlobalSize|LocalSize(ptr) = malloc_size
;= ptr VirtualAlloc(ptr, i64, i32, i32) = memory.map
;= i32 VirtualFree(ptr, i64, i32) = memory.unmap
;= i32 VirtualProtect(ptr, i64, i32, ptr) = memory.protect
;= i64 VirtualQuery(ptr, ptr, i64) = memory.query
;= i32 GlobalMemoryStatusEx(ptr) = memory.status

; What VirtualAlloc has given out: address, size, next.
%region = type { ptr, i64, ptr }
@regions = internal global ptr null

declare void @bl.error(i32)
declare ptr @malloc(i64)
declare ptr @calloc(i64, i64)
declare ptr @realloc(ptr, i64)
declare void @free(ptr)
declare i64 @malloc_size(ptr)
declare ptr @mmap(ptr, i64, i32, i32, i32, i64)
declare i32 @munmap(ptr, i64)
declare i64 @sysconf(i32)
declare void @llvm.memset.p0.i64(ptr, i8, i64, i1)

define ptr @memory.same(ptr %p) {
  ret ptr %p
}

; Flag 8 asks for zeroes.
define ptr @memory.allocate(i64 %heap, i32 %flags, i64 %size) {
  %z = and i32 %flags, 8
  %zeroed = icmp ne i32 %z, 0
  br i1 %zeroed, label %zeroes, label %plain
zeroes:
  %p = call ptr @calloc(i64 1, i64 %size)
  ret ptr %p
plain:
  %q = call ptr @malloc(i64 %size)
  ret ptr %q
}

define ptr @memory.reallocate(i64 %heap, i32 %flags, ptr %p, i64 %size) {
  %old = call i64 @malloc_size(ptr %p)
  ; Flag 16: only in place.
  %i = and i32 %flags, 16
  %in_place = icmp ne i32 %i, 0
  br i1 %in_place, label %stay, label %move
stay:
  %fits = icmp ule i64 %size, %old
  %r = select i1 %fits, ptr %p, ptr null
  ret ptr %r
move:
  %q = call ptr @realloc(ptr %p, i64 %size)
  %z = and i32 %flags, 8
  %zeroed = icmp ne i32 %z, 0
  %some = icmp ne ptr %q, null
  %grown = icmp ugt i64 %size, %old
  %c1 = and i1 %zeroed, %some
  %clear = and i1 %c1, %grown
  br i1 %clear, label %zero, label %done
zero:
  %from = getelementptr i8, ptr %q, i64 %old
  %n = sub i64 %size, %old
  call void @llvm.memset.p0.i64(ptr %from, i8 0, i64 %n, i1 false)
  br label %done
done:
  ret ptr %q
}

define i32 @memory.release(i64 %heap, i32 %flags, ptr %p) {
  call void @free(ptr %p)
  ret i32 1
}
define i64 @memory.size(i64 %heap, i32 %flags, ptr %p) {
  %n = call i64 @malloc_size(ptr %p)
  ret i64 %n
}

; Flag 64 asks for zeroes. Movable memory is never moved.
define ptr @memory.local(i32 %flags, i64 %size) {
  %z = lshr i32 %flags, 3
  %f = and i32 %z, 8
  %p = call ptr @memory.allocate(i64 0, i32 %f, i64 %size)
  ret ptr %p
}
define ptr @memory.local_free(ptr %p) {
  call void @free(ptr %p)
  ret ptr null
}

define internal ptr @find(ptr %a) {
entry:
  br label %loop
loop:
  %link = phi ptr [ @regions, %entry ], [ %next.p, %next ]
  %r = load ptr, ptr %link
  %end = icmp eq ptr %r, null
  br i1 %end, label %no, label %look
look:
  %from = load i64, ptr %r
  %size.p = getelementptr %region, ptr %r, i64 0, i32 1
  %size = load i64, ptr %size.p
  %v = ptrtoint ptr %a to i64
  %off = sub i64 %v, %from
  %in = icmp ult i64 %off, %size
  br i1 %in, label %yes, label %next
next:
  %next.p = getelementptr %region, ptr %r, i64 0, i32 2
  br label %loop
yes:
  ret ptr %link
no:
  ret ptr null
}

; Reserving takes the memory at once, which costs nothing until it is used.
; Protection is not applied: the pages of macOS are larger than those of Windows.
define ptr @memory.map(ptr %at, i64 %size, i32 %kind, i32 %protection) {
  %known = call ptr @find(ptr %at)
  %inside = icmp ne ptr %known, null
  br i1 %inside, label %commit, label %new
commit:
  ret ptr %at
new:
  %up = add i64 %size, 16383
  %whole = and i64 %up, -16384
  ; With room to begin on a multiple of 64 KB.
  %room = add i64 %whole, 65536
  %p = call ptr @mmap(ptr null, i64 %room, i32 3, i32 4098, i32 -1, i64 0)
  %v = ptrtoint ptr %p to i64
  %failed = icmp eq i64 %v, -1
  br i1 %failed, label %none, label %align
none:
  call void @bl.error(i32 8)
  ret ptr null
align:
  %v.up = add i64 %v, 65535
  %start = and i64 %v.up, -65536
  %head = sub i64 %start, %v
  %has_head = icmp ne i64 %head, 0
  br i1 %has_head, label %trim, label %tail
trim:
  %u1 = call i32 @munmap(ptr %p, i64 %head)
  br label %tail
tail:
  %end = add i64 %start, %whole
  %rest = sub i64 65536, %head
  %end.p = inttoptr i64 %end to ptr
  %has_tail = icmp ne i64 %rest, 0
  br i1 %has_tail, label %cut, label %check
cut:
  %u2 = call i32 @munmap(ptr %end.p, i64 %rest)
  br label %check
check:
  %start.p = inttoptr i64 %start to ptr
  %wanted = icmp ne ptr %at, null
  ; Nobody can be given a certain address.
  br i1 %wanted, label %refuse, label %record
refuse:
  %u3 = call i32 @munmap(ptr %start.p, i64 %whole)
  call void @bl.error(i32 487)
  ret ptr null
record:
  %r = call ptr @malloc(i64 24)
  store ptr %start.p, ptr %r
  %size.p = getelementptr %region, ptr %r, i64 0, i32 1
  store i64 %whole, ptr %size.p
  %next.p = getelementptr %region, ptr %r, i64 0, i32 2
  %first = load ptr, ptr @regions
  store ptr %first, ptr %next.p
  store ptr %r, ptr @regions
  ret ptr %start.p
}

define i32 @memory.unmap(ptr %at, i64 %size, i32 %kind) {
  %link = call ptr @find(ptr %at)
  %none = icmp eq ptr %link, null
  br i1 %none, label %unknown, label %found
unknown:
  call void @bl.error(i32 487)
  ret i32 0
found:
  %r = load ptr, ptr %link
  %whole.p = getelementptr %region, ptr %r, i64 0, i32 1
  %whole = load i64, ptr %whole.p
  %rel = and i32 %kind, 32768
  %release = icmp ne i32 %rel, 0
  br i1 %release, label %drop, label %decommit
drop:
  %next.p = getelementptr %region, ptr %r, i64 0, i32 2
  %next = load ptr, ptr %next.p
  store ptr %next, ptr %link
  %start = load ptr, ptr %r
  %u = call i32 @munmap(ptr %start, i64 %whole)
  call void @free(ptr %r)
  ret i32 1
decommit:
  ; It reads as zeroes when it is used again.
  %start.d = load i64, ptr %r
  %at.i = ptrtoint ptr %at to i64
  %into = sub i64 %at.i, %start.d
  %left = sub i64 %whole, %into
  %all = icmp eq i64 %size, 0
  %n = select i1 %all, i64 %left, i64 %size
  call void @llvm.memset.p0.i64(ptr %at, i8 0, i64 %n, i1 false)
  ret i32 1
}

define i32 @memory.protect(ptr %at, i64 %size, i32 %new, ptr %old) {
  %wanted = icmp ne ptr %old, null
  br i1 %wanted, label %give, label %done
give:
  store i32 4, ptr %old
  br label %done
done:
  ret i32 1
}

; MEMORY_BASIC_INFORMATION: base, allocation and its protection, size, state,
; protection, type.
define i64 @memory.query(ptr %at, ptr %info, i64 %size) {
  call void @llvm.memset.p0.i64(ptr %info, i8 0, i64 48, i1 false)
  %v = ptrtoint ptr %at to i64
  %page = and i64 %v, -4096
  store i64 %page, ptr %info
  %link = call ptr @find(ptr %at)
  %known = icmp ne ptr %link, null
  br i1 %known, label %region, label %other
region:
  %r = load ptr, ptr %link
  %start = load i64, ptr %r
  %whole.p = getelementptr %region, ptr %r, i64 0, i32 1
  %whole = load i64, ptr %whole.p
  %into = sub i64 %page, %start
  %left = sub i64 %whole, %into
  br label %fill
other:
  br label %fill
fill:
  %base = phi i64 [ %start, %region ], [ %page, %other ]
  %n = phi i64 [ %left, %region ], [ 4096, %other ]
  %base.p = getelementptr i8, ptr %info, i64 8
  store i64 %base, ptr %base.p
  %first.p = getelementptr i8, ptr %info, i64 16
  store i32 4, ptr %first.p
  %n.p = getelementptr i8, ptr %info, i64 24
  store i64 %n, ptr %n.p
  %state.p = getelementptr i8, ptr %info, i64 32
  store i32 4096, ptr %state.p
  %protect.p = getelementptr i8, ptr %info, i64 36
  store i32 4, ptr %protect.p
  %type.p = getelementptr i8, ptr %info, i64 40
  store i32 131072, ptr %type.p
  ret i64 48
}

; MEMORYSTATUSEX, with half of the memory free.
define i32 @memory.status(ptr %p) {
  %load.p = getelementptr i32, ptr %p, i64 1
  store i32 50, ptr %load.p
  ; _SC_PHYS_PAGES and _SC_PAGESIZE.
  %pages = call i64 @sysconf(i32 200)
  %page = call i64 @sysconf(i32 29)
  %all = mul i64 %pages, %page
  %half = lshr i64 %all, 1
  %a1 = getelementptr i64, ptr %p, i64 1
  store i64 %all, ptr %a1
  %a2 = getelementptr i64, ptr %p, i64 2
  store i64 %half, ptr %a2
  %a3 = getelementptr i64, ptr %p, i64 3
  store i64 %all, ptr %a3
  %a4 = getelementptr i64, ptr %p, i64 4
  store i64 %half, ptr %a4
  %a5 = getelementptr i64, ptr %p, i64 5
  store i64 140737488224256, ptr %a5
  %a6 = getelementptr i64, ptr %p, i64 6
  store i64 140737488224256, ptr %a6
  %a7 = getelementptr i64, ptr %p, i64 7
  store i64 0, ptr %a7
  ret i32 1
}
