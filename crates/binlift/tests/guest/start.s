    .syntax unified
    .cpu arm7tdmi
    .section .start, "ax"
    .arm
    .global _start
_start:
    b       init
    .space  0xbc            @ header, filled in by the test
init:
    ldr     sp, =0x03007f00
    ldr     r0, =__data_load
    ldr     r1, =__data_start
    ldr     r2, =__data_end
1:  cmp     r1, r2
    ldrlo   r3, [r0], #4
    strlo   r3, [r1], #4
    blo     1b
    ldr     r2, =__bss_end
    mov     r3, #0
2:  cmp     r1, r2
    strlo   r3, [r1], #4
    blo     2b
    ldr     r3, =main
    mov     lr, pc
    bx      r3
3:  b       3b

    @ Handle interrupts in system mode, as games do to allow nesting.
    .global irq_entry
irq_entry:
    mrs     r2, spsr
    push    {r2, lr}
    msr     cpsr_c, #0x9f
    push    {r3, lr}
    ldr     r3, =irq_main
    mov     lr, pc
    bx      r3
    pop     {r3, lr}
    msr     cpsr_c, #0x92
    pop     {r2, lr}
    msr     spsr_cxsf, r2
    bx      lr
    .pool
