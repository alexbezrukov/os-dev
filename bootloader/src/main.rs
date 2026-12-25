//! Show BOOT.CFG, validate KERNEL.ELF headers, and wait for a key.

// Use core without automatically linking the std standard library.
#![no_std]
// Firmware starts the application at efi_main; the usual Rust main startup is unnecessary.
#![no_main]

// This module defines UEFI table layouts and the types of the functions we call.
mod efi;
mod elf;

use core::{mem::size_of, panic::PanicInfo, ptr};
use efi::{
    File, FileSystem, Guid, Handle, InputKey, LoadedImage, Status, SystemTable, TextOutput,
    BAD_BUFFER_SIZE, FILE_SYSTEM, INVALID_PARAMETER, LOADED_IMAGE, NOT_READY, SUCCESS, UNSUPPORTED,
};

// The limit applies to file data, not the console's terminating zero.
const CONFIG_LIMIT: usize = 128;
// The backslash specifies the volume root, not the application's EFI/BOOT directory.
// Each path character occupies a u16; the final zero terminates the UEFI string.
const CONFIG_PATH: [u16; 10] = [92, 66, 79, 79, 84, 46, 67, 70, 71, 0];
// shortcut: the kernel is limited to 16 KiB, switch to page allocation when it grows.
// This size currently fits the whole ELF, including headers and section alignment.
const KERNEL_LIMIT: usize = 16 * 1024;
// Specify \KERNEL.ELF as the same null-terminated array of UTF-16 code units.
const KERNEL_PATH: [u16; 12] = [92, 75, 69, 82, 78, 69, 76, 46, 69, 76, 70, 0];

/// Firmware passes the application handle and the UEFI system table address.
/// Preconditions: non-null pointers must refer to accessible, aligned
/// UEFI tables and protocols. The checks below do not prove memory accessibility.
// Preserve the entry point name for the linker; efiapi selects the UEFI calling convention.
#[no_mangle]
pub unsafe extern "efiapi" fn efi_main(handle: Handle, system: *mut SystemTable) -> Status {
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

    let mut config = [0u8; CONFIG_LIMIT];
    let status = match read_file(handle, boot, &CONFIG_PATH, &mut config) {
        Ok(length) => {
            // Check the whole file first, rather than showing only a valid prefix.
            if config[..length]
                .iter()
                .any(|byte| !matches!(*byte, b' '..=b'~' | b'\r' | b'\n'))
            {
                UNSUPPORTED
            } else {
                let status = output_ascii(output, b"BOOT.CFG:\n");
                if status == SUCCESS {
                    output_ascii(output, &config[..length])
                } else {
                    status
                }
            }
        }
        Err(status) => status,
    };
    if status != SUCCESS {
        // Attempt to report the error while preserving the original operation status.
        let _ = output_ascii(output, b"\nBOOT.CFG: read or display failed.\n");
        return status;
    }

    // ELF bytes are not text: read them into a separate buffer for parsing.
    // The buffer belongs to the application's stack; we do not call kernel functions from it.
    let mut kernel = [0u8; KERNEL_LIMIT];
    let length = match read_file(handle, boot, &KERNEL_PATH, &mut kernel) {
        Ok(length) => length,
        Err(status) => {
            let _ = output_ascii(output, b"\nKERNEL.ELF: read failed.\n");
            return status;
        }
    };
    let status = output_ascii(output, b"\nKERNEL.ELF: ");
    if status != SUCCESS {
        return status;
    }
    let status = output_number(output, length);
    if status != SUCCESS {
        return status;
    }
    let status = output_ascii(output, b" bytes read. Kernel has not been started.\n");
    if status != SUCCESS {
        return status;
    }

    // Pass only the bytes read, excluding the unfilled array tail.
    let description = match elf::Elf::parse(&kernel[..length]) {
        Ok(description) => description,
        Err(reason) => {
            let _ = output_ascii(output, b"ELF rejected: ");
            let _ = output_ascii(output, reason.as_bytes());
            let _ = output_ascii(output, b"\n");
            return UNSUPPORTED;
        }
    };
    let status = output_elf(output, &description);
    if status != SUCCESS {
        return status;
    }

    let status = output_ascii(output, b"\nPress a key to return to firmware.\n");
    if status != SUCCESS {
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

/// Obtain the requested interface type from a specific firmware object.
/// Preconditions: boot and handle come from live firmware, and the GUID matches T.
/// A non-null address does not prove the type is correct; choosing the GUID ensures it.
unsafe fn protocol<T>(
    boot: *mut efi::BootServices,
    handle: Handle,
    guid: &Guid,
) -> Result<*mut T, Status> {
    let mut interface = ptr::null_mut();
    let status = ((*boot).handle_protocol)(handle, guid, &mut interface);
    if status != SUCCESS {
        return Err(status);
    }
    if interface.is_null() {
        return Err(INVALID_PARAMETER);
    }
    Ok(interface.cast())
}

/// Find the volume through LoadedImage and close every successfully opened object.
/// Preconditions: handle and boot belong to the current application before ExitBootServices.
/// path holds a null-terminated UEFI path and remains alive until the function returns.
/// buffer sets the maximum file size and receives the file bytes.
unsafe fn read_file(
    handle: Handle,
    boot: *mut efi::BootServices,
    path: &[u16],
    buffer: &mut [u8],
) -> Result<usize, Status> {
    // Adapt the LoadedImage → device → FileSystem chain from our OS.
    let image = protocol::<LoadedImage>(boot, handle, &LOADED_IMAGE)?;
    let device = (*image).device;
    if device.is_null() {
        return Err(INVALID_PARAMETER);
    }
    let fs = protocol::<FileSystem>(boot, device, &FILE_SYSTEM)?;
    let mut root = ptr::null_mut();
    let status = ((*fs).open_volume)(fs, &mut root);
    if status != SUCCESS {
        return Err(status);
    }
    if root.is_null() {
        return Err(INVALID_PARAMETER);
    }

    let mut file = ptr::null_mut();
    // 1 means EFI_FILE_MODE_READ, with 0 attributes: do not create or modify the file.
    let status = ((*root).open)(root, &mut file, path.as_ptr(), 1, 0);
    let result = if status != SUCCESS {
        Err(status)
    } else if file.is_null() {
        Err(INVALID_PARAMETER)
    } else {
        let result = read_bounded(file, buffer);
        // Even after a read error, release the open file, then the root directory.
        let status = ((*file).close)(file);
        if result.is_ok() && status != SUCCESS {
            Err(status)
        } else {
            result
        }
    };
    let status = ((*root).close)(root);
    // A Close error must not hide an earlier open or read error.
    if result.is_ok() && status != SUCCESS {
        Err(status)
    } else {
        result
    }
}

/// Read into the supplied stack buffer without allocating pages or requesting metadata.
/// Preconditions: file represents an ordinary open file in read mode.
unsafe fn read_bounded(file: *mut File, buffer: &mut [u8]) -> Result<usize, Status> {
    let mut done = 0;
    while done < buffer.len() {
        let remaining = buffer.len() - done;
        let mut amount = remaining;
        // Each Read advances the file position by the number of bytes read.
        // add(done) stays inside buffer; the request size equals the remaining room.
        let status = ((*file).read)(file, &mut amount, buffer.as_mut_ptr().add(done));
        if status != SUCCESS {
            return Err(status);
        }
        if amount > remaining {
            return Err(INVALID_PARAMETER);
        }
        if amount == 0 {
            // Zero after a successful ordinary-file read means end of file.
            return Ok(done);
        }
        done += amount;
    }

    // A full buffer does not yet mean end of file: check with a separate byte.
    // This byte does not enter buffer and is not displayed if the limit is exceeded.
    let mut tail = 0u8;
    let mut amount = 1;
    let status = ((*file).read)(file, &mut amount, &mut tail);
    if status != SUCCESS {
        return Err(status);
    }
    if amount > 1 {
        return Err(INVALID_PARAMETER);
    }
    if amount != 0 {
        return Err(BAD_BUFFER_SIZE);
    }
    Ok(done)
}

/// Convert the byte count to decimal ASCII digits without allocating memory.
/// Preconditions: output identifies a live firmware console.
unsafe fn output_number(output: *mut TextOutput, mut number: usize) -> Status {
    // The maximum 64-bit usize has 20 decimal digits.
    let mut digits = [0u8; 20];
    let mut start = digits.len();
    loop {
        start -= 1;
        // The remainder gives the last digit; division removes it. Fill right to left.
        digits[start] = b'0' + (number % 10) as u8;
        number /= 10;
        if number == 0 {
            break;
        }
    }
    output_ascii(output, &digits[start..])
}

/// Print the validated plan; addresses remain numbers, with no memory access through them.
/// Preconditions: output identifies a live firmware console.
unsafe fn output_elf(output: *mut TextOutput, description: &elf::Elf) -> Status {
    // Result lets the ? operator return the original console error immediately.
    let write = |bytes: &[u8]| match output_ascii(output, bytes) {
        SUCCESS => Ok(()),
        status => Err(status),
    };
    let hex = |number| match output_hex(output, number) {
        SUCCESS => Ok(()),
        status => Err(status),
    };
    let result = (|| -> Result<(), Status> {
        write(b"ELF64 entry=")?;
        hex(description.entry)?;
        write(b"\n")?;
        for segment in &description.segments[..description.count] {
            write(b"LOAD offset=")?;
            hex(segment.offset)?;
            write(b" vaddr=")?;
            hex(segment.virtual_address)?;
            write(b"\n  filesz=")?;
            hex(segment.file_size)?;
            write(b" memsz=")?;
            hex(segment.memory_size)?;
            write(b"\n  flags=")?;
            // Masks 4, 2, and 1 select the read, write, and execute bits.
            let rights = [
                if segment.flags & 4 != 0 { b'R' } else { b'-' },
                if segment.flags & 2 != 0 { b'W' } else { b'-' },
                if segment.flags & 1 != 0 { b'X' } else { b'-' },
            ];
            write(&rights)?;
            write(b" align=")?;
            hex(segment.align)?;
            write(b"\n")?;
        }
        Ok(())
    })();
    match result {
        Ok(()) => SUCCESS,
        Err(status) => status,
    }
}

/// Print a u64 as 0x followed by 16 hexadecimal digits, including leading zeroes.
/// Preconditions: output identifies a live firmware console.
unsafe fn output_hex(output: *mut TextOutput, number: u64) -> Status {
    let mut text = *b"0x0000000000000000";
    for index in 0..16 {
        // One digit encodes four bits. Start with bits 60..63,
        // then 56..59 and so on down to 0..3. Mask 15 (binary 1111)
        // keeps only the lowest four bits after the shift.
        let digit = ((number >> ((15 - index) * 4)) & 15) as usize;
        text[2 + index] = b"0123456789abcdef"[digit];
    }
    output_ascii(output, &text)
}

/// Print validated ASCII: printable characters, CR, and LF, not arbitrary UTF-8.
/// Preconditions: output identifies a live console; bytes contains only that set.
unsafe fn output_ascii(output: *mut TextOutput, bytes: &[u8]) -> Status {
    // One character at a time: turn LF into CR+LF, adding a zero for each call.
    // Three u16 elements fit CR/LF and a terminator; the buffer lives until return.
    for &byte in bytes {
        let text = if byte == b'\n' {
            [b'\r' as u16, b'\n' as u16, 0]
        } else {
            [byte as u16, 0, 0]
        };
        let status = ((*output).output_string)(output, text.as_ptr());
        if status != SUCCESS {
            return status;
        }
    }
    SUCCESS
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
