; Threads and what they wait for.
;
; Lifted code holds @bl.lock while it runs, so none of this needs atomic
; operations. Waiting is always the same: until a condition is true, sleep on
; @bl.changed, which is signalled after every change.
;
;= ptr CreateThread(ptr, i64, i64, i64, i32, ptr) = threads.create
;= ptr _beginthreadex(ptr, i32, i64, i64, i32, ptr) = threads.create_crt
;= void ExitThread|_endthreadex(cpu, i32) = threads.exit
;= i32 ResumeThread(ptr) = threads.resume
;= i64 GetCurrentThread() => -2
;= i32 GetCurrentThreadId() = threads.id
;= i32 GetExitCodeThread(ptr, ptr) = threads.exit_code
;= i32 SetThreadPriority(ptr, i32) => 1
;= i32 GetThreadPriority(ptr) => 0
;= i32 SetThreadDescription(ptr, ptr) => 0
;= i64 SetThreadAffinityMask(ptr, i64) => 1
;= i32 SetThreadStackGuarantee(ptr) => 1
;= i32 SwitchToThread() = sched_yield blocks
;= i32 WaitForSingleObject(ptr, i32) = threads.wait
;= i32 WaitForSingleObjectEx(ptr, i32, i32) = threads.wait_ex
;= i32 WaitForMultipleObjects(i32, ptr, i32, i32) = threads.wait_many
;= ptr CreateEventA|CreateEventW(ptr, i32, i32, ptr) = threads.event
;= ptr CreateEventExA|CreateEventExW(ptr, ptr, i32, i32) = threads.event_ex
;= i32 SetEvent(ptr) = threads.set
;= i32 ResetEvent(ptr) = threads.reset
;= ptr CreateMutexA|CreateMutexW(ptr, i32, ptr) = threads.mutex
;= i32 ReleaseMutex(ptr) = threads.release_mutex
;= ptr CreateSemaphoreA|CreateSemaphoreW(ptr, i32, i32, ptr) = threads.semaphore
;= i32 ReleaseSemaphore(ptr, i32, ptr) = threads.release_semaphore
;= void InitializeCriticalSection|RtlInitializeCriticalSection(ptr) = threads.section
;= i32 InitializeCriticalSectionAndSpinCount(ptr, i32) = threads.section_spin
;= i32 InitializeCriticalSectionEx(ptr, i32, i32) = threads.section_spin
;= void DeleteCriticalSection|RtlDeleteCriticalSection(ptr) = threads.section
;= void EnterCriticalSection|RtlEnterCriticalSection(ptr) = threads.enter
;= i32 TryEnterCriticalSection(ptr) = threads.try_enter
;= void LeaveCriticalSection|RtlLeaveCriticalSection(ptr) = threads.leave
;= void InitializeSRWLock|InitializeConditionVariable(ptr) = threads.clear
;= void AcquireSRWLockExclusive(ptr) = threads.exclusive
;= void AcquireSRWLockShared(ptr) = threads.shared
;= i8 TryAcquireSRWLockExclusive(ptr) = threads.try_exclusive
;= i8 TryAcquireSRWLockShared(ptr) = threads.try_shared
;= void ReleaseSRWLockExclusive(ptr) = threads.end_exclusive
;= void ReleaseSRWLockShared(ptr) = threads.end_shared
;= i32 SleepConditionVariableCS(ptr, ptr, i32) = threads.sleep_section
;= i32 SleepConditionVariableSRW(ptr, ptr, i32, i32) = threads.sleep_srw
;= void WakeConditionVariable|WakeAllConditionVariable(ptr) = threads.wake
;= i32 WaitOnAddress(ptr, ptr, i64, i32) = threads.wait_on
;= void WakeByAddressSingle|WakeByAddressAll(ptr) = threads.changed
;= i32 InitOnceExecuteOnce(cpu, ptr, i64, i64, ptr) = threads.once
;= i32 InitOnceBeginInitialize(ptr, i32, ptr, ptr) = threads.once_begin
;= i32 InitOnceComplete(ptr, i32, i64) = threads.once_end
;= i32 TlsAlloc() = threads.slot
;= i32 FlsAlloc(ptr) = threads.slot
;= i32 TlsFree|FlsFree(i32) = threads.free_slot
;= i64 TlsGetValue|FlsGetValue(i32) = threads.get
;= i32 TlsSetValue|FlsSetValue(i32, i64) = threads.put
;= void InitializeSListHead|RtlInitializeSListHead(ptr) = threads.list
;= ptr InterlockedPushEntrySList(ptr, ptr) = threads.push
;= ptr InterlockedPopEntrySList(ptr) = threads.pop
;= ptr InterlockedFlushSList(ptr) = threads.flush

; Kind (1 event, 2 mutex, 3 semaphore, 4 thread), references, then:
;   event      signalled, whether it stays so
;   mutex      times taken, -, owner
;   semaphore  count, largest count
;   thread     ended, suspended, its number, exit code
%object = type { i32, i32, i32, i32, i32, i32 }

@bl.changed = external global i8
@bl.lock = external global i8
@bl.threads = external global i32
@bl.teb = external thread_local global ptr

declare void @bl.enter()
declare void @bl.leave()
declare void @bl.error(i32)
declare i32 @bl.new_id()
declare ptr @bl.thread_start(i32)
declare void @bl.thread_end(ptr)
declare void @bl.tls_callbacks(ptr, i64)
declare i64 @bl.callback(ptr, i64, i64, i64, i64, i64)
declare void @process.release(ptr)
declare void @exit(i32) noreturn
declare ptr @calloc(i64, i64)
declare void @free(ptr)
declare i32 @sched_yield()
declare i32 @pthread_attr_init(ptr)
declare i32 @pthread_attr_setstacksize(ptr, i64)
declare i32 @pthread_attr_setdetachstate(ptr, i32)
declare i32 @pthread_attr_destroy(ptr)
declare i32 @pthread_create(ptr, ptr, ptr, ptr)
declare void @pthread_exit(ptr) noreturn
declare i32 @pthread_cond_broadcast(ptr)
declare i32 @pthread_cond_wait(ptr, ptr)
declare i32 @pthread_cond_timedwait_relative_np(ptr, ptr, ptr)
declare i64 @clock_gettime_nsec_np(i32)
declare i32 @memcmp(ptr, ptr, i64)
declare void @llvm.memset.p0.i64(ptr, i8, i64, i1)

define i32 @threads.id() {
  %teb = load ptr, ptr @bl.teb
  %p = getelementptr i8, ptr %teb, i64 72
  %id = load i32, ptr %p
  ret i32 %id
}

define void @threads.changed(ptr %what) {
  %r = call i32 @pthread_cond_broadcast(ptr @bl.changed)
  ret void
}

; ---- Waiting ---------------------------------------------------------------

; When a wait of some milliseconds is over, -1 being never.
define internal i64 @deadline(i32 %ms) {
  %forever = icmp eq i32 %ms, -1
  br i1 %forever, label %never, label %some
never:
  ret i64 -1
some:
  %now = call i64 @clock_gettime_nsec_np(i32 8)
  %w = zext i32 %ms to i64
  %ns = mul i64 %w, 1000000
  %r = add i64 %now, %ns
  ret i64 %r
}

; Sleep until something changes. False once the time is over.
define internal i1 @pause(i64 %deadline) {
  %t = alloca { i64, i64 }
  %forever = icmp eq i64 %deadline, -1
  br i1 %forever, label %wait, label %timed
wait:
  %r1 = call i32 @pthread_cond_wait(ptr @bl.changed, ptr @bl.lock)
  ret i1 true
timed:
  %now = call i64 @clock_gettime_nsec_np(i32 8)
  %over = icmp uge i64 %now, %deadline
  br i1 %over, label %no, label %sleep
no:
  ret i1 false
sleep:
  %left = sub i64 %deadline, %now
  %s = udiv i64 %left, 1000000000
  %ns = urem i64 %left, 1000000000
  store i64 %s, ptr %t
  %ns.p = getelementptr i64, ptr %t, i64 1
  store i64 %ns, ptr %ns.p
  %r2 = call i32 @pthread_cond_timedwait_relative_np(ptr @bl.changed, ptr @bl.lock, ptr %t)
  ret i1 true
}

; Whether a wait for an object is over, and with %take, what that does to it.
define internal i1 @ready(ptr %h, i1 %take) {
  %v = ptrtoint ptr %h to i64
  %small = icmp ult i64 %v, 1048576
  br i1 %small, label %yes, label %pseudo
pseudo:
  ; This process and this thread have not ended.
  %negative = icmp slt i64 %v, 0
  br i1 %negative, label %no, label %look
look:
  %kind = load i32, ptr %h
  %a.p = getelementptr %object, ptr %h, i64 0, i32 2
  %a = load i32, ptr %a.p
  %set = icmp ne i32 %a, 0
  %b.p = getelementptr %object, ptr %h, i64 0, i32 3
  %b = load i32, ptr %b.p
  switch i32 %kind, label %yes [
    i32 1, label %event
    i32 2, label %mutex
    i32 3, label %semaphore
    i32 4, label %thread
  ]
event:
  br i1 %set, label %event.set, label %no
event.set:
  %stays = icmp ne i32 %b, 0
  %automatic = xor i1 %stays, true
  %clear = and i1 %automatic, %take
  br i1 %clear, label %event.clear, label %yes
event.clear:
  store i32 0, ptr %a.p
  br label %yes
mutex:
  %owner.p = getelementptr %object, ptr %h, i64 0, i32 4
  %owner = load i32, ptr %owner.p
  %me = call i32 @threads.id()
  %mine = icmp eq i32 %owner, %me
  %free = xor i1 %set, true
  %ok = or i1 %mine, %free
  br i1 %ok, label %mutex.ok, label %no
mutex.ok:
  br i1 %take, label %mutex.take, label %yes
mutex.take:
  store i32 %me, ptr %owner.p
  %a.1 = add i32 %a, 1
  store i32 %a.1, ptr %a.p
  br label %yes
semaphore:
  br i1 %set, label %semaphore.ok, label %no
semaphore.ok:
  br i1 %take, label %semaphore.take, label %yes
semaphore.take:
  %a.2 = sub i32 %a, 1
  store i32 %a.2, ptr %a.p
  br label %yes
thread:
  br i1 %set, label %yes, label %no
yes:
  ret i1 true
no:
  ret i1 false
}

define i32 @threads.wait(ptr %h, i32 %ms) {
  %none = icmp eq ptr %h, null
  br i1 %none, label %bad, label %go
bad:
  call void @bl.error(i32 6)
  ret i32 -1
go:
  %end = call i64 @deadline(i32 %ms)
  br label %loop
loop:
  %r = call i1 @ready(ptr %h, i1 true)
  br i1 %r, label %yes, label %sleep
sleep:
  %more = call i1 @pause(i64 %end)
  br i1 %more, label %loop, label %over
yes:
  ret i32 0
over:
  ret i32 258
}
define i32 @threads.wait_ex(ptr %h, i32 %ms, i32 %alertable) {
  %r = call i32 @threads.wait(ptr %h, i32 %ms)
  ret i32 %r
}

define i32 @threads.wait_many(i32 %count, ptr %list, i32 %all, i32 %ms) {
  %end = call i64 @deadline(i32 %ms)
  %every = icmp ne i32 %all, 0
  %any = xor i1 %every, true
  br label %again
again:
  br label %loop
loop:
  %n = phi i32 [ 0, %again ], [ %n.1, %next ]
  %done = icmp eq i32 %n, %count
  br i1 %done, label %checked, label %look
look:
  %n.w = zext i32 %n to i64
  %h.p = getelementptr ptr, ptr %list, i64 %n.w
  %h = load ptr, ptr %h.p
  %r = call i1 @ready(ptr %h, i1 %any)
  %n.1 = add i32 %n, 1
  ; The first that is ready ends one kind of wait, the first that is not the
  ; other's attempt.
  %decided = xor i1 %r, %every
  br i1 %decided, label %stop, label %next
next:
  br label %loop
stop:
  br i1 %any, label %one, label %sleep
one:
  ret i32 %n
checked:
  br i1 %every, label %take, label %sleep
take:
  %m = phi i32 [ 0, %checked ], [ %m.1, %taken ]
  %t.done = icmp eq i32 %m, %count
  br i1 %t.done, label %yes, label %taken
taken:
  %m.w = zext i32 %m to i64
  %t.p = getelementptr ptr, ptr %list, i64 %m.w
  %t = load ptr, ptr %t.p
  %t.r = call i1 @ready(ptr %t, i1 true)
  %m.1 = add i32 %m, 1
  br label %take
yes:
  ret i32 0
sleep:
  %more = call i1 @pause(i64 %end)
  br i1 %more, label %again, label %over
over:
  ret i32 258
}

; ---- Objects ---------------------------------------------------------------

define internal ptr @new(i32 %kind, i32 %a, i32 %b) {
  %o = call ptr @calloc(i64 1, i64 24)
  store i32 %kind, ptr %o
  %refs = getelementptr %object, ptr %o, i64 0, i32 1
  store i32 1, ptr %refs
  %a.p = getelementptr %object, ptr %o, i64 0, i32 2
  store i32 %a, ptr %a.p
  %b.p = getelementptr %object, ptr %o, i64 0, i32 3
  store i32 %b, ptr %b.p
  call void @bl.error(i32 0)
  ret ptr %o
}

define ptr @threads.event(ptr %security, i32 %manual, i32 %set, ptr %name) {
  %o = call ptr @new(i32 1, i32 %set, i32 %manual)
  ret ptr %o
}
; Flag 1 is manual reset, 2 initially set.
define ptr @threads.event_ex(ptr %security, ptr %name, i32 %flags, i32 %access) {
  %manual = and i32 %flags, 1
  %set = and i32 %flags, 2
  %o = call ptr @new(i32 1, i32 %set, i32 %manual)
  ret ptr %o
}
define internal i32 @state(ptr %h, i32 %v) {
  %p = getelementptr %object, ptr %h, i64 0, i32 2
  store i32 %v, ptr %p
  call void @threads.changed(ptr %h)
  ret i32 1
}
define i32 @threads.set(ptr %h) {
  %r = call i32 @state(ptr %h, i32 1)
  ret i32 %r
}
define i32 @threads.reset(ptr %h) {
  %r = call i32 @state(ptr %h, i32 0)
  ret i32 %r
}

define ptr @threads.mutex(ptr %security, i32 %owned, ptr %name) {
  %o = call ptr @new(i32 2, i32 0, i32 0)
  %own = icmp ne i32 %owned, 0
  br i1 %own, label %take, label %done
take:
  %r = call i1 @ready(ptr %o, i1 true)
  br label %done
done:
  ret ptr %o
}
define i32 @threads.release_mutex(ptr %h) {
  %n.p = getelementptr %object, ptr %h, i64 0, i32 2
  %n = load i32, ptr %n.p
  %owner.p = getelementptr %object, ptr %h, i64 0, i32 4
  %owner = load i32, ptr %owner.p
  %me = call i32 @threads.id()
  %mine = icmp eq i32 %owner, %me
  %taken = icmp ne i32 %n, 0
  %ok = and i1 %mine, %taken
  br i1 %ok, label %yes, label %no
yes:
  %left = sub i32 %n, 1
  %r = call i32 @state(ptr %h, i32 %left)
  ret i32 1
no:
  ; ERROR_NOT_OWNER.
  call void @bl.error(i32 288)
  ret i32 0
}

define ptr @threads.semaphore(ptr %security, i32 %count, i32 %most, ptr %name) {
  %o = call ptr @new(i32 3, i32 %count, i32 %most)
  ret ptr %o
}
define i32 @threads.release_semaphore(ptr %h, i32 %by, ptr %old) {
  %n.p = getelementptr %object, ptr %h, i64 0, i32 2
  %n = load i32, ptr %n.p
  %most.p = getelementptr %object, ptr %h, i64 0, i32 3
  %most = load i32, ptr %most.p
  %new = add i32 %n, %by
  %ok = icmp sle i32 %new, %most
  br i1 %ok, label %yes, label %no
no:
  ; ERROR_TOO_MANY_POSTS.
  call void @bl.error(i32 298)
  ret i32 0
yes:
  %tell = icmp ne ptr %old, null
  br i1 %tell, label %store, label %go
store:
  store i32 %n, ptr %old
  br label %go
go:
  %r = call i32 @state(ptr %h, i32 %new)
  ret i32 1
}

; ---- Threads ---------------------------------------------------------------

define ptr @threads.create(ptr %security, i64 %stack, i64 %start, i64 %argument, i32 %flags, ptr %id.to) {
  %attr = alloca [64 x i8], align 8
  %pthread = alloca ptr
  ; Flag 4: suspended.
  %s = lshr i32 %flags, 2
  %suspended = and i32 %s, 1
  %o = call ptr @new(i32 4, i32 0, i32 %suspended)
  %refs = getelementptr %object, ptr %o, i64 0, i32 1
  store i32 2, ptr %refs
  %id = call i32 @bl.new_id()
  %id.p = getelementptr %object, ptr %o, i64 0, i32 4
  store i32 %id, ptr %id.p
  ; STILL_ACTIVE.
  %code.p = getelementptr %object, ptr %o, i64 0, i32 5
  store i32 259, ptr %code.p
  %tell = icmp ne ptr %id.to, null
  br i1 %tell, label %store, label %go
store:
  store i32 %id, ptr %id.to
  br label %go
go:
  %a = call ptr @calloc(i64 3, i64 8)
  store ptr %o, ptr %a
  %a1 = getelementptr i64, ptr %a, i64 1
  store i64 %start, ptr %a1
  %a2 = getelementptr i64, ptr %a, i64 2
  store i64 %argument, ptr %a2
  %r1 = call i32 @pthread_attr_init(ptr %attr)
  %r2 = call i32 @pthread_attr_setstacksize(ptr %attr, i64 67108864)
  %r3 = call i32 @pthread_attr_setdetachstate(ptr %attr, i32 2)
  %n = load i32, ptr @bl.threads
  %n.1 = add i32 %n, 1
  store i32 %n.1, ptr @bl.threads
  %r4 = call i32 @pthread_create(ptr %pthread, ptr %attr, ptr @thread_main, ptr %a)
  %r5 = call i32 @pthread_attr_destroy(ptr %attr)
  %bad = icmp ne i32 %r4, 0
  br i1 %bad, label %failed, label %good
failed:
  store i32 %n, ptr @bl.threads
  call void @free(ptr %a)
  call void @free(ptr %o)
  call void @bl.error(i32 8)
  ret ptr null
good:
  ret ptr %o
}
define ptr @threads.create_crt(ptr %security, i32 %stack, i64 %start, i64 %argument, i32 %flags, ptr %id) {
  %o = call ptr @threads.create(ptr %security, i64 0, i64 %start, i64 %argument, i32 %flags, ptr %id)
  ret ptr %o
}

define internal ptr @thread_main(ptr %a) {
  call void @bl.enter()
  %o = load ptr, ptr %a
  %a1 = getelementptr i64, ptr %a, i64 1
  %start = load i64, ptr %a1
  %a2 = getelementptr i64, ptr %a, i64 2
  %argument = load i64, ptr %a2
  call void @free(ptr %a)
  %id.p = getelementptr %object, ptr %o, i64 0, i32 4
  %id = load i32, ptr %id.p
  %cpu = call ptr @bl.thread_start(i32 %id)
  %teb = load ptr, ptr @bl.teb
  %self = getelementptr i8, ptr %teb, i64 12000
  store ptr %o, ptr %self
  %suspended.p = getelementptr %object, ptr %o, i64 0, i32 3
  br label %held
held:
  %suspended = load i32, ptr %suspended.p
  %wait = icmp ne i32 %suspended, 0
  br i1 %wait, label %sleep, label %go
sleep:
  %p = call i1 @pause(i64 -1)
  br label %held
go:
  call void @bl.tls_callbacks(ptr %cpu, i64 2)
  %r = call i64 @bl.callback(ptr %cpu, i64 %start, i64 %argument, i64 0, i64 0, i64 0)
  %code = trunc i64 %r to i32
  call void @threads.exit(ptr %cpu, i32 %code)
  unreachable
}

define void @threads.exit(ptr %cpu, i32 %code) {
  %teb = load ptr, ptr @bl.teb
  %self = getelementptr i8, ptr %teb, i64 12000
  %o = load ptr, ptr %self
  call void @bl.thread_end(ptr %cpu)
  %n = load i32, ptr @bl.threads
  %left = sub i32 %n, 1
  store i32 %left, ptr @bl.threads
  ; The process ends with its last thread.
  %last = icmp eq i32 %left, 0
  br i1 %last, label %end, label %more
end:
  call void @exit(i32 %code)
  unreachable
more:
  %first = icmp eq ptr %o, null
  br i1 %first, label %leave, label %tell
tell:
  %code.p = getelementptr %object, ptr %o, i64 0, i32 5
  store i32 %code, ptr %code.p
  %s = call i32 @state(ptr %o, i32 1)
  call void @process.release(ptr %o)
  br label %leave
leave:
  call void @bl.leave()
  call void @pthread_exit(ptr null)
  unreachable
}

define i32 @threads.resume(ptr %h) {
  %p = getelementptr %object, ptr %h, i64 0, i32 3
  %old = load i32, ptr %p
  store i32 0, ptr %p
  call void @threads.changed(ptr %h)
  ret i32 %old
}

define i32 @threads.exit_code(ptr %h, ptr %to) {
  %v = ptrtoint ptr %h to i64
  %self = icmp slt i64 %v, 0
  br i1 %self, label %active, label %look
active:
  store i32 259, ptr %to
  ret i32 1
look:
  %code.p = getelementptr %object, ptr %h, i64 0, i32 5
  %code = load i32, ptr %code.p
  store i32 %code, ptr %to
  ret i32 1
}

; ---- Locks in the program's memory -----------------------------------------

; CRITICAL_SECTION: a pointer for debuggers, count of locks, recursion at 12,
; owner at 16.
define void @threads.section(ptr %s) {
  call void @llvm.memset.p0.i64(ptr %s, i8 0, i64 40, i1 false)
  %count = getelementptr i8, ptr %s, i64 8
  store i32 -1, ptr %count
  ret void
}
define i32 @threads.section_spin(ptr %s, i32 %spins) {
  call void @threads.section(ptr %s)
  ret i32 1
}
define i32 @threads.try_enter(ptr %s) {
  %me = call i32 @threads.id()
  %owner.p = getelementptr i8, ptr %s, i64 16
  %owner = load i32, ptr %owner.p
  %free = icmp eq i32 %owner, 0
  %mine = icmp eq i32 %owner, %me
  %ok = or i1 %free, %mine
  br i1 %ok, label %take, label %no
take:
  store i32 %me, ptr %owner.p
  %n.p = getelementptr i8, ptr %s, i64 12
  %n = load i32, ptr %n.p
  %n.1 = add i32 %n, 1
  store i32 %n.1, ptr %n.p
  ret i32 1
no:
  ret i32 0
}
define void @threads.enter(ptr %s) {
  br label %loop
loop:
  %r = call i32 @threads.try_enter(ptr %s)
  %ok = icmp ne i32 %r, 0
  br i1 %ok, label %done, label %sleep
sleep:
  %p = call i1 @pause(i64 -1)
  br label %loop
done:
  ret void
}
define void @threads.leave(ptr %s) {
  %n.p = getelementptr i8, ptr %s, i64 12
  %n = load i32, ptr %n.p
  %left = sub i32 %n, 1
  store i32 %left, ptr %n.p
  %free = icmp eq i32 %left, 0
  br i1 %free, label %release, label %done
release:
  %owner.p = getelementptr i8, ptr %s, i64 16
  store i32 0, ptr %owner.p
  call void @threads.changed(ptr %s)
  br label %done
done:
  ret void
}

; SRWLOCK: 0 free, -1 one writer, else the number of readers.
define void @threads.clear(ptr %p) {
  store i64 0, ptr %p
  ret void
}
define i8 @threads.try_exclusive(ptr %l) {
  %v = load i64, ptr %l
  %free = icmp eq i64 %v, 0
  br i1 %free, label %take, label %no
take:
  store i64 -1, ptr %l
  ret i8 1
no:
  ret i8 0
}
define i8 @threads.try_shared(ptr %l) {
  %v = load i64, ptr %l
  %ok = icmp sge i64 %v, 0
  br i1 %ok, label %take, label %no
take:
  %v.1 = add i64 %v, 1
  store i64 %v.1, ptr %l
  ret i8 1
no:
  ret i8 0
}
define void @threads.exclusive(ptr %l) {
  br label %loop
loop:
  %r = call i8 @threads.try_exclusive(ptr %l)
  %ok = icmp ne i8 %r, 0
  br i1 %ok, label %done, label %sleep
sleep:
  %p = call i1 @pause(i64 -1)
  br label %loop
done:
  ret void
}
define void @threads.shared(ptr %l) {
  br label %loop
loop:
  %r = call i8 @threads.try_shared(ptr %l)
  %ok = icmp ne i8 %r, 0
  br i1 %ok, label %done, label %sleep
sleep:
  %p = call i1 @pause(i64 -1)
  br label %loop
done:
  ret void
}
define void @threads.end_exclusive(ptr %l) {
  store i64 0, ptr %l
  call void @threads.changed(ptr %l)
  ret void
}
define void @threads.end_shared(ptr %l) {
  %v = load i64, ptr %l
  %v.1 = sub i64 %v, 1
  store i64 %v.1, ptr %l
  call void @threads.changed(ptr %l)
  ret void
}

; CONDITION_VARIABLE: how often it was signalled. Every signal wakes everyone,
; which programs have to expect.
define void @threads.wake(ptr %c) {
  %v = load i64, ptr %c
  %v.1 = add i64 %v, 1
  store i64 %v.1, ptr %c
  call void @threads.changed(ptr %c)
  ret void
}
define internal i1 @signalled(ptr %c, i64 %before, i32 %ms) {
  %end = call i64 @deadline(i32 %ms)
  br label %loop
loop:
  %v = load i64, ptr %c
  %same = icmp eq i64 %v, %before
  br i1 %same, label %sleep, label %yes
sleep:
  %more = call i1 @pause(i64 %end)
  br i1 %more, label %loop, label %no
yes:
  ret i1 true
no:
  call void @bl.error(i32 1460)
  ret i1 false
}
define i32 @threads.sleep_section(ptr %c, ptr %s, i32 %ms) {
  %before = load i64, ptr %c
  call void @threads.leave(ptr %s)
  %ok = call i1 @signalled(ptr %c, i64 %before, i32 %ms)
  call void @threads.enter(ptr %s)
  %r = zext i1 %ok to i32
  ret i32 %r
}
; Flag 1: the lock is held for reading.
define i32 @threads.sleep_srw(ptr %c, ptr %l, i32 %ms, i32 %flags) {
  %before = load i64, ptr %c
  %f = and i32 %flags, 1
  %reading = icmp ne i32 %f, 0
  br i1 %reading, label %shared, label %exclusive
shared:
  call void @threads.end_shared(ptr %l)
  %ok1 = call i1 @signalled(ptr %c, i64 %before, i32 %ms)
  call void @threads.shared(ptr %l)
  %r1 = zext i1 %ok1 to i32
  ret i32 %r1
exclusive:
  call void @threads.end_exclusive(ptr %l)
  %ok2 = call i1 @signalled(ptr %c, i64 %before, i32 %ms)
  call void @threads.exclusive(ptr %l)
  %r2 = zext i1 %ok2 to i32
  ret i32 %r2
}

define i32 @threads.wait_on(ptr %at, ptr %undesired, i64 %size, i32 %ms) {
  %end = call i64 @deadline(i32 %ms)
  br label %loop
loop:
  %c = call i32 @memcmp(ptr %at, ptr %undesired, i64 %size)
  %same = icmp eq i32 %c, 0
  br i1 %same, label %sleep, label %yes
sleep:
  %more = call i1 @pause(i64 %end)
  br i1 %more, label %loop, label %no
yes:
  ret i32 1
no:
  call void @bl.error(i32 1460)
  ret i32 0
}

; INIT_ONCE: 0 new, 1 being done, else the result with bit 1 set.
define i32 @threads.once_begin(ptr %once, i32 %flags, ptr %pending, ptr %result) {
  br label %loop
loop:
  %v = load i64, ptr %once
  switch i64 %v, label %done [
    i64 0, label %new
    i64 1, label %busy
  ]
new:
  ; Flag 1 only asks.
  %f = and i32 %flags, 1
  %asks = icmp ne i32 %f, 0
  store i32 1, ptr %pending
  br i1 %asks, label %not_yet, label %begin
not_yet:
  ret i32 0
begin:
  store i64 1, ptr %once
  ret i32 1
busy:
  %p = call i1 @pause(i64 -1)
  br label %loop
done:
  store i32 0, ptr %pending
  %tell = icmp ne ptr %result, null
  br i1 %tell, label %store, label %yes
store:
  %r = and i64 %v, -4
  store i64 %r, ptr %result
  br label %yes
yes:
  ret i32 1
}
; Flag 4: it failed, so somebody else may try.
define i32 @threads.once_end(ptr %once, i32 %flags, i64 %result) {
  %f = and i32 %flags, 4
  %failed = icmp ne i32 %f, 0
  %done = or i64 %result, 2
  %v = select i1 %failed, i64 0, i64 %done
  store i64 %v, ptr %once
  call void @threads.changed(ptr %once)
  ret i32 1
}
define i32 @threads.once(ptr %cpu, ptr %once, i64 %f, i64 %argument, ptr %result) {
  %pending.p = alloca i32
  %context.p = alloca i64
  store i64 0, ptr %context.p
  %b = call i32 @threads.once_begin(ptr %once, i32 0, ptr %pending.p, ptr %result)
  %pending = load i32, ptr %pending.p
  %mine = icmp ne i32 %pending, 0
  br i1 %mine, label %run, label %done
run:
  %once.i = ptrtoint ptr %once to i64
  %context.i = ptrtoint ptr %context.p to i64
  %r = call i64 @bl.callback(ptr %cpu, i64 %f, i64 %once.i, i64 %argument, i64 %context.i, i64 0)
  %r.n = trunc i64 %r to i32
  %ok = icmp ne i32 %r.n, 0
  %flags = select i1 %ok, i32 0, i32 4
  %context = load i64, ptr %context.p
  %e = call i32 @threads.once_end(ptr %once, i32 %flags, i64 %context)
  %wanted = icmp ne ptr %result, null
  %tell = and i1 %wanted, %ok
  br i1 %tell, label %store, label %ran
store:
  store i64 %context, ptr %result
  br label %ran
ran:
  %r.b = zext i1 %ok to i32
  ret i32 %r.b
done:
  ret i32 1
}

; ---- Thread-local slots ----------------------------------------------------

; In the thread block, where Windows has the first 64.
@slots = internal global [512 x i8] zeroinitializer

define internal ptr @slot(i32 %n) {
  %teb = load ptr, ptr @bl.teb
  %w = zext i32 %n to i64
  %first = getelementptr i8, ptr %teb, i64 5248
  %p = getelementptr i64, ptr %first, i64 %w
  ret ptr %p
}
define i32 @threads.slot() {
entry:
  br label %loop
loop:
  %n = phi i32 [ 0, %entry ], [ %n.1, %next ]
  %full = icmp eq i32 %n, 512
  br i1 %full, label %none, label %look
look:
  %w = zext i32 %n to i64
  %p = getelementptr i8, ptr @slots, i64 %w
  %used = load i8, ptr %p
  %free = icmp eq i8 %used, 0
  br i1 %free, label %take, label %next
next:
  %n.1 = add i32 %n, 1
  br label %loop
take:
  store i8 1, ptr %p
  %v = call ptr @slot(i32 %n)
  store i64 0, ptr %v
  ret i32 %n
none:
  ret i32 -1
}
define i32 @threads.free_slot(i32 %n) {
  %ok = icmp ult i32 %n, 512
  br i1 %ok, label %free, label %bad
free:
  %w = zext i32 %n to i64
  %p = getelementptr i8, ptr @slots, i64 %w
  store i8 0, ptr %p
  ret i32 1
bad:
  call void @bl.error(i32 87)
  ret i32 0
}
define i64 @threads.get(i32 %n) {
  %ok = icmp ult i32 %n, 512
  br i1 %ok, label %get, label %bad
get:
  %p = call ptr @slot(i32 %n)
  %v = load i64, ptr %p
  call void @bl.error(i32 0)
  ret i64 %v
bad:
  call void @bl.error(i32 87)
  ret i64 0
}
define i32 @threads.put(i32 %n, i64 %v) {
  %ok = icmp ult i32 %n, 512
  br i1 %ok, label %put, label %bad
put:
  %p = call ptr @slot(i32 %n)
  store i64 %v, ptr %p
  ret i32 1
bad:
  call void @bl.error(i32 87)
  ret i32 0
}

; ---- Lists -----------------------------------------------------------------

; SLIST_HEADER: here simply the first entry and the length.
define void @threads.list(ptr %l) {
  call void @llvm.memset.p0.i64(ptr %l, i8 0, i64 16, i1 false)
  ret void
}
define ptr @threads.push(ptr %l, ptr %e) {
  %old = load ptr, ptr %l
  store ptr %old, ptr %e
  store ptr %e, ptr %l
  ret ptr %old
}
define ptr @threads.pop(ptr %l) {
  %e = load ptr, ptr %l
  %empty = icmp eq ptr %e, null
  br i1 %empty, label %done, label %take
take:
  %next = load ptr, ptr %e
  store ptr %next, ptr %l
  br label %done
done:
  ret ptr %e
}
define ptr @threads.flush(ptr %l) {
  %e = load ptr, ptr %l
  store ptr null, ptr %l
  ret ptr %e
}
