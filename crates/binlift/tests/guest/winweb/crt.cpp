// Calls msvcrt.dll's functions and writes what they gave into report.txt. What
// is expected of each is in the test.
typedef unsigned U;
typedef unsigned short W;
typedef unsigned long long Q;
#define CC __cdecl
#define API extern "C" __declspec(dllimport)
struct FILE;
typedef __builtin_va_list va_list;
struct Tm { int sec, min, hour, mday, mon, year, wday, yday, isdst; };
API int CC sprintf(char *, const char *, ...);
API int CC _snprintf(char *, U, const char *, ...);
API int CC vsprintf(char *, const char *, va_list);
API int CC swprintf(wchar_t *, const wchar_t *, ...);
API int CC sscanf(const char *, const char *, ...);
API int CC fscanf(FILE *, const char *, ...);
API int CC fprintf(FILE *, const char *, ...);
API int CC printf(const char *, ...);
API FILE *CC fopen(const char *, const char *);
API int CC fclose(FILE *);
API U CC fread(void *, U, U, FILE *);
API U CC fwrite(const void *, U, U, FILE *);
API char *CC fgets(char *, int, FILE *);
API int CC fgetc(FILE *);
API int CC ungetc(int, FILE *);
API int CC fseek(FILE *, long, int);
API long CC ftell(FILE *);
API int CC feof(FILE *);
API int CC remove(const char *);
API int CC _open(const char *, int, ...);
API int CC _read(int, void *, U);
API int CC _close(int);
API int *CC _errno();
API void *CC malloc(U);
API void *CC realloc(void *, U);
API void CC free(void *);
API int CC strlen(const char *);
API int CC strcmp(const char *, const char *);
API int CC _stricmp(const char *, const char *);
API char *CC strtok(char *, const char *);
API char *CC strrchr(const char *, int);
API char *CC _strupr(char *);
API int CC strcpy_s(char *, U, const char *);
API int CC wcslen(const wchar_t *);
API long CC strtol(const char *, char **, int);
API double CC atof(const char *);
API Q CC _atoi64(const char *);
API double CC pow(double, double);
API double CC sqrt(double);
API double CC frexp(double, int *);
API float CC sinf(float);
API void CC qsort(void *, U, U, int(CC *)(const void *, const void *));
API void *CC bsearch(const void *, const void *, U, U, int(CC *)(const void *, const void *));
API void CC srand(U);
API int CC rand();
API int CC atexit(void(CC *)());
API void CC exit(int);
API int CC _setjmp3(void *, int, ...) __attribute__((returns_twice));
API __declspec(noreturn) void CC longjmp(void *, int);
API Tm *CC gmtime(const long *);
API long CC _mkgmtime(Tm *);
API U CC strftime(char *, U, const char *, const Tm *);
API int CC _putenv(const char *);
API char *CC getenv(const char *);

extern "C" int _fltused;
int _fltused;
extern "C" void *CC memset(void *p, int c, U n) {
    for (volatile char *q = (char *)p; n--;) *q++ = c;
    return p;
}

// Kept from the compiler, which would otherwise work the results out itself.
static double volatile_two() { static volatile double v = 2; return v; }
static double volatile_one() { static volatile double v = 1; return v; }

static char report[4000];
static int length;
static void say(const char *what, U value) {
    while (*what) report[length++] = *what++;
    report[length++] = ' ';
    for (int shift = 28; shift >= 0; shift -= 4) report[length++] = "0123456789abcdef"[value >> shift & 15];
    report[length++] = '\n';
}
static void same(const char *what, const char *got, const char *expected) { say(what, strcmp(got, expected) == 0); }

static int CC ascending(const void *a, const void *b) { return *(const int *)a - *(const int *)b; }

static void CC last() {
    FILE *f = fopen("report.txt", "wb");
    fwrite(report, 1, length, f);
    fclose(f);
}

static U jump[16];
static __declspec(noinline) void leave() { longjmp(jump, 7); }

static int through(char *to, const char *f, ...) {
    va_list a;
    __builtin_va_start(a, f);
    int n = vsprintf(to, f, a);
    __builtin_va_end(a);
    return n;
}

extern "C" void start() {
    atexit(last);
    char text[200];
    say("sprintf.length", sprintf(text, "%d|%05u|%-4x|%s|%.3f|%c|%I64d|%+d", -5, 42u, 255, "hi", 3.14159, 'z', 1234567890123LL, 7));
    same("sprintf", text, "-5|00042|ff  |hi|3.142|z|1234567890123|+7");
    through(text, "%g %g %e", 0.5, 1e20, 1234.5);
    same("vsprintf", text, "0.5 1e+020 1.234500e+003");
    say("snprintf.cut", _snprintf(text, 3, "%s", "abcdef"));
    wchar_t wide[64];
    say("swprintf", swprintf(wide, L"%s-%S-%d", L"ab", "cd", 12));
    say("wcslen", wcslen(wide));

    int number = 0, hex = 0;
    char word[16];
    float real = 0;
    say("sscanf.count", sscanf("  -42 0x1F word 2.5", "%d %i %s %f", &number, &hex, word, &real));
    say("sscanf.number", number);
    say("sscanf.hex", hex);
    same("sscanf.word", word, "word");
    say("sscanf.real", (U)(real * 10));
    say("sscanf.none", sscanf("", "%d", &number));

    // Text mode writes "\r\n" and reads "\n".
    FILE *f = fopen("t.txt", "w");
    fprintf(f, "one %d\ntwo\n", 1);
    fclose(f);
    f = fopen("t.txt", "rb");
    say("file.binary", fread(text, 1, sizeof text, f));
    say("file.end", feof(f) != 0);
    fseek(f, 0, 2);
    say("file.size", ftell(f));
    fclose(f);
    f = fopen("t.txt", "r");
    fgets(text, sizeof text, f);
    same("file.line", text, "one 1\n");
    int c = fgetc(f);
    ungetc(c, f);
    say("file.ungetc", fgetc(f) == 't');
    fseek(f, 0, 0);
    number = 0;
    say("fscanf", fscanf(f, "one %d %s", &number, word));
    same("fscanf.word", word, "two");
    fclose(f);
    int fd = _open("t.txt", 0x8000);
    say("open.read", _read(fd, text, 5));
    _close(fd);
    say("remove", remove("t.txt"));
    say("fopen.gone", fopen("t.txt", "r") == 0);
    say("errno", *_errno());

    char *p = (char *)malloc(8);
    strcpy_s(p, 8, "heap");
    p = (char *)realloc(p, 4000);
    same("realloc", p, "heap");
    same("strupr", _strupr(p), "HEAP");
    say("stricmp", _stricmp(p, "heap"));
    free(p);
    say("strcpy_s.small", strcpy_s(text, 3, "long"));
    char list[] = "a, b,,c";
    U parts = 0;
    for (char *t = strtok(list, ", "); t; t = strtok(0, ", ")) parts = parts << 8 | *t;
    say("strtok", parts);
    same("strrchr", strrchr("a/b/c", '/'), "/c");
    say("strtol", strtol("0x7fffffffff", 0, 16));
    say("atoi64", (U)(_atoi64("5000000000") >> 32));
    say("atof", (U)(atof(" 2.5e2xx") * 2));

    say("pow", (U)pow(volatile_two(), 10.0));
    say("sqrt", (U)(sqrt(1024.0 * volatile_one()) * 10));
    int exponent;
    frexp(8.0, &exponent);
    say("frexp", exponent);
    say("sinf", (U)(sinf(1.5707964f) * 1000 + 0.5f));
    say("ftol", (U)(long long)(volatile_two() * 1e10 / 4));

    int numbers[] = {5, 2, 9, 1, 7};
    qsort(numbers, 5, sizeof(int), ascending);
    say("qsort", numbers[0] << 16 | numbers[1] << 12 | numbers[2] << 8 | numbers[3] << 4 | numbers[4]);
    int key = 7;
    say("bsearch", (int *)bsearch(&key, numbers, 5, sizeof(int), ascending) - numbers);
    srand(1);
    say("rand", rand());

    volatile int times = 0;
    int back = _setjmp3(jump, 0);
    times = times + 1;
    if (back == 0) leave();
    say("longjmp", back << 4 | times);

    long when = 1000000000;
    Tm tm = *gmtime(&when);
    strftime(text, sizeof text, "%Y-%m-%d %H:%M:%S %a %b %j", &tm);
    same("strftime", text, "2001-09-09 01:46:40 Sun Sep 252");
    say("mkgmtime", _mkgmtime(&tm));

    _putenv("GAME=pinball");
    same("getenv", getenv("game"), "pinball");
    printf("printed %d\n", 1);
    exit(0);
}
