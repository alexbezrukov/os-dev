//! First firmware application: print text, wait, and return a status to OVMF.

// Use core without automatically linking the std standard library.
#![no_std]
// Firmware starts the application at efi_main; the usual Rust main startup is unnecessary.
#![no_main]

// This module defines UEFI table layouts and the types of the functions we call.
mod efi;

use core::{mem::size_of, panic::PanicInfo};
use efi::{Handle, Status, SystemTable, INVALID_PARAMETER, SUCCESS};

// ASCII only: each byte's numeric value can be placed in one u16.
// This byte-widening approach does not work for arbitrary UTF-8 text.
// \r returns the cursor to the start of the line; \n moves it to the next line.
const MESSAGE: &[u8] = b"Hello, world!\r\nReturning to firmware in 5 seconds.\r\n";

/// Firmware passes the application handle and the UEFI system table address.
/// Preconditions: non-null pointers must refer to accessible, aligned
/// UEFI tables and protocols. The checks below do not prove memory accessibility.
// Preserve the entry point name for the linker; efiapi selects the UEFI calling convention.
#[no_mangle]
pub unsafe extern "efiapi" fn efi_main(_handle: Handle, system: *mut SystemTable) -> Status {
    // A null address cannot be dereferenced, so check it before reading any fields.
    if system.is_null() {
        return INVALID_PARAMETER;
    }

    // Signature 0x5453595320494249 identifies the system table: the bytes "IBI SYST".
    // Require enough space for our fields and an interface revision of at least 2.0.
    // 0x20000 contains 2 in the upper 16 bits of the revision and 0 in the lower half.
    if (*system).header.signature != 0x5453595320494249
        || (*system).header.size < size_of::<SystemTable>() as u32
        || (*system).header.revision < 0x20000
    {
        return INVALID_PARAMETER;
    }

    // The firmware owns the interface objects; get their addresses for calls.
    let output = (*system).output;
    let boot = (*system).boot;
    if output.is_null() || boot.is_null() {
        return INVALID_PARAMETER;
    }

    // The "BOOTSERV" signature distinguishes boot services from other tables.
    // Check only the prefix we use, through Stall inclusive.
    if (*boot).header.signature != 0x56524553544f4f42
        || (*boot).header.size < size_of::<efi::BootServices>() as u32
    {
        return INVALID_PARAMETER;
    }

    // The console reads u16 values until the first zero. Leave the extra element zeroed.
    let mut text = [0u16; MESSAGE.len() + 1];
    for (index, byte) in MESSAGE.iter().enumerate() {
        // ASCII codes match the 16-bit UEFI character codes we need.
        text[index] = *byte as u16;
    }

    // Read the function address from the protocol and pass the console object itself (This).
    // The text array lives on our stack until the synchronous firmware call returns.
    let status = ((*output).output_string)(output, text.as_ptr());
    if status != SUCCESS {
        // Return the original firmware status, including a possible warning.
        return status;
    }

    // Stall takes microseconds: 5 seconds = 5_000_000 microseconds.
    // The processor stays busy until the delay ends. Stall has no This argument.
    // Return Stall's status to the firmware so the boot manager can continue.
    ((*boot).stall)(5_000_000)
}

// For no_std, provide our own emergency path that never returns.
// Do not call the console: the panic may have occurred before valid interfaces were obtained.
#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {
        // PAUSE hints to the processor that this is a spin loop; it does not halt execution.
        // This is not a timed delay; the firmware watchdog remains active.
        core::hint::spin_loop();
    }
}
