#include <stdio.h>
void workload(void);
void emit(const char *name, unsigned value) { printf("%s %08x\n", name, value); }
int main(void) {
    workload();
    return 0;
}
