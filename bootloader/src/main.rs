#![no_std]
#![no_main]

mod efi;

use core::{mem::size_of, panic::PanicInfo};
use efi::{Handle, Status, SystemTable, INVALID_PARAMETER, SUCCESS};

const MESSAGE: &[u8] = b"Hello, world!\r\nReturning to firmware in 5 seconds.\r\n";

#[no_mangle]
pub unsafe extern "efiapi" fn efi_main(_handle: Handle, system: *mut SystemTable) -> Status {
    if system.is_null() {
        return INVALID_PARAMETER;
    }

    if (*system).header.signature != 0x5453595320494249
        || (*system).header.size < size_of::<SystemTable>() as u32
        || (*system).header.revision < 0x20000
    {
        return INVALID_PARAMETER;
    }

    let output = (*system).output;
    let boot = (*system).boot;
    if output.is_null() || boot.is_null() {
        return INVALID_PARAMETER;
    }

    if (*boot).header.signature != 0x56524553544f4f42
        || (*boot).header.size < size_of::<efi::BootServices>() as u32
    {
        return INVALID_PARAMETER;
    }

    let mut text = [0u16; MESSAGE.len() + 1];
    for (index, byte) in MESSAGE.iter().enumerate() {
        text[index] = *byte as u16;
    }

    let status = ((*output).output_string)(output, text.as_ptr());
    if status != SUCCESS {
        return status;
    }

    ((*boot).stall)(5_000_000)
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {
        core::hint::spin_loop();
    }
}
