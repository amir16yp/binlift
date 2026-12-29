// A DLL that the program loads itself. Loaded again, it is as at first.
extern "C" {
static int calls = 7;
int __stdcall start(void *, unsigned, void *) { return 1; }
__declspec(dllexport) int three() { return ++calls; }
}
