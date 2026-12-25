ENTRY(_start)
MEMORY
{
    rom (rx) : ORIGIN = 0x08000000, LENGTH = 32M
    ram (rwx) : ORIGIN = 0x03000000, LENGTH = 31K
}
SECTIONS
{
    .text : { KEEP(*(.start)) *(.text*) *(.rodata*) . = ALIGN(4); } > rom
    .data : {
        __data_start = .;
        *(.iwram*) *(.data*)
        . = ALIGN(4);
        __data_end = .;
    } > ram AT > rom
    __data_load = LOADADDR(.data);
    .bss (NOLOAD) : { *(.bss*) *(COMMON) . = ALIGN(4); __bss_end = .; } > ram
    /DISCARD/ : { *(.comment) *(.ARM*) *(.note*) }
}
