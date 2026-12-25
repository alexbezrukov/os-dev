//! Firmware application: print a prompt, wait for a key, and return to OVMF.

// Use core without automatically linking the std standard library.
#![no_std]
// Firmware starts the application at efi_main; the usual Rust main startup is unnecessary.
#![no_main]

// This module defines UEFI table layouts and the types of the functions we call.
mod efi;

use core::{mem::size_of, panic::PanicInfo, ptr};
use efi::{Handle, InputKey, Status, SystemTable, INVALID_PARAMETER, NOT_READY, SUCCESS};

// ASCII only: each byte's numeric value can be placed in one u16.
// This byte-widening approach does not work for arbitrary UTF-8 text.
// \r returns the cursor to the start of the line; \n moves it to the next line.
const MESSAGE: &[u8] = b"Hello, world!\r\nPress a key to return to firmware.\r\n";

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
    let input = (*system).input;
    let output = (*system).output;
    let boot = (*system).boot;
    if input.is_null() || output.is_null() || boot.is_null() {
        return INVALID_PARAMETER;
    }

    // The "BOOTSERV" signature distinguishes boot services from other tables.
    // Check only the prefix we use, through SetWatchdogTimer inclusive.
    if (*boot).header.signature != 0x56524553544f4f42
        || (*boot).header.size < size_of::<efi::BootServices>() as u32
    {
        return INVALID_PARAMETER;
    }

    // The firmware created this event with the protocol; do not create or close it.
    // The array holds one opaque value, not a copy of the event object.
    let mut events = [(*input).wait_for_key];
    if events[0].is_null() {
        return INVALID_PARAMETER;
    }

    // The firmware limits boot application runtime with a watchdog timer.
    // Timeout 0 disables it, so the user need not hurry to press a key.
    // No diagnostic string: size 0, null address. No This is required.
    let status = ((*boot).watchdog)(0, 0, 0, ptr::null());
    if status != SUCCESS {
        return status;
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

    // The firmware writes a keystroke into our 4-byte object; it does not keep its address.
    // We do not print the fields yet: successfully reading any key is enough.
    let mut key = InputKey {
        scan_code: 0,
        unicode_char: 0,
    };

    loop {
        // First try to take an already queued keystroke from the console.
        let status = ((*input).read_key_stroke)(input, &mut key);
        if status != NOT_READY {
            // SUCCESS ends the application; return all other statuses unchanged.
            return status;
        }

        // The queue is empty: let firmware wait instead of polling in our code.
        // The index refers to the events array; on success it can only be 0 here.
        let mut index = 0;
        let status = ((*boot).wait_for_event)(events.len(), events.as_mut_ptr(), &mut index);
        if status != SUCCESS {
            return status;
        }
        // The event does not contain the key. Read the queue again after waking;
        // if ReadKeyStroke returns NOT_READY again, repeat the wait.
    }
}

// For no_std, provide our own emergency path that never returns.
// Do not call the console: the panic may have occurred before valid interfaces were obtained.
#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {
        // PAUSE hints to the processor that this is a spin loop; it does not halt execution.
        // This is not a timed delay; after disabling the watchdog, a failure will not restart the guest automatically.
        core::hint::spin_loop();
    }
}
