//! Validate the kernel description without accessing addresses stored in the file.
//! Adapted from our OS's boot/protocol/src/elf.rs: no page allocation,
//! section parsing, or memory mapping preparation yet.

// shortcut: at most 16 program headers, increase the limit for a larger kernel.
const MAX_HEADERS: usize = 16;

#[derive(Clone, Copy, Default)]
pub struct Segment {
    pub offset: u64,
    pub virtual_address: u64,
    pub file_size: u64,
    pub memory_size: u64,
    pub flags: u32,
    pub align: u64,
}

pub struct Elf {
    pub entry: u64,
    pub count: usize,
    pub segments: [Segment; MAX_HEADERS],
}

// Read numbers from bytes without dereferencing pointers to ELF structures.
// Preconditions: the caller has already checked the field's entire range.
fn u16_at(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(bytes[offset..offset + 2].try_into().unwrap())
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

fn u64_at(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap())
}

impl Elf {
    /// Accept only the supported ELF64 subset for our x86-64 kernel.
    /// The result holds numbers and sizes, not pointers or permission to execute.
    pub fn parse(bytes: &[u8]) -> Result<Self, &'static str> {
        // || evaluates left to right and stops at the first true operand.
        // A short file is therefore rejected before any header field is read.
        if bytes.len() < 64
            || &bytes[..4] != b"\x7fELF"
            || bytes[4..7] != [2, 1, 1]
            || !matches!(bytes[7], 0 | 3)
            || u16_at(bytes, 16) != 2
            || u16_at(bytes, 18) != 62
            || u32_at(bytes, 20) != 1
            || u32_at(bytes, 48) != 0
            || u16_at(bytes, 52) != 64
        {
            return Err("ELF identity/type/header");
        }

        let offset = u64_at(bytes, 32);
        let count = u16_at(bytes, 56) as usize;
        // ELF64_Phdr occupies 56 bytes. Extended numbering is not supported.
        if offset < 64 || u16_at(bytes, 54) != 56 || !(1..=MAX_HEADERS).contains(&count) {
            return Err("ELF program table shape");
        }
        // Multiplication is safe: count is already limited to 16. The file offset
        // can be any u64, so its addition must be checked separately.
        let end = offset
            .checked_add((count * 56) as u64)
            .ok_or("ELF program table overflow")?;
        if end > bytes.len() as u64 {
            return Err("ELF truncated program table");
        }
        // The bootloader target is 64-bit; offset <= end <= the actual slice length.
        let offset = offset as usize;
        let mut result = Self {
            entry: u64_at(bytes, 24),
            count: 0,
            segments: [Segment::default(); MAX_HEADERS],
        };

        for index in 0..count {
            // The entire table range was checked above; each entry occupies 56 bytes.
            let start = offset + index * 56;
            let header = &bytes[start..start + 56];
            match u32_at(header, 0) {
                0 => continue, // PT_NULL does not describe a loadable region.
                1 => (),       // PT_LOAD describes a segment to place in memory.
                _ => return Err("ELF unsupported program type"),
            }
            let segment = Segment {
                flags: u32_at(header, 4),
                offset: u64_at(header, 8),
                virtual_address: u64_at(header, 16),
                // p_paddr at offset 24 is unused: we will choose memory in chapter 06.
                file_size: u64_at(header, 32),
                memory_size: u64_at(header, 40),
                align: u64_at(header, 48),
            };
            if segment.memory_size == 0 || segment.file_size > segment.memory_size {
                return Err("ELF segment sizes");
            }
            let file_end = segment
                .offset
                .checked_add(segment.file_size)
                .ok_or("ELF segment file overflow")?;
            if file_end > bytes.len() as u64 {
                return Err("ELF segment outside file");
            }
            let memory_end = segment
                .virtual_address
                .checked_add(segment.memory_size)
                .ok_or("ELF segment address overflow")?;
            // Our linker.ld places the kernel in the upper 2 GiB. Check that contract,
            // rather than any virtual address ELF permits.
            if segment.virtual_address < 0xffff_ffff_8000_0000 {
                return Err("ELF segment outside kernel range");
            }
            // PF_R=4, PF_W=2, PF_X=1. Accept only these bits, require read permission,
            // and forbid simultaneous write and execute permissions in our kernel.
            if segment.flags & !7 != 0 || segment.flags & 4 == 0 || segment.flags & 3 == 3 {
                return Err("ELF segment flags");
            }
            // 0 and 1 impose no alignment requirement. For other values,
            // ELF requires a power of two and matching address/offset remainders.
            if segment.align > 1
                && (!segment.align.is_power_of_two()
                    || segment.virtual_address % segment.align != segment.offset % segment.align)
            {
                return Err("ELF segment alignment");
            }
            for previous in &result.segments[..result.count] {
                // The ends of earlier segments have already passed checked_add.
                let previous_end = previous.virtual_address + previous.memory_size;
                if segment.virtual_address < previous_end && previous.virtual_address < memory_end {
                    return Err("ELF overlapping segments");
                }
            }
            result.segments[result.count] = segment;
            result.count += 1;
        }
        // Our kernel's entry point must be in the file-backed part of an executable
        // segment, not its future zero-filled tail. The sum is safe after the memsz check.
        if !result.segments[..result.count].iter().any(|segment| {
            segment.flags & 1 != 0
                && result.entry >= segment.virtual_address
                && result.entry < segment.virtual_address + segment.file_size
        }) {
            return Err("ELF entry outside file-backed executable segment");
        }
        Ok(result)
    }
}
