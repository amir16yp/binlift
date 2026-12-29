; Files and directories. The handle of descriptor n is 4 * (n + 1), so that it is
; never zero and looks like one of Windows.
;
;= i64 CreateFileA(path, i32, i32, ptr, i32, i32) = files.open
;= i64 CreateFileW(wpath, i32, i32, ptr, i32, i32) = files.open
;= i32 ReadFile(i64, ptr, i32, ptr, ptr) = files.read blocks
;= i32 GetOverlappedResult(i64, ptr, ptr, i32) = files.overlapped_result
;= i32 WriteFile(i64, ptr, i32, ptr, ptr) = files.write blocks
;= ok FlushFileBuffers(i64) = files.flush
;= i32 SetFilePointer(i64, i32, ptr, i32) = files.seek_old
;= i32 SetFilePointerEx(i64, i64, ptr, i32) = files.seek
;= i32 GetFileSize(i64, ptr) = files.size_old
;= i32 GetFileSizeEx(i64, ptr) = files.size
;= ok SetEndOfFile(i64) = files.truncate
;= i32 GetFileType(i64) = files.type
;= i32 GetFileInformationByHandle(i64, ptr) = files.information
;= i32 GetFileTime(i64, ptr, ptr, ptr) = files.times
;= ok DeleteFileA(path) = unlink
;= ok DeleteFileW(wpath) = unlink
;= i32 MoveFileA(path, path) = files.move
;= i32 MoveFileW(wpath, wpath) = files.move
;= i32 MoveFileExA(path, path, i32) = files.move_ex
;= i32 MoveFileExW(wpath, wpath, i32) = files.move_ex
;= ok CopyFileA(path, path, i32) = files.copy
;= ok CopyFileW(wpath, wpath, i32) = files.copy
;= ok CreateDirectoryA(path) = files.make_directory
;= ok CreateDirectoryW(wpath) = files.make_directory
;= ok RemoveDirectoryA(path) = rmdir
;= ok RemoveDirectoryW(wpath) = rmdir
;= ok SetCurrentDirectoryA(path) = chdir
;= ok SetCurrentDirectoryW(wpath) = chdir
;= i32 GetCurrentDirectoryA(i32, ptr) = files.directory
;= i32 GetCurrentDirectoryW(i32, ptr) = files.directory_w
;= i32 GetLongPathNameW(ptr, ptr, i32) = files.long_name_w
;= i32 GetFinalPathNameByHandleW(i64, ptr, i32, i32) = files.final_path_w
;= i32 CompareFileTime(ptr, ptr) = files.compare_times
;= i32 GetFullPathNameA(path, i32, ptr, ptr) = files.full_path
;= i32 GetFullPathNameW(wpath, i32, ptr, ptr) = files.full_path_w
;= i32 GetTempPathA(i32, ptr) = files.temporary
;= i32 GetTempPathW|GetTempPath2W(i32, ptr) = files.temporary_w
;= i32 GetFileAttributesA(path) = files.attributes
;= i32 GetFileAttributesW(wpath) = files.attributes
;= ok SetFileAttributesA(path, i32) = files.set_attributes
;= ok SetFileAttributesW(wpath, i32) = files.set_attributes
;= i32 GetFileAttributesExA(path, i32, ptr) = files.attributes_ex
;= i32 GetFileAttributesExW(wpath, i32, ptr) = files.attributes_ex
;= ptr FindFirstFileA(path, ptr) = files.find
;= ptr FindFirstFileW(wpath, ptr) = files.find_w
;= ptr FindFirstFileExW(wpath, i32, ptr) = files.find_ex
;= i32 FindNextFileA(ptr, ptr) = files.next
;= i32 FindNextFileW(ptr, ptr) = files.next_w
;= i32 FindClose(ptr) = files.find_close

declare void @bl.error(i32)
declare void @bl.fail()
declare i32 @bl.result(i32)
declare i32 @bl.give(ptr, ptr, i32, i1)
declare i64 @bl.to_utf16(ptr, i64, ptr, i64)
declare ptr @bl.windows_path(ptr)
declare i32 @open(ptr, i32, ...)
declare i64 @read(i32, ptr, i64)
declare i64 @write(i32, ptr, i64)
declare i64 @pread(i32, ptr, i64, i64)
declare i64 @pwrite(i32, ptr, i64, i64)
declare i64 @lseek(i32, i64, i32)
declare i32 @ftruncate(i32, i64)
declare i32 @fsync(i32)
declare i32 @"stat${inode64}"(ptr, ptr)
declare i32 @"fstat${inode64}"(i32, ptr)
declare i32 @chmod(ptr, i16)
declare i32 @mkdir(ptr, i16)
declare i32 @access(ptr, i32)
declare ptr @bl.path(ptr)
declare ptr @bl.narrow(ptr)
declare i32 @fcntl(i32, i32, ...)
declare i32 @rename(ptr, ptr)
declare i32 @copyfile(ptr, ptr, ptr, i32)
declare ptr @getcwd(ptr, i64)
declare ptr @getenv(ptr)
declare ptr @"opendir${inode64}"(ptr)
declare ptr @"readdir${inode64}"(ptr)
declare i32 @closedir(ptr)
declare i32 @fnmatch(ptr, ptr, i32)
declare ptr @strrchr(ptr, i32)
declare ptr @strdup(ptr)
declare i32 @strcmp(ptr, ptr)
declare i64 @strlen(ptr)
declare ptr @strcpy(ptr, ptr)
declare ptr @strcat(ptr, ptr)
declare ptr @malloc(i64)
declare ptr @calloc(i64, i64)
declare void @free(ptr)
declare void @llvm.memset.p0.i64(ptr, i8, i64, i1)
declare void @llvm.memcpy.p0.p0.i64(ptr, ptr, i64, i1)

define internal i32 @descriptor(i64 %h) alwaysinline {
  %n = lshr i64 %h, 2
  %fd = sub i64 %n, 1
  %r = trunc i64 %fd to i32
  ret i32 %r
}

define i64 @files.open(ptr %path, i32 %access, i32 %share, ptr %security, i32 %how, i32 %flags) {
  ; GENERIC_READ and _ALL, and FILE_READ_DATA; the same for writing, and
  ; FILE_APPEND_DATA.
  %r.bits = and i32 %access, -1879048191
  %reads = icmp ne i32 %r.bits, 0
  %w.bits = and i32 %access, 1342177286
  %writes = icmp ne i32 %w.bits, 0
  %w.mode = select i1 %reads, i32 2, i32 1
  %mode = select i1 %writes, i32 %w.mode, i32 0
  %a.bits = and i32 %access, 1073741830
  %appends = icmp eq i32 %a.bits, 4
  %append = select i1 %appends, i32 8, i32 0
  switch i32 %how, label %invalid [
    i32 1, label %create_new
    i32 2, label %create_always
    i32 3, label %open_existing
    i32 4, label %open_always
    i32 5, label %truncate
  ]
invalid:
  call void @bl.error(i32 87)
  ret i64 -1
create_new:
  br label %go
create_always:
  br label %go
open_existing:
  br label %go
open_always:
  br label %go
truncate:
  br label %go
go:
  ; O_CREAT 0x200, O_TRUNC 0x400, O_EXCL 0x800, and always O_CLOEXEC.
  %create = phi i32 [ 2560, %create_new ], [ 1536, %create_always ], [ 0, %open_existing ], [ 512, %open_always ], [ 1024, %truncate ]
  %tells = phi i1 [ false, %create_new ], [ true, %create_always ], [ false, %open_existing ], [ true, %open_always ], [ false, %truncate ]
  %there = call i32 @access(ptr %path, i32 0)
  %exists = icmp eq i32 %there, 0
  %f1 = or i32 %mode, %append
  %f2 = or i32 %f1, %create
  %f3 = or i32 %f2, 16777216
  %fd = call i32 (ptr, i32, ...) @open(ptr %path, i32 %f3, i32 438)
  %bad = icmp slt i32 %fd, 0
  br i1 %bad, label %failed, label %opened
failed:
  call void @bl.fail()
  %new = icmp eq i32 %how, 1
  %taken = and i1 %new, %exists
  br i1 %taken, label %file_exists, label %none
file_exists:
  ; ERROR_FILE_EXISTS, not the ERROR_ALREADY_EXISTS of other calls.
  call void @bl.error(i32 80)
  br label %none
none:
  ret i64 -1
opened:
  %told = and i1 %tells, %exists
  %e = select i1 %told, i32 183, i32 0
  call void @bl.error(i32 %e)
  %up = add i32 %fd, 1
  %h.n = shl i32 %up, 2
  %h = zext i32 %h.n to i64
  ret i64 %h
}

; Where an OVERLAPPED says to read or write.
define internal i64 @place(ptr %overlapped) {
  %p = getelementptr i8, ptr %overlapped, i64 16
  %v = load i64, ptr %p
  ret i64 %v
}

; Note in the OVERLAPPED how it went, and set its event.
define internal void @completed(ptr %overlapped, i64 %status, i64 %n) {
  store i64 %status, ptr %overlapped
  %count.p = getelementptr i8, ptr %overlapped, i64 8
  store i64 %n, ptr %count.p
  %event.p = getelementptr i8, ptr %overlapped, i64 24
  %event = load i64, ptr %event.p
  %even = and i64 %event, -2
  %none = icmp eq i64 %even, 0
  br i1 %none, label %done, label %set
set:
  %h = inttoptr i64 %even to ptr
  %r = call i32 @threads.set(ptr %h)
  br label %done
done:
  ret void
}

define i32 @files.overlapped_result(i64 %file, ptr %overlapped, ptr %count, i32 %wait) {
  %status = load i64, ptr %overlapped
  %count.p = getelementptr i8, ptr %overlapped, i64 8
  %n = load i64, ptr %count.p
  %n.n = trunc i64 %n to i32
  store i32 %n.n, ptr %count
  %good = icmp eq i64 %status, 0
  br i1 %good, label %yes, label %no
yes:
  ret i32 1
no:
  call void @bl.error(i32 38)
  ret i32 0
}
declare i32 @threads.set(ptr)

define internal i32 @transferred(i64 %n, ptr %count) {
  %bad = icmp slt i64 %n, 0
  %n.n = trunc i64 %n to i32
  %n.s = select i1 %bad, i32 0, i32 %n.n
  %tell = icmp ne ptr %count, null
  br i1 %tell, label %store, label %check
store:
  store i32 %n.s, ptr %count
  br label %check
check:
  br i1 %bad, label %failed, label %good
failed:
  call void @bl.fail()
  ret i32 0
good:
  ret i32 1
}

define i32 @files.read(i64 %h, ptr %to, i32 %size, ptr %count, ptr %overlapped) {
  %fd = call i32 @descriptor(i64 %h)
  %size.w = zext i32 %size to i64
  %placed = icmp ne ptr %overlapped, null
  br i1 %placed, label %there, label %here
there:
  %at = call i64 @place(ptr %overlapped)
  %n1 = call i64 @pread(i32 %fd, ptr %to, i64 %size.w, i64 %at)
  %end = icmp eq i64 %n1, 0
  br i1 %end, label %eof, label %done
eof:
  ; ERROR_HANDLE_EOF.
  %t = call i32 @transferred(i64 0, ptr %count)
  call void @completed(ptr %overlapped, i64 3221225489, i64 0)
  call void @bl.error(i32 38)
  ret i32 0
here:
  %n2 = call i64 @read(i32 %fd, ptr %to, i64 %size.w)
  br label %done
done:
  %n = phi i64 [ %n1, %there ], [ %n2, %here ]
  %r = call i32 @transferred(i64 %n, ptr %count)
  %worked = icmp sge i64 %n, 0
  %tell = and i1 %placed, %worked
  br i1 %tell, label %note, label %out
note:
  call void @completed(ptr %overlapped, i64 0, i64 %n)
  br label %out
out:
  ret i32 %r
}

define i32 @files.write(i64 %h, ptr %from, i32 %size, ptr %count, ptr %overlapped) {
  %fd = call i32 @descriptor(i64 %h)
  %size.w = zext i32 %size to i64
  %placed = icmp ne ptr %overlapped, null
  br i1 %placed, label %there, label %here
there:
  %at = call i64 @place(ptr %overlapped)
  %n1 = call i64 @pwrite(i32 %fd, ptr %from, i64 %size.w, i64 %at)
  br label %done
here:
  %n2 = call i64 @files.write_all(i32 %fd, ptr %from, i64 %size.w)
  br label %done
done:
  %n = phi i64 [ %n1, %there ], [ %n2, %here ]
  %r = call i32 @transferred(i64 %n, ptr %count)
  %worked = icmp sge i64 %n, 0
  %tell = and i1 %placed, %worked
  br i1 %tell, label %note, label %out
note:
  call void @completed(ptr %overlapped, i64 0, i64 %n)
  br label %out
out:
  ret i32 %r
}

; Pipes take large writes in parts.
define i64 @files.write_all(i32 %fd, ptr %from, i64 %size) {
entry:
  br label %loop
loop:
  %n = phi i64 [ 0, %entry ], [ %n.next, %more ]
  %left = sub i64 %size, %n
  %p = getelementptr i8, ptr %from, i64 %n
  %w = call i64 @write(i32 %fd, ptr %p, i64 %left)
  %bad = icmp slt i64 %w, 0
  br i1 %bad, label %failed, label %more
more:
  %n.next = add i64 %n, %w
  %short = icmp ult i64 %n.next, %size
  %moved = icmp ne i64 %w, 0
  %again = and i1 %short, %moved
  br i1 %again, label %loop, label %done
done:
  ret i64 %n.next
failed:
  ret i64 -1
}

define i32 @files.flush(i64 %h) {
  %fd = call i32 @descriptor(i64 %h)
  %r = call i32 @fsync(i32 %fd)
  ret i32 %r
}

; FILE_BEGIN, _CURRENT and _END are SEEK_SET, _CUR and _END.
define i32 @files.seek(i64 %h, i64 %by, ptr %result, i32 %from) {
  %fd = call i32 @descriptor(i64 %h)
  %at = call i64 @lseek(i32 %fd, i64 %by, i32 %from)
  %bad = icmp slt i64 %at, 0
  br i1 %bad, label %failed, label %good
failed:
  call void @bl.fail()
  ret i32 0
good:
  %tell = icmp ne ptr %result, null
  br i1 %tell, label %store, label %done
store:
  store i64 %at, ptr %result
  br label %done
done:
  ret i32 1
}

define i32 @files.seek_old(i64 %h, i32 %low, ptr %high, i32 %from) {
  %fd = call i32 @descriptor(i64 %h)
  %short = icmp eq ptr %high, null
  %low.s = sext i32 %low to i64
  br i1 %short, label %seek, label %long
long:
  %h.v = load i32, ptr %high
  %h.w = zext i32 %h.v to i64
  %h.up = shl i64 %h.w, 32
  %low.w = zext i32 %low to i64
  %both = or i64 %h.up, %low.w
  br label %seek
seek:
  %by = phi i64 [ %low.s, %0 ], [ %both, %long ]
  %at = call i64 @lseek(i32 %fd, i64 %by, i32 %from)
  %bad = icmp slt i64 %at, 0
  br i1 %bad, label %failed, label %good
failed:
  call void @bl.fail()
  ret i32 -1
good:
  call void @bl.error(i32 0)
  br i1 %short, label %done, label %store
store:
  %at.up = lshr i64 %at, 32
  %at.high = trunc i64 %at.up to i32
  store i32 %at.high, ptr %high
  br label %done
done:
  %r = trunc i64 %at to i32
  ret i32 %r
}

; struct stat: mode at 4, inode at 8, times of access, change of contents and
; creation at 32, 48 and 80, size at 96.
define i32 @files.size(i64 %h, ptr %to) {
  %s = alloca [144 x i8], align 8
  %fd = call i32 @descriptor(i64 %h)
  %r = call i32 @"fstat${inode64}"(i32 %fd, ptr %s)
  %ok = call i32 @bl.result(i32 %r)
  %good = icmp ne i32 %ok, 0
  br i1 %good, label %store, label %done
store:
  %size.p = getelementptr i8, ptr %s, i64 96
  %size = load i64, ptr %size.p
  store i64 %size, ptr %to
  br label %done
done:
  ret i32 %ok
}
define i32 @files.size_old(i64 %h, ptr %high) {
  %size.p = alloca i64
  %ok = call i32 @files.size(i64 %h, ptr %size.p)
  %bad = icmp eq i32 %ok, 0
  br i1 %bad, label %failed, label %good
failed:
  ret i32 -1
good:
  %size = load i64, ptr %size.p
  %tell = icmp ne ptr %high, null
  br i1 %tell, label %store, label %done
store:
  %up = lshr i64 %size, 32
  %up.n = trunc i64 %up to i32
  store i32 %up.n, ptr %high
  br label %done
done:
  %low = trunc i64 %size to i32
  ret i32 %low
}

define i32 @files.truncate(i64 %h) {
  %fd = call i32 @descriptor(i64 %h)
  %at = call i64 @lseek(i32 %fd, i64 0, i32 1)
  %r = call i32 @ftruncate(i32 %fd, i64 %at)
  ret i32 %r
}

; 1 on disk, 2 a character device, 3 a pipe or socket.
define i32 @files.type(i64 %h) {
  %s = alloca [144 x i8], align 8
  %fd = call i32 @descriptor(i64 %h)
  %r = call i32 @"fstat${inode64}"(i32 %fd, ptr %s)
  %bad = icmp ne i32 %r, 0
  br i1 %bad, label %failed, label %good
failed:
  call void @bl.fail()
  ret i32 0
good:
  %mode.p = getelementptr i8, ptr %s, i64 4
  %mode = load i16, ptr %mode.p
  %kind = lshr i16 %mode, 12
  switch i16 %kind, label %disk [
    i16 1, label %pipe
    i16 2, label %character
    i16 12, label %pipe
  ]
disk:
  ret i32 1
character:
  ret i32 2
pipe:
  ret i32 3
}

; 100 ns since 1601 from a struct timespec.
define i64 @files.filetime(ptr %t) {
  %s = load i64, ptr %t
  %ns.p = getelementptr i64, ptr %t, i64 1
  %ns = load i64, ptr %ns.p
  %s.1 = mul i64 %s, 10000000
  %ns.1 = sdiv i64 %ns, 100
  %v = add i64 %s.1, %ns.1
  %r = add i64 %v, 116444736000000000
  ret i64 %r
}

define internal i32 @attributes_of(ptr %s) {
  %mode.p = getelementptr i8, ptr %s, i64 4
  %mode = load i16, ptr %mode.p
  %kind = lshr i16 %mode, 12
  %directory = icmp eq i16 %kind, 4
  %a = select i1 %directory, i32 16, i32 32
  %w = and i16 %mode, 146
  %fixed = icmp eq i16 %w, 0
  %ro = select i1 %fixed, i32 1, i32 0
  %r = or i32 %a, %ro
  ret i32 %r
}

; Attributes, times of creation, access and writing, and the size, high half
; first: how WIN32_FILE_ATTRIBUTE_DATA and WIN32_FIND_DATA begin.
define internal void @describe(ptr %s, ptr %to) {
  %a = call i32 @attributes_of(ptr %s)
  store i32 %a, ptr %to
  %born = getelementptr i8, ptr %s, i64 80
  %c = call i64 @files.filetime(ptr %born)
  %c.p = getelementptr i8, ptr %to, i64 4
  store i64 %c, ptr %c.p, align 1
  %used = getelementptr i8, ptr %s, i64 32
  %u = call i64 @files.filetime(ptr %used)
  %u.p = getelementptr i8, ptr %to, i64 12
  store i64 %u, ptr %u.p, align 1
  %changed = getelementptr i8, ptr %s, i64 48
  %m = call i64 @files.filetime(ptr %changed)
  %m.p = getelementptr i8, ptr %to, i64 20
  store i64 %m, ptr %m.p, align 1
  %size.p = getelementptr i8, ptr %s, i64 96
  %size = load i64, ptr %size.p
  %swapped = call i64 @llvm.fshl.i64(i64 %size, i64 %size, i64 32)
  %z.p = getelementptr i8, ptr %to, i64 28
  store i64 %swapped, ptr %z.p, align 1
  ret void
}
declare i64 @llvm.fshl.i64(i64, i64, i64)

define i32 @files.attributes(ptr %path) {
  %s = alloca [144 x i8], align 8
  %r = call i32 @"stat${inode64}"(ptr %path, ptr %s)
  %bad = icmp ne i32 %r, 0
  br i1 %bad, label %failed, label %good
failed:
  call void @bl.fail()
  ret i32 -1
good:
  %a = call i32 @attributes_of(ptr %s)
  ret i32 %a
}
define i32 @files.attributes_ex(ptr %path, i32 %level, ptr %to) {
  %s = alloca [144 x i8], align 8
  %r = call i32 @"stat${inode64}"(ptr %path, ptr %s)
  %ok = call i32 @bl.result(i32 %r)
  %good = icmp ne i32 %ok, 0
  br i1 %good, label %fill, label %done
fill:
  call void @describe(ptr %s, ptr %to)
  br label %done
done:
  ret i32 %ok
}

; Only being read-only means something here.
define i32 @files.set_attributes(ptr %path, i32 %a) {
  %s = alloca [144 x i8], align 8
  %r = call i32 @"stat${inode64}"(ptr %path, ptr %s)
  %bad = icmp ne i32 %r, 0
  br i1 %bad, label %failed, label %good
failed:
  ret i32 -1
good:
  %mode.p = getelementptr i8, ptr %s, i64 4
  %mode = load i16, ptr %mode.p
  %ro = and i32 %a, 1
  %fixed = icmp ne i32 %ro, 0
  %without = and i16 %mode, 3949
  %keep = and i16 %mode, 4095
  %with = or i16 %keep, 128
  %new = select i1 %fixed, i16 %without, i16 %with
  %c = call i32 @chmod(ptr %path, i16 zeroext %new)
  ret i32 %c
}

define i32 @files.information(i64 %h, ptr %to) {
  %s = alloca [144 x i8], align 8
  %fd = call i32 @descriptor(i64 %h)
  %r = call i32 @"fstat${inode64}"(i32 %fd, ptr %s)
  %ok = call i32 @bl.result(i32 %r)
  %good = icmp ne i32 %ok, 0
  br i1 %good, label %fill, label %done
fill:
  call void @llvm.memset.p0.i64(ptr %to, i8 0, i64 52, i1 false)
  call void @describe(ptr %s, ptr %to)
  ; The volume comes before the size.
  %device = load i32, ptr %s
  %size.p = getelementptr i8, ptr %to, i64 28
  %size = load i64, ptr %size.p, align 1
  store i32 %device, ptr %size.p
  %size.n = getelementptr i8, ptr %to, i64 32
  store i64 %size, ptr %size.n, align 1
  %links.p = getelementptr i8, ptr %s, i64 6
  %links = load i16, ptr %links.p
  %links.w = zext i16 %links to i32
  %links.t = getelementptr i8, ptr %to, i64 40
  store i32 %links.w, ptr %links.t
  %inode.p = getelementptr i8, ptr %s, i64 8
  %inode = load i64, ptr %inode.p
  %swapped = call i64 @llvm.fshl.i64(i64 %inode, i64 %inode, i64 32)
  %inode.t = getelementptr i8, ptr %to, i64 44
  store i64 %swapped, ptr %inode.t, align 1
  br label %done
done:
  ret i32 %ok
}

define i32 @files.times(i64 %h, ptr %created, ptr %used, ptr %written) {
  %d = alloca [64 x i8], align 8
  %ok = call i32 @files.information(i64 %h, ptr %d)
  %good = icmp ne i32 %ok, 0
  br i1 %good, label %fill, label %done
fill:
  %c = getelementptr i8, ptr %d, i64 4
  call void @copy_time(ptr %c, ptr %created)
  %u = getelementptr i8, ptr %d, i64 12
  call void @copy_time(ptr %u, ptr %used)
  %w = getelementptr i8, ptr %d, i64 20
  call void @copy_time(ptr %w, ptr %written)
  br label %done
done:
  ret i32 %ok
}
define internal void @copy_time(ptr %from, ptr %to) {
  %wanted = icmp ne ptr %to, null
  br i1 %wanted, label %copy, label %done
copy:
  %t = load i64, ptr %from, align 1
  store i64 %t, ptr %to, align 1
  br label %done
done:
  ret void
}

; rename replaces what is there, which only happens on Windows with flag 1.
define i32 @files.move_ex(ptr %from, ptr %to, i32 %flags) {
  %f = and i32 %flags, 1
  %replace = icmp ne i32 %f, 0
  %a = call i32 @access(ptr %to, i32 0)
  %there = icmp eq i32 %a, 0
  %keep = xor i1 %replace, true
  %refuse = and i1 %there, %keep
  br i1 %refuse, label %exists, label %go
exists:
  call void @bl.error(i32 183)
  ret i32 0
go:
  %r = call i32 @rename(ptr %from, ptr %to)
  %ok = call i32 @bl.result(i32 %r)
  ret i32 %ok
}
define i32 @files.move(ptr %from, ptr %to) {
  %r = call i32 @files.move_ex(ptr %from, ptr %to, i32 0)
  ret i32 %r
}

; COPYFILE_ALL is 15, _EXCL 1 << 17, _UNLINK 1 << 21.
define i32 @files.copy(ptr %from, ptr %to, i32 %keep) {
  %k = icmp ne i32 %keep, 0
  %flags = select i1 %k, i32 131087, i32 2097167
  %r = call i32 @copyfile(ptr %from, ptr %to, ptr null, i32 %flags)
  ret i32 %r
}

define i32 @files.make_directory(ptr %path) {
  %r = call i32 @mkdir(ptr %path, i16 zeroext 511)
  ret i32 %r
}

; Give a path of this system in the Windows form.
define internal i32 @give_path(ptr %path, ptr %to, i32 %room, i1 %wide) {
  %w = call ptr @bl.windows_path(ptr %path)
  %n = call i32 @bl.give(ptr %w, ptr %to, i32 %room, i1 %wide)
  call void @free(ptr %w)
  ret i32 %n
}
define internal i32 @directory(i32 %room, ptr %to, i1 %wide) {
  %d = call ptr @getcwd(ptr null, i64 0)
  %n = call i32 @give_path(ptr %d, ptr %to, i32 %room, i1 %wide)
  call void @free(ptr %d)
  ret i32 %n
}
define i32 @files.directory(i32 %room, ptr %to) {
  %n = call i32 @directory(i32 %room, ptr %to, i1 false)
  ret i32 %n
}
define i32 @files.directory_w(i32 %room, ptr %to) {
  %n = call i32 @directory(i32 %room, ptr %to, i1 true)
  ret i32 %n
}

@tmpdir = private constant [7 x i8] c"TMPDIR\00"
@tmp = private constant [6 x i8] c"/tmp/\00"
@slash = private constant [2 x i8] c"/\00"
define internal i32 @temporary(i32 %room, ptr %to, i1 %wide) {
  %e = call ptr @getenv(ptr @tmpdir)
  %none = icmp eq ptr %e, null
  %d = select i1 %none, ptr @tmp, ptr %e
  %n = call i64 @strlen(ptr %d)
  %size = add i64 %n, 2
  %p = call ptr @malloc(i64 %size)
  %c1 = call ptr @strcpy(ptr %p, ptr %d)
  ; It ends with a backslash.
  %last.n = sub i64 %n, 1
  %last.p = getelementptr i8, ptr %p, i64 %last.n
  %last = load i8, ptr %last.p
  %has = icmp eq i8 %last, 47
  br i1 %has, label %give, label %add
add:
  %c2 = call ptr @strcat(ptr %p, ptr @slash)
  br label %give
give:
  %r = call i32 @give_path(ptr %p, ptr %to, i32 %room, i1 %wide)
  call void @free(ptr %p)
  ret i32 %r
}
define i32 @files.temporary(i32 %room, ptr %to) {
  %n = call i32 @temporary(i32 %room, ptr %to, i1 false)
  ret i32 %n
}
define i32 @files.temporary_w(i32 %room, ptr %to) {
  %n = call i32 @temporary(i32 %room, ptr %to, i1 true)
  ret i32 %n
}

; An absolute path without `.`, `..` and doubled slashes. The file need not
; exist, so realpath will not do. Returns a new string.
define ptr @files.absolute(ptr %path) {
entry:
  %n = call i64 @strlen(ptr %path)
  %cwd = call ptr @getcwd(ptr null, i64 0)
  %c.n = call i64 @strlen(ptr %cwd)
  %s1 = add i64 %n, %c.n
  %size = add i64 %s1, 3
  %full = call ptr @malloc(i64 %size)
  %out = call ptr @malloc(i64 %size)
  %first = load i8, ptr %path
  %absolute = icmp eq i8 %first, 47
  %start = select i1 %absolute, ptr @empty, ptr %cwd
  %c1 = call ptr @strcpy(ptr %full, ptr %start)
  %c2 = call ptr @strcat(ptr %full, ptr @slash)
  %c3 = call ptr @strcat(ptr %full, ptr %path)
  call void @free(ptr %cwd)
  br label %part
part:
  ; %i is at a slash or the end; %o is the length of the output.
  %i = phi i64 [ 0, %entry ], [ %j, %next ]
  %o = phi i64 [ 0, %entry ], [ %o.next, %next ]
  %i.p = getelementptr i8, ptr %full, i64 %i
  %i.c = load i8, ptr %i.p
  %end = icmp eq i8 %i.c, 0
  br i1 %end, label %finish, label %begin
begin:
  %from = add i64 %i, 1
  br label %scan
scan:
  %j = phi i64 [ %from, %begin ], [ %j.next, %scan.more ]
  %j.p = getelementptr i8, ptr %full, i64 %j
  %j.c = load i8, ptr %j.p
  %is_end = icmp eq i8 %j.c, 0
  %is_slash = icmp eq i8 %j.c, 47
  %stop = or i1 %is_end, %is_slash
  br i1 %stop, label %whole, label %scan.more
scan.more:
  %j.next = add i64 %j, 1
  br label %scan
whole:
  %length = sub i64 %j, %from
  %from.p = getelementptr i8, ptr %full, i64 %from
  %nothing = icmp eq i64 %length, 0
  %b0 = load i8, ptr %from.p
  %dot0 = icmp eq i8 %b0, 46
  %one = icmp eq i64 %length, 1
  %same = and i1 %dot0, %one
  %skip = or i1 %nothing, %same
  br i1 %skip, label %next, label %maybe_up
maybe_up:
  %b1.p = getelementptr i8, ptr %from.p, i64 1
  %b1 = load i8, ptr %b1.p
  %dot1 = icmp eq i8 %b1, 46
  %two = icmp eq i64 %length, 2
  %d = and i1 %dot0, %dot1
  %up = and i1 %d, %two
  br i1 %up, label %back, label %copy
back:
  %k = phi i64 [ %o, %maybe_up ], [ %k.1, %back.more ]
  %root = icmp eq i64 %k, 0
  br i1 %root, label %next, label %back.more
back.more:
  %k.1 = sub i64 %k, 1
  %k.p = getelementptr i8, ptr %out, i64 %k.1
  %k.c = load i8, ptr %k.p
  %at_slash = icmp eq i8 %k.c, 47
  br i1 %at_slash, label %next, label %back
copy:
  %o.p = getelementptr i8, ptr %out, i64 %o
  store i8 47, ptr %o.p
  %o.1 = add i64 %o, 1
  %o.1p = getelementptr i8, ptr %out, i64 %o.1
  call void @llvm.memcpy.p0.p0.i64(ptr %o.1p, ptr %from.p, i64 %length, i1 false)
  %o.copied = add i64 %o.1, %length
  br label %next
next:
  %o.next = phi i64 [ %o, %whole ], [ 0, %back ], [ %k.1, %back.more ], [ %o.copied, %copy ]
  br label %part
finish:
  %is_root = icmp eq i64 %o, 0
  %o.s = select i1 %is_root, i64 1, i64 %o
  store i8 47, ptr %out
  %z.p = getelementptr i8, ptr %out, i64 %o.s
  store i8 0, ptr %z.p
  call void @free(ptr %full)
  ret ptr %out
}
@empty = private constant [1 x i8] zeroinitializer

define i32 @files.full_path(ptr %path, i32 %room, ptr %to, ptr %name) {
  %a = call ptr @files.absolute(ptr %path)
  %n = call i32 @give_path(ptr %a, ptr %to, i32 %room, i1 false)
  call void @free(ptr %a)
  %wanted = icmp ne ptr %name, null
  %fits = icmp ult i32 %n, %room
  %tell = and i1 %wanted, %fits
  br i1 %tell, label %find, label %done
find:
  %last = call ptr @strrchr(ptr %to, i32 92)
  %after = getelementptr i8, ptr %last, i64 1
  store ptr %after, ptr %name
  br label %done
done:
  ret i32 %n
}
define i32 @files.full_path_w(ptr %path, i32 %room, ptr %to, ptr %name) {
entry:
  %a = call ptr @files.absolute(ptr %path)
  %n = call i32 @give_path(ptr %a, ptr %to, i32 %room, i1 true)
  call void @free(ptr %a)
  %wanted = icmp ne ptr %name, null
  %fits = icmp ult i32 %n, %room
  %tell = and i1 %wanted, %fits
  %n.w = zext i32 %n to i64
  br i1 %tell, label %find, label %done
find:
  %i = phi i64 [ %n.w, %entry ], [ %i.1, %find ]
  %i.1 = sub i64 %i, 1
  %p = getelementptr i16, ptr %to, i64 %i.1
  %c = load i16, ptr %p, align 1
  %slash = icmp eq i16 %c, 92
  br i1 %slash, label %found, label %find
found:
  %after = getelementptr i16, ptr %to, i64 %i
  store ptr %after, ptr %name
  br label %done
done:
  ret i32 %n
}

; A search: kind and references, then the DIR, the directory and the pattern.
%search = type { i32, i32, ptr, ptr, ptr }
@every = private constant [4 x i8] c"*.*\00"
@star = private constant [2 x i8] c"*\00"
@dot = private constant [2 x i8] c".\00"

define internal ptr @find_first(ptr %path, ptr %to, i1 %wide) {
  %p = call ptr @strdup(ptr %path)
  %last = call ptr @strrchr(ptr %p, i32 47)
  %plain = icmp eq ptr %last, null
  br i1 %plain, label %here, label %split
here:
  br label %go
split:
  store i8 0, ptr %last
  %after = getelementptr i8, ptr %last, i64 1
  %first = load i8, ptr %p
  %root = icmp eq i8 %first, 0
  %dir.s = select i1 %root, ptr @slash, ptr %p
  br label %go
go:
  %dir = phi ptr [ @dot, %here ], [ %dir.s, %split ]
  %pattern = phi ptr [ %p, %here ], [ %after, %split ]
  %c = call i32 @strcmp(ptr %pattern, ptr @every)
  %all = icmp eq i32 %c, 0
  %pattern.s = select i1 %all, ptr @star, ptr %pattern
  %d = call ptr @"opendir${inode64}"(ptr %dir)
  %none = icmp eq ptr %d, null
  br i1 %none, label %no_directory, label %open
no_directory:
  ; ERROR_PATH_NOT_FOUND.
  call void @free(ptr %p)
  call void @bl.error(i32 3)
  ret ptr inttoptr (i64 -1 to ptr)
open:
  %s = call ptr @calloc(i64 1, i64 32)
  store i32 5, ptr %s
  %d.p = getelementptr %search, ptr %s, i64 0, i32 2
  store ptr %d, ptr %d.p
  %dir.p = getelementptr %search, ptr %s, i64 0, i32 3
  %dir.c = call ptr @strdup(ptr %dir)
  store ptr %dir.c, ptr %dir.p
  %pattern.p = getelementptr %search, ptr %s, i64 0, i32 4
  %pattern.c = call ptr @strdup(ptr %pattern.s)
  store ptr %pattern.c, ptr %pattern.p
  call void @free(ptr %p)
  %ok = call i32 @find_next(ptr %s, ptr %to, i1 %wide)
  %found = icmp ne i32 %ok, 0
  br i1 %found, label %yes, label %no
yes:
  ret ptr %s
no:
  %x = call i32 @files.find_close(ptr %s)
  call void @bl.error(i32 2)
  ret ptr inttoptr (i64 -1 to ptr)
}

define internal i32 @find_next(ptr %s, ptr %to, i1 %wide) {
  %st = alloca [144 x i8], align 8
  %d.p = getelementptr %search, ptr %s, i64 0, i32 2
  %d = load ptr, ptr %d.p
  %dir.p = getelementptr %search, ptr %s, i64 0, i32 3
  %dir = load ptr, ptr %dir.p
  %pattern.p = getelementptr %search, ptr %s, i64 0, i32 4
  %pattern = load ptr, ptr %pattern.p
  br label %loop
loop:
  %e = call ptr @"readdir${inode64}"(ptr %d)
  %end = icmp eq ptr %e, null
  br i1 %end, label %no_more, label %look
no_more:
  ; ERROR_NO_MORE_FILES.
  call void @bl.error(i32 18)
  ret i32 0
look:
  %name = getelementptr i8, ptr %e, i64 21
  ; FNM_CASEFOLD and FNM_NOESCAPE.
  %m = call i32 @fnmatch(ptr %pattern, ptr %name, i32 17)
  %matches = icmp eq i32 %m, 0
  br i1 %matches, label %found, label %loop
found:
  %n1 = call i64 @strlen(ptr %dir)
  %n2 = call i64 @strlen(ptr %name)
  %n3 = add i64 %n1, %n2
  %size = add i64 %n3, 2
  %path = call ptr @malloc(i64 %size)
  %c1 = call ptr @strcpy(ptr %path, ptr %dir)
  %c2 = call ptr @strcat(ptr %path, ptr @slash)
  %c3 = call ptr @strcat(ptr %path, ptr %name)
  call void @llvm.memset.p0.i64(ptr %st, i8 0, i64 144, i1 false)
  %r = call i32 @"stat${inode64}"(ptr %path, ptr %st)
  call void @free(ptr %path)
  %whole = select i1 %wide, i64 592, i64 320
  call void @llvm.memset.p0.i64(ptr %to, i8 0, i64 %whole, i1 false)
  call void @describe(ptr %st, ptr %to)
  %name.to = getelementptr i8, ptr %to, i64 44
  %g = call i32 @bl.give(ptr %name, ptr %name.to, i32 260, i1 %wide)
  ret i32 1
}

define ptr @files.find(ptr %path, ptr %to) {
  %r = call ptr @find_first(ptr %path, ptr %to, i1 false)
  ret ptr %r
}
define ptr @files.find_w(ptr %path, ptr %to) {
  %r = call ptr @find_first(ptr %path, ptr %to, i1 true)
  ret ptr %r
}
define ptr @files.find_ex(ptr %path, i32 %level, ptr %to) {
  %r = call ptr @find_first(ptr %path, ptr %to, i1 true)
  ret ptr %r
}
define i32 @files.next(ptr %s, ptr %to) {
  %r = call i32 @find_next(ptr %s, ptr %to, i1 false)
  ret i32 %r
}
define i32 @files.next_w(ptr %s, ptr %to) {
  %r = call i32 @find_next(ptr %s, ptr %to, i1 true)
  ret i32 %r
}
define i32 @files.find_close(ptr %s) {
  %d.p = getelementptr %search, ptr %s, i64 0, i32 2
  %d = load ptr, ptr %d.p
  %c = call i32 @closedir(ptr %d)
  %dir.p = getelementptr %search, ptr %s, i64 0, i32 3
  %dir = load ptr, ptr %dir.p
  call void @free(ptr %dir)
  %pattern.p = getelementptr %search, ptr %s, i64 0, i32 4
  %pattern = load ptr, ptr %pattern.p
  call void @free(ptr %pattern)
  call void @free(ptr %s)
  ret i32 1
}

; ---- Names -----------------------------------------------------------------

; There are no short names, so the long one is the one given.
define i32 @files.long_name_w(ptr %from, ptr %to, i32 %room) {
  %s = call ptr @bl.narrow(ptr %from)
  %path = call ptr @bl.path(ptr %s)
  %a = call i32 @access(ptr %path, i32 0)
  call void @free(ptr %path)
  %there = icmp eq i32 %a, 0
  br i1 %there, label %give, label %missing
give:
  %n = call i32 @bl.give(ptr %s, ptr %to, i32 %room, i1 true)
  call void @free(ptr %s)
  ret i32 %n
missing:
  call void @free(ptr %s)
  call void @bl.error(i32 2)
  ret i32 0
}

define i32 @files.final_path_w(i64 %h, ptr %to, i32 %room, i32 %flags) {
  %buffer = alloca [1024 x i8]
  %h.n = trunc i64 %h to i32
  %fd.1 = sdiv i32 %h.n, 4
  %fd = sub i32 %fd.1, 1
  ; F_GETPATH
  %r = call i32 (i32, i32, ...) @fcntl(i32 %fd, i32 50, ptr %buffer)
  %ok = icmp eq i32 %r, 0
  br i1 %ok, label %give, label %bad
give:
  %w = call ptr @bl.windows_path(ptr %buffer)
  %n = call i32 @bl.give(ptr %w, ptr %to, i32 %room, i1 true)
  call void @free(ptr %w)
  ret i32 %n
bad:
  call void @bl.error(i32 6)
  ret i32 0
}

define i32 @files.compare_times(ptr %a, ptr %b) {
  %x = load i64, ptr %a, align 4
  %y = load i64, ptr %b, align 4
  %more = icmp ugt i64 %x, %y
  %less = icmp ult i64 %x, %y
  %m = zext i1 %more to i32
  %l = zext i1 %less to i32
  %r = sub i32 %m, %l
  ret i32 %r
}
