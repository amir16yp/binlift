; 64-bit only.
add rax, 1
add r8b, sil
adc r9w, [rax+r12*4]
sub rbx, [r13]
xor [rsp+8], r15
and dword [rbp-4], 7
cmp qword [r12], 0x1000
mov rax, 0x123456789abcdef0
mov r11d, 5
mov spl, 1
mov rax, [rel $+0x100]
mov dword [rel $+0x40], 0x1234
lea rdi, [rel $]
mov rax, [0x1000]
mov rax, [abs qword 0x123456789a]
movsxd rax, ecx
movsx r10, byte [rsi]
movzx r15d, word [rdi+rsi]
xchg r8, rax
xchg r8d, eax
push r12
pop rbp
push qword [r9]
pushfq
popfq
cqo
cdqe
movsq
rep stosq
jrcxz $
jmp rax
call [rel $+0x1000]
jmp qword [r11+rax*8]
ret
iretq
retfq
syscall
sysret
swapgs
bswap r14
cmpxchg16b [rdi]
shl r10, 40
imul r8, r9, -3
mul qword [r8]
idiv r15
bt r9, 33
bsr rax, r8
cmovg r10, rdx
setne r8b
movq rax, xmm9
movq xmm10, r11
movd xmm8, r9d
movdqa xmm15, [r14]
addps xmm8, xmm9
cvtsi2sd xmm1, rax
cvttss2si r9, xmm12
pextrw r10d, xmm13, 3
movmskps r8d, xmm8
movnti [rax], r8
fxsave [r8]
fld qword [rsp+rax]
lgdt [rax]
mov cr8, rax
mov rax, cr0
pause
xchg eax, eax
