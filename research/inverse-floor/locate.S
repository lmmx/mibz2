.text
.macro step op
.ifc \op,absolute
    movl (%rax),%eax
.endif
.ifc \op,indexed
    movl (%rdi,%rax,4),%eax
.endif
.ifc \op,masked
    movl (%rdi,%rax,4),%eax
    andl $1048575,%eax
.endif
.ifc \op,indexed32
    movl (%edi,%eax,4),%eax
.endif
.endm
.macro path op
.p2align 6
.globl \op
.type \op,@function
\op:
    movl %esi,%eax
    movl %edx,%ecx
    shrl $4,%ecx
    jz 2f
.p2align 4
1:
    .rept 16
        step \op
    .endr
    subl $1,%ecx
    jnz 1b
2:
    andl $15,%edx
    jz 4f
3:
    step \op
    subl $1,%edx
    jnz 3b
4:
    ret
.size \op,.-\op
.endm
path absolute
path indexed
path indexed32
path masked
.section .note.GNU-stack,"",@progbits
