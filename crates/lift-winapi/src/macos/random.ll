; Random numbers.
;
;= i8 SystemFunction036(ptr, i32) = random.fill
;= i32 ProcessPrng(ptr, i64) = random.fill_64
;= i32 BCryptGenRandom(ptr, ptr, i32, i32) = random.bcrypt
;= i32 rand_s(ptr) = random.one

declare void @arc4random_buf(ptr, i64)

define i8 @random.fill(ptr %to, i32 %n) {
  %w = zext i32 %n to i64
  call void @arc4random_buf(ptr %to, i64 %w)
  ret i8 1
}
define i32 @random.fill_64(ptr %to, i64 %n) {
  call void @arc4random_buf(ptr %to, i64 %n)
  ret i32 1
}
define i32 @random.bcrypt(ptr %algorithm, ptr %to, i32 %n, i32 %flags) {
  %w = zext i32 %n to i64
  call void @arc4random_buf(ptr %to, i64 %w)
  ret i32 0
}
define i32 @random.one(ptr %to) {
  call void @arc4random_buf(ptr %to, i64 4)
  ret i32 0
}
