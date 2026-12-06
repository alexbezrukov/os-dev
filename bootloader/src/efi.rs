//! Объявления таблиц адаптированы из boot/uefi/src/efi.rs нашей ОС.
//! Описываем только используемые начала таблиц; порядок и размеры полей
//! должны совпадать с UEFI x64. Неиспользуемые адреса функций храним как usize.

#![allow(dead_code)]

use core::ffi::c_void;

pub type Handle = *mut c_void;
pub type Status = usize;

pub const SUCCESS: Status = 0;
pub const ERROR_BIT: Status = 1usize << 63;
pub const INVALID_PARAMETER: Status = ERROR_BIT | 2;

#[repr(C)]
pub struct Header {
    pub signature: u64,
    pub revision: u32,
    pub size: u32,
    pub crc: u32,
    pub reserved: u32,
}

#[repr(C)]
pub struct SystemTable {
    pub header: Header,
    pub vendor: *const u16,
    pub revision: u32,
    pub console_in: Handle,
    pub input: Handle,
    pub console_out: Handle,
    pub output: *mut TextOutput,
    pub console_err: Handle,
    pub error: Handle,
    pub runtime: Handle,
    pub boot: *mut BootServices,
    pub table_count: usize,
    pub tables: *const c_void,
}

#[repr(C)]
pub struct TextOutput {
    pub reset: usize,
    pub output_string: unsafe extern "efiapi" fn(*mut Self, *const u16) -> Status,
}

#[repr(C)]
pub struct BootServices {
    pub header: Header,
    pub raise_tpl: usize,
    pub restore_tpl: usize,
    pub allocate_pages: usize,
    pub free_pages: usize,
    pub get_memory_map: usize,
    pub allocate_pool: usize,
    pub free_pool: usize,
    pub events: [usize; 6],
    pub install_protocol: usize,
    pub reinstall_protocol: usize,
    pub uninstall_protocol: usize,
    pub handle_protocol: usize,
    pub reserved: usize,
    pub register_notify: usize,
    pub locate_handle: usize,
    pub locate_device_path: usize,
    pub install_config: usize,
    pub load_image: usize,
    pub start_image: usize,
    pub exit: usize,
    pub unload_image: usize,
    pub exit_boot_services: usize,
    pub monotonic: usize,
    pub stall: unsafe extern "efiapi" fn(usize) -> Status,
}

const _: () = {
    assert!(core::mem::offset_of!(SystemTable, boot) == 96);
};
