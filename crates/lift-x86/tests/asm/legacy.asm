; Instructions that do not exist in 64-bit mode.
push es
pop es
push cs
push ss
pop ss
push ds
pop ds
daa
das
aaa
aas
aam
aam 7
aad
aad 16
salc
into
pusha
popa
pushad
popad
bound ax, [bx]
arpl [bx], ax
inc cx
dec di
mov eax, [bx+si+0x100]
mov ax, [bp]
call 0x1234:0x5678
jmp 0x10:0x1000
jcxz $
jecxz $
sysenter
sysexit
