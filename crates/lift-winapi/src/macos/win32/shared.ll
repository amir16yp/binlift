; Conversions of text and paths, for programs of 32 bits: the functions of
; core.ll, with what they need declared.
declare ptr @malloc(i64)
declare void @free(ptr)
declare ptr @strdup(ptr)
declare i64 @strlen(ptr)
declare i32 @strcasecmp(ptr, ptr)
declare void @bl.error(i32)
declare void @llvm.memcpy.p0.p0.i64(ptr, ptr, i64, i1)

