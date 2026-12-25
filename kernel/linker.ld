/*
Adapted from our OS's linker-uefi.ld: only the entry point and sections are needed yet.
0xffffffff80000000 places kernel virtual addresses in the upper half of the address space.
This is not the read buffer's address or a requirement to place the file in that physical memory.
ENTRY writes the address of kernel_main into the ELF header; it does not call it.
*/
ENTRY(kernel_main)

/* PT_LOAD describes a region for the future loader. FLAGS bits: 4 for read,
   2 for write, 1 for execute; 5 = read + execute, 6 = read + write. */
PHDRS {
    text PT_LOAD FLAGS(5);
    rodata PT_LOAD FLAGS(4);
    data PT_LOAD FLAGS(6);
}

SECTIONS {
    . = 0xffffffff80000000;

    /* Start regions on 4096-byte boundaries so permissions can later be assigned per page.
       KEEP retains the entry point when the linker removes unused code. */
    .text ALIGN(4096) : { KEEP(*(.text.kernel_main)) *(.text .text.*) } :text
    .rodata ALIGN(4096) : { *(.rodata .rodata.*) } :rodata
    .data ALIGN(4096) : { *(.data .data.*) *(.got .got.*) } :data

    /* BSS reserves memory for zero-initialized data without storing those bytes in the file.
       NOLOAD does not zero memory: the bootloader will have to do that. */
    .bss ALIGN(4096) (NOLOAD) : { *(.bss .bss.*) *(COMMON) } :data

    /* Halting on panic requires no stack unwinding tables or auxiliary notes. */
    /DISCARD/ : { *(.eh_frame*) *(.note*) *(.comment) }
}
