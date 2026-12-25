//! Table declarations adapted from our OS's boot/uefi/src/efi.rs.
//! Describe the UEFI x64 table prefixes we use.
//! Do not remove unused fields: doing so would shift the addresses of later fields.

// Some fields only preserve the layout and therefore need not be read.
#![allow(dead_code)]

use core::ffi::c_void;

// Opaque handle: pass it to the firmware, but do not read data at its address.
pub type Handle = *mut c_void;
// An event is opaque too: we only pass it to UEFI services.
pub type Event = *mut c_void;
// On UEFI x64, a status code occupies as much space as an address: 64 bits.
pub type Status = usize;

pub const SUCCESS: Status = 0;
// Bits are numbered from zero: shifting 1 by 63 sets only the high error bit.
// This yields 0x8000000000000000; the usize suffix sets the bit width before shifting.
pub const ERROR_BIT: Status = 1usize << 63;
// Bitwise OR preserves the high bit and adds error number 2: invalid parameter.
pub const INVALID_PARAMETER: Status = ERROR_BIT | 2;
// Number 6 with the high error bit set: no data is available to read yet.
pub const NOT_READY: Status = ERROR_BIT | 6;
// Number 4: the file size does not fit within our chosen limit.
pub const BAD_BUFFER_SIZE: Status = ERROR_BIT | 4;
// Number 3: our limited text output does not support the contents.
pub const UNSUPPORTED: Status = ERROR_BIT | 3;

/// Protocol identifier: 16 bytes, alignment 4, fields at offsets 0, 4, 6, 8.
/// The numbers and bytes come from the specification, not from the protocol's name.
#[repr(C)]
pub struct Guid(pub u32, pub u16, pub u16, pub [u8; 8]);

// Information about a loaded application, including the device it was read from.
pub const LOADED_IMAGE: Guid = Guid(
    0x5b1b31a1,
    0x9562,
    0x11d2,
    [0x8e, 0x3f, 0, 0xa0, 0xc9, 0x69, 0x72, 0x3b],
);
// File-system access for a specific boot device.
pub const FILE_SYSTEM: Guid = Guid(
    0x964e5b22,
    0x6459,
    0x11d2,
    [0x8e, 0x39, 0, 0xa0, 0xc9, 0x69, 0x72, 0x3b],
);

/// Common UEFI table header, 24 bytes. repr(C) preserves field order and alignment.
#[repr(C)]
pub struct Header {
    pub signature: u64, // Offset 0: signature identifying the table type.
    pub revision: u32,  // Offset 8: table interface revision.
    pub size: u32,      // Offset 12: size of the entire table, not just its header.
    pub crc: u32,       // Offset 16: CRC32 checksum; not recomputed here.
    pub reserved: u32,  // Offset 20: space reserved by the standard.
}

/// System table: firmware passes its address as the second efi_main argument.
/// On x86-64, pointers and usize occupy 8 bytes; this whole structure occupies 120 bytes.
#[repr(C)]
pub struct SystemTable {
    pub header: Header,     // 0: the common 24-byte header.
    pub vendor: *const u16, // 24: address of the firmware vendor's name.
    pub revision: u32,      // 32: firmware revision, not the interface revision in header.
    // repr(C) leaves 4 padding bytes before the 8-byte console_in field.
    pub console_in: Handle,      // 40: input device handle.
    pub input: *mut TextInput,   // 48: address of the text input protocol.
    pub console_out: Handle,     // 56: output console handle.
    pub output: *mut TextOutput, // 64: address of its protocol, used for output calls.
    pub console_err: Handle,     // 72: error console handle.
    pub error: Handle,           // 80: address of its protocol; not used here.
    pub runtime: Handle,         // 88: address of OS runtime services; not called yet.
    pub boot: *mut BootServices, // 96: address of the boot services table, including waiting and the timer.
    pub table_count: usize,      // 104: number of configuration tables.
    pub tables: *const c_void,   // 112: address of their array; not inspected here.
}

/// Text protocol prefix, the first 16 bytes. We do not need the remaining tail.
#[repr(C)]
pub struct TextOutput {
    // Offset 0: Reset address. Do not call it, but preserve its slot.
    pub reset: usize,
    // Offset 8: output function. This points to the protocol object,
    // the second argument points to a null-terminated u16 string; the result is a UEFI status.
    pub output_string: unsafe extern "efiapi" fn(*mut Self, *const u16) -> Status,
}

/// A keystroke from the firmware queue: two u16 fields, alignment 2, 4 bytes total.
#[repr(C)]
pub struct InputKey {
    pub scan_code: u16,    // 0: a UEFI special key code, such as an arrow key.
    pub unicode_char: u16, // 2: a 16-bit character code, if the key has a character.
}

/// Input protocol: two function addresses and an event, 24 bytes total, alignment 8.
#[repr(C)]
pub struct TextInput {
    pub reset: usize, // 0: do not call Reset, preserving already queued keystrokes.
    // 8: This points to the protocol; the second argument points to writable InputKey.
    pub read_key_stroke: unsafe extern "efiapi" fn(*mut Self, *mut InputKey) -> Status,
    pub wait_for_key: Event, // 16: an input readiness event, not a function address.
}

/// Boot services prefix through SetWatchdogTimer: 264 bytes total.
/// Store uncalled function addresses as usize, preserving their 8-byte slots.
#[repr(C)]
pub struct BootServices {
    pub header: Header,
    // These addresses preserve the slots for task priority and memory services.
    pub raise_tpl: usize,
    pub restore_tpl: usize,
    pub allocate_pages: usize,
    pub free_pages: usize,
    pub get_memory_map: usize,
    pub allocate_pool: usize,
    pub free_pool: usize,
    // The same six 8-byte slots occupied by the events array in chapter 01.
    pub create_event: usize, // 80: create an event; not called here.
    pub set_timer: usize,    // 88: configure a timer event; not called here.
    // 96: event count, event array address, and address for the ready event's index.
    // This service needs no This. It is valid at the ordinary UEFI application level.
    pub wait_for_event: unsafe extern "efiapi" fn(usize, *mut Event, *mut usize) -> Status,
    pub signal_event: usize, // 104: set the signal.
    pub close_event: usize,  // 112: close an event.
    pub check_event: usize,  // 120: check an event.
    // Preserve every slot through SetWatchdogTimer, even for services we do not call.
    pub install_protocol: usize,
    pub reinstall_protocol: usize,
    pub uninstall_protocol: usize,
    // 152: object handle, GUID address, and address of the result variable.
    // No This is needed; the firmware writes the interface pointer.
    pub handle_protocol: unsafe extern "efiapi" fn(Handle, *const Guid, *mut Handle) -> Status,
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
    // Stall offset: 24 header bytes + 28 slots * 8 bytes = 248 bytes.
    // The only argument specifies microseconds; no This pointer is passed.
    pub stall: unsafe extern "efiapi" fn(usize) -> Status,
    // 256: timeout in seconds, reason code, data size in bytes, address of a u16 string.
    // A zero timeout disables the watchdog; we do not use the remaining parameters.
    pub watchdog: unsafe extern "efiapi" fn(usize, u64, usize, *const u16) -> Status,
}

// At compile time, check the offset of the field used to read the boot services address.
// A layout change stops compilation, but this assert does not check memory contents.
const _: () = {
    assert!(core::mem::offset_of!(SystemTable, boot) == 96);
};

/// LoadedImage prefix through DeviceHandle: 32 bytes, alignment 8.
/// We do not read the remaining fields. Adapted from the existing bootloader.
#[repr(C)]
pub struct LoadedImage {
    pub revision: u32,            // 0: protocol revision; then 4 padding bytes.
    pub parent: Handle,           // 8: handle of the application that started us.
    pub system: *mut SystemTable, // 16: firmware system table.
    pub device: Handle,           // 24: device our EFI file was loaded from.
}

/// Simple File System: revision and root-directory access function, 16 bytes.
#[repr(C)]
pub struct FileSystem {
    pub revision: u64, // 0: protocol revision, not a function address.
    // 8: This and the address of a variable for the open root-directory pointer.
    pub open_volume: unsafe extern "efiapi" fn(*mut Self, *mut *mut File) -> Status,
}

/// File Protocol prefix through Read: 40 bytes, alignment 8.
/// One interface represents an open file or an open directory.
#[repr(C)]
pub struct File {
    pub revision: u64, // 0: protocol revision.
    // 8: directory's This, result, null-terminated u16 path, u64 mode, u64 attributes.
    pub open: unsafe extern "efiapi" fn(*mut Self, *mut *mut Self, *const u16, u64, u64) -> Status,
    // 16: closes this open file or directory; the pointer is invalid afterward.
    pub close: unsafe extern "efiapi" fn(*mut Self) -> Status,
    pub delete: usize, // 24: not called, but keep the slot before Read.
    // 32: This, address of a usize size in bytes, and a writable buffer.
    // Before the call, size is capacity; after success, it is the number of bytes read.
    pub read: unsafe extern "efiapi" fn(*mut Self, *mut usize, *mut u8) -> Status,
}
