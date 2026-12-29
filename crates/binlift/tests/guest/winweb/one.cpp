// The DLL that the program imports from. It counts the threads it is told of.
extern "C" {
__declspec(dllimport) int two();
static int first, threads;
int __stdcall start(void *, unsigned reason, void *) {
    if (reason == 1) first = two();
    if (reason == 2) threads++;
    return 1;
}
__declspec(dllexport) int one() { return first; }
__declspec(dllexport) int one_threads() { return threads; }
}
