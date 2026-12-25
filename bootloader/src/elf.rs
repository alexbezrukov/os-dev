//! Проверяем описание ядра, не обращаясь к адресам, записанным внутри файла.
//! Адаптация boot/protocol/src/elf.rs нашей ОС: пока без выделения страниц,
//! разбора секций и подготовки отображений памяти.

// shortcut: не более 16 программных заголовков, для большего ядра расширим лимит.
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

// Числа читаем из байтов, без разыменования указателей на структуры ELF.
// Условия вызова: весь диапазон поля уже проверен вызывающим кодом.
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
    /// Принимаем только поддержанное подмножество ELF64 для нашего ядра x86-64.
    /// Результат содержит числа и размеры, а не указатели или разрешение запуска.
    pub fn parse(bytes: &[u8]) -> Result<Self, &'static str> {
        // || вычисляется слева направо и останавливается на первом true.
        // Поэтому короткий файл отвергается до чтения любого поля заголовка.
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
        // ELF64_Phdr занимает 56 байт. Расширенную нумерацию не поддерживаем.
        if offset < 64 || u16_at(bytes, 54) != 56 || !(1..=MAX_HEADERS).contains(&count) {
            return Err("ELF program table shape");
        }
        // Умножение безопасно: count уже ограничен 16. Смещение из файла
        // может быть любым u64, поэтому сложение обязательно проверяем отдельно.
        let end = offset
            .checked_add((count * 56) as u64)
            .ok_or("ELF program table overflow")?;
        if end > bytes.len() as u64 {
            return Err("ELF truncated program table");
        }
        // Цель загрузчика 64-битная; offset <= end <= длина реального среза.
        let offset = offset as usize;
        let mut result = Self {
            entry: u64_at(bytes, 24),
            count: 0,
            segments: [Segment::default(); MAX_HEADERS],
        };

        for index in 0..count {
            // Весь диапазон таблицы проверен выше, каждый элемент имеет 56 байт.
            let start = offset + index * 56;
            let header = &bytes[start..start + 56];
            match u32_at(header, 0) {
                0 => continue, // PT_NULL не описывает загружаемую область.
                1 => (),       // PT_LOAD задаёт сегмент для размещения в памяти.
                _ => return Err("ELF unsupported program type"),
            }
            let segment = Segment {
                flags: u32_at(header, 4),
                offset: u64_at(header, 8),
                virtual_address: u64_at(header, 16),
                // p_paddr по смещению 24 не используем: память выберем в главе 06.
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
            // Наш linker.ld помещает ядро в верхние 2 ГиБ. Проверяем этот договор,
            // а не любой допустимый для ELF виртуальный адрес.
            if segment.virtual_address < 0xffff_ffff_8000_0000 {
                return Err("ELF segment outside kernel range");
            }
            // PF_R=4, PF_W=2, PF_X=1. Принимаем только эти биты, требуем чтение
            // и запрещаем одновременную запись и исполнение в нашем ядре.
            if segment.flags & !7 != 0 || segment.flags & 4 == 0 || segment.flags & 3 == 3 {
                return Err("ELF segment flags");
            }
            // 0 и 1 означают отсутствие требований к выравниванию. Для остальных
            // значений ELF требует степень двойки и равенство остатков адреса/смещения.
            if segment.align > 1
                && (!segment.align.is_power_of_two()
                    || segment.virtual_address % segment.align != segment.offset % segment.align)
            {
                return Err("ELF segment alignment");
            }
            for previous in &result.segments[..result.count] {
                // Концы предыдущих сегментов уже прошли checked_add.
                let previous_end = previous.virtual_address + previous.memory_size;
                if segment.virtual_address < previous_end && previous.virtual_address < memory_end {
                    return Err("ELF overlapping segments");
                }
            }
            result.segments[result.count] = segment;
            result.count += 1;
        }
        // Точка входа нашего ядра должна лежать в файловой части исполняемого
        // сегмента, а не в будущем нулевом хвосте. Сумма безопасна после memsz.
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
