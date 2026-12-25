//! Показываем BOOT.CFG, проверяем заголовки KERNEL.ELF и ждём клавишу.

// Используем core без автоматического подключения стандартной библиотеки std.
#![no_std]
// Приложение начинает прошивка через efi_main; обычный запуск Rust main не нужен.
#![no_main]

// В этом модуле описано расположение таблиц UEFI и типы вызываемых функций.
mod efi;
mod elf;

use core::{mem::size_of, panic::PanicInfo, ptr};
use efi::{
    File, FileSystem, Guid, Handle, InputKey, LoadedImage, Status, SystemTable, TextOutput,
    BAD_BUFFER_SIZE, FILE_SYSTEM, INVALID_PARAMETER, LOADED_IMAGE, NOT_READY, SUCCESS, UNSUPPORTED,
};

// Ограничение относится к данным файла, а не к завершающему нулю консоли.
const CONFIG_LIMIT: usize = 128;
// Обратная косая черта задаёт корень тома, а не каталог EFI/BOOT приложения.
// Каждый символ пути занимает u16; последний ноль завершает строку UEFI.
const CONFIG_PATH: [u16; 10] = [92, 66, 79, 79, 84, 46, 67, 70, 71, 0];
// shortcut: ядро ограничено 16 КиБ, при росте файла перейдём к выделению страниц.
// Сейчас этот размер вмещает весь ELF, включая заголовки и выравнивание секций.
const KERNEL_LIMIT: usize = 16 * 1024;
// Путь \KERNEL.ELF задаём тем же массивом кодовых единиц UTF-16 с нулём в конце.
const KERNEL_PATH: [u16; 12] = [92, 75, 69, 82, 78, 69, 76, 46, 69, 76, 70, 0];

/// Прошивка передаёт дескриптор приложения и адрес системной таблицы UEFI.
/// Условия вызова: ненулевые указатели должны вести к доступным, выровненным
/// таблицам и протоколам UEFI. Проверки ниже не доказывают доступность памяти.
// Сохраняем имя точки входа для компоновщика; efiapi задаёт соглашение вызова UEFI.
#[no_mangle]
pub unsafe extern "efiapi" fn efi_main(handle: Handle, system: *mut SystemTable) -> Status {
    // Нулевой адрес нельзя разыменовывать, поэтому проверяем его до чтения полей.
    if system.is_null() {
        return INVALID_PARAMETER;
    }

    // Подпись 0x5453595320494249 обозначает системную таблицу: байты "IBI SYST".
    // Требуем достаточный размер для наших полей и версию интерфейса не ниже 2.0.
    // 0x20000 содержит 2 в старшей 16-битной половине номера версии и 0 в младшей.
    if (*system).header.signature != 0x5453595320494249
        || (*system).header.size < size_of::<SystemTable>() as u32
        || (*system).header.revision < 0x20000
    {
        return INVALID_PARAMETER;
    }

    // Объекты интерфейсов принадлежат прошивке; получаем их адреса для вызовов.
    let input = (*system).input;
    let output = (*system).output;
    let boot = (*system).boot;
    if input.is_null() || output.is_null() || boot.is_null() {
        return INVALID_PARAMETER;
    }

    // Подпись "BOOTSERV" отличает таблицу загрузочных служб от других таблиц.
    // Проверяем длину только используемого начала, до SetWatchdogTimer включительно.
    if (*boot).header.signature != 0x56524553544f4f42
        || (*boot).header.size < size_of::<efi::BootServices>() as u32
    {
        return INVALID_PARAMETER;
    }

    // Событие создано прошивкой вместе с протоколом; не создаём и не закрываем его.
    // Массив содержит одно непрозрачное значение, а не копию объекта события.
    let mut events = [(*input).wait_for_key];
    if events[0].is_null() {
        return INVALID_PARAMETER;
    }

    // Прошивка ограничивает время загрузочного приложения сторожевым таймером.
    // Таймаут 0 отключает его, чтобы пользователь мог не спешить с клавишей.
    // Строку диагностики не передаём: размер 0, адрес null. This не требуется.
    let status = ((*boot).watchdog)(0, 0, 0, ptr::null());
    if status != SUCCESS {
        return status;
    }

    let mut config = [0u8; CONFIG_LIMIT];
    let status = match read_file(handle, boot, &CONFIG_PATH, &mut config) {
        Ok(length) => {
            // Сначала проверяем весь файл, чтобы не показать лишь начало неверного текста.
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
        // Пытаемся сообщить об ошибке, сохраняя исходный статус операции.
        let _ = output_ascii(output, b"\nBOOT.CFG: read or display failed.\n");
        return status;
    }

    // Байты ELF не являются текстом: читаем их в отдельный буфер для разбора.
    // Буфер принадлежит стеку приложения; из него не вызываем функции ядра.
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

    // Передаём только прочитанные байты, без незаполненного хвоста массива.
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

    // Прошивка записывает нажатие в наш 4-байтовый объект, не сохраняет его адрес.
    // Поля пока не выводим: нам достаточно факта успешного чтения любой клавиши.
    let mut key = InputKey {
        scan_code: 0,
        unicode_char: 0,
    };

    loop {
        // Сначала пробуем взять уже накопленную клавишу из очереди консоли.
        let status = ((*input).read_key_stroke)(input, &mut key);
        if status != NOT_READY {
            // SUCCESS завершает приложение; другие статусы возвращаем без подмены.
            return status;
        }

        // Очередь пуста: отдаём ожидание прошивке вместо частого опроса из нашего кода.
        // Индекс относится к массиву events; при успехе здесь возможен только 0.
        let mut index = 0;
        let status = ((*boot).wait_for_event)(events.len(), events.as_mut_ptr(), &mut index);
        if status != SUCCESS {
            return status;
        }
        // Событие не содержит клавишу. После пробуждения читаем очередь ещё раз;
        // если ReadKeyStroke снова вернёт NOT_READY, повторим ожидание.
    }
}

/// Получаем интерфейс нужного вида у конкретного объекта прошивки.
/// Условия вызова: boot и handle получены от живой прошивки, GUID соответствует T.
/// Ненулевой адрес не доказывает правильность типа, её обеспечивает выбор GUID.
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

/// Находим том через LoadedImage и закрываем все успешно открытые объекты.
/// Условия вызова: handle и boot принадлежат текущему приложению до ExitBootServices.
/// path содержит путь UEFI с завершающим нулём и живёт до возврата функции.
/// buffer задаёт максимально допустимый размер файла и принимает его байты.
unsafe fn read_file(
    handle: Handle,
    boot: *mut efi::BootServices,
    path: &[u16],
    buffer: &mut [u8],
) -> Result<usize, Status> {
    // Адаптация цепочки LoadedImage → device → FileSystem из нашей ОС.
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
    // 1 означает EFI_FILE_MODE_READ, 0 атрибутов: файл не создаём и не меняем.
    let status = ((*root).open)(root, &mut file, path.as_ptr(), 1, 0);
    let result = if status != SUCCESS {
        Err(status)
    } else if file.is_null() {
        Err(INVALID_PARAMETER)
    } else {
        let result = read_bounded(file, buffer);
        // Даже при ошибке чтения освобождаем открытый файл, затем корневой каталог.
        let status = ((*file).close)(file);
        if result.is_ok() && status != SUCCESS {
            Err(status)
        } else {
            result
        }
    };
    let status = ((*root).close)(root);
    // Ошибка Close не должна скрывать более раннюю ошибку открытия или чтения.
    if result.is_ok() && status != SUCCESS {
        Err(status)
    } else {
        result
    }
}

/// Читаем без выделения страниц и запроса метаданных в переданный буфер на стеке.
/// Условия вызова: file обозначает обычный открытый файл в режиме чтения.
unsafe fn read_bounded(file: *mut File, buffer: &mut [u8]) -> Result<usize, Status> {
    let mut done = 0;
    while done < buffer.len() {
        let remaining = buffer.len() - done;
        let mut amount = remaining;
        // После каждого Read позиция файла продвигается на прочитанное число байтов.
        // add(done) остаётся внутри buffer, размер запроса равен оставшемуся месту.
        let status = ((*file).read)(file, &mut amount, buffer.as_mut_ptr().add(done));
        if status != SUCCESS {
            return Err(status);
        }
        if amount > remaining {
            return Err(INVALID_PARAMETER);
        }
        if amount == 0 {
            // Ноль после успешного чтения обычного файла означает конец файла.
            return Ok(done);
        }
        done += amount;
    }

    // Полный буфер ещё не означает конец файла: проверяем отдельным байтом.
    // Этот байт не попадает в buffer и не выводится при превышении лимита.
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

/// Переводим число байтов в десятичные ASCII-цифры без выделения памяти.
/// Условия вызова: output обозначает живую консоль прошивки.
unsafe fn output_number(output: *mut TextOutput, mut number: usize) -> Status {
    // Максимум для 64-битного usize содержит 20 десятичных цифр.
    let mut digits = [0u8; 20];
    let mut start = digits.len();
    loop {
        start -= 1;
        // Остаток даёт последнюю цифру, деление убирает её; заполняем справа налево.
        digits[start] = b'0' + (number % 10) as u8;
        number /= 10;
        if number == 0 {
            break;
        }
    }
    output_ascii(output, &digits[start..])
}

/// Печатаем проверенный план; адреса остаются числами, память по ним не трогаем.
/// Условия вызова: output обозначает живую консоль прошивки.
unsafe fn output_elf(output: *mut TextOutput, description: &elf::Elf) -> Status {
    // Result позволяет сразу вернуть исходную ошибку консоли через оператор ?.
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
            // Маски 4, 2 и 1 выбирают биты чтения, записи и исполнения.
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

/// Печатаем u64 как 0x и 16 шестнадцатеричных цифр, включая ведущие нули.
/// Условия вызова: output обозначает живую консоль прошивки.
unsafe fn output_hex(output: *mut TextOutput, number: u64) -> Status {
    let mut text = *b"0x0000000000000000";
    for index in 0..16 {
        // Одна цифра кодирует четыре бита. Сначала берём биты 60..63,
        // затем 56..59 и так до 0..3. Маска 15 (1111 в двоичной записи)
        // оставляет только младшие четыре бита после сдвига.
        let digit = ((number >> ((15 - index) * 4)) & 15) as usize;
        text[2 + index] = b"0123456789abcdef"[digit];
    }
    output_ascii(output, &text)
}

/// Выводим проверенный ASCII: печатные символы, CR и LF, не произвольный UTF-8.
/// Условия вызова: output обозначает живую консоль, bytes содержит только этот набор.
unsafe fn output_ascii(output: *mut TextOutput, bytes: &[u8]) -> Status {
    // По одному символу: LF превращаем в CR+LF, каждому вызову добавляем ноль.
    // Три u16 достаточно для пары CR/LF и завершающего нуля; буфер жив до возврата.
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

// Для no_std предоставляем свой аварийный путь, который не возвращает управление.
// Не вызываем консоль: паника могла произойти до получения исправных интерфейсов.
#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {
        // PAUSE даёт процессору подсказку о циклическом ожидании, но не выключает его.
        // Это не задержка на заданное время; после отключения watchdog сбой сам не перезапустит гостя.
        core::hint::spin_loop();
    }
}
