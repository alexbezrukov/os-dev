//! Приложение прошивки: вывести приглашение, дождаться клавиши и вернуться в OVMF.

// Используем core без автоматического подключения стандартной библиотеки std.
#![no_std]
// Приложение начинает прошивка через efi_main; обычный запуск Rust main не нужен.
#![no_main]

// В этом модуле описано расположение таблиц UEFI и типы вызываемых функций.
mod efi;

use core::{mem::size_of, panic::PanicInfo, ptr};
use efi::{Handle, InputKey, Status, SystemTable, INVALID_PARAMETER, NOT_READY, SUCCESS};

// Только ASCII: числовой код каждого байта можно перенести в один u16.
// Для произвольного текста UTF-8 такое расширение байтов не подходит.
// \r возвращает курсор в начало строки, \n переводит его на следующую.
const MESSAGE: &[u8] = b"Hello, world!\r\nPress a key to return to firmware.\r\n";

/// Прошивка передаёт дескриптор приложения и адрес системной таблицы UEFI.
/// Условия вызова: ненулевые указатели должны вести к доступным, выровненным
/// таблицам и протоколам UEFI. Проверки ниже не доказывают доступность памяти.
// Сохраняем имя точки входа для компоновщика; efiapi задаёт соглашение вызова UEFI.
#[no_mangle]
pub unsafe extern "efiapi" fn efi_main(_handle: Handle, system: *mut SystemTable) -> Status {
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

    // Консоль читает u16 до первого нуля. Дополнительный элемент оставляем нулевым.
    let mut text = [0u16; MESSAGE.len() + 1];
    for (index, byte) in MESSAGE.iter().enumerate() {
        // Коды ASCII совпадают с кодами нужных нам 16-битных символов UEFI.
        text[index] = *byte as u16;
    }

    // Читаем адрес функции из протокола и передаём ей сам объект консоли (This).
    // Массив text живёт на нашем стеке до завершения синхронного вызова прошивки.
    let status = ((*output).output_string)(output, text.as_ptr());
    if status != SUCCESS {
        // Возвращаем исходный код прошивки, в том числе возможное предупреждение.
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
