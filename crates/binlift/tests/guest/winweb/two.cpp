// A DLL that another needs: it is to be started first.
extern "C" {
static int started;
int __stdcall start(void *, unsigned reason, void *) {
    if (reason == 1) started = 40;
    return 1;
}
__declspec(dllexport) int two() { return ++started; }
}
