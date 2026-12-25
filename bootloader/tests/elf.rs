//! Parser checks against actual ./build.sh output and modified copies of that file.
//! Run from the root: rustc --edition=2021 --test bootloader/tests/elf.rs
//! -o build/elf-tests && build/elf-tests

#[path = "../src/elf.rs"]
mod elf;

fn kernel() -> Vec<u8> {
    std::fs::read("build/esp/KERNEL.ELF").expect("run ./build.sh first")
}

fn put(bytes: &mut [u8], offset: usize, value: u64, size: usize) {
    bytes[offset..offset + size].copy_from_slice(&value.to_le_bytes()[..size]);
}

fn program_offset(bytes: &[u8]) -> usize {
    u64::from_le_bytes(bytes[32..40].try_into().unwrap()) as usize
}

#[test]
fn describes_built_kernel() {
    let bytes = kernel();
    let elf = elf::Elf::parse(&bytes).unwrap();
    assert_eq!(elf.entry, 0xffff_ffff_8000_0000);
    assert_eq!(elf.count, 1);
    let segment = elf.segments[0];
    assert_eq!(segment.virtual_address, elf.entry);
    assert_eq!(segment.offset, 4096);
    assert_eq!(segment.file_size, 4);
    assert_eq!(segment.memory_size, 4);
    assert_eq!(segment.flags, 5);
    assert_eq!(segment.align, 4096);
}

#[test]
fn every_truncated_prefix_is_safe() {
    let bytes = kernel();
    // The parser does not need the section table, so some truncated files are valid.
    // The key requirement: no short slice may cause a panic or an out-of-bounds access.
    for length in 0..bytes.len() {
        let result = std::panic::catch_unwind(|| elf::Elf::parse(&bytes[..length]));
        assert!(result.is_ok(), "panic at length {length}");
        if length < 4100 {
            assert!(
                result.unwrap().is_err(),
                "accepted an incomplete segment: {length}"
            );
        }
    }
}

#[test]
fn rejects_unsupported_headers_and_table_overflow() {
    // Offset, replacement value, field size. Do not keep copies of the real ELF.
    let changes = [
        (0, 0, 1),
        (4, 1, 1),
        (5, 2, 1),
        (6, 0, 1),
        (7, 255, 1),
        (16, 3, 2),
        (18, 3, 2),
        (20, 0, 4),
        (48, 1, 4),
        (52, 63, 2),
        (32, 0, 8),
        (32, u64::MAX, 8),
        (32, 16_000, 8),
        (54, 55, 2),
        (56, 0, 2),
        (56, 17, 2),
        (56, 0xffff, 2),
    ];
    for (offset, value, size) in changes {
        let mut bytes = kernel();
        put(&mut bytes, offset, value, size);
        assert!(
            elf::Elf::parse(&bytes).is_err(),
            "field {offset}, value {value}"
        );
    }
}

#[test]
fn rejects_bad_segments_and_entry() {
    let changes = [
        (0, 2, 4),
        (0, 0, 4), // unsupported type or missing LOAD
        (4, 7, 4),
        (4, 1, 4),
        (4, 13, 4), // permissions
        (8, u64::MAX, 8),
        (8, 16_000, 8), // past the end of the file
        (16, 0x8000_0000, 8),
        (16, u64::MAX - 1, 8), // address and overflow
        (32, 5, 8),
        (40, 0, 8), // filesz > memsz, empty segment
        (48, 3, 8),
        (8, 4097, 8), // alignment
    ];
    for (offset, value, size) in changes {
        let mut bytes = kernel();
        let start = program_offset(&bytes);
        put(&mut bytes, start + offset, value, size);
        assert!(
            elf::Elf::parse(&bytes).is_err(),
            "Phdr field {offset}, value {value}"
        );
    }
    let mut bytes = kernel();
    put(&mut bytes, 24, 0xffff_ffff_8000_0004, 8);
    assert!(elf::Elf::parse(&bytes).is_err());
    // The entry point cannot land in the zero-filled tail even if memsz contains it.
    let start = program_offset(&bytes);
    put(&mut bytes, start + 40, 8, 8);
    assert!(elf::Elf::parse(&bytes).is_err());
}

#[test]
fn accepts_optional_alignment_and_rejects_overlap() {
    for align in [0, 1] {
        let mut bytes = kernel();
        let start = program_offset(&bytes);
        put(&mut bytes, start + 48, align, 8);
        assert!(elf::Elf::parse(&bytes).is_ok());
    }
    let mut bytes = kernel();
    let start = program_offset(&bytes);
    let header = bytes[start..start + 56].to_vec();
    // The second entry points to the same region to exercise overlap detection.
    bytes[start + 56..start + 112].copy_from_slice(&header);
    put(&mut bytes, 56, 2, 2);
    assert!(elf::Elf::parse(&bytes).is_err());
}
