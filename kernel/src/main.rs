//! Separate kernel without firmware services; the bootloader only reads its ELF file for now.

// A target without an operating system provides core and our own functions.
#![no_std]
// linker.ld sets the entry point; there is no standard Rust main here.
#![no_main]

use core::panic::PanicInfo;

// Keep the symbol name for ENTRY and place the function in the section retained by KEEP.
// extern "C" on x86_64-unknown-none uses the System V ABI, not UEFI efiapi.
// The future loader must prepare memory and the stack before transferring control.
#[no_mangle]
#[link_section = ".text.kernel_main"]
pub extern "C" fn kernel_main() -> ! {
    loop {
        // PAUSE tells the processor this is a wait loop; execution does not stop.
        core::hint::spin_loop();
    }
}

// Without std, we supply a panic handler; the kernel has no output facility yet.
#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {
        core::hint::spin_loop();
    }
}
