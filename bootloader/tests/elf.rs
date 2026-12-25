//! Проверки парсера на реальном результате ./build.sh и изменённых копиях файла.
//! Запуск из корня: rustc --edition=2021 --test bootloader/tests/elf.rs
//! -o build/elf-tests && build/elf-tests

#[path = "../src/elf.rs"]
mod elf;

fn kernel() -> Vec<u8> {
    std::fs::read("build/esp/KERNEL.ELF").expect("сначала выполните ./build.sh")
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
    // Таблица секций не нужна парсеру, поэтому часть усечённых файлов допустима.
    // Главное: ни один короткий срез не вызывает panic или обращение вне границ.
    for length in 0..bytes.len() {
        let result = std::panic::catch_unwind(|| elf::Elf::parse(&bytes[..length]));
        assert!(result.is_ok(), "panic при длине {length}");
        if length < 4100 {
            assert!(
                result.unwrap().is_err(),
                "принят неполный сегмент: {length}"
            );
        }
    }
}

#[test]
fn rejects_unsupported_headers_and_table_overflow() {
    // Смещение, новое значение, размер поля. Копии реального ELF не сохраняем.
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
            "поле {offset}, значение {value}"
        );
    }
}

#[test]
fn rejects_bad_segments_and_entry() {
    let changes = [
        (0, 2, 4),
        (0, 0, 4), // неподдержанный тип или отсутствие LOAD
        (4, 7, 4),
        (4, 1, 4),
        (4, 13, 4), // права
        (8, u64::MAX, 8),
        (8, 16_000, 8), // выход за файл
        (16, 0x8000_0000, 8),
        (16, u64::MAX - 1, 8), // адрес и переполнение
        (32, 5, 8),
        (40, 0, 8), // filesz > memsz, пустой сегмент
        (48, 3, 8),
        (8, 4097, 8), // выравнивание
    ];
    for (offset, value, size) in changes {
        let mut bytes = kernel();
        let start = program_offset(&bytes);
        put(&mut bytes, start + offset, value, size);
        assert!(
            elf::Elf::parse(&bytes).is_err(),
            "поле Phdr {offset}, значение {value}"
        );
    }
    let mut bytes = kernel();
    put(&mut bytes, 24, 0xffff_ffff_8000_0004, 8);
    assert!(elf::Elf::parse(&bytes).is_err());
    // Точка входа не может попасть в нулевой хвост, даже если memsz его содержит.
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
    // Вторая запись указывает на ту же область, чтобы проверить пересечение.
    bytes[start + 56..start + 112].copy_from_slice(&header);
    put(&mut bytes, 56, 2, 2);
    assert!(elf::Elf::parse(&bytes).is_err());
}
