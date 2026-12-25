; Instructions that assemble in every mode. One per line.
add al, 5
add ax, 0x1234
add eax, 0x12345678
add bl, cl
adc dx, si
sbb esi, edi
and byte [bx+si], 3
or word [di+4], 0x1234
sub dword [bp+0x100], -1
xor [0x1234], al
cmp al, [ss:bx]
cmp cx, [es:bp+si-2]
add word [bx], 1
test al, 1
test bx, cx
test dword [si], 0x10
not byte [bx]
neg eax
mul bl
imul cx
imul eax, ebx
imul ax, [bx], 100
imul edx, ecx, 0x12345
div byte [bx]
idiv ecx
inc ax
dec ebx
inc byte [di]
rol al, 1
ror bx, cl
rcl ecx, 7
rcr byte [bx], 3
shl dx, 1
shr eax, cl
sar dword [si], 31
shld eax, ebx, 3
shrd [bx], cx, cl
mov al, 1
mov bx, 0x1234
mov ecx, 0x12345678
mov [bx], al
mov ax, [si]
mov al, [0x1000]
mov [0x2000], ax
mov byte [bx], 7
mov dword [di], 0x1234
mov ax, ds
mov es, bx
mov fs, [bx]
movzx ax, bl
movzx ecx, word [bx]
movsx edx, al
xchg ax, bx
xchg [bx], cx
lea ax, [bx+di+4]
lea ecx, [eax+ebx*8+16]
nop
pause
push ax
pop bx
push word [bx]
pop word [si]
push 5
push word 0x1234
push fs
pop gs
pushf
popf
sahf
lahf
cbw
cwd
cwde
cdq
xlatb
movsb
movsw
movsd
rep movsb
rep stosw
repe cmpsb
repne scasb
lodsd
insb
rep outsw
in al, 0x60
in ax, dx
out 0x20, al
out dx, eax
ret
ret 4
retf
retf 8
int 0x21
int3
int1
iret
hlt
wait
cmc
clc
stc
cli
sti
cld
std
enter 16, 0
leave
loop $
loope $+2
loopne $-4
jmp short $
jmp near $+0x100
call $+0x200
je short $
jg near $+0x80
jmp ax
call word [bx]
jmp far [bx]
call far [si]
lds si, [bx]
les di, [bx]
lss sp, [bx]
lfs ax, [bx]
lgs ax, [bx]
sldt ax
str bx
lldt cx
ltr dx
verr ax
verw [bx]
sgdt [bx]
sidt [bx]
lgdt [bx]
lidt [bx]
smsw ax
lmsw bx
invlpg [bx]
lar ax, bx
lsl cx, dx
clts
mov cr0, eax
mov eax, cr3
mov dr7, eax
mov eax, dr0
sete al
setg byte [bx]
cmovb ax, bx
cmovle eax, [si]
bt ax, bx
bts dword [bx], 3
btr cx, 1
btc [bx], eax
bsf ax, bx
bsr eax, [bx]
bswap eax
xadd [bx], al
cmpxchg [bx], cx
cmpxchg8b [bx]
lock add [bx], ax
lock xchg [bx], al
cpuid
invd
wbinvd
rdtsc
rdmsr
wrmsr
rdpmc
ud2
rsm
fxsave [bx]
fxrstor [bx]
ldmxcsr [bx]
stmxcsr [bx]
emms
prefetchnta [bx]
prefetcht0 [bx]
lfence
mfence
sfence
clflush [bx]
movnti [bx], eax
monitor
mwait
vmcall
vmxoff
; x87
fadd dword [bx]
fmul qword [bx]
fcom dword [bx]
fsubr qword [si]
fdiv dword [di]
fld dword [bx]
fld qword [bx]
fld tword [bx]
fst dword [bx]
fstp qword [bx]
fstp tword [bx]
fild word [bx]
fild dword [bx]
fild qword [bx]
fist word [bx]
fistp dword [bx]
fistp qword [bx]
fisttp word [bx]
fisttp dword [bx]
fisttp qword [bx]
fiadd word [bx]
fimul dword [bx]
fbld [bx]
fbstp [bx]
fldenv [bx]
fnstenv [bx]
fnsave [bx]
frstor [bx]
fldcw [bx]
fnstcw [bx]
fnstsw [bx]
fnstsw ax
fadd st0, st3
fadd st3, st0
faddp st1, st0
fsub st0, st2
fsub st2, st0
fsubr st2, st0
fsubp st1, st0
fsubrp st4, st0
fdiv st2, st0
fdivp st1, st0
fcom st2
fcomp st2
fcompp
fucom st1
fucomp st1
fucompp
fcomi st0, st1
fucomip st0, st2
fcmovb st0, st1
fcmovnbe st0, st3
fld st2
fxch st1
fst st3
fstp st3
ffree st2
ffreep st2
fnop
fchs
fabs
ftst
fxam
fld1
fldl2t
fldl2e
fldpi
fldlg2
fldln2
fldz
f2xm1
fyl2x
fptan
fpatan
fxtract
fprem1
fdecstp
fincstp
fprem
fyl2xp1
fsqrt
fsincos
frndint
fscale
fsin
fcos
fninit
fnclex
; MMX and SSE
movd mm0, eax
movd ebx, mm1
movq mm2, [bx]
movq [bx], mm3
movd xmm0, [bx]
movd [bx], xmm1
movq xmm2, xmm3
movq xmm2, [bx]
movq [bx], xmm4
movdqa xmm0, [bx]
movdqu [bx], xmm7
movaps xmm1, xmm2
movups [bx], xmm1
movapd xmm1, [bx]
movupd xmm1, xmm2
movss xmm0, [bx]
movsd xmm0, [bx]
movss [bx], xmm1
movsd xmm1, xmm2
movlps xmm0, [bx]
movhps [bx], xmm0
movlpd xmm0, [bx]
movhpd xmm0, [bx]
movhlps xmm1, xmm2
movlhps xmm1, xmm2
movddup xmm1, [bx]
movsldup xmm1, xmm2
movshdup xmm1, [bx]
lddqu xmm1, [bx]
movntps [bx], xmm1
movntq [bx], mm1
movntdq [bx], xmm1
movmskps eax, xmm1
movmskpd eax, xmm1
pmovmskb eax, mm1
pmovmskb eax, xmm1
paddb mm0, mm1
paddw xmm0, xmm1
paddd xmm0, [bx]
paddq mm0, [bx]
psubusb xmm2, xmm3
pmullw mm1, mm2
pmulhuw xmm1, xmm2
pmuludq xmm1, xmm2
pmaddwd mm1, [bx]
psadbw xmm0, xmm1
pand mm0, mm1
pandn xmm0, xmm1
por xmm0, [bx]
pxor mm7, mm7
pcmpeqb xmm0, xmm1
pcmpgtd mm0, mm1
psllw mm0, 3
psrad xmm1, 5
psrlq xmm1, xmm2
psllq mm1, [bx]
pslldq xmm1, 4
psrldq xmm1, 5
punpcklbw mm0, mm1
punpckhwd xmm0, xmm1
punpckldq xmm0, [bx]
punpcklqdq xmm0, xmm1
punpckhqdq xmm0, xmm1
packsswb xmm0, xmm1
packuswb mm0, mm1
packssdw xmm0, [bx]
pshufw mm0, mm1, 0x1b
pshufd xmm0, xmm1, 0x1b
pshuflw xmm0, [bx], 2
pshufhw xmm0, xmm1, 3
pinsrw mm0, eax, 2
pinsrw xmm0, [bx], 7
pextrw eax, mm1, 1
pextrw ecx, xmm1, 6
maskmovq mm0, mm1
maskmovdqu xmm0, xmm1
addps xmm0, xmm1
addss xmm0, [bx]
addpd xmm0, [bx]
addsd xmm0, xmm1
mulps xmm0, xmm1
subsd xmm0, [bx]
divpd xmm0, xmm1
minss xmm0, xmm1
maxpd xmm0, xmm1
sqrtps xmm0, xmm1
sqrtsd xmm0, [bx]
rcpps xmm0, xmm1
rsqrtss xmm0, xmm1
andps xmm0, xmm1
andnpd xmm0, xmm1
orps xmm0, [bx]
xorpd xmm0, xmm1
addsubps xmm0, xmm1
addsubpd xmm0, xmm1
haddps xmm0, xmm1
hsubpd xmm0, [bx]
shufps xmm0, xmm1, 3
shufpd xmm0, [bx], 1
unpcklps xmm0, xmm1
unpckhpd xmm0, [bx]
comiss xmm0, xmm1
ucomisd xmm0, [bx]
cmpps xmm0, xmm1, 2
cmpss xmm0, [bx], 5
cmppd xmm0, xmm1, 0
cmpsd xmm0, xmm1, 7
cvtdq2ps xmm0, xmm1
cvtps2dq xmm0, [bx]
cvttps2dq xmm0, xmm1
cvtps2pd xmm0, xmm1
cvtpd2ps xmm0, [bx]
cvtdq2pd xmm0, xmm1
cvtpd2dq xmm0, xmm1
cvttpd2dq xmm0, [bx]
cvtss2sd xmm0, xmm1
cvtsd2ss xmm0, [bx]
cvtsi2ss xmm0, eax
cvtsi2sd xmm0, dword [bx]
cvtss2si eax, xmm0
cvttsd2si ecx, [bx]
cvtpi2ps xmm0, mm1
cvtps2pi mm0, xmm1
cvttpd2pi mm0, [bx]
cvtpi2pd xmm0, [bx]
movq2dq xmm0, mm1
movdq2q mm0, xmm1
