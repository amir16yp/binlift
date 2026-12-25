; run(context: rcx, target: rdx): load the context into the CPU, jump to the
; target, which jumps to `back`, and save the context again.
;
; context: 16 registers, RFLAGS at 128, an FXSAVE image at 256, the YMM
; registers at 768.
bits 64

trampoline:
    push rbx
    push rbp
    push rsi
    push rdi
    push r12
    push r13
    push r14
    push r15
    sub rsp, 168
%assign i 0
%rep 10
%assign j 6+i
    movdqu [rsp+16*i], xmm %+ j
%assign i i+1
%endrep
    mov [rel native_rsp], rsp
    mov [rel context], rcx
    mov [rel target], rdx
    fxrstor64 [rcx+256]
%assign i 0
%rep 16
    vmovdqu ymm %+ i, [rcx+768+32*i]
%assign i i+1
%endrep
    lea rsp, [rcx+128]
    popfq
    mov rax, [rcx]
    mov rdx, [rcx+16]
    mov rbx, [rcx+24]
    mov rsp, [rcx+32]
    mov rbp, [rcx+40]
    mov rsi, [rcx+48]
    mov rdi, [rcx+56]
%assign i 8
%rep 8
    mov r %+ i, [rcx+8*i]
%assign i i+1
%endrep
    mov rcx, [rcx+8]
    jmp [rel target]

back:
    mov [rel saved_rax], rax
    mov rax, [rel context]
    mov [rax+8], rcx
    mov [rax+16], rdx
    mov [rax+24], rbx
    mov [rax+32], rsp
    mov [rax+40], rbp
    mov [rax+48], rsi
    mov [rax+56], rdi
%assign i 8
%rep 8
    mov [rax+8*i], r %+ i
%assign i i+1
%endrep
    lea rsp, [rax+136]
    pushfq
    mov rcx, [rel saved_rax]
    mov [rax], rcx
    cld
    fxsave64 [rax+256]
%assign i 0
%rep 16
    vmovdqu [rax+768+32*i], ymm %+ i
%assign i i+1
%endrep
    vzeroupper
    fninit
    mov rsp, [rel native_rsp]
%assign i 0
%rep 10
%assign j 6+i
    movdqu xmm %+ j, [rsp+16*i]
%assign i i+1
%endrep
    add rsp, 168
    pop r15
    pop r14
    pop r13
    pop r12
    pop rdi
    pop rsi
    pop rbp
    pop rbx
    ret

align 8
native_rsp: dq 0
context: dq 0
target: dq 0
saved_rax: dq 0
