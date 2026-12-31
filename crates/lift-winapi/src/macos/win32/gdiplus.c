// GDI+ for 32-bit programs: all of `gdiplus.m`, but for the memory that a
// program frees itself, which has to be its own.
//
//= void GdiplusShutdown(i64) = gp_nothing
//= ptr GdipAlloc(i64) = crt_malloc
//= void GdipFree(ptr) = crt_free
