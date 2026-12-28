; The C library: starting and ending a program, memory, strings, numbers.
;
;= i32 __getmainargs(ptr, ptr, ptr, i32, ptr) = crt.main_arguments
;= i32 __wgetmainargs(ptr, ptr, ptr, i32, ptr) = crt.main_arguments_w
;= i32 _configure_narrow_argv|_configure_wide_argv(i32) => 0
;= i32 _initialize_narrow_environment|_initialize_wide_environment() => 0
;= ptr _get_initial_narrow_environment() = crt.environment
;= ptr _get_initial_wide_environment() = crt.environment_w
;= ptr _get_narrow_winmain_command_line() = process.command_line
;= ptr _get_wide_winmain_command_line() = process.command_line_w
;= ptr __p___argc() = crt.argc
;= ptr __p___argv() = crt.argv
;= ptr __p___wargv() = crt.argv_w
;= ptr __p__environ|__p___initenv() = crt.environ
;= ptr __p__wenviron|__p___winitenv() = crt.environ_w
;= ptr __p__acmdln() = crt.line
;= ptr __p__wcmdln() = crt.line_w
;= ptr __p__fmode() = crt.fmode.p
;= ptr __p__commode() = crt.commode.p
;= data __argc = bl.argc
;= data __argv = crt.args
;= data __wargv = crt.args_w
;= data _environ = crt.env
;= data __initenv = crt.env
;= data _wenviron = crt.env_w
;= data __winitenv = crt.env_w
;= data _acmdln = crt.command
;= data _wcmdln = crt.command_w
;= data _fmode = crt.fmode
;= data _commode = crt.commode
;= data __mb_cur_max = crt.max_bytes
;= void _initterm(cpu, ptr, ptr) = crt.start_all
;= i32 _initterm_e(cpu, ptr, ptr) = crt.start_all_checked
;= void __set_app_type|_set_app_type(i32) = crt.nothing
;= void __setusermatherr(ptr) = crt.nothing_p
;= i32 _set_fmode(i32) => 0
;= i32 _configthreadlocale(i32) => 2
;= i32 _set_new_mode|_callnewh(i64) => 0
;= i32 __lconv_init() => 0
;= void _fpreset() = crt.none
;= i32 _controlfp|_control87|_clearfp|_statusfp(i32, i32) => 589855
;= i32 _controlfp_s(ptr, i32, i32) => 0
;= void _lock|_unlock(i32) = crt.nothing
;= i32 _seh_filter_exe|_seh_filter_dll|_XcptFilter(i32, ptr) => 0
;= i32 __C_specific_handler|__CxxFrameHandler3|__CxxFrameHandler4(ptr, ptr, ptr, ptr) => 1
;= void _CxxThrowException(ptr, ptr) = crt.thrown
;= void __std_exception_copy(ptr, ptr) = crt.copy_exception
;= void __std_exception_destroy(ptr) = crt.destroy_exception
;= void __std_type_info_destroy_list(ptr) = crt.nothing_p
;= void _register_thread_local_exe_atexit_callback(ptr) = crt.nothing_p
;= ptr _set_invalid_parameter_handler|_set_purecall_handler(ptr) => 0
;= ptr signal(i32, ptr) => 0
;= i32 _set_abort_behavior(i32, i32) => 0
;= void abort|terminate|_purecall|_invalid_parameter_noinfo_noreturn|_invoke_watson() = crt.abort
;= void _invalid_parameter_noinfo() = crt.none
;= void _amsg_exit(i32) = crt.message_exit
;= void exit(cpu, i32) = crt.exit
;= void _exit|_Exit|quick_exit(i32) = crt.exit_now
;= void _cexit(cpu) = crt.run_exits
;= void _c_exit() = crt.none
;= ptr _onexit|__dllonexit(ptr) = crt.at_exit_old
;= i32 atexit|_crt_atexit(ptr) = crt.at_exit
;= i32 _crt_at_quick_exit(ptr) => 0
;= i32 _initialize_onexit_table(ptr) = crt.table
;= i32 _register_onexit_function(ptr, ptr) = crt.table_add
;= i32 _execute_onexit_table(cpu, ptr) = crt.table_run
;= i32 _setjmp|_setjmpex(ptr, ptr) => 0
;= ptr _errno() = __error
;= ptr setlocale(i32, ptr) = crt.locale
;= ptr _wsetlocale(i32, wstr) = crt.locale_w
;= ptr localeconv()
;= i32 ___lc_codepage_func() => 65001
;= i32 ___mb_cur_max_func() => 4
;= ptr getenv(ptr)
;= ptr _wgetenv(wstr) = crt.variable_w
;= i32 _putenv(ptr) = crt.put_variable
;= i32 _wputenv(wstr) = crt.put_variable
;= ptr malloc|_malloc_base(i64) = malloc
;= ptr calloc|_calloc_base(i64, i64) = calloc
;= ptr realloc|_realloc_base(ptr, i64) = realloc
;= void free|_free_base(ptr) = free
;= ptr ??2@YAPEAX_K@Z|??_U@YAPEAX_K@Z(i64) = malloc
;= void ??3@YAXPEAX@Z|??_V@YAXPEAX@Z|??3@YAXPEAX_K@Z|??_V@YAXPEAX_K@Z(ptr) = free
;= i64 _msize(ptr) = malloc_size
;= ptr _aligned_malloc(i64, i64) = crt.aligned
;= void _aligned_free(ptr) = free
;= ptr _recalloc(ptr, i64, i64) = crt.recalloc
;= ptr memcpy|memmove(ptr, ptr, i64) = memmove
;= ptr memset(ptr, i32, i64) = memset
;= i32 memcmp(ptr, ptr, i64)
;= ptr memchr(ptr, i32, i64)
;= i32 memcpy_s|memmove_s(ptr, i64, ptr, i64) = crt.copy_safe
;= i64 strlen(ptr)
;= i64 strnlen(ptr, i64)
;= i32 strcmp(ptr, ptr)
;= i32 strcoll(ptr, ptr) = strcmp
;= i32 strncmp(ptr, ptr, i64)
;= ptr strcpy(ptr, ptr)
;= ptr strncpy(ptr, ptr, i64)
;= ptr strcat(ptr, ptr)
;= ptr strncat(ptr, ptr, i64)
;= ptr strchr(ptr, i32)
;= ptr strrchr(ptr, i32)
;= ptr strstr(ptr, ptr)
;= ptr strpbrk(ptr, ptr)
;= i64 strspn(ptr, ptr)
;= i64 strcspn(ptr, ptr)
;= ptr strtok(ptr, ptr)
;= ptr strtok_s(ptr, ptr, ptr) = strtok_r
;= ptr _strdup|strdup(ptr) = strdup
;= i32 _stricmp|_strcmpi|stricmp|strcmpi|_stricoll(ptr, ptr) = strcasecmp
;= i32 _strnicmp|strnicmp(ptr, ptr, i64) = strncasecmp
;= ptr _strlwr(ptr) = crt.lower
;= ptr _strupr(ptr) = crt.upper
;= ptr strerror(i32)
;= i32 strcpy_s(ptr, i64, ptr) = crt.string_copy
;= i32 strcat_s(ptr, i64, ptr) = crt.string_append
;= i32 strncpy_s(ptr, i64, ptr, i64) = crt.string_copy_some
;= i32 strncat_s(ptr, i64, ptr, i64) = crt.string_append_some
;= i64 wcslen(ptr) = bl.wcslen
;= i64 wcsnlen(ptr, i64) = crt.length_most_w
;= i32 wcscmp(ptr, ptr) = crt.compare_w
;= i32 wcscoll(ptr, ptr) = crt.compare_w
;= i32 wcsncmp(ptr, ptr, i64) = crt.compare_some_w
;= i32 _wcsicmp|_wcsicoll(ptr, ptr) = crt.compare_folded_w
;= i32 _wcsnicmp(ptr, ptr, i64) = crt.compare_some_folded_w
;= ptr wcscpy(ptr, ptr) = text.copy_w
;= ptr wcscat(ptr, ptr) = text.append_w
;= ptr wcsncpy(ptr, ptr, i64) = crt.copy_some_w
;= ptr wcsncat(ptr, ptr, i64) = crt.append_some_w
;= ptr wcschr(ptr, i16) = crt.find_w
;= ptr wcsrchr(ptr, i16) = crt.find_last_w
;= ptr wcsstr(ptr, ptr) = crt.search_w
;= ptr wcspbrk(ptr, ptr) = crt.find_any_w
;= i64 wcsspn(ptr, ptr) = crt.span_w
;= i64 wcscspn(ptr, ptr) = crt.span_not_w
;= ptr wcstok(ptr, ptr) = crt.token_w
;= ptr wcstok_s(ptr, ptr, ptr) = crt.token_state_w
;= ptr _wcsdup(ptr) = crt.duplicate_w
;= ptr _wcsupr(ptr) = text.upper
;= ptr _wcslwr(ptr) = text.lower
;= ptr _wcsrev(ptr) = crt.reverse_w
;= i32 wcscpy_s(ptr, i64, ptr) = crt.string_copy_w
;= i32 wcscat_s(ptr, i64, ptr) = crt.string_append_w
;= i32 wcsncpy_s(ptr, i64, ptr, i64) = crt.string_copy_some_w
;= i32 wcsncat_s(ptr, i64, ptr, i64) = crt.string_append_some_w
;= i64 mbstowcs(ptr, ptr, i64) = crt.widen
;= i64 wcstombs(ptr, ptr, i64) = crt.narrow
;= i32 isalpha(i32)
;= i32 isdigit(i32)
;= i32 isalnum(i32)
;= i32 isspace(i32)
;= i32 isupper(i32)
;= i32 islower(i32)
;= i32 isxdigit(i32)
;= i32 isprint(i32)
;= i32 ispunct(i32)
;= i32 iscntrl(i32)
;= i32 isgraph(i32)
;= i32 toupper|_toupper(i32) = toupper
;= i32 tolower|_tolower(i32) = tolower
;= i32 iswctype(i16, i16) = crt.type_w
;= void _wassert(wstr, wstr, i32) = crt.assert
;= i16 towupper(i16) = text.upper_unit
;= i16 towlower(i16) = text.lower_unit
;= i32 atoi|atol(ptr) = atoi
;= i64 _atoi64|atoll(ptr) = atoll
;= double atof(ptr)
;= double strtod(ptr, ptr)
;= float strtof(ptr, ptr)
;= i32 strtol(ptr, ptr, i32) = crt.to_long
;= i32 strtoul(ptr, ptr, i32) = crt.to_unsigned
;= i64 _strtoi64|strtoll(ptr, ptr, i32) = strtoll
;= i64 _strtoui64|strtoull(ptr, ptr, i32) = strtoull
;= i32 _wtoi|_wtol(wstr) = atoi
;= i64 _wtoi64|_wtoll(wstr) = atoll
;= double _wtof(wstr) = atof
;= double wcstod(ptr, ptr) = crt.to_double_w
;= i32 wcstol(ptr, ptr, i32) = crt.to_long_w
;= i32 wcstoul(ptr, ptr, i32) = crt.to_unsigned_w
;= i64 _wcstoi64|wcstoll(ptr, ptr, i32) = crt.to_64_w
;= i64 _wcstoui64|wcstoull(ptr, ptr, i32) = crt.to_unsigned_64_w
;= ptr _itoa|_ltoa|itoa|ltoa(i32, ptr, i32) = crt.from_long
;= ptr _ultoa(i32, ptr, i32) = crt.from_unsigned
;= ptr _i64toa(i64, ptr, i32) = crt.from_64
;= ptr _ui64toa(i64, ptr, i32) = crt.from_unsigned_64
;= ptr _itow|_ltow(i32, ptr, i32) = crt.from_long_w
;= ptr _ultow(i32, ptr, i32) = crt.from_unsigned_w
;= ptr _i64tow(i64, ptr, i32) = crt.from_64_w
;= ptr _ui64tow(i64, ptr, i32) = crt.from_unsigned_64_w
;= i32 abs|labs(i32) = abs
;= i64 llabs|_abs64(i64) = llabs
;= i32 rand() = crt.random
;= void srand(i32) = crt.seed
;= void qsort(cpu, ptr, i64, i64, i64) = crt.sort
;= ptr bsearch(cpu, ptr, ptr, i64, i64, i64) = crt.look_up
;= void _wsplitpath(ptr, ptr, ptr, ptr, ptr) = crt.split_path_w
;= void _splitpath(ptr, ptr, ptr, ptr, ptr) = crt.split_path
;= i64 _time64|time(ptr) = time
;= i32 _time32(ptr) = crt.time_32
;= i32 clock() = crt.clock
;= double _difftime64(i64, i64) = difftime
;= ptr _localtime64(ptr) = localtime
;= ptr _gmtime64(ptr) = gmtime
;= i32 _localtime64_s(ptr, ptr) = crt.local_time
;= i32 _gmtime64_s(ptr, ptr) = crt.universal_time
;= i64 _mktime64(ptr) = crt.make_time
;= i64 _mkgmtime64(ptr) = crt.make_universal_time
;= ptr _ctime64(ptr) = ctime
;= ptr asctime(ptr)
;= i64 strftime(ptr, i64, ptr, ptr) = crt.format_time
;= void _tzset() = tzset
;= double modf(double, ptr)
;= double frexp(double, ptr)
;= double ldexp(double, i32)
;= double scalbn(double, i32)
;= i32 _isnan(double) = crt.is_nan
;= i32 _finite(double) = crt.is_finite
;= i16 _dclass(double) = crt.class
;= i64 llround(double)
;= i64 llrint(double)
;= i32 lround(double)
;= i32 lrint(double)
;= double sin(double)
;= float sinf(float)
;= double cos(double)
;= float cosf(float)
;= double tan(double)
;= float tanf(float)
;= double asin(double)
;= float asinf(float)
;= double acos(double)
;= float acosf(float)
;= double atan(double)
;= float atanf(float)
;= double sinh(double)
;= float sinhf(float)
;= double cosh(double)
;= float coshf(float)
;= double tanh(double)
;= float tanhf(float)
;= double asinh(double)
;= float asinhf(float)
;= double acosh(double)
;= float acoshf(float)
;= double atanh(double)
;= float atanhf(float)
;= double exp(double)
;= float expf(float)
;= double exp2(double)
;= float exp2f(float)
;= double expm1(double)
;= float expm1f(float)
;= double log(double)
;= float logf(float)
;= double log2(double)
;= float log2f(float)
;= double log10(double)
;= float log10f(float)
;= double log1p(double)
;= float log1pf(float)
;= double sqrt(double)
;= float sqrtf(float)
;= double cbrt(double)
;= float cbrtf(float)
;= double ceil(double)
;= float ceilf(float)
;= double floor(double)
;= float floorf(float)
;= double trunc(double)
;= float truncf(float)
;= double round(double)
;= float roundf(float)
;= double rint(double)
;= float rintf(float)
;= double nearbyint(double)
;= float nearbyintf(float)
;= double fabs(double)
;= float fabsf(float)
;= double erf(double)
;= float erff(float)
;= double erfc(double)
;= float erfcf(float)
;= double tgamma(double)
;= float tgammaf(float)
;= double lgamma(double)
;= float lgammaf(float)
;= double pow(double, double) = pow
;= float powf(float, float)
;= double atan2(double, double) = atan2
;= float atan2f(float, float)
;= double fmod(double, double) = fmod
;= float fmodf(float, float)
;= double hypot|_hypot(double, double) = hypot
;= float hypotf(float, float)
;= double copysign|_copysign(double, double) = copysign
;= float copysignf(float, float)
;= double remainder(double, double) = remainder
;= float remainderf(float, float)
;= double fmin(double, double) = fmin
;= float fminf(float, float)
;= double fmax(double, double) = fmax
;= float fmaxf(float, float)
;= double fdim(double, double) = fdim
;= float fdimf(float, float)
;= i32 iswalpha(i16) = crt.is_alpha_w
;= i32 iswdigit(i16) = crt.is_digit_w
;= i32 iswalnum(i16) = crt.is_alnum_w
;= i32 iswspace(i16) = crt.is_space_w
;= i32 iswupper(i16) = crt.is_upper_w
;= i32 iswlower(i16) = crt.is_lower_w
;= i32 iswxdigit(i16) = crt.is_xdigit_w
;= i32 iswpunct(i16) = crt.is_punct_w
;= i32 iswcntrl(i16) = crt.is_cntrl_w
;= i32 iswprint(i16) = crt.is_print_w

@crt.args = global ptr null
@crt.args_w = global ptr null
@crt.env = global ptr null
@crt.env_w = global ptr null
@crt.command = global ptr null
@crt.command_w = global ptr null
@crt.fmode = global i32 0
@crt.commode = global i32 0
@crt.max_bytes = global i32 4
@bl.argc = external global i32
@bl.argv = external global ptr
@environ = external global ptr
@exits = internal global [3 x ptr] zeroinitializer
@name.c = private constant [2 x i8] c"C\00"
@name.c.w = private constant [2 x i16] [i16 67, i16 0]
@m.start = private constant [42 x i8] c"binlift: the C runtime gave up: error %d\0A\00"
@m.thrown = private constant [79 x i8] c"binlift: the program threw a C++ exception, which lifted code does not handle\0A\00"

declare ptr @process.command_line()
declare ptr @process.command_line_w()
declare i64 @bl.callback(ptr, i64, i64, i64, i64, i64)
declare void @bl.die() noreturn
declare ptr @bl.widen(ptr)
declare ptr @bl.narrow(ptr)
declare i64 @bl.wcslen(ptr)
declare i64 @bl.to_utf8(ptr, i64, ptr, i64)
declare i64 @bl.to_utf16(ptr, i64, ptr, i64)
declare i32 @text.difference(ptr, ptr, i64, i1)
declare i32 @text.types(i32, ptr, i32, ptr)
declare i32 @dprintf(i32, ptr, ...)
declare void @abort()
declare i32 @fflush(ptr)
declare void @exit(i32) noreturn
declare void @_exit(i32) noreturn
declare ptr @_NSGetArgv()
declare ptr @_NSGetArgc()
declare ptr @malloc(i64)
declare ptr @calloc(i64, i64)
declare ptr @realloc(ptr, i64)
declare void @free(ptr)
declare i64 @malloc_size(ptr)
declare i32 @posix_memalign(ptr, i64, i64)
declare i64 @strlen(ptr)
declare i64 @strnlen(ptr, i64)
declare i32 @strcmp(ptr, ptr)
declare ptr @strchr(ptr, i32)
declare ptr @strrchr(ptr, i32)
declare ptr @strdup(ptr)
declare i32 @toupper(i32)
declare i32 @tolower(i32)
declare ptr @getenv(ptr)
declare i32 @setenv(ptr, ptr, i32)
declare i32 @unsetenv(ptr)
declare i64 @strtoll(ptr, ptr, i32)
declare i64 @strtoull(ptr, ptr, i32)
declare double @strtod(ptr, ptr)
declare ptr @__error()
declare i64 @time(ptr)
declare i64 @clock()
declare ptr @localtime_r(ptr, ptr)
declare ptr @gmtime_r(ptr, ptr)
declare i64 @mktime(ptr)
declare i64 @timegm(ptr)
declare i64 @strftime(ptr, i64, ptr, ptr)
declare void @llvm.memcpy.p0.p0.i64(ptr, ptr, i64, i1)
declare void @llvm.memmove.p0.p0.i64(ptr, ptr, i64, i1)
declare void @llvm.memset.p0.i64(ptr, i8, i64, i1)
declare i1 @llvm.is.fpclass.f64(double, i32)

; ---- Starting --------------------------------------------------------------

; Programs read these variables without asking for them first.
@llvm.global_ctors = appending global [1 x { i32, ptr, ptr }] [{ i32, ptr, ptr } { i32 65535, ptr @prepare, ptr null }]

define internal void @prepare() {
  %argc.p = call ptr @_NSGetArgc()
  %argc = load i32, ptr %argc.p
  store i32 %argc, ptr @bl.argc
  %argv.p = call ptr @_NSGetArgv()
  %argv = load ptr, ptr %argv.p
  store ptr %argv, ptr @bl.argv
  store ptr %argv, ptr @crt.args
  %argv.w = call ptr @widen_all(ptr %argv)
  store ptr %argv.w, ptr @crt.args_w
  %env = load ptr, ptr @environ
  store ptr %env, ptr @crt.env
  %env.w = call ptr @widen_all(ptr %env)
  store ptr %env.w, ptr @crt.env_w
  %line = call ptr @process.command_line()
  store ptr %line, ptr @crt.command
  %line.w = call ptr @process.command_line_w()
  store ptr %line.w, ptr @crt.command_w
  ret void
}

; A copy of a list that ends with a null, in UTF-16.
define internal ptr @widen_all(ptr %list) {
entry:
  br label %count
count:
  %n = phi i64 [ 0, %entry ], [ %n.1, %count ]
  %p = getelementptr ptr, ptr %list, i64 %n
  %s = load ptr, ptr %p
  %n.1 = add i64 %n, 1
  %end = icmp eq ptr %s, null
  br i1 %end, label %make, label %count
make:
  %to = call ptr @calloc(i64 %n.1, i64 8)
  br label %loop
loop:
  %i = phi i64 [ 0, %make ], [ %i.1, %one ]
  %all = icmp eq i64 %i, %n
  br i1 %all, label %done, label %one
one:
  %a.p = getelementptr ptr, ptr %list, i64 %i
  %a = load ptr, ptr %a.p
  %w = call ptr @bl.widen(ptr %a)
  %w.p = getelementptr ptr, ptr %to, i64 %i
  store ptr %w, ptr %w.p
  %i.1 = add i64 %i, 1
  br label %loop
done:
  ret ptr %to
}

define i32 @crt.main_arguments(ptr %argc, ptr %argv, ptr %env, i32 %expand, ptr %info) {
  %n = load i32, ptr @bl.argc
  store i32 %n, ptr %argc
  %a = load ptr, ptr @crt.args
  store ptr %a, ptr %argv
  %e = load ptr, ptr @crt.env
  store ptr %e, ptr %env
  ret i32 0
}
define i32 @crt.main_arguments_w(ptr %argc, ptr %argv, ptr %env, i32 %expand, ptr %info) {
  %n = load i32, ptr @bl.argc
  store i32 %n, ptr %argc
  %a = load ptr, ptr @crt.args_w
  store ptr %a, ptr %argv
  %e = load ptr, ptr @crt.env_w
  store ptr %e, ptr %env
  ret i32 0
}
define ptr @crt.environment() {
  %e = load ptr, ptr @crt.env
  ret ptr %e
}
define ptr @crt.environment_w() {
  %e = load ptr, ptr @crt.env_w
  ret ptr %e
}
define ptr @crt.argc() {
  ret ptr @bl.argc
}
define ptr @crt.argv() {
  ret ptr @crt.args
}
define ptr @crt.argv_w() {
  ret ptr @crt.args_w
}
define ptr @crt.environ() {
  ret ptr @crt.env
}
define ptr @crt.environ_w() {
  ret ptr @crt.env_w
}
define ptr @crt.line() {
  ret ptr @crt.command
}
define ptr @crt.line_w() {
  ret ptr @crt.command_w
}
define ptr @crt.fmode.p() {
  ret ptr @crt.fmode
}
define ptr @crt.commode.p() {
  ret ptr @crt.commode
}
define void @crt.none() {
  ret void
}
define void @crt.nothing(i32 %n) {
  ret void
}
define void @crt.nothing_p(ptr %p) {
  ret void
}

; Call a list of functions, of which some are null. The second one stops at the
; first that fails.
define void @crt.start_all(ptr %cpu, ptr %from, ptr %to) {
  %r = call i32 @call_all(ptr %cpu, ptr %from, ptr %to, i1 false)
  ret void
}
define i32 @crt.start_all_checked(ptr %cpu, ptr %from, ptr %to) {
  %r = call i32 @call_all(ptr %cpu, ptr %from, ptr %to, i1 true)
  ret i32 %r
}
define internal i32 @call_all(ptr %cpu, ptr %from, ptr %to, i1 %check) {
entry:
  br label %loop
loop:
  %p = phi ptr [ %from, %entry ], [ %p.1, %next ]
  %end = icmp uge ptr %p, %to
  br i1 %end, label %done, label %look
look:
  %p.1 = getelementptr i64, ptr %p, i64 1
  %f = load i64, ptr %p
  %null = icmp eq i64 %f, 0
  br i1 %null, label %skip, label %run
skip:
  br label %next
run:
  %r = call i64 @bl.callback(ptr %cpu, i64 %f, i64 0, i64 0, i64 0, i64 0)
  %r.n = trunc i64 %r to i32
  %failed = icmp ne i32 %r.n, 0
  %stop = and i1 %failed, %check
  br i1 %stop, label %bad, label %next
next:
  br label %loop
bad:
  ret i32 %r.n
done:
  ret i32 0
}

; ---- The end ---------------------------------------------------------------

; A table of functions is where it starts, ends, and could end.
define i32 @crt.table(ptr %t) {
  call void @llvm.memset.p0.i64(ptr %t, i8 0, i64 24, i1 false)
  ret i32 0
}
define i32 @crt.table_add(ptr %t, ptr %f) {
  %first = load ptr, ptr %t
  %last.p = getelementptr ptr, ptr %t, i64 1
  %last = load ptr, ptr %last.p
  %end.p = getelementptr ptr, ptr %t, i64 2
  %end = load ptr, ptr %end.p
  %full = icmp eq ptr %last, %end
  br i1 %full, label %grow, label %put
grow:
  %a = ptrtoint ptr %first to i64
  %b = ptrtoint ptr %last to i64
  %used = sub i64 %b, %a
  %more = add i64 %used, 256
  %new = call ptr @realloc(ptr %first, i64 %more)
  store ptr %new, ptr %t
  %new.last = getelementptr i8, ptr %new, i64 %used
  store ptr %new.last, ptr %last.p
  %new.end = getelementptr i8, ptr %new, i64 %more
  store ptr %new.end, ptr %end.p
  br label %put
put:
  %at = load ptr, ptr %last.p
  store ptr %f, ptr %at
  %at.1 = getelementptr ptr, ptr %at, i64 1
  store ptr %at.1, ptr %last.p
  ret i32 0
}
; The last one first. They may add others.
define i32 @crt.table_run(ptr %cpu, ptr %t) {
entry:
  %last.p = getelementptr ptr, ptr %t, i64 1
  br label %loop
loop:
  %first = load ptr, ptr %t
  %last = load ptr, ptr %last.p
  %end = icmp eq ptr %first, %last
  br i1 %end, label %done, label %one
one:
  %at = getelementptr ptr, ptr %last, i64 -1
  store ptr %at, ptr %last.p
  %f = load i64, ptr %at
  %null = icmp eq i64 %f, 0
  br i1 %null, label %loop, label %run
run:
  %r = call i64 @bl.callback(ptr %cpu, i64 %f, i64 0, i64 0, i64 0, i64 0)
  br label %loop
done:
  ret i32 0
}
define i32 @crt.at_exit(ptr %f) {
  %r = call i32 @crt.table_add(ptr @exits, ptr %f)
  ret i32 %r
}
define ptr @crt.at_exit_old(ptr %f) {
  %r = call i32 @crt.table_add(ptr @exits, ptr %f)
  ret ptr %f
}
define void @crt.run_exits(ptr %cpu) {
  %r = call i32 @crt.table_run(ptr %cpu, ptr @exits)
  %f = call i32 @fflush(ptr null)
  ret void
}
define void @crt.exit(ptr %cpu, i32 %code) {
  call void @crt.run_exits(ptr %cpu)
  call void @exit(i32 %code)
  unreachable
}
define void @crt.exit_now(i32 %code) {
  call void @_exit(i32 %code)
  unreachable
}
define void @crt.abort() {
  %f = call i32 @fflush(ptr null)
  call void @_exit(i32 3)
  unreachable
}
define void @crt.message_exit(i32 %n) {
  %p = call i32 (i32, ptr, ...) @dprintf(i32 2, ptr @m.start, i32 %n)
  call void @_exit(i32 255)
  unreachable
}
define void @crt.thrown(ptr %object, ptr %info) {
  %p = call i32 (i32, ptr, ...) @dprintf(i32 2, ptr @m.thrown)
  call void @bl.die()
  unreachable
}
; An exception's message, and whether it owns it.
define void @crt.copy_exception(ptr %from, ptr %to) {
  %owned.p = getelementptr i8, ptr %from, i64 8
  %owned = load i8, ptr %owned.p
  %s = load ptr, ptr %from
  %copies = icmp ne i8 %owned, 0
  %some = icmp ne ptr %s, null
  %both = and i1 %copies, %some
  br i1 %both, label %copy, label %same
copy:
  %new = call ptr @strdup(ptr %s)
  store ptr %new, ptr %to
  %o1 = getelementptr i8, ptr %to, i64 8
  store i8 1, ptr %o1
  ret void
same:
  store ptr %s, ptr %to
  %o2 = getelementptr i8, ptr %to, i64 8
  store i8 0, ptr %o2
  ret void
}
define void @crt.destroy_exception(ptr %e) {
  %owned.p = getelementptr i8, ptr %e, i64 8
  %owned = load i8, ptr %owned.p
  %is = icmp ne i8 %owned, 0
  br i1 %is, label %drop, label %done
drop:
  %s = load ptr, ptr %e
  call void @free(ptr %s)
  br label %done
done:
  call void @llvm.memset.p0.i64(ptr %e, i8 0, i64 16, i1 false)
  ret void
}

; ---- Locale and environment ------------------------------------------------

; There is only "C".
define ptr @crt.locale(i32 %category, ptr %name) {
  %ask = icmp eq ptr %name, null
  br i1 %ask, label %yes, label %look
look:
  %c = load i8, ptr %name
  %default = icmp eq i8 %c, 0
  %d = call i32 @strcmp(ptr %name, ptr @name.c)
  %is = icmp eq i32 %d, 0
  %ok = or i1 %default, %is
  br i1 %ok, label %yes, label %no
yes:
  ret ptr @name.c
no:
  ret ptr null
}
define ptr @crt.locale_w(i32 %category, ptr %name) {
  %r = call ptr @crt.locale(i32 %category, ptr %name)
  %no = icmp eq ptr %r, null
  %w = select i1 %no, ptr null, ptr @name.c.w
  ret ptr %w
}
; The program keeps the result, so it is never freed.
define ptr @crt.variable_w(ptr %name) {
  %v = call ptr @getenv(ptr %name)
  %w = call ptr @bl.widen(ptr %v)
  ret ptr %w
}
; NAME=value, or NAME= to remove it.
define i32 @crt.put_variable(ptr %s) {
  %name = call ptr @strdup(ptr %s)
  %eq = call ptr @strchr(ptr %name, i32 61)
  %none = icmp eq ptr %eq, null
  br i1 %none, label %bad, label %some
bad:
  call void @free(ptr %name)
  ret i32 -1
some:
  store i8 0, ptr %eq
  %value = getelementptr i8, ptr %eq, i64 1
  %c = load i8, ptr %value
  %empty = icmp eq i8 %c, 0
  br i1 %empty, label %remove, label %set
remove:
  %r.0 = call i32 @unsetenv(ptr %name)
  br label %done
set:
  %r.1 = call i32 @setenv(ptr %name, ptr %value, i32 1)
  br label %done
done:
  %r = phi i32 [ %r.0, %remove ], [ %r.1, %set ]
  call void @free(ptr %name)
  ret i32 %r
}

; ---- Memory ----------------------------------------------------------------

define ptr @crt.aligned(i64 %size, i64 %align) {
  %p = alloca ptr
  store ptr null, ptr %p
  %small = icmp ult i64 %align, 8
  %a = select i1 %small, i64 8, i64 %align
  %e = call i32 @posix_memalign(ptr %p, i64 %a, i64 %size)
  %r = load ptr, ptr %p
  ret ptr %r
}
define ptr @crt.recalloc(ptr %p, i64 %n, i64 %each) {
  %m = call { i64, i1 } @llvm.umul.with.overflow.i64(i64 %n, i64 %each)
  %over = extractvalue { i64, i1 } %m, 1
  br i1 %over, label %no, label %go
no:
  ret ptr null
go:
  %size = extractvalue { i64, i1 } %m, 0
  %null = icmp eq ptr %p, null
  br i1 %null, label %new, label %old
new:
  %r.new = call ptr @calloc(i64 1, i64 %size)
  ret ptr %r.new
old:
  %had = call i64 @malloc_size(ptr %p)
  %r = call ptr @realloc(ptr %p, i64 %size)
  %bad = icmp eq ptr %r, null
  %more = icmp ugt i64 %size, %had
  %good = xor i1 %bad, true
  %clear = and i1 %more, %good
  br i1 %clear, label %zero, label %done
zero:
  %from = getelementptr i8, ptr %r, i64 %had
  %rest = sub i64 %size, %had
  call void @llvm.memset.p0.i64(ptr %from, i8 0, i64 %rest, i1 false)
  br label %done
done:
  ret ptr %r
}
declare { i64, i1 } @llvm.umul.with.overflow.i64(i64, i64)

; Results of the safe functions: 22 for a bad argument, 34 for too little room.
define i32 @crt.copy_safe(ptr %to, i64 %room, ptr %from, i64 %n) {
  %fits = icmp ule i64 %n, %room
  br i1 %fits, label %yes, label %no
yes:
  call void @llvm.memmove.p0.p0.i64(ptr %to, ptr %from, i64 %n, i1 false)
  ret i32 0
no:
  call void @llvm.memset.p0.i64(ptr %to, i8 0, i64 %room, i1 false)
  ret i32 34
}

; ---- Strings ---------------------------------------------------------------

define ptr @crt.lower(ptr %s) {
entry:
  br label %loop
loop:
  %n = phi i64 [ 0, %entry ], [ %n.1, %loop ]
  %p = getelementptr i8, ptr %s, i64 %n
  %c = load i8, ptr %p
  %c.w = zext i8 %c to i32
  %u = call i32 @tolower(i32 %c.w)
  %u.n = trunc i32 %u to i8
  store i8 %u.n, ptr %p
  %n.1 = add i64 %n, 1
  %end = icmp eq i8 %c, 0
  br i1 %end, label %done, label %loop
done:
  ret ptr %s
}
define ptr @crt.upper(ptr %s) {
entry:
  br label %loop
loop:
  %n = phi i64 [ 0, %entry ], [ %n.1, %loop ]
  %p = getelementptr i8, ptr %s, i64 %n
  %c = load i8, ptr %p
  %c.w = zext i8 %c to i32
  %u = call i32 @toupper(i32 %c.w)
  %u.n = trunc i32 %u to i8
  store i8 %u.n, ptr %p
  %n.1 = add i64 %n, 1
  %end = icmp eq i8 %c, 0
  br i1 %end, label %done, label %loop
done:
  ret ptr %s
}
define i64 @crt.length_most_w(ptr %s, i64 %most) {
entry:
  br label %loop
loop:
  %n = phi i64 [ 0, %entry ], [ %n.1, %next ]
  %full = icmp eq i64 %n, %most
  br i1 %full, label %done, label %look
look:
  %p = getelementptr i16, ptr %s, i64 %n
  %c = load i16, ptr %p, align 1
  %end = icmp eq i16 %c, 0
  br i1 %end, label %done, label %next
next:
  %n.1 = add i64 %n, 1
  br label %loop
done:
  ret i64 %n
}

; Append at most `most` characters, or as many as fit if it is -1, at `at`.
define internal i32 @place(ptr %to, i64 %room, i64 %at, ptr %from, i64 %most) {
  %nowhere = icmp eq ptr %to, null
  %none = icmp eq i64 %room, 0
  %bad = or i1 %nowhere, %none
  br i1 %bad, label %invalid, label %check
invalid:
  ret i32 22
check:
  %nothing = icmp eq ptr %from, null
  br i1 %nothing, label %clear, label %measure
clear:
  store i8 0, ptr %to
  ret i32 22
measure:
  ; A search beyond the room is of no use.
  %left = sub i64 %room, %at
  %more = icmp ugt i64 %most, %left
  %limit = select i1 %more, i64 %left, i64 %most
  %n = call i64 @strnlen(ptr %from, i64 %limit)
  %fits = icmp ult i64 %n, %left
  %cuts = icmp eq i64 %most, -1
  %last = sub i64 %left, 1
  %may.0 = icmp ne i64 %left, 0
  %may.1 = and i1 %cuts, %may.0
  %ok = or i1 %fits, %may.1
  br i1 %ok, label %copy, label %small
small:
  store i8 0, ptr %to
  ret i32 34
copy:
  %m = select i1 %fits, i64 %n, i64 %last
  %m.b = add i64 %m, 0
  %start = getelementptr i8, ptr %to, i64 %at
  call void @llvm.memmove.p0.p0.i64(ptr %start, ptr %from, i64 %m.b, i1 false)
  %z = getelementptr i8, ptr %start, i64 %m
  store i8 0, ptr %z
  ; STRUNCATE
  %r = select i1 %fits, i32 0, i32 80
  ret i32 %r
}
define i32 @crt.string_copy(ptr %to, i64 %room, ptr %from) {
  %r = call i32 @place(ptr %to, i64 %room, i64 0, ptr %from, i64 -2)
  ret i32 %r
}
define i32 @crt.string_copy_some(ptr %to, i64 %room, ptr %from, i64 %most) {
  %r = call i32 @place(ptr %to, i64 %room, i64 0, ptr %from, i64 %most)
  ret i32 %r
}
define i32 @crt.string_append(ptr %to, i64 %room, ptr %from) {
  %at = call i64 @strnlen(ptr %to, i64 %room)
  %r = call i32 @place(ptr %to, i64 %room, i64 %at, ptr %from, i64 -2)
  ret i32 %r
}
define i32 @crt.string_append_some(ptr %to, i64 %room, ptr %from, i64 %most) {
  %at = call i64 @strnlen(ptr %to, i64 %room)
  %r = call i32 @place(ptr %to, i64 %room, i64 %at, ptr %from, i64 %most)
  ret i32 %r
}

; Append at most `most` characters, or as many as fit if it is -1, at `at`.
define internal i32 @place_w(ptr %to, i64 %room, i64 %at, ptr %from, i64 %most) {
  %nowhere = icmp eq ptr %to, null
  %none = icmp eq i64 %room, 0
  %bad = or i1 %nowhere, %none
  br i1 %bad, label %invalid, label %check
invalid:
  ret i32 22
check:
  %nothing = icmp eq ptr %from, null
  br i1 %nothing, label %clear, label %measure
clear:
  store i16 0, ptr %to, align 1
  ret i32 22
measure:
  ; A search beyond the room is of no use.
  %left = sub i64 %room, %at
  %more = icmp ugt i64 %most, %left
  %limit = select i1 %more, i64 %left, i64 %most
  %n = call i64 @crt.length_most_w(ptr %from, i64 %limit)
  %fits = icmp ult i64 %n, %left
  %cuts = icmp eq i64 %most, -1
  %last = sub i64 %left, 1
  %may.0 = icmp ne i64 %left, 0
  %may.1 = and i1 %cuts, %may.0
  %ok = or i1 %fits, %may.1
  br i1 %ok, label %copy, label %small
small:
  store i16 0, ptr %to, align 1
  ret i32 34
copy:
  %m = select i1 %fits, i64 %n, i64 %last
  %m.b = shl i64 %m, 1
  %start = getelementptr i16, ptr %to, i64 %at
  call void @llvm.memmove.p0.p0.i64(ptr %start, ptr %from, i64 %m.b, i1 false)
  %z = getelementptr i16, ptr %start, i64 %m
  store i16 0, ptr %z, align 1
  ; STRUNCATE
  %r = select i1 %fits, i32 0, i32 80
  ret i32 %r
}
define i32 @crt.string_copy_w(ptr %to, i64 %room, ptr %from) {
  %r = call i32 @place_w(ptr %to, i64 %room, i64 0, ptr %from, i64 -2)
  ret i32 %r
}
define i32 @crt.string_copy_some_w(ptr %to, i64 %room, ptr %from, i64 %most) {
  %r = call i32 @place_w(ptr %to, i64 %room, i64 0, ptr %from, i64 %most)
  ret i32 %r
}
define i32 @crt.string_append_w(ptr %to, i64 %room, ptr %from) {
  %at = call i64 @crt.length_most_w(ptr %to, i64 %room)
  %r = call i32 @place_w(ptr %to, i64 %room, i64 %at, ptr %from, i64 -2)
  ret i32 %r
}
define i32 @crt.string_append_some_w(ptr %to, i64 %room, ptr %from, i64 %most) {
  %at = call i64 @crt.length_most_w(ptr %to, i64 %room)
  %r = call i32 @place_w(ptr %to, i64 %room, i64 %at, ptr %from, i64 %most)
  ret i32 %r
}

define internal i32 @sign(i32 %d) {
  %p = icmp sgt i32 %d, 0
  %n = icmp slt i32 %d, 0
  %p.w = zext i1 %p to i32
  %n.w = zext i1 %n to i32
  %r = sub i32 %p.w, %n.w
  ret i32 %r
}
define i32 @crt.compare_w(ptr %a, ptr %b) {
  %d = call i32 @text.difference(ptr %a, ptr %b, i64 -1, i1 false)
  %r = call i32 @sign(i32 %d)
  ret i32 %r
}
define i32 @crt.compare_folded_w(ptr %a, ptr %b) {
  %d = call i32 @text.difference(ptr %a, ptr %b, i64 -1, i1 true)
  %r = call i32 @sign(i32 %d)
  ret i32 %r
}
define i32 @crt.compare_some_w(ptr %a, ptr %b, i64 %n) {
  %d = call i32 @text.difference(ptr %a, ptr %b, i64 %n, i1 false)
  %r = call i32 @sign(i32 %d)
  ret i32 %r
}
define i32 @crt.compare_some_folded_w(ptr %a, ptr %b, i64 %n) {
  %d = call i32 @text.difference(ptr %a, ptr %b, i64 %n, i1 true)
  %r = call i32 @sign(i32 %d)
  ret i32 %r
}
define ptr @crt.copy_some_w(ptr %to, ptr %from, i64 %most) {
  %n = call i64 @crt.length_most_w(ptr %from, i64 %most)
  %n.b = shl i64 %n, 1
  call void @llvm.memmove.p0.p0.i64(ptr %to, ptr %from, i64 %n.b, i1 false)
  %rest = getelementptr i8, ptr %to, i64 %n.b
  %left = sub i64 %most, %n
  %left.b = shl i64 %left, 1
  call void @llvm.memset.p0.i64(ptr %rest, i8 0, i64 %left.b, i1 false)
  ret ptr %to
}
define ptr @crt.append_some_w(ptr %to, ptr %from, i64 %most) {
  %at = call i64 @bl.wcslen(ptr %to)
  %start = getelementptr i16, ptr %to, i64 %at
  %n = call i64 @crt.length_most_w(ptr %from, i64 %most)
  %n.b = shl i64 %n, 1
  call void @llvm.memmove.p0.p0.i64(ptr %start, ptr %from, i64 %n.b, i1 false)
  %z = getelementptr i8, ptr %start, i64 %n.b
  store i16 0, ptr %z, align 1
  ret ptr %to
}
define ptr @crt.find_w(ptr %s, i16 %c) {
entry:
  br label %loop
loop:
  %n = phi i64 [ 0, %entry ], [ %n.1, %next ]
  %p = getelementptr i16, ptr %s, i64 %n
  %u = load i16, ptr %p, align 1
  %is = icmp eq i16 %u, %c
  br i1 %is, label %yes, label %next
yes:
  ret ptr %p
next:
  %n.1 = add i64 %n, 1
  %end = icmp eq i16 %u, 0
  br i1 %end, label %no, label %loop
no:
  ret ptr null
}
define ptr @crt.find_last_w(ptr %s, i16 %c) {
entry:
  %n.0 = call i64 @bl.wcslen(ptr %s)
  br label %loop
loop:
  %n = phi i64 [ %n.0, %entry ], [ %n.1, %next ]
  %p = getelementptr i16, ptr %s, i64 %n
  %u = load i16, ptr %p, align 1
  %is = icmp eq i16 %u, %c
  br i1 %is, label %yes, label %next
yes:
  ret ptr %p
next:
  %n.1 = sub i64 %n, 1
  %end = icmp eq i64 %n, 0
  br i1 %end, label %no, label %loop
no:
  ret ptr null
}
define ptr @crt.search_w(ptr %s, ptr %what) {
entry:
  %n = call i64 @bl.wcslen(ptr %what)
  br label %loop
loop:
  %p = phi ptr [ %s, %entry ], [ %p.1, %next ]
  %d = call i32 @text.difference(ptr %p, ptr %what, i64 %n, i1 false)
  %is = icmp eq i32 %d, 0
  br i1 %is, label %yes, label %next
yes:
  ret ptr %p
next:
  %u = load i16, ptr %p, align 1
  %p.1 = getelementptr i16, ptr %p, i64 1
  %end = icmp eq i16 %u, 0
  br i1 %end, label %no, label %loop
no:
  ret ptr null
}
; How many characters are all in the set, or all not in it.
define internal i64 @span(ptr %s, ptr %set, i1 %in) {
entry:
  br label %loop
loop:
  %n = phi i64 [ 0, %entry ], [ %n.1, %next ]
  %p = getelementptr i16, ptr %s, i64 %n
  %u = load i16, ptr %p, align 1
  %end = icmp eq i16 %u, 0
  br i1 %end, label %done, label %look
look:
  %f = call ptr @crt.find_w(ptr %set, i16 %u)
  %is = icmp ne ptr %f, null
  %good = icmp eq i1 %is, %in
  br i1 %good, label %next, label %done
next:
  %n.1 = add i64 %n, 1
  br label %loop
done:
  ret i64 %n
}
define i64 @crt.span_w(ptr %s, ptr %set) {
  %n = call i64 @span(ptr %s, ptr %set, i1 true)
  ret i64 %n
}
define i64 @crt.span_not_w(ptr %s, ptr %set) {
  %n = call i64 @span(ptr %s, ptr %set, i1 false)
  ret i64 %n
}
define ptr @crt.find_any_w(ptr %s, ptr %set) {
  %n = call i64 @span(ptr %s, ptr %set, i1 false)
  %p = getelementptr i16, ptr %s, i64 %n
  %u = load i16, ptr %p, align 1
  %none = icmp eq i16 %u, 0
  %r = select i1 %none, ptr null, ptr %p
  ret ptr %r
}
@token = internal global ptr null
define ptr @crt.token_w(ptr %s, ptr %set) {
  %r = call ptr @crt.token_state_w(ptr %s, ptr %set, ptr @token)
  ret ptr %r
}
define ptr @crt.token_state_w(ptr %s, ptr %set, ptr %state) {
  %old = load ptr, ptr %state
  %first = icmp ne ptr %s, null
  %from = select i1 %first, ptr %s, ptr %old
  %over = icmp eq ptr %from, null
  br i1 %over, label %no, label %some
no:
  ret ptr null
some:
  %skip = call i64 @span(ptr %from, ptr %set, i1 true)
  %start = getelementptr i16, ptr %from, i64 %skip
  %n = call i64 @span(ptr %start, ptr %set, i1 false)
  %end = getelementptr i16, ptr %start, i64 %n
  %u = load i16, ptr %end, align 1
  %last = icmp eq i16 %u, 0
  %after = getelementptr i16, ptr %end, i64 1
  %next = select i1 %last, ptr %end, ptr %after
  store ptr %next, ptr %state
  %empty = icmp eq i64 %n, 0
  br i1 %empty, label %no, label %yes
yes:
  store i16 0, ptr %end, align 1
  ret ptr %start
}
define ptr @crt.duplicate_w(ptr %s) {
  %null = icmp eq ptr %s, null
  br i1 %null, label %none, label %some
none:
  ret ptr null
some:
  %n = call i64 @bl.wcslen(ptr %s)
  %n.b = shl i64 %n, 1
  %size = add i64 %n.b, 2
  %to = call ptr @malloc(i64 %size)
  call void @llvm.memcpy.p0.p0.i64(ptr %to, ptr %s, i64 %size, i1 false)
  ret ptr %to
}
define ptr @crt.reverse_w(ptr %s) {
entry:
  %n = call i64 @bl.wcslen(ptr %s)
  br label %loop
loop:
  %i = phi i64 [ 0, %entry ], [ %i.1, %swap ]
  %j = phi i64 [ %n, %entry ], [ %j.1, %swap ]
  %j.1 = sub i64 %j, 1
  %more = icmp slt i64 %i, %j.1
  br i1 %more, label %swap, label %done
swap:
  %p = getelementptr i16, ptr %s, i64 %i
  %q = getelementptr i16, ptr %s, i64 %j.1
  %a = load i16, ptr %p, align 1
  %b = load i16, ptr %q, align 1
  store i16 %b, ptr %p, align 1
  store i16 %a, ptr %q, align 1
  %i.1 = add i64 %i, 1
  br label %loop
done:
  ret ptr %s
}
define i64 @crt.widen(ptr %to, ptr %from, i64 %room) {
  %n = call i64 @strlen(ptr %from)
  %units = call i64 @bl.to_utf16(ptr %from, i64 %n, ptr null, i64 0)
  %ask = icmp eq ptr %to, null
  br i1 %ask, label %done, label %write
write:
  %n.z = add i64 %n, 1
  %r = call i64 @bl.to_utf16(ptr %from, i64 %n.z, ptr %to, i64 %room)
  %full = icmp ugt i64 %units, %room
  %m = select i1 %full, i64 %room, i64 %units
  ret i64 %m
done:
  ret i64 %units
}
define i64 @crt.narrow(ptr %to, ptr %from, i64 %room) {
  %n = call i64 @bl.wcslen(ptr %from)
  %bytes = call i64 @bl.to_utf8(ptr %from, i64 %n, ptr null, i64 0)
  %ask = icmp eq ptr %to, null
  br i1 %ask, label %done, label %write
write:
  %n.z = add i64 %n, 1
  %r = call i64 @bl.to_utf8(ptr %from, i64 %n.z, ptr %to, i64 %room)
  %full = icmp ugt i64 %bytes, %room
  %m = select i1 %full, i64 %room, i64 %bytes
  ret i64 %m
done:
  ret i64 %bytes
}

; The bits are those of GetStringType.
define i32 @crt.type_w(i16 %c, i16 %mask) {
  %from = alloca i16
  %to = alloca i16
  store i16 %c, ptr %from
  %ok = call i32 @text.types(i32 1, ptr %from, i32 1, ptr %to)
  %t = load i16, ptr %to
  %r = and i16 %t, %mask
  %r.w = zext i16 %r to i32
  ret i32 %r.w
}
define i32 @crt.is_alpha_w(i16 %c) {
  %r = call i32 @crt.type_w(i16 %c, i16 259)
  ret i32 %r
}
define i32 @crt.is_digit_w(i16 %c) {
  %r = call i32 @crt.type_w(i16 %c, i16 4)
  ret i32 %r
}
define i32 @crt.is_alnum_w(i16 %c) {
  %r = call i32 @crt.type_w(i16 %c, i16 263)
  ret i32 %r
}
define i32 @crt.is_space_w(i16 %c) {
  %r = call i32 @crt.type_w(i16 %c, i16 8)
  ret i32 %r
}
define i32 @crt.is_upper_w(i16 %c) {
  %r = call i32 @crt.type_w(i16 %c, i16 1)
  ret i32 %r
}
define i32 @crt.is_lower_w(i16 %c) {
  %r = call i32 @crt.type_w(i16 %c, i16 2)
  ret i32 %r
}
define i32 @crt.is_xdigit_w(i16 %c) {
  %r = call i32 @crt.type_w(i16 %c, i16 128)
  ret i32 %r
}
define i32 @crt.is_punct_w(i16 %c) {
  %r = call i32 @crt.type_w(i16 %c, i16 16)
  ret i32 %r
}
define i32 @crt.is_cntrl_w(i16 %c) {
  %r = call i32 @crt.type_w(i16 %c, i16 32)
  ret i32 %r
}
define i32 @crt.is_print_w(i16 %c) {
  %r = call i32 @crt.type_w(i16 %c, i16 343)
  ret i32 %r
}

; ---- Numbers ---------------------------------------------------------------

; `long` has 32 bits in Windows: results beyond them are the largest there are.
define internal i32 @fit(i64 %v) {
  %low = icmp slt i64 %v, -2147483648
  %high = icmp sgt i64 %v, 2147483647
  %a = select i1 %low, i64 -2147483648, i64 %v
  %b = select i1 %high, i64 2147483647, i64 %a
  %out = or i1 %low, %high
  br i1 %out, label %range, label %done
range:
  %e = call ptr @__error()
  store i32 34, ptr %e
  br label %done
done:
  %r = trunc i64 %b to i32
  ret i32 %r
}
define internal i32 @fit_unsigned(i64 %v) {
  ; Negative numbers wrap around.
  %up = add i64 %v, 4294967295
  %in = icmp ult i64 %up, 8589934591
  br i1 %in, label %yes, label %range
range:
  %e = call ptr @__error()
  store i32 34, ptr %e
  ret i32 -1
yes:
  %r = trunc i64 %v to i32
  ret i32 %r
}
define i32 @crt.to_long(ptr %s, ptr %end, i32 %base) {
  %v = call i64 @strtoll(ptr %s, ptr %end, i32 %base)
  %r = call i32 @fit(i64 %v)
  ret i32 %r
}
define i32 @crt.to_unsigned(ptr %s, ptr %end, i32 %base) {
  %v = call i64 @strtoull(ptr %s, ptr %end, i32 %base)
  %r = call i32 @fit_unsigned(i64 %v)
  ret i32 %r
}
; Where a number ended in UTF-16. What is before the end is ASCII.
define internal void @ended(ptr %s, ptr %narrow, ptr %stop, ptr %end) {
  %skip = icmp eq ptr %end, null
  br i1 %skip, label %done, label %set
set:
  %a = ptrtoint ptr %narrow to i64
  %b = ptrtoint ptr %stop to i64
  %n = sub i64 %b, %a
  %p = getelementptr i16, ptr %s, i64 %n
  store ptr %p, ptr %end
  br label %done
done:
  ret void
}
define i64 @crt.to_64_w(ptr %s, ptr %end, i32 %base) {
  %stop = alloca ptr
  %a = call ptr @bl.narrow(ptr %s)
  %v = call i64 @strtoll(ptr %a, ptr %stop, i32 %base)
  %at = load ptr, ptr %stop
  call void @ended(ptr %s, ptr %a, ptr %at, ptr %end)
  call void @free(ptr %a)
  ret i64 %v
}
define i64 @crt.to_unsigned_64_w(ptr %s, ptr %end, i32 %base) {
  %stop = alloca ptr
  %a = call ptr @bl.narrow(ptr %s)
  %v = call i64 @strtoull(ptr %a, ptr %stop, i32 %base)
  %at = load ptr, ptr %stop
  call void @ended(ptr %s, ptr %a, ptr %at, ptr %end)
  call void @free(ptr %a)
  ret i64 %v
}
define i32 @crt.to_long_w(ptr %s, ptr %end, i32 %base) {
  %v = call i64 @crt.to_64_w(ptr %s, ptr %end, i32 %base)
  %r = call i32 @fit(i64 %v)
  ret i32 %r
}
define i32 @crt.to_unsigned_w(ptr %s, ptr %end, i32 %base) {
  %v = call i64 @crt.to_unsigned_64_w(ptr %s, ptr %end, i32 %base)
  %r = call i32 @fit_unsigned(i64 %v)
  ret i32 %r
}
define double @crt.to_double_w(ptr %s, ptr %end) {
  %stop = alloca ptr
  %a = call ptr @bl.narrow(ptr %s)
  %v = call double @strtod(ptr %a, ptr %stop)
  %at = load ptr, ptr %stop
  call void @ended(ptr %s, ptr %a, ptr %at, ptr %end)
  call void @free(ptr %a)
  ret double %v
}

; Write a number in some base. A minus sign goes in front if asked for.
define internal ptr @digits(i64 %v, i1 %minus, ptr %to, i32 %base, i1 %wide) {
entry:
  %room = alloca [72 x i8]
  %base.w = zext i32 %base to i64
  %low = icmp ult i32 %base, 2
  %high = icmp ugt i32 %base, 36
  %bad = or i1 %low, %high
  br i1 %bad, label %none, label %loop
none:
  store i16 0, ptr %to, align 1
  ret ptr %to
loop:
  %n = phi i64 [ 71, %entry ], [ %n.1, %loop ]
  %x = phi i64 [ %v, %entry ], [ %x.1, %loop ]
  %d = urem i64 %x, %base.w
  %x.1 = udiv i64 %x, %base.w
  %letter = icmp ugt i64 %d, 9
  %from = select i1 %letter, i64 87, i64 48
  %c = add i64 %d, %from
  %c.b = trunc i64 %c to i8
  %n.1 = sub i64 %n, 1
  %p = getelementptr i8, ptr %room, i64 %n.1
  store i8 %c.b, ptr %p
  %end = icmp eq i64 %x.1, 0
  br i1 %end, label %sign, label %loop
sign:
  br i1 %minus, label %put, label %ready
put:
  %m = sub i64 %n.1, 1
  %q = getelementptr i8, ptr %room, i64 %m
  store i8 45, ptr %q
  br label %ready
ready:
  %start = phi i64 [ %n.1, %sign ], [ %m, %put ]
  %length = sub i64 71, %start
  %s = getelementptr i8, ptr %room, i64 %start
  br i1 %wide, label %w, label %a
w:
  %r = call i64 @bl.to_utf16(ptr %s, i64 %length, ptr %to, i64 %length)
  %z.w = getelementptr i16, ptr %to, i64 %length
  store i16 0, ptr %z.w, align 1
  ret ptr %to
a:
  call void @llvm.memcpy.p0.p0.i64(ptr %to, ptr %s, i64 %length, i1 false)
  %z.a = getelementptr i8, ptr %to, i64 %length
  store i8 0, ptr %z.a
  ret ptr %to
}
define ptr @crt.from_64(i64 %v, ptr %to, i32 %base) {
  %negative = icmp slt i64 %v, 0
  %ten = icmp eq i32 %base, 10
  %minus = and i1 %negative, %ten
  %opposite = sub i64 0, %v
  %u = select i1 %minus, i64 %opposite, i64 %v
  %r = call ptr @digits(i64 %u, i1 %minus, ptr %to, i32 %base, i1 false)
  ret ptr %r
}
define ptr @crt.from_unsigned_64(i64 %v, ptr %to, i32 %base) {
  %r = call ptr @digits(i64 %v, i1 false, ptr %to, i32 %base, i1 false)
  ret ptr %r
}
define ptr @crt.from_long(i32 %v, ptr %to, i32 %base) {
  %s = sext i32 %v to i64
  %z = zext i32 %v to i64
  %ten = icmp eq i32 %base, 10
  %w = select i1 %ten, i64 %s, i64 %z
  %r = call ptr @crt.from_64(i64 %w, ptr %to, i32 %base)
  ret ptr %r
}
define ptr @crt.from_unsigned(i32 %v, ptr %to, i32 %base) {
  %z = zext i32 %v to i64
  %r = call ptr @digits(i64 %z, i1 false, ptr %to, i32 %base, i1 false)
  ret ptr %r
}
define ptr @crt.from_64_w(i64 %v, ptr %to, i32 %base) {
  %negative = icmp slt i64 %v, 0
  %ten = icmp eq i32 %base, 10
  %minus = and i1 %negative, %ten
  %opposite = sub i64 0, %v
  %u = select i1 %minus, i64 %opposite, i64 %v
  %r = call ptr @digits(i64 %u, i1 %minus, ptr %to, i32 %base, i1 true)
  ret ptr %r
}
define ptr @crt.from_unsigned_64_w(i64 %v, ptr %to, i32 %base) {
  %r = call ptr @digits(i64 %v, i1 false, ptr %to, i32 %base, i1 true)
  ret ptr %r
}
define ptr @crt.from_long_w(i32 %v, ptr %to, i32 %base) {
  %s = sext i32 %v to i64
  %z = zext i32 %v to i64
  %ten = icmp eq i32 %base, 10
  %w = select i1 %ten, i64 %s, i64 %z
  %r = call ptr @crt.from_64_w(i64 %w, ptr %to, i32 %base)
  ret ptr %r
}
define ptr @crt.from_unsigned_w(i32 %v, ptr %to, i32 %base) {
  %z = zext i32 %v to i64
  %r = call ptr @digits(i64 %z, i1 false, ptr %to, i32 %base, i1 true)
  ret ptr %r
}

; The same numbers as in Windows, where RAND_MAX is 32767.
@seed = internal thread_local global i32 1
define void @crt.seed(i32 %s) {
  store i32 %s, ptr @seed
  ret void
}
define i32 @crt.random() {
  %s = load i32, ptr @seed
  %m = mul i32 %s, 214013
  %n = add i32 %m, 2531011
  store i32 %n, ptr @seed
  %h = lshr i32 %n, 16
  %r = and i32 %h, 32767
  ret i32 %r
}

define i32 @crt.is_nan(double %x) {
  %is = fcmp uno double %x, 0.0
  %r = zext i1 %is to i32
  ret i32 %r
}
define i32 @crt.is_finite(double %x) {
  %is = call i1 @llvm.is.fpclass.f64(double %x, i32 504)
  %r = zext i1 %is to i32
  ret i32 %r
}
; 2 not a number, 1 infinite, 0 zero, -1 normal, -2 subnormal.
define i16 @crt.class(double %x) {
  %nan = call i1 @llvm.is.fpclass.f64(double %x, i32 3)
  %inf = call i1 @llvm.is.fpclass.f64(double %x, i32 516)
  %zero = call i1 @llvm.is.fpclass.f64(double %x, i32 96)
  %sub = call i1 @llvm.is.fpclass.f64(double %x, i32 144)
  %a = select i1 %nan, i16 2, i16 -1
  %b = select i1 %inf, i16 1, i16 %a
  %c = select i1 %zero, i16 0, i16 %b
  %d = select i1 %sub, i16 -2, i16 %c
  ret i16 %d
}

; ---- Sorting ---------------------------------------------------------------

define internal i32 @compare(ptr %cpu, i64 %f, ptr %a, ptr %b) {
  %a.i = ptrtoint ptr %a to i64
  %b.i = ptrtoint ptr %b to i64
  %r = call i64 @bl.callback(ptr %cpu, i64 %f, i64 %a.i, i64 %b.i, i64 0, i64 0)
  %r.n = trunc i64 %r to i32
  ret i32 %r.n
}

; A heap sort: the program's function may do anything, even fail to order.
define void @crt.sort(ptr %cpu, ptr %base, i64 %n, i64 %size, i64 %f) {
entry:
  %spare = call ptr @malloc(i64 %size)
  %half = lshr i64 %n, 1
  br label %loop
loop:
  %start = phi i64 [ %half, %entry ], [ %start.1, %placed ]
  %end = phi i64 [ %n, %entry ], [ %end.1, %placed ]
  %trivial = icmp ult i64 %end, 2
  br i1 %trivial, label %done, label %which
which:
  %building = icmp ne i64 %start, 0
  br i1 %building, label %build, label %extract
build:
  %start.b = sub i64 %start, 1
  br label %sift
extract:
  ; The largest one goes behind the others.
  %end.x = sub i64 %end, 1
  %last.o = mul i64 %end.x, %size
  %last = getelementptr i8, ptr %base, i64 %last.o
  call void @exchange(ptr %base, ptr %last, ptr %spare, i64 %size)
  br label %sift
sift:
  %start.1 = phi i64 [ %start.b, %build ], [ 0, %extract ]
  %end.1 = phi i64 [ %end, %build ], [ %end.x, %extract ]
  br label %down
down:
  %root = phi i64 [ %start.1, %sift ], [ %child, %lower ]
  %twice = shl i64 %root, 1
  %left = add i64 %twice, 1
  %right = add i64 %twice, 2
  %has_left = icmp ult i64 %left, %end.1
  br i1 %has_left, label %children, label %placed
children:
  %left.o = mul i64 %left, %size
  %left.p = getelementptr i8, ptr %base, i64 %left.o
  %right.p = getelementptr i8, ptr %left.p, i64 %size
  %has_right = icmp ult i64 %right, %end.1
  br i1 %has_right, label %two, label %one
two:
  %c = call i32 @compare(ptr %cpu, i64 %f, ptr %left.p, ptr %right.p)
  %right_larger = icmp slt i32 %c, 0
  br label %one
one:
  %take_right = phi i1 [ false, %children ], [ %right_larger, %two ]
  %child = select i1 %take_right, i64 %right, i64 %left
  %child.p = select i1 %take_right, ptr %right.p, ptr %left.p
  %root.o = mul i64 %root, %size
  %root.p = getelementptr i8, ptr %base, i64 %root.o
  %d = call i32 @compare(ptr %cpu, i64 %f, ptr %root.p, ptr %child.p)
  %smaller = icmp slt i32 %d, 0
  br i1 %smaller, label %lower, label %placed
lower:
  call void @exchange(ptr %root.p, ptr %child.p, ptr %spare, i64 %size)
  br label %down
placed:
  br label %loop
done:
  call void @free(ptr %spare)
  ret void
}
define internal void @exchange(ptr %a, ptr %b, ptr %spare, i64 %size) {
  call void @llvm.memcpy.p0.p0.i64(ptr %spare, ptr %a, i64 %size, i1 false)
  call void @llvm.memmove.p0.p0.i64(ptr %a, ptr %b, i64 %size, i1 false)
  call void @llvm.memcpy.p0.p0.i64(ptr %b, ptr %spare, i64 %size, i1 false)
  ret void
}
define ptr @crt.look_up(ptr %cpu, ptr %key, ptr %base, i64 %n, i64 %size, i64 %f) {
entry:
  br label %loop
loop:
  %low = phi i64 [ 0, %entry ], [ %low.1, %step ]
  %high = phi i64 [ %n, %entry ], [ %high.1, %step ]
  %empty = icmp uge i64 %low, %high
  br i1 %empty, label %no, label %look
no:
  ret ptr null
look:
  %sum = add i64 %low, %high
  %mid = lshr i64 %sum, 1
  %o = mul i64 %mid, %size
  %p = getelementptr i8, ptr %base, i64 %o
  %c = call i32 @compare(ptr %cpu, i64 %f, ptr %key, ptr %p)
  %is = icmp eq i32 %c, 0
  br i1 %is, label %yes, label %step
yes:
  ret ptr %p
step:
  %before = icmp slt i32 %c, 0
  %mid.1 = add i64 %mid, 1
  %low.1 = select i1 %before, i64 %low, i64 %mid.1
  %high.1 = select i1 %before, i64 %mid, i64 %high
  br label %loop
}

; ---- Paths -----------------------------------------------------------------

; Copy a part of a path if the program wants it.
define internal void @part(ptr %from, i64 %start, i64 %end, ptr %to) {
  %skip = icmp eq ptr %to, null
  br i1 %skip, label %done, label %copy
copy:
  %n = sub i64 %end, %start
  %p = getelementptr i8, ptr %from, i64 %start
  %n.b = mul i64 %n, 1
  call void @llvm.memcpy.p0.p0.i64(ptr %to, ptr %p, i64 %n.b, i1 false)
  %z = getelementptr i8, ptr %to, i64 %n
  store i8 0, ptr %z
  br label %done
done:
  ret void
}
define void @crt.split_path(ptr %s, ptr %drive, ptr %directory, ptr %name, ptr %extension) {
entry:
  %n = call i64 @strlen(ptr %s)
  %long = icmp uge i64 %n, 2
  br i1 %long, label %look, label %go
look:
  %colon.p = getelementptr i8, ptr %s, i64 1
  %colon = load i8, ptr %colon.p
  %is = icmp eq i8 %colon, 58
  %two = select i1 %is, i64 2, i64 0
  br label %go
go:
  %d = phi i64 [ 0, %entry ], [ %two, %look ]
  br label %loop
loop:
  ; The last separator, and the last dot after it.
  %i = phi i64 [ %d, %go ], [ %i.1, %next ]
  %file = phi i64 [ %d, %go ], [ %file.1, %next ]
  %dot = phi i64 [ -1, %go ], [ %dot.1, %next ]
  %end = icmp eq i64 %i, %n
  br i1 %end, label %found, label %next
next:
  %p = getelementptr i8, ptr %s, i64 %i
  %c = load i8, ptr %p
  %i.1 = add i64 %i, 1
  %back = icmp eq i8 %c, 92
  %slash = icmp eq i8 %c, 47
  %separates = or i1 %back, %slash
  %is_dot = icmp eq i8 %c, 46
  %file.1 = select i1 %separates, i64 %i.1, i64 %file
  %dot.0 = select i1 %is_dot, i64 %i, i64 %dot
  %dot.1 = select i1 %separates, i64 -1, i64 %dot.0
  br label %loop
found:
  %no_dot = icmp eq i64 %dot, -1
  %e = select i1 %no_dot, i64 %n, i64 %dot
  call void @part(ptr %s, i64 0, i64 %d, ptr %drive)
  call void @part(ptr %s, i64 %d, i64 %file, ptr %directory)
  call void @part(ptr %s, i64 %file, i64 %e, ptr %name)
  call void @part(ptr %s, i64 %e, i64 %n, ptr %extension)
  ret void
}
; Copy a part of a path if the program wants it.
define internal void @part_w(ptr %from, i64 %start, i64 %end, ptr %to) {
  %skip = icmp eq ptr %to, null
  br i1 %skip, label %done, label %copy
copy:
  %n = sub i64 %end, %start
  %p = getelementptr i16, ptr %from, i64 %start
  %n.b = mul i64 %n, 2
  call void @llvm.memcpy.p0.p0.i64(ptr %to, ptr %p, i64 %n.b, i1 false)
  %z = getelementptr i16, ptr %to, i64 %n
  store i16 0, ptr %z, align 1
  br label %done
done:
  ret void
}
define void @crt.split_path_w(ptr %s, ptr %drive, ptr %directory, ptr %name, ptr %extension) {
entry:
  %n = call i64 @bl.wcslen(ptr %s)
  %long = icmp uge i64 %n, 2
  br i1 %long, label %look, label %go
look:
  %colon.p = getelementptr i16, ptr %s, i64 1
  %colon = load i16, ptr %colon.p, align 1
  %is = icmp eq i16 %colon, 58
  %two = select i1 %is, i64 2, i64 0
  br label %go
go:
  %d = phi i64 [ 0, %entry ], [ %two, %look ]
  br label %loop
loop:
  ; The last separator, and the last dot after it.
  %i = phi i64 [ %d, %go ], [ %i.1, %next ]
  %file = phi i64 [ %d, %go ], [ %file.1, %next ]
  %dot = phi i64 [ -1, %go ], [ %dot.1, %next ]
  %end = icmp eq i64 %i, %n
  br i1 %end, label %found, label %next
next:
  %p = getelementptr i16, ptr %s, i64 %i
  %c = load i16, ptr %p, align 1
  %i.1 = add i64 %i, 1
  %back = icmp eq i16 %c, 92
  %slash = icmp eq i16 %c, 47
  %separates = or i1 %back, %slash
  %is_dot = icmp eq i16 %c, 46
  %file.1 = select i1 %separates, i64 %i.1, i64 %file
  %dot.0 = select i1 %is_dot, i64 %i, i64 %dot
  %dot.1 = select i1 %separates, i64 -1, i64 %dot.0
  br label %loop
found:
  %no_dot = icmp eq i64 %dot, -1
  %e = select i1 %no_dot, i64 %n, i64 %dot
  call void @part_w(ptr %s, i64 0, i64 %d, ptr %drive)
  call void @part_w(ptr %s, i64 %d, i64 %file, ptr %directory)
  call void @part_w(ptr %s, i64 %file, i64 %e, ptr %name)
  call void @part_w(ptr %s, i64 %e, i64 %n, ptr %extension)
  ret void
}

; ---- Time ------------------------------------------------------------------
;
; `struct tm` is the 36 bytes that both have, with 20 more in macOS.

define i32 @crt.time_32(ptr %to) {
  %t = call i64 @time(ptr null)
  %r = trunc i64 %t to i32
  %none = icmp eq ptr %to, null
  br i1 %none, label %done, label %store
store:
  store i32 %r, ptr %to
  br label %done
done:
  ret i32 %r
}
; Milliseconds instead of microseconds.
define i32 @crt.clock() {
  %c = call i64 @clock()
  %ms = udiv i64 %c, 1000
  %r = trunc i64 %ms to i32
  ret i32 %r
}
define i32 @crt.local_time(ptr %to, ptr %time) {
  %tm = alloca [56 x i8], align 8
  %r = call ptr @localtime_r(ptr %time, ptr %tm)
  %bad = icmp eq ptr %r, null
  br i1 %bad, label %no, label %yes
yes:
  call void @llvm.memcpy.p0.p0.i64(ptr %to, ptr %tm, i64 36, i1 false)
  ret i32 0
no:
  ret i32 22
}
define i32 @crt.universal_time(ptr %to, ptr %time) {
  %tm = alloca [56 x i8], align 8
  %r = call ptr @gmtime_r(ptr %time, ptr %tm)
  %bad = icmp eq ptr %r, null
  br i1 %bad, label %no, label %yes
yes:
  call void @llvm.memcpy.p0.p0.i64(ptr %to, ptr %tm, i64 36, i1 false)
  ret i32 0
no:
  ret i32 22
}
define i64 @crt.make_time(ptr %from) {
  %tm = alloca [56 x i8], align 8
  call void @llvm.memset.p0.i64(ptr %tm, i8 0, i64 56, i1 false)
  call void @llvm.memcpy.p0.p0.i64(ptr %tm, ptr %from, i64 36, i1 false)
  %r = call i64 @mktime(ptr %tm)
  call void @llvm.memcpy.p0.p0.i64(ptr %from, ptr %tm, i64 36, i1 false)
  ret i64 %r
}
define i64 @crt.make_universal_time(ptr %from) {
  %tm = alloca [56 x i8], align 8
  call void @llvm.memset.p0.i64(ptr %tm, i8 0, i64 56, i1 false)
  call void @llvm.memcpy.p0.p0.i64(ptr %tm, ptr %from, i64 36, i1 false)
  %r = call i64 @timegm(ptr %tm)
  call void @llvm.memcpy.p0.p0.i64(ptr %from, ptr %tm, i64 36, i1 false)
  ret i64 %r
}
define i64 @crt.format_time(ptr %to, i64 %room, ptr %format, ptr %from) {
  ; A copy that has the zone.
  %zoned = alloca [56 x i8], align 8
  %tm = alloca [56 x i8], align 8
  call void @llvm.memset.p0.i64(ptr %zoned, i8 0, i64 56, i1 false)
  call void @llvm.memcpy.p0.p0.i64(ptr %zoned, ptr %from, i64 36, i1 false)
  %t = call i64 @mktime(ptr %zoned)
  call void @llvm.memcpy.p0.p0.i64(ptr %tm, ptr %zoned, i64 56, i1 false)
  call void @llvm.memcpy.p0.p0.i64(ptr %tm, ptr %from, i64 36, i1 false)
  %r = call i64 @strftime(ptr %to, i64 %room, ptr %format, ptr %tm)
  ret i64 %r
}

; ---- Assertions -------------------------------------------------------------

@crt.asserted = private constant [30 x i8] c"Assertion failed: %s, %s:%d\0A\00\00"

define void @crt.assert(ptr %what, ptr %file, i32 %line) {
  %p = call i32 (i32, ptr, ...) @dprintf(i32 2, ptr @crt.asserted, ptr %what, ptr %file, i32 %line)
  call void @abort()
  unreachable
}
