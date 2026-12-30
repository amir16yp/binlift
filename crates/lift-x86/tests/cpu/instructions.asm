; One instruction per line. RBX, RBP, RSI, RDI and RSP point into a scratch
; buffer, each 32-byte aligned; nothing else may be used as a base.
add al, bl
add ax, cx
add eax, edx
add rax, r8
add byte [rsi], al
add dword [rdi], edx
add rax, [rbx]
adc al, cl
adc eax, [rsi]
adc rax, r9
sub ah, dl
sub cx, [rbx]
sub rdx, r10
sbb eax, ebx
sbb rax, rdx
sbb byte [rdi], 3
cmp al, 5
cmp rax, rdx
and eax, ebx
and word [rsi], 0x1234
or rax, r11
xor edx, edx
xor ax, bx
test al, ah
test rax, -5
inc al
inc dword [rsi]
dec r15
dec word [rbx]
neg al
neg rax
neg dword [rdi]
not r12w
mul bl
mul cx
mul edx
mul r8
imul bl
imul cx
imul edx
imul r8
imul eax, ebx
imul rax, rdx
imul cx, dx, -7
imul r9, [rsi], 100000
div bl
div cx
div ecx
div r8
idiv bl
idiv cx
idiv ecx
idiv r8
rol al, 1
rol eax, cl
rol rax, 13
ror bx, 1
ror edx, cl
ror r9, cl
rcl al, 1
rcl al, cl
rcl ax, cl
rcl eax, cl
rcl rax, cl
rcr al, cl
rcr ax, 1
rcr ecx, cl
rcr rdx, cl
rcr rax, 7
shl al, 1
shl al, cl
shl ax, cl
shl eax, cl
shl rax, cl
shr al, 1
shr al, cl
shr eax, 3
shr rax, cl
sar al, cl
sar eax, 1
sar rax, cl
sar dword [rsi], cl
shld eax, ebx, 1
shld eax, ebx, cl
shld rax, rdx, 40
shld ax, bx, 5
shrd eax, ebx, 1
shrd rax, rdx, cl
shrd dword [rdi], ecx, 9
mov al, bh
mov ah, [rsi]
mov ax, 0x1234
mov eax, ebx
mov [rdi], rax
mov dword [rbx+4], 7
movzx eax, bl
movzx rcx, word [rsi]
movsx rax, bl
movsx cx, dh
movsxd rax, ebx
xchg al, ah
xchg rax, rdx
xchg [rsi], ecx
xchg eax, eax
lea rax, [rbx+rcx*4+7]
lea eax, [rbx+rcx*8-9]
cbw
cwde
cdqe
cwd
cdq
cqo
xlatb
cmc
clc
stc
cld
std
lahf
sahf
pushfq
push rax
push word 0x1234
push -1
pop rdx
pop word [rdi]
popfq
enter 32, 0
enter 16, 3
leave
call $+5
movsb
movsw
movsd
movsq
stosb
stosq
lodsb
lodsd
scasb
scasd
cmpsb
cmpsq
rep movsb
rep stosd
repe cmpsb
repne scasb
repe scasw
loop $
sete al
setne bl
seto cl
setno dl
setb al
setbe al
sets al
setp al
setl al
setle al
setg byte [rsi]
cmovb eax, ebx
cmovne rax, rdx
cmovl ax, bx
cmovge r8d, [rsi]
bt eax, ecx
bt rax, 63
bt dword [rbx], ecx
bts ax, cx
bts [rbx], rcx
btr eax, 7
btr word [rbx], cx
btc rax, rdx
bsf eax, ebx
bsf rax, rdx
bsr ax, bx
bsr rax, [rsi]
bswap eax
bswap r8
xadd al, bl
xadd [rsi], ecx
xadd rax, rax
cmpxchg bl, cl
cmpxchg eax, ecx
cmpxchg [rsi], edx
cmpxchg rbx, rdx
cmpxchg8b [rsi]
cmpxchg16b [rsi]
movnti [rsi], eax
; SSE
movd xmm0, eax
movd ebx, xmm1
movq xmm2, rax
movq rax, xmm3
movq xmm1, xmm2
movq [rsi], xmm4
movd mm0, eax
movq mm1, mm2
movdqa xmm0, [rsi]
movdqu [rdi+1], xmm7
movss xmm0, [rsi]
movss xmm1, xmm2
movsd xmm0, [rsi]
movsd xmm1, xmm2
movlps xmm0, [rsi]
movhps [rsi], xmm0
movhlps xmm1, xmm2
movlhps xmm1, xmm2
movddup xmm1, [rsi]
movsldup xmm1, xmm2
movshdup xmm1, xmm2
movmskps eax, xmm1
movmskpd eax, xmm1
pmovmskb eax, mm1
pmovmskb eax, xmm1
paddb mm0, mm1
paddb xmm0, xmm1
paddw xmm0, xmm1
paddd xmm0, [rsi]
paddq xmm0, xmm1
psubb xmm0, xmm1
psubw mm0, mm1
psubd xmm0, xmm1
psubq mm0, mm1
paddsb xmm2, xmm3
paddsw mm2, mm3
paddusb xmm2, xmm3
paddusw xmm2, xmm3
psubsb xmm2, xmm3
psubsw xmm2, xmm3
psubusb xmm2, xmm3
psubusw mm2, mm3
pmullw mm1, mm2
pmulhw xmm1, xmm2
pmulhuw xmm1, xmm2
pmuludq xmm1, xmm2
pmuludq mm1, mm2
pmaddwd mm1, [rsi]
psadbw xmm0, xmm1
pavgb xmm0, xmm1
pavgw mm0, mm1
pmaxub xmm0, xmm1
pminsw xmm0, xmm1
pand mm0, mm1
pandn xmm0, xmm1
por xmm0, [rsi]
pxor mm7, mm6
pcmpeqb xmm0, xmm1
pcmpeqw xmm0, xmm1
pcmpeqd mm0, mm1
pcmpgtb xmm0, xmm1
pcmpgtw mm0, mm1
pcmpgtd xmm0, xmm1
psllw mm0, 3
psllw xmm0, xmm1
pslld xmm0, 33
psllq mm1, [rsi]
psrlw xmm0, 15
psrld mm0, mm1
psrlq xmm1, xmm2
psraw xmm1, 20
psrad xmm1, 5
psrad mm1, mm2
pslldq xmm1, 4
psrldq xmm1, 5
punpcklbw mm0, mm1
punpckhbw mm0, mm1
punpcklwd xmm0, xmm1
punpckhwd xmm0, xmm1
punpckldq xmm0, [rsi]
punpckhdq mm0, mm1
punpcklqdq xmm0, xmm1
punpckhqdq xmm0, xmm1
packsswb xmm0, xmm1
packuswb mm0, mm1
packssdw xmm0, [rsi]
pshufw mm0, mm1, 0x1b
pshufd xmm0, xmm1, 0x4e
pshuflw xmm0, xmm1, 0x93
pshufhw xmm0, xmm1, 3
pinsrw mm0, eax, 2
pinsrw xmm0, [rsi], 7
pextrw eax, mm1, 1
pextrw ecx, xmm1, 6
maskmovq mm0, mm1
maskmovdqu xmm0, xmm1
andps xmm0, xmm1
andnpd xmm0, xmm1
orps xmm0, [rsi]
xorpd xmm0, xmm1
addps xmm0, xmm1
addss xmm0, [rsi]
addpd xmm0, [rsi]
addsd xmm0, xmm1
subps xmm0, xmm1
subsd xmm0, [rsi]
mulps xmm0, xmm1
mulsd xmm0, xmm1
divps xmm0, xmm1
divpd xmm0, xmm1
minss xmm0, xmm1
minps xmm0, xmm1
maxsd xmm0, xmm1
maxpd xmm0, xmm1
sqrtps xmm0, xmm1
sqrtss xmm0, xmm1
sqrtsd xmm0, [rsi]
addsubps xmm0, xmm1
addsubpd xmm0, xmm1
haddps xmm0, xmm1
haddpd xmm0, xmm1
hsubps xmm0, xmm1
hsubpd xmm0, [rsi]
shufps xmm0, xmm1, 0x1b
shufpd xmm0, xmm1, 1
unpcklps xmm0, xmm1
unpckhps xmm0, xmm1
unpcklpd xmm0, xmm1
unpckhpd xmm0, [rsi]
comiss xmm0, xmm1
comisd xmm0, xmm1
ucomiss xmm0, xmm1
ucomisd xmm0, [rsi]
cmpps xmm0, xmm1, 0
cmpps xmm0, xmm1, 2
cmpss xmm0, xmm1, 5
cmppd xmm0, xmm1, 3
cmpsd xmm0, xmm1, 7
cvtdq2ps xmm0, xmm1
cvtps2dq xmm0, xmm1
cvttps2dq xmm0, xmm1
cvtps2pd xmm0, xmm1
cvtpd2ps xmm0, xmm1
cvtdq2pd xmm0, xmm1
cvtpd2dq xmm0, xmm1
cvttpd2dq xmm0, xmm1
cvtss2sd xmm0, xmm1
cvtsd2ss xmm0, xmm1
cvtsi2ss xmm0, eax
cvtsi2ss xmm0, rax
cvtsi2sd xmm0, ebx
cvtsi2sd xmm0, qword [rsi]
cvtss2si eax, xmm0
cvtss2si rax, xmm0
cvtsd2si eax, xmm0
cvttss2si ecx, xmm1
cvttsd2si rcx, xmm1
cvtpi2ps xmm0, mm1
cvtps2pi mm0, xmm1
cvttps2pi mm0, xmm1
cvtpd2pi mm0, xmm1
cvttpd2pi mm0, xmm1
cvtpi2pd xmm0, mm1
movq2dq xmm0, mm1
movdq2q mm0, xmm1
emms
; x87
fadd dword [rsi]
fadd qword [rsi]
fadd st0, st3
fadd st3, st0
faddp st1, st0
fsub st0, st2
fsub st2, st0
fsubr st0, st2
fsubrp st4, st0
fsubp st1, st0
fsub qword [rsi]
fsubr dword [rsi]
fmul st0, st1
fmul qword [rsi]
fdiv st0, st1
fdiv st2, st0
fdivr st0, st1
fdivp st1, st0
fdiv dword [rsi]
fiadd word [rsi]
fisub dword [rsi]
fimul word [rsi]
fidivr dword [rsi]
fcom st2
fcomp qword [rsi]
fcompp
fucom st1
fucompp
ficom word [rsi]
fcomi st0, st1
fucomip st0, st2
ftst
fxam
fcmovb st0, st1
fcmove st0, st2
fcmovbe st0, st3
fcmovu st0, st1
fcmovnb st0, st1
fcmovnbe st0, st3
fld dword [rsi]
fld qword [rsi]
fld tword [rsi]
fst dword [rdi]
fst qword [rdi]
fstp dword [rdi]
fstp qword [rdi]
fstp tword [rdi]
fild word [rsi]
fild dword [rsi]
fild qword [rsi]
fist word [rdi]
fist dword [rdi]
fistp word [rdi]
fistp dword [rdi]
fistp qword [rdi]
fisttp word [rdi]
fisttp qword [rdi]
fbld [rsi]
fbstp [rdi]
fld st2
fxch st1
fst st3
fstp st3
ffree st2
fchs
fabs
fld1
fldl2t
fldl2e
fldpi
fldlg2
fldln2
fldz
fsqrt
frndint
fscale
fxtract
fprem
fprem1
f2xm1
fyl2x
fyl2xp1
fptan
fpatan
fsin
fcos
fsincos
fdecstp
fincstp
fnclex
fninit
fnstsw ax
fnstsw [rdi]
fnstcw [rdi]
fnstenv [rdi]
fnsave [rdi]
fxsave [rdi]
; Bit manipulation and other additions
popcnt eax, ebx
popcnt rax, [rsi]
popcnt cx, dx
tzcnt eax, ebx
tzcnt rax, rdx
tzcnt cx, dx
lzcnt eax, ebx
lzcnt rax, [rsi]
lzcnt cx, dx
movbe eax, [rsi]
movbe rcx, [rsi]
movbe cx, [rsi]
movbe [rdi], edx
crc32 eax, bl
crc32 eax, cx
crc32 eax, edx
crc32 rax, rdx
crc32 rax, byte [rsi]
adcx eax, ebx
adcx rax, [rsi]
adox eax, ecx
adox rax, rdx
andn eax, ebx, ecx
andn rax, rbx, [rsi]
blsr eax, ebx
blsr rax, rdx
blsmsk eax, ebx
blsmsk r9, [rsi]
blsi eax, ebx
blsi rax, rdx
bextr eax, ebx, ecx
bextr rax, rdx, r8
bzhi eax, ebx, ecx
bzhi rax, [rsi], rcx
pdep eax, ebx, ecx
pdep rax, rbx, [rsi]
pext eax, ebx, ecx
pext rax, rbx, rdx
mulx eax, ebx, ecx
mulx rax, rbx, [rsi]
mulx rax, rax, rcx
rorx eax, ebx, 7
rorx rax, rbx, 0
rorx rax, [rsi], 61
sarx eax, ebx, ecx
sarx rax, rbx, rcx
shlx eax, ebx, ecx
shlx rax, [rsi], rcx
shrx eax, ebx, ecx
shrx r10, r11, r12
; SSSE3 and SSE4
pshufb mm0, mm1
pshufb xmm0, xmm1
vpshufb xmm0, xmm1, xmm2
vpshufb ymm8, ymm1, ymm2
phaddw mm0, mm1
phaddw xmm0, xmm1
vphaddw xmm0, xmm1, xmm2
vphaddw ymm8, ymm1, ymm2
phaddd mm0, mm1
phaddd xmm0, xmm1
vphaddd xmm0, xmm1, xmm2
vphaddd ymm8, ymm1, ymm2
phaddsw mm0, mm1
phaddsw xmm0, xmm1
vphaddsw xmm0, xmm1, xmm2
vphaddsw ymm8, ymm1, ymm2
pmaddubsw mm0, mm1
pmaddubsw xmm0, xmm1
vpmaddubsw xmm0, xmm1, xmm2
vpmaddubsw ymm8, ymm1, ymm2
phsubw mm0, mm1
phsubw xmm0, xmm1
vphsubw xmm0, xmm1, xmm2
vphsubw ymm8, ymm1, ymm2
phsubd mm0, mm1
phsubd xmm0, xmm1
vphsubd xmm0, xmm1, xmm2
vphsubd ymm8, ymm1, ymm2
phsubsw mm0, mm1
phsubsw xmm0, xmm1
vphsubsw xmm0, xmm1, xmm2
vphsubsw ymm8, ymm1, ymm2
psignb mm0, mm1
psignb xmm0, xmm1
vpsignb xmm0, xmm1, xmm2
vpsignb ymm8, ymm1, ymm2
psignw mm0, mm1
psignw xmm0, xmm1
vpsignw xmm0, xmm1, xmm2
vpsignw ymm8, ymm1, ymm2
psignd mm0, mm1
psignd xmm0, xmm1
vpsignd xmm0, xmm1, xmm2
vpsignd ymm8, ymm1, ymm2
pmulhrsw mm0, mm1
pmulhrsw xmm0, xmm1
vpmulhrsw xmm0, xmm1, xmm2
vpmulhrsw ymm8, ymm1, ymm2
pabsb mm0, mm1
pabsb xmm0, xmm1
vpabsb xmm0, xmm1
vpabsb ymm8, ymm1
pabsw mm0, mm1
pabsw xmm0, xmm1
vpabsw xmm0, xmm1
vpabsw ymm8, ymm1
pabsd mm0, mm1
pabsd xmm0, xmm1
vpabsd xmm0, xmm1
vpabsd ymm8, ymm1
pmuldq xmm0, xmm1
vpmuldq xmm0, xmm9, [rsi]
vpmuldq ymm0, ymm1, ymm2
pcmpeqq xmm0, xmm1
vpcmpeqq xmm0, xmm9, [rsi]
vpcmpeqq ymm0, ymm1, ymm2
pcmpgtq xmm0, xmm1
vpcmpgtq xmm0, xmm9, [rsi]
vpcmpgtq ymm0, ymm1, ymm2
packusdw xmm0, xmm1
vpackusdw xmm0, xmm9, [rsi]
vpackusdw ymm0, ymm1, ymm2
pminsb xmm0, xmm1
vpminsb xmm0, xmm9, [rsi]
vpminsb ymm0, ymm1, ymm2
pminsd xmm0, xmm1
vpminsd xmm0, xmm9, [rsi]
vpminsd ymm0, ymm1, ymm2
pminuw xmm0, xmm1
vpminuw xmm0, xmm9, [rsi]
vpminuw ymm0, ymm1, ymm2
pminud xmm0, xmm1
vpminud xmm0, xmm9, [rsi]
vpminud ymm0, ymm1, ymm2
pmaxsb xmm0, xmm1
vpmaxsb xmm0, xmm9, [rsi]
vpmaxsb ymm0, ymm1, ymm2
pmaxsd xmm0, xmm1
vpmaxsd xmm0, xmm9, [rsi]
vpmaxsd ymm0, ymm1, ymm2
pmaxuw xmm0, xmm1
vpmaxuw xmm0, xmm9, [rsi]
vpmaxuw ymm0, ymm1, ymm2
pmaxud xmm0, xmm1
vpmaxud xmm0, xmm9, [rsi]
vpmaxud ymm0, ymm1, ymm2
pmulld xmm0, xmm1
vpmulld xmm0, xmm9, [rsi]
vpmulld ymm0, ymm1, ymm2
pmovsxbw xmm0, xmm1
vpmovsxbw ymm0, xmm1
pmovsxbw xmm2, [rsi]
pmovzxbw xmm0, xmm1
vpmovzxbw ymm0, xmm1
pmovzxbw xmm2, [rsi]
pmovsxbd xmm0, xmm1
vpmovsxbd ymm0, xmm1
pmovsxbd xmm2, [rsi]
pmovzxbd xmm0, xmm1
vpmovzxbd ymm0, xmm1
pmovzxbd xmm2, [rsi]
pmovsxbq xmm0, xmm1
vpmovsxbq ymm0, xmm1
pmovsxbq xmm2, [rsi]
pmovzxbq xmm0, xmm1
vpmovzxbq ymm0, xmm1
pmovzxbq xmm2, [rsi]
pmovsxwd xmm0, xmm1
vpmovsxwd ymm0, xmm1
pmovsxwd xmm2, [rsi]
pmovzxwd xmm0, xmm1
vpmovzxwd ymm0, xmm1
pmovzxwd xmm2, [rsi]
pmovsxwq xmm0, xmm1
vpmovsxwq ymm0, xmm1
pmovsxwq xmm2, [rsi]
pmovzxwq xmm0, xmm1
vpmovzxwq ymm0, xmm1
pmovzxwq xmm2, [rsi]
pmovsxdq xmm0, xmm1
vpmovsxdq ymm0, xmm1
pmovsxdq xmm2, [rsi]
pmovzxdq xmm0, xmm1
vpmovzxdq ymm0, xmm1
pmovzxdq xmm2, [rsi]
palignr mm0, mm1, 3
palignr xmm0, xmm1, 0
palignr xmm0, xmm1, 5
palignr xmm0, xmm1, 16
palignr xmm0, xmm1, 27
vpalignr xmm0, xmm1, xmm2, 9
vpalignr ymm0, ymm1, ymm2, 13
pblendvb xmm1, xmm2
blendvps xmm1, xmm2
blendvpd xmm1, [rsi]
vpblendvb xmm0, xmm1, xmm2, xmm3
vpblendvb ymm0, ymm1, ymm2, ymm3
vblendvps ymm0, ymm1, [rsi], ymm3
vblendvpd xmm0, xmm1, xmm2, xmm9
ptest xmm0, xmm1
ptest xmm0, xmm0
vptest ymm0, ymm1
vtestps xmm0, xmm1
vtestps ymm0, ymm1
vtestpd ymm0, ymm1
movntdqa xmm0, [rsi]
vmovntdqa ymm0, [rsi]
phminposuw xmm0, xmm1
vphminposuw xmm0, xmm1
roundps xmm0, xmm1, 0
roundps xmm0, xmm1, 3
roundpd xmm0, xmm1, 1
roundss xmm0, xmm1, 2
roundsd xmm0, [rsi], 4
vroundps ymm0, ymm1, 1
vroundss xmm0, xmm1, xmm2, 0
vroundsd xmm0, xmm1, xmm2, 11
blendps xmm0, xmm1, 5
blendpd xmm0, xmm1, 2
pblendw xmm0, xmm1, 0x5a
vblendps ymm0, ymm1, ymm2, 0xa5
vblendpd ymm0, ymm1, ymm2, 9
vpblendw ymm0, ymm1, ymm2, 0xc3
vpblendd ymm0, ymm1, ymm2, 0x3c
vpblendd xmm0, xmm1, xmm2, 6
pextrb eax, xmm1, 13
pextrb [rdi], xmm1, 3
pextrw [rdi], xmm1, 5
pextrd eax, xmm1, 2
pextrq rax, xmm1, 1
extractps eax, xmm1, 3
vpextrb eax, xmm1, 7
pinsrb xmm0, eax, 9
pinsrb xmm0, [rsi], 15
pinsrd xmm0, ebx, 3
pinsrq xmm0, rbx, 1
vpinsrb xmm0, xmm1, eax, 2
vpinsrw xmm0, xmm1, eax, 6
vpinsrd xmm0, xmm1, [rsi], 1
vpinsrq xmm8, xmm1, rax, 0
insertps xmm0, xmm1, 0x9a
insertps xmm0, [rsi], 0x21
vinsertps xmm0, xmm1, xmm2, 0x54
dpps xmm0, xmm1, 0xf1
dpps xmm0, xmm1, 0x75
dppd xmm0, xmm1, 0x31
vdpps ymm0, ymm1, ymm2, 0xff
mpsadbw xmm0, xmm1, 0
mpsadbw xmm0, xmm1, 6
vmpsadbw ymm0, ymm1, ymm2, 0x2d
pcmpestrm xmm0, xmm1, 0
pcmpestrm xmm2, xmm1, 0x44
pcmpestri xmm0, xmm1, 0x0c
pcmpestri xmm2, xmm1, 0x19
pcmpistri xmm0, xmm1, 0x00
pcmpistri xmm2, xmm1, 0x34
pcmpistri xmm2, [rsi], 0x4a
pcmpistrm xmm2, xmm1, 0x66
pcmpistrm xmm2, xmm1, 0x09
vpcmpistri xmm2, xmm1, 0x08
vpcmpistrm xmm2, xmm1, 0x50
aesenc xmm0, xmm1
aesenclast xmm0, [rsi]
aesdec xmm0, xmm1
aesdeclast xmm0, xmm1
aesimc xmm0, xmm1
aeskeygenassist xmm0, xmm1, 0x1b
vaesenc xmm0, xmm1, xmm2
pclmulqdq xmm0, xmm1, 0
pclmulqdq xmm0, xmm1, 0x11
vpclmulqdq xmm0, xmm1, xmm2, 0x10
; VEX forms of older instructions
vmovd xmm0, eax
vmovq xmm1, rax
vmovq rax, xmm1
vmovd ebx, xmm1
vmovq xmm1, xmm2
vmovdqa ymm0, [rsi]
vmovdqu [rdi+1], ymm7
vmovups xmm0, xmm9
vmovaps ymm8, ymm1
vmovss xmm0, [rsi]
vmovss xmm0, xmm1, xmm2
vmovsd [rdi], xmm1
vmovsd xmm0, xmm1, xmm2
vmovlps xmm0, xmm1, [rsi]
vmovhps [rdi], xmm1
vmovhlps xmm0, xmm1, xmm2
vmovlhps xmm0, xmm1, xmm2
vmovddup xmm0, [rsi]
vmovddup ymm0, ymm1
vmovsldup ymm0, ymm1
vmovshdup xmm0, xmm1
vmovmskps eax, ymm1
vmovmskpd eax, ymm9
vpmovmskb eax, ymm1
vpmovmskb eax, xmm1
vpaddb xmm0, xmm1, xmm2
vpaddq ymm0, ymm1, [rsi]
vpsubusw ymm0, ymm1, ymm2
vpmullw ymm0, ymm1, ymm2
vpmaddwd ymm0, ymm1, ymm2
vpsadbw ymm0, ymm1, ymm2
vpandn ymm0, ymm1, ymm2
vpcmpgtw ymm0, ymm1, ymm2
vpsllw ymm0, ymm1, 3
vpslld xmm0, xmm1, xmm2
vpsrad ymm0, ymm1, xmm2
vpsrlq ymm9, ymm1, 17
vpslldq ymm0, ymm1, 7
vpsrldq ymm0, ymm1, 3
vpunpcklbw ymm0, ymm1, ymm2
vpunpckhqdq ymm0, ymm1, ymm2
vpacksswb ymm0, ymm1, ymm2
vpshufd ymm0, ymm1, 0x1b
vpshuflw ymm0, ymm1, 0x93
vpshufhw ymm0, ymm1, 3
vshufps ymm0, ymm1, ymm2, 0x1b
vshufpd ymm0, ymm1, ymm2, 6
vunpcklps ymm0, ymm1, ymm2
vunpckhpd ymm0, ymm1, [rsi]
vandps ymm0, ymm1, ymm2
vxorpd ymm0, ymm1, ymm2
vaddps ymm0, ymm1, ymm2
vaddss xmm0, xmm1, xmm2
vsubpd ymm0, ymm1, [rsi]
vmulsd xmm0, xmm1, [rsi]
vdivps ymm0, ymm1, ymm2
vminss xmm0, xmm1, xmm2
vmaxpd ymm0, ymm1, ymm2
vsqrtps ymm0, ymm1
vsqrtsd xmm0, xmm1, xmm2
vaddsubps ymm0, ymm1, ymm2
vhaddps ymm0, ymm1, ymm2
vhsubpd ymm0, ymm1, ymm2
vcomiss xmm0, xmm1
vucomisd xmm0, [rsi]
vcmpps ymm0, ymm1, ymm2, 1
vcmpps ymm0, ymm1, ymm2, 8
vcmpps ymm0, ymm1, ymm2, 9
vcmppd ymm0, ymm1, ymm2, 0x0c
vcmppd ymm0, ymm1, ymm2, 0x1a
vcmpss xmm0, xmm1, xmm2, 0x0f
vcmpsd xmm0, xmm1, xmm2, 0x1d
vcvtdq2ps ymm0, ymm1
vcvtps2dq ymm0, ymm1
vcvtps2pd ymm0, xmm1
vcvtpd2ps xmm0, ymm1
vcvtdq2pd ymm0, xmm1
vcvtpd2dq xmm0, ymm1
vcvttpd2dq xmm0, xmm1
vcvtss2sd xmm0, xmm1, xmm2
vcvtsd2ss xmm0, xmm1, [rsi]
vcvtsi2ss xmm0, xmm1, eax
vcvtsi2sd xmm0, xmm1, rax
vcvtss2si eax, xmm1
vcvttsd2si rax, xmm1
vmaskmovdqu xmm0, xmm1
vzeroupper
vzeroall
; AVX and AVX2
vbroadcastss xmm0, [rsi]
vbroadcastss ymm0, [rsi]
vbroadcastss ymm0, xmm1
vbroadcastsd ymm0, [rsi]
vbroadcastsd ymm0, xmm1
vbroadcastf128 ymm0, [rsi]
vbroadcasti128 ymm0, [rsi]
vpbroadcastb ymm0, xmm1
vpbroadcastb xmm0, [rsi]
vpbroadcastw ymm0, [rsi]
vpbroadcastd xmm0, xmm1
vpbroadcastq ymm0, xmm1
vpermilps ymm0, ymm1, ymm2
vpermilps xmm0, xmm1, 0x1b
vpermilpd ymm0, ymm1, ymm2
vpermilpd ymm0, ymm1, 6
vpermps ymm0, ymm1, ymm2
vpermd ymm0, ymm1, [rsi]
vpermq ymm0, ymm1, 0x4e
vpermpd ymm0, ymm1, 0x1b
vperm2f128 ymm0, ymm1, ymm2, 0x21
vperm2f128 ymm0, ymm1, ymm2, 0x83
vperm2i128 ymm0, ymm1, ymm2, 0x13
vinsertf128 ymm0, ymm1, xmm2, 1
vinserti128 ymm0, ymm1, [rsi], 0
vextractf128 xmm0, ymm1, 1
vextracti128 [rdi], ymm1, 0
vmaskmovps ymm0, ymm1, [rsi]
vmaskmovpd xmm0, xmm1, [rsi]
vmaskmovps [rdi], ymm1, ymm2
vpmaskmovd ymm0, ymm1, [rsi]
vpmaskmovq [rdi], ymm1, ymm2
vpsrlvd ymm0, ymm1, ymm2
vpsrlvq ymm0, ymm1, ymm2
vpsravd ymm0, ymm1, ymm2
vpsllvd xmm0, xmm1, xmm2
vpsllvq ymm0, ymm1, ymm2
vpgatherdd xmm0, [rsi+xmm1*4], xmm2
vpgatherdd ymm0, [rsi+ymm1*8], ymm2
vpgatherdq ymm0, [rsi+xmm1*2], ymm2
vpgatherqd xmm0, [rsi+ymm1*4], xmm2
vpgatherqq ymm0, [rsi+ymm1], ymm2
vgatherdps ymm0, [rsi+ymm1*4], ymm2
vgatherdpd ymm0, [rsi+xmm1*8], ymm2
vgatherqps xmm0, [rsi+xmm1*4+8], xmm2
vgatherqpd ymm0, [rsi+ymm1*8], ymm2
; F16C
vcvtph2ps xmm0, xmm1
vcvtph2ps ymm0, [rsi]
vcvtps2ph xmm0, xmm1, 0
vcvtps2ph xmm0, ymm1, 3
vcvtps2ph [rdi], ymm1, 4
; FMA
vfmadd132ps ymm0, ymm1, ymm2
vfmadd132pd xmm0, xmm1, [rsi]
vfmadd132ss xmm0, xmm1, xmm2
vfmadd132sd xmm0, xmm1, xmm2
vfmadd213ps ymm0, ymm1, ymm2
vfmadd213pd xmm0, xmm1, [rsi]
vfmadd213ss xmm0, xmm1, xmm2
vfmadd213sd xmm0, xmm1, xmm2
vfmadd231ps ymm0, ymm1, ymm2
vfmadd231pd xmm0, xmm1, [rsi]
vfmadd231ss xmm0, xmm1, xmm2
vfmadd231sd xmm0, xmm1, xmm2
vfmsub132ps ymm0, ymm1, ymm2
vfmsub132pd xmm0, xmm1, [rsi]
vfmsub132ss xmm0, xmm1, xmm2
vfmsub132sd xmm0, xmm1, xmm2
vfmsub213ps ymm0, ymm1, ymm2
vfmsub213pd xmm0, xmm1, [rsi]
vfmsub213ss xmm0, xmm1, xmm2
vfmsub213sd xmm0, xmm1, xmm2
vfmsub231ps ymm0, ymm1, ymm2
vfmsub231pd xmm0, xmm1, [rsi]
vfmsub231ss xmm0, xmm1, xmm2
vfmsub231sd xmm0, xmm1, xmm2
vfnmadd132ps ymm0, ymm1, ymm2
vfnmadd132pd xmm0, xmm1, [rsi]
vfnmadd132ss xmm0, xmm1, xmm2
vfnmadd132sd xmm0, xmm1, xmm2
vfnmadd213ps ymm0, ymm1, ymm2
vfnmadd213pd xmm0, xmm1, [rsi]
vfnmadd213ss xmm0, xmm1, xmm2
vfnmadd213sd xmm0, xmm1, xmm2
vfnmadd231ps ymm0, ymm1, ymm2
vfnmadd231pd xmm0, xmm1, [rsi]
vfnmadd231ss xmm0, xmm1, xmm2
vfnmadd231sd xmm0, xmm1, xmm2
vfnmsub132ps ymm0, ymm1, ymm2
vfnmsub132pd xmm0, xmm1, [rsi]
vfnmsub132ss xmm0, xmm1, xmm2
vfnmsub132sd xmm0, xmm1, xmm2
vfnmsub213ps ymm0, ymm1, ymm2
vfnmsub213pd xmm0, xmm1, [rsi]
vfnmsub213ss xmm0, xmm1, xmm2
vfnmsub213sd xmm0, xmm1, xmm2
vfnmsub231ps ymm0, ymm1, ymm2
vfnmsub231pd xmm0, xmm1, [rsi]
vfnmsub231ss xmm0, xmm1, xmm2
vfnmsub231sd xmm0, xmm1, xmm2
vfmaddsub132ps ymm0, ymm1, ymm2
vfmaddsub132pd xmm0, xmm1, [rsi]
vfmaddsub213ps ymm0, ymm1, ymm2
vfmaddsub213pd xmm0, xmm1, [rsi]
vfmaddsub231ps ymm0, ymm1, ymm2
vfmaddsub231pd xmm0, xmm1, [rsi]
vfmsubadd132ps ymm0, ymm1, ymm2
vfmsubadd132pd xmm0, xmm1, [rsi]
vfmsubadd213ps ymm0, ymm1, ymm2
vfmsubadd213pd xmm0, xmm1, [rsi]
vfmsubadd231ps ymm0, ymm1, ymm2
vfmsubadd231pd xmm0, xmm1, [rsi]
; Edge forms, for the CPU comparison only
push rsp
pop rsp
push qword [rsp+8]
pop qword [rsp+8]
push sp
pop sp
push word [rbx]
pushfw
popfw
xchg rsp, rsp
lea rsp, [rsp+16]
mul ah
mul ch
imul dh
idiv ch
div dh
add ah, ch
adc dh, ah
sbb ch, ch
sbb eax, eax
adc eax, -1
sbb rax, -1
cmp rax, -0x80000000
shl ah, cl
shr ch, cl
sar dh, cl
rol ah, cl
ror ch, cl
rcl dh, cl
rcr ah, cl
shl byte [rsi], 9
shr word [rsi], 17
sar word [rsi], 31
rcl word [rsi], 17
rcr byte [rsi], 9
rol byte [rsi], 8
ror word [rsi], 16
rol byte [rsi], 0
shl eax, 32
shl rax, 64
shld [rsi], eax, cl
shrd [rsi], rax, 63
shld eax, eax, cl
inc ah
dec ch
neg dh
not ah
xchg ah, ah
xchg [rsi], ah
xadd ah, ch
xadd eax, eax
cmpxchg ah, ch
cmpxchg cx, dx
cmpxchg eax, eax
cmpxchg rax, rcx
bswap ax
bsf ax, ax
bsr eax, eax
bsf rcx, [rsi]
bt word [rsi], 17
bt dword [rsi], 40
bts qword [rsi], 70
btc ax, 20
xadd [rsi], rsi
movzx eax, ah
movsx eax, ch
movsxd rax, dword [rsi]
movzx cx, byte [rsi]
a32 lea rax, [ebx+ecx*4+100]
lea ax, [rbx+rcx]
rep lodsd
rep movsq
rep stosw
repne cmpsd
repe scasq
mov ax, [rsi]
mov ah, [rsi]
mov [rsi], ch
mov eax, eax
cmovo ax, [rsi]
cmovs eax, eax
enter 0, 1
enter 8, 2
popcnt ax, [rsi]
lzcnt ax, bx
tzcnt ax, bx
lzcnt rax, [rsi]
movbe ax, [rsi]
movbe [rsi], rax
crc32 eax, ah
crc32 rax, qword [rsi]
imul ax, [rsi], 1000
imul rax, rax
mulx eax, eax, edx
mulx rax, rbx, rcx
bextr eax, [rsi], ecx
bzhi rax, rbx, rcx
shlx eax, [rsi], ecx
rorx eax, ebx, 33
