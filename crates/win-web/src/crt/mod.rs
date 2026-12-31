//! What 32-bit programs take from `msvcrt.dll`: here its start and end, memory,
//! the process, errors and the locale. Its caller removes the arguments, which
//! the families' names tell the lifter.

pub mod math;
pub mod stdio;
pub mod strings;
pub mod time;

use crate::core::{global, *};
use lift_x86::state::State;
use std::collections::BTreeMap;

pub(crate) const ENOENT: i32 = 2;
pub(crate) const EBADF: i32 = 9;
pub(crate) const ENOMEM: i32 = 12;
pub(crate) const EACCES: i32 = 13;
pub(crate) const EEXIST: i32 = 17;
pub(crate) const EINVAL: i32 = 22;
pub(crate) const ERANGE: i32 = 34;

// ---- The variables that programs import ------------------------------------------

static mut EMPTY_LIST: [u32; 1] = [0];
static mut ARGUMENTS: [u32; 2] = [0; 2];
static mut WIDE_ARGUMENTS: [u32; 2] = [0; 2];
static mut NAME: [u8; 16] = [0; 16];

#[no_mangle]
pub static mut crt_acmdln: u32 = 0;
#[no_mangle]
pub static mut crt_wcmdln: u32 = 0;
#[no_mangle]
pub static mut crt_fmode: u32 = 0;
#[no_mangle]
pub static mut crt_commode: u32 = 0;
#[no_mangle]
pub static mut crt_adjust_fdiv: u32 = 0;
#[no_mangle]
pub static mut crt_argc: u32 = 1;
#[no_mangle]
pub static mut crt_argv: u32 = 0;
#[no_mangle]
pub static mut crt_wargv: u32 = 0;
#[no_mangle]
pub static mut crt_environ: u32 = 0;
#[no_mangle]
pub static mut crt_wenviron: u32 = 0;
#[no_mangle]
pub static mut crt_initenv: u32 = 0;
#[no_mangle]
pub static mut crt_winitenv: u32 = 0;
#[no_mangle]
pub static mut crt_max_bytes: u32 = 1;
#[no_mangle]
pub static mut crt_huge: f64 = f64::INFINITY;
//= data _acmdln = crt_acmdln
//= data _wcmdln = crt_wcmdln
//= data _fmode = crt_fmode
//= data _commode = crt_commode
//= data _adjust_fdiv = crt_adjust_fdiv
//= data __argc = crt_argc
//= data __argv = crt_argv
//= data __wargv = crt_wargv
//= data _environ = crt_environ
//= data _wenviron = crt_wenviron
//= data __initenv = crt_initenv
//= data __winitenv = crt_winitenv
//= data __mb_cur_max = crt_max_bytes
//= data _HUGE = crt_huge

/// Make the variables that point at what is only known once the program runs.
pub(crate) fn init() {
    let done = global!(DONE: bool = false);
    if std::mem::replace(done, true) {
        return;
    }
    let line = crate::kernel::x_GetCommandLineA();
    let length = cstr(line).len() as u32;
    let wide = alloc(2 * length + 2);
    for i in 0..=length {
        write(wide + 2 * i, read::<u8>(line + i) as u16);
    }
    unsafe {
        let name = std::ptr::addr_of_mut!(NAME) as u32;
        bytes(name, 9).copy_from_slice(b"game.exe\0");
        let arguments = std::ptr::addr_of_mut!(ARGUMENTS) as u32;
        write(arguments, line);
        let wide_arguments = std::ptr::addr_of_mut!(WIDE_ARGUMENTS) as u32;
        write(wide_arguments, wide);
        let none = std::ptr::addr_of_mut!(EMPTY_LIST) as u32;
        (crt_acmdln, crt_wcmdln, crt_argv, crt_wargv) = (line, wide, arguments, wide_arguments);
        (crt_environ, crt_wenviron, crt_initenv, crt_winitenv) = (none, none, none, none);
    }
}

macro_rules! pointers {
    ($($name:ident => $of:ident;)*) => { $(
        #[no_mangle]
        pub extern "C" fn $name() -> u32 {
            init();
            std::ptr::addr_of!($of) as u32
        }
    )* };
}
//= ptr __p__acmdln()
//= ptr __p__wcmdln()
//= ptr __p__fmode()
//= ptr __p__commode()
//= ptr __p___argc()
//= ptr __p___argv()
//= ptr __p___wargv()
//= ptr __p__environ()
//= ptr __p___initenv() = x___p__environ
//= ptr __p__wenviron()
//= ptr __p___winitenv() = x___p__wenviron
pointers! {
    x___p__acmdln => crt_acmdln;
    x___p__wcmdln => crt_wcmdln;
    x___p__fmode => crt_fmode;
    x___p__commode => crt_commode;
    x___p___argc => crt_argc;
    x___p___argv => crt_argv;
    x___p___wargv => crt_wargv;
    x___p__environ => crt_environ;
    x___p__wenviron => crt_wenviron;
}

// ---- Starting ------------------------------------------------------------------

//= void __set_app_type(i32)
//= void _set_app_type(i32) = x___set_app_type
#[no_mangle]
pub extern "C" fn x___set_app_type(_type: i32) {
    init();
}
//= void __setusermatherr(ptr) => 0
//= i32 _XcptFilter(i32, ptr) => 0
//= i32 _except_handler3(ptr, ptr, ptr, ptr) => 1
//= i32 _except_handler4_common(ptr, ptr, ptr, ptr, ptr, ptr) => 1
//= i32 __CxxFrameHandler3(ptr, ptr, ptr, ptr) => 1
//= i32 ?_set_new_mode@@YAHH@Z(i32) => 0
//= i32 ?_set_new_handler@@YAP6AHI@ZP6AHI@Z@Z(ptr) => 0
//= i32 _ismbblead(i32) => 0
//= void ?terminate@@YAXXZ() = x_abort
//= void _CxxThrowException(ptr, ptr) = x__CxxThrowException
//= i32 _configure_narrow_argv|_configure_wide_argv(i32) => 0
//= i32 _initialize_narrow_environment|_initialize_wide_environment() => 0
//= i32 _set_fmode(i32) => 0
//= i32 _set_new_mode(i32) => 0
//= i32 _callnewh(i32) => 0
//= i32 _set_abort_behavior(i32, i32) => 0
//= i32 _set_invalid_parameter_handler|_set_purecall_handler(ptr) => 0
//= void _invalid_parameter_noinfo() => 0
//= i32 _seh_filter_exe|_seh_filter_dll(i32, ptr) => 0
//= void _register_thread_local_exe_atexit_callback(i32) => 0
//= void _lock|_unlock(i32) => 0
//= void __std_type_info_destroy_list(ptr) => 0
//= i32 __lconv_init() => 0
//= i32 _configthreadlocale(i32) => 2

fn main_arguments(count: u32, words: u32, environment: u32, wide: bool) -> i32 {
    init();
    unsafe {
        write(count, crt_argc);
        write(words, if wide { crt_wargv } else { crt_argv });
        write(environment, crt_environ);
    }
    0
}
//= i32 __getmainargs(ptr, ptr, ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x___getmainargs(count: u32, words: u32, environment: u32, _wildcards: i32, _how: u32) -> i32 {
    main_arguments(count, words, environment, false)
}
//= i32 __wgetmainargs(ptr, ptr, ptr, i32, ptr)
#[no_mangle]
pub extern "C" fn x___wgetmainargs(count: u32, words: u32, environment: u32, _wildcards: i32, _how: u32) -> i32 {
    main_arguments(count, words, environment, true)
}
//= ptr _get_initial_narrow_environment()
//= ptr _get_initial_wide_environment() = x__get_initial_narrow_environment
#[no_mangle]
pub extern "C" fn x__get_initial_narrow_environment() -> u32 {
    init();
    unsafe { crt_environ }
}
//= ptr _get_narrow_winmain_command_line()
#[no_mangle]
pub extern "C" fn x__get_narrow_winmain_command_line() -> u32 {
    init();
    let line = unsafe { crt_acmdln };
    // Without the program's name.
    line + cstr(line).len() as u32
}
//= ptr _get_wide_winmain_command_line()
#[no_mangle]
pub extern "C" fn x__get_wide_winmain_command_line() -> u32 {
    init();
    let line = unsafe { crt_wcmdln };
    line + 2 * (0..).take_while(|i| read::<u16>(line + 2 * i) != 0).count() as u32
}

//= void _initterm(ptr, ptr)
#[no_mangle]
pub extern "C" fn x__initterm(mut from: u32, end: u32) {
    init();
    while from < end {
        let f = read::<u32>(from);
        if f != 0 {
            call(f, &[]);
        }
        from += 4;
    }
}
//= i32 _initterm_e(ptr, ptr)
#[no_mangle]
pub extern "C" fn x__initterm_e(mut from: u32, end: u32) -> i32 {
    init();
    while from < end {
        let f = read::<u32>(from);
        if f != 0 {
            let answer = call(f, &[]);
            if answer != 0 {
                return answer as i32;
            }
        }
        from += 4;
    }
    0
}

// ---- Ending ----------------------------------------------------------------------

fn at_end() -> &'static mut Vec<u32> {
    global!(AT_END: Vec<u32> = Vec::new())
}
/// Call what was registered, the last first.
fn finish() {
    while let Some(f) = at_end().pop() {
        call(f, &[]);
    }
    stdio::flush_all();
}
//= i32 atexit(ptr)
//= i32 _crt_atexit(ptr) = x_atexit
#[no_mangle]
pub extern "C" fn x_atexit(f: u32) -> i32 {
    at_end().push(f);
    0
}
//= i32 _crt_at_quick_exit(ptr) => 0
//= ptr _onexit(ptr)
#[no_mangle]
pub extern "C" fn x__onexit(f: u32) -> u32 {
    x_atexit(f);
    f
}
//= ptr __dllonexit(ptr, ptr, ptr)
#[no_mangle]
pub extern "C" fn x___dllonexit(f: u32, _begin: u32, _end: u32) -> u32 {
    x__onexit(f)
}
//= i32 _initialize_onexit_table(ptr) => 0
//= i32 _execute_onexit_table(ptr) => 0
//= i32 _register_onexit_function(ptr, ptr)
#[no_mangle]
pub extern "C" fn x__register_onexit_function(_table: u32, f: u32) -> i32 {
    x_atexit(f)
}
//= void exit(i32)
#[no_mangle]
pub extern "C" fn x_exit(code: i32) {
    finish();
    crate::kernel::x_ExitProcess(code)
}
//= void _exit(i32)
//= void _Exit|quick_exit(i32) = x__exit
#[no_mangle]
pub extern "C" fn x__exit(code: i32) {
    stdio::flush_all();
    crate::kernel::x_ExitProcess(code)
}
//= void _cexit()
#[no_mangle]
pub extern "C" fn x__cexit() {
    finish();
}
//= void _c_exit() => 0

//= void abort()
//= void _invalid_parameter_noinfo_noreturn|_invoke_watson|terminate() = x_abort
#[no_mangle]
pub extern "C" fn x_abort() {
    stdio::flush_all();
    die("binlift: the program ended itself with abort")
}
//= void _amsg_exit(i32)
#[no_mangle]
pub extern "C" fn x__amsg_exit(code: i32) {
    die(&format!("binlift: the C library ended the program with error R60{code:02}"))
}
//= void _purecall()
#[no_mangle]
pub extern "C" fn x__purecall() {
    die("binlift: the program called a pure virtual function")
}
fn assertion(what: u32, file: u32, line: u32) {
    let text = |a| String::from_utf8_lossy(cstr(a)).into_owned();
    die(&format!("Assertion failed: {}, file {}, line {line}", text(what), text(file)))
}
//= void _assert(ptr, ptr, i32)
#[no_mangle]
pub extern "C" fn x__assert(what: u32, file: u32, line: u32) {
    assertion(what, file, line)
}
//= void _wassert(wstr, wstr, i32) = x__assert
//= i32 DbgPrint(ptr, va) => 0
//= i32 signal(i32, ptr) => 0

// ---- Jumping -----------------------------------------------------------------------

/// `_JUMP_BUFFER`: the registers that a function keeps, the stack and where to
/// go on, and the chain of exception handlers.
fn save(cpu: *mut State, buffer: u32) {
    let s = unsafe { &mut *cpu };
    let esp = s.gpr[4] as u32;
    let back: u32 = read(esp);
    let chain: u32 = read(current().teb());
    let values = [s.gpr[5] as u32, s.gpr[3] as u32, s.gpr[7] as u32, s.gpr[6] as u32, esp + 4, back, chain];
    for (i, v) in values.iter().enumerate() {
        write(buffer + 4 * i as u32, *v);
    }
    s.gpr[0] = 0;
    s.gpr[4] = (esp + 4) as u64;
    s.rip = back as u64;
}
//= jump _setjmp(cpu, ptr)
//= jump _setjmpex(cpu, ptr) = x__setjmp
#[no_mangle]
pub extern "C" fn x__setjmp(cpu: *mut State, buffer: u32) {
    save(cpu, buffer)
}
//= jump _setjmp3(cpu, ptr, i32)
#[no_mangle]
pub extern "C" fn x__setjmp3(cpu: *mut State, buffer: u32, _count: i32) {
    save(cpu, buffer)
}
//= jump longjmp(cpu, ptr, i32)
#[no_mangle]
pub extern "C" fn x_longjmp(cpu: *mut State, buffer: u32, value: i32) {
    let s = unsafe { &mut *cpu };
    let [ebp, ebx, edi, esi, esp, back, chain]: [u32; 7] = read(buffer);
    (s.gpr[5], s.gpr[3], s.gpr[7], s.gpr[6], s.gpr[4]) = (ebp as u64, ebx as u64, edi as u64, esi as u64, esp as u64);
    s.gpr[0] = if value == 0 { 1 } else { value as u32 as u64 };
    s.rip = back as u64;
    write(current().teb(), chain);
}

//= void __std_exception_copy(ptr, ptr)
#[no_mangle]
pub extern "C" fn x___std_exception_copy(from: u32, to: u32) {
    let (what, owned): (u32, u8) = (read(from), read(from + 4));
    write(to, if what != 0 && owned != 0 { strings::x__strdup(what) } else { what });
    write(to + 4, owned as u32);
}
//= void __std_exception_destroy(ptr)
#[no_mangle]
pub extern "C" fn x___std_exception_destroy(e: u32) {
    if read::<u8>(e + 4) != 0 {
        x_free(read(e));
    }
    write(e, 0u32);
    write(e + 4, 0u32);
}

// ---- Threads ---------------------------------------------------------------------

//= ptr _beginthreadex(ptr, i32, i32, i32, i32, ptr)
#[no_mangle]
pub extern "C" fn x__beginthreadex(security: u32, stack: u32, start: u32, parameter: u32, flags: u32, id: u32) -> u32 {
    crate::kernel::x_CreateThread(security, stack, start, parameter, flags, id) as u32
}
//= ptr _beginthread(i32, i32, i32)
#[no_mangle]
pub extern "C" fn x__beginthread(start: u32, stack: u32, parameter: u32) -> u32 {
    crate::kernel::x_CreateThread(0, stack, start, parameter, 0, 0) as u32
}
//= void _endthreadex(i32)
//= void _endthread() = x__endthread
#[no_mangle]
pub extern "C" fn x__endthreadex(code: u32) {
    crate::kernel::x_ExitThread(code)
}
#[no_mangle]
pub extern "C" fn x__endthread() {
    crate::kernel::x_ExitThread(0)
}

// ---- Memory ------------------------------------------------------------------

//= ptr malloc(i32)
//= ptr _malloc_base(i32) = x_malloc
//= ptr ??2@YAPAXI@Z(i32) = x_malloc
//= ptr ??_U@YAPAXI@Z(i32) = x_malloc
#[no_mangle]
pub extern "C" fn x_malloc(size: u32) -> u32 {
    alloc(size)
}
//= void free(ptr)
//= void _free_base(ptr) = x_free
//= void ??3@YAXPAX@Z(ptr) = x_free
//= void ??_V@YAXPAX@Z(ptr) = x_free
#[no_mangle]
pub extern "C" fn x_free(at: u32) {
    if at != 0 {
        free(at);
    }
}
//= ptr calloc(i32, i32)
//= ptr _calloc_base(i32, i32) = x_calloc
#[no_mangle]
pub extern "C" fn x_calloc(count: u32, size: u32) -> u32 {
    let Some(all) = count.checked_mul(size) else {
        set_errno(ENOMEM);
        return 0;
    };
    let at = alloc(all);
    if at != 0 {
        bytes(at, all).fill(0);
    }
    at
}
//= ptr realloc(ptr, i32)
//= ptr _realloc_base(ptr, i32) = x_realloc
#[no_mangle]
pub extern "C" fn x_realloc(at: u32, size: u32) -> u32 {
    if at == 0 {
        alloc(size)
    } else if size == 0 {
        free(at);
        0
    } else {
        memory().realloc(at, size)
    }
}
//= ptr _recalloc(ptr, i32, i32)
#[no_mangle]
pub extern "C" fn x__recalloc(at: u32, count: u32, size: u32) -> u32 {
    let Some(all) = count.checked_mul(size) else { return 0 };
    let old = if at == 0 { 0 } else { memory().size(at) };
    let new = x_realloc(at, all);
    if new != 0 && all > old {
        bytes(new + old, all - old).fill(0);
    }
    new
}
//= i32 _msize(ptr)
#[no_mangle]
pub extern "C" fn x__msize(at: u32) -> u32 {
    memory().size(at)
}
//= ptr _aligned_malloc(i32, i32)
#[no_mangle]
pub extern "C" fn x__aligned_malloc(size: u32, alignment: u32) -> u32 {
    let alignment = alignment.max(4);
    if !alignment.is_power_of_two() {
        set_errno(EINVAL);
        return 0;
    }
    // Where the block starts is kept just before what the program gets.
    let block = alloc(size.saturating_add(alignment + 4));
    if block == 0 {
        return 0;
    }
    let at = (block + 4 + alignment - 1) & !(alignment - 1);
    write(at - 4, block);
    at
}
//= void _aligned_free(ptr)
#[no_mangle]
pub extern "C" fn x__aligned_free(at: u32) {
    if at != 0 {
        free(read(at - 4));
    }
}

// ---- Errors, the environment and other programs --------------------------------

static mut ERRNO: i32 = 0;
pub(crate) fn set_errno(code: i32) {
    unsafe { ERRNO = code }
}
pub(crate) fn errno() -> i32 {
    unsafe { ERRNO }
}
//= ptr _errno()
#[no_mangle]
pub extern "C" fn x__errno() -> u32 {
    std::ptr::addr_of!(ERRNO) as u32
}

/// What `_putenv` has set, with the string that `getenv` gives.
fn environment() -> &'static mut BTreeMap<Vec<u8>, u32> {
    global!(ENVIRONMENT: BTreeMap<Vec<u8>, u32> = BTreeMap::new())
}
//= ptr getenv(ptr)
#[no_mangle]
pub extern "C" fn x_getenv(name: u32) -> u32 {
    environment().get(&cstr(name).to_ascii_uppercase()).copied().unwrap_or(0)
}
//= ptr _wgetenv(wstr)
#[no_mangle]
pub extern "C" fn x__wgetenv(name: u32) -> u32 {
    let found = x_getenv(name);
    if found == 0 {
        return 0;
    }
    let value = cstr(found);
    let wide = alloc(2 * value.len() as u32 + 2);
    for i in 0..=value.len() as u32 {
        write(wide + 2 * i, read::<u8>(found + i) as u16);
    }
    wide
}
//= i32 _putenv(ptr)
//= i32 _wputenv(wstr) = x__putenv
#[no_mangle]
pub extern "C" fn x__putenv(line: u32) -> i32 {
    let line = cstr(line);
    let Some(at) = line.iter().position(|&c| c == b'=') else { return -1 };
    let (name, value) = (line[..at].to_ascii_uppercase(), &line[at + 1..]);
    if value.is_empty() {
        environment().remove(&name);
    } else {
        let to = alloc(value.len() as u32 + 1);
        put_str(to, value.len() as u32 + 1, value);
        environment().insert(name, to);
    }
    0
}
// There are no other programs.
//= i32 system(ptr)
#[no_mangle]
pub extern "C" fn x_system(command: u32) -> i32 {
    if command == 0 {
        0
    } else {
        set_errno(ENOENT);
        -1
    }
}
//= ptr _popen(ptr, ptr) => 0
//= ptr _wpopen(wstr, wstr) => 0
//= i32 _pclose(ptr) => -1

// ---- The locale: there is only the "C" one ---------------------------------------

static C: [u8; 2] = *b"C\0";
static WIDE_C: [u16; 2] = [b'C' as u16, 0];
//= ptr setlocale(i32, ptr)
#[no_mangle]
pub extern "C" fn x_setlocale(_what: i32, _name: u32) -> u32 {
    C.as_ptr() as u32
}
//= ptr _wsetlocale(i32, ptr)
#[no_mangle]
pub extern "C" fn x__wsetlocale(_what: i32, _name: u32) -> u32 {
    WIDE_C.as_ptr() as u32
}
//= ptr localeconv()
#[no_mangle]
pub extern "C" fn x_localeconv() -> u32 {
    // `struct lconv`: ten strings, then eight numbers that say nothing.
    let made = global!(MADE: [u32; 13] = [0; 13]);
    let at = made.as_mut_ptr() as u32;
    let dot = b".\0".as_ptr() as u32;
    let empty = b"\0".as_ptr() as u32;
    made[0] = dot;
    made[1..10].fill(empty);
    bytes(at + 40, 8).fill(127);
    at
}
//= i32 ___lc_codepage_func() => 1252
//= i32 ___mb_cur_max_func() => 1

// C++ exceptions are not carried to their handlers here.
#[no_mangle]
pub extern "C" fn x__CxxThrowException(_object: u32, _info: u32) {
    crate::core::die("binlift: the program threw a C++ exception, which is not carried out on the web");
}
