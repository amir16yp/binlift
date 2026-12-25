; What needs no registers from the CPU comparison's list.
clac
stac
xgetbv
xsetbv
rdtscp
vmfunc
xend
xtest
encls
enclu
getsec
xabort 5
xbegin $+10
clflushopt [ebx]
prefetchw [ebx]
rdrand eax
rdseed cx
xsave [ebx]
xrstor [ebx]
xsaveopt [ebx]
xsavec [ebx]
xsaves [ebx]
xrstors [ebx]
invpcid eax, [ebx]
invept eax, [ebx]
invvpid eax, [ebx]
