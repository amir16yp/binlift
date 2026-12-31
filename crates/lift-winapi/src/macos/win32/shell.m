// ole32, oleaut32 and the rest of shell32 for 32-bit programs.
//
// No classes of COM are registered. The two objects that are here, the task
// allocator and a stream on memory, have their methods among the replaced
// functions, and their tables of them in the program's memory.
#import <Cocoa/Cocoa.h>
#include <copyfile.h>
#include <removefile.h>
#include <spawn.h>
#include <sys/stat.h>
#include "guest.h"

typedef uint16_t utf16;
extern void bl_error(int) __asm("_bl.error");
extern void bl_fail(void) __asm("_bl.fail");
extern char *bl_path(const char *) __asm("_bl.path");
extern char *bl_windows_path(const char *) __asm("_bl.windows_path");

#define S_OK 0
#define E_NOTIMPL ((int)0x80004001)
#define E_INVALIDARG ((int)0x80070057)
#define E_OUTOFMEMORY ((int)0x8007000e)

// ---- COM ----------------------------------------------------------------------

//= i32 OleInitialize(ptr) => 0
//= i32 SHChangeNotify(i32, i32, ptr, ptr) => 0

extern int bl_ddraw_instance(const void *, const void *, uint32_t *);
extern int bl_dsound_instance(uint32_t, uint32_t *);
extern int bl_quartz_instance(uint32_t, const void *, uint32_t *);
extern int bl_games_instance(uint32_t *);

//= i32 CoCreateInstance(ptr, ptr, i32, ptr, ptr)
int x_CoCreateInstance(const void *class, void *outer, uint32_t context, const void *interface, uint32_t *to) {
    if (to) *to = 0;
    // DirectDraw, DirectDraw7 and the clipper.
    uint32_t first = *(const uint32_t *)class;
    if (to && (first == 0xd7b70ee0 || first == 0x3c305196 || first == 0x593817a0)) return bl_ddraw_instance(class, interface, to);
    // DirectShow's graph of filters.
    if (to && (first == 0xe436ebb3 || first == 0xe436ebb8)) return bl_quartz_instance(first, interface, to);
    // The Games Explorer, which the games of Windows 7 ask whether they may run.
    if (to && first == 0x9a5ea990) return bl_games_instance(to);
    // DirectSound's, and otherwise the class is not registered.
    return to ? bl_dsound_instance(first, to) : (int)0x80040154;
}
