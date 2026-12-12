//! Объявления таблиц адаптированы из boot/uefi/src/efi.rs нашей ОС.
//! Описываем используемые начала таблиц UEFI x64.
//! Нельзя удалять неиспользуемые поля: тогда следующие поля сменят свои адреса.

// Часть полей нужна только для сохранения расположения, поэтому не требует чтения.
#![allow(dead_code)]

use core::ffi::c_void;

// Непрозрачный дескриптор: передаём прошивке, но не читаем данные по его адресу.
pub type Handle = *mut c_void;
// Событие также непрозрачно: только передаём его службам UEFI.
pub type Event = *mut c_void;
// В UEFI x64 код результата занимает столько же места, сколько адрес: 64 бита.
pub type Status = usize;

pub const SUCCESS: Status = 0;
// Биты считаются от нуля: сдвиг единицы на 63 ставит только старший бит ошибки.
// Получаем 0x8000000000000000; суффикс usize задаёт разрядность до сдвига.
pub const ERROR_BIT: Status = 1usize << 63;
// Побитовое ИЛИ сохраняет старший бит и добавляет номер 2: неверный параметр.
pub const INVALID_PARAMETER: Status = ERROR_BIT | 2;
// Номер 6 со старшим битом ошибки: данных для чтения пока нет.
pub const NOT_READY: Status = ERROR_BIT | 6;
// Номер 4: размер файла не укладывается в выбранную нами границу.
pub const BAD_BUFFER_SIZE: Status = ERROR_BIT | 4;
// Номер 3: содержимое не поддерживается нашим ограниченным текстовым выводом.
pub const UNSUPPORTED: Status = ERROR_BIT | 3;

/// Идентификатор протокола: 16 байт, выравнивание 4, поля со смещениями 0, 4, 6, 8.
/// Числа и байты взяты из спецификации, а не вычислены из имени протокола.
#[repr(C)]
pub struct Guid(pub u32, pub u16, pub u16, pub [u8; 8]);

// Сведения о загруженном приложении, включая устройство, с которого оно прочитано.
pub const LOADED_IMAGE: Guid = Guid(
    0x5b1b31a1,
    0x9562,
    0x11d2,
    [0x8e, 0x3f, 0, 0xa0, 0xc9, 0x69, 0x72, 0x3b],
);
// Доступ к файловой системе конкретного устройства загрузки.
pub const FILE_SYSTEM: Guid = Guid(
    0x964e5b22,
    0x6459,
    0x11d2,
    [0x8e, 0x39, 0, 0xa0, 0xc9, 0x69, 0x72, 0x3b],
);

/// Общий заголовок таблиц UEFI, 24 байта. repr(C) сохраняет порядок и выравнивание.
#[repr(C)]
pub struct Header {
    pub signature: u64, // Смещение 0: подпись, определяющая вид таблицы.
    pub revision: u32,  // Смещение 8: версия интерфейса таблицы.
    pub size: u32,      // Смещение 12: размер всей таблицы, а не только заголовка.
    pub crc: u32,       // Смещение 16: контрольная сумма CRC32, здесь не пересчитывается.
    pub reserved: u32,  // Смещение 20: место, зарезервированное стандартом.
}

/// Системная таблица: прошивка передаёт её адрес вторым аргументом efi_main.
/// На x86-64 указатель и usize занимают 8 байт; полный размер этой структуры 120 байт.
#[repr(C)]
pub struct SystemTable {
    pub header: Header,     // 0: общий заголовок из 24 байт.
    pub vendor: *const u16, // 24: адрес имени производителя прошивки.
    pub revision: u32,      // 32: версия прошивки, не версия интерфейса в header.
    // repr(C) оставляет 4 байта выравнивания перед 8-байтовым console_in.
    pub console_in: Handle,      // 40: дескриптор устройства ввода.
    pub input: *mut TextInput,   // 48: адрес протокола текстового ввода.
    pub console_out: Handle,     // 56: дескриптор консоли вывода.
    pub output: *mut TextOutput, // 64: адрес её протокола; через него вызываем вывод.
    pub console_err: Handle,     // 72: дескриптор консоли сообщений об ошибках.
    pub error: Handle,           // 80: адрес её протокола, здесь не используем.
    pub runtime: Handle,         // 88: адрес служб времени работы ОС, пока не вызываем.
    pub boot: *mut BootServices, // 96: адрес таблицы загрузочных служб, включая ожидание и таймер.
    pub table_count: usize,      // 104: количество конфигурационных таблиц.
    pub tables: *const c_void,   // 112: адрес их массива, здесь не разбираем.
}

/// Начало текстового протокола, первые 16 байт. Его остальной хвост нам не нужен.
#[repr(C)]
pub struct TextOutput {
    // Смещение 0: адрес Reset. Не вызываем, но сохраняем занятое им место.
    pub reset: usize,
    // Смещение 8: функция вывода. This указывает на объект протокола,
    // второй аргумент на строку u16 с нулём в конце; результат содержит статус UEFI.
    pub output_string: unsafe extern "efiapi" fn(*mut Self, *const u16) -> Status,
}

/// Нажатие из очереди прошивки: два u16, выравнивание 2, всего 4 байта.
#[repr(C)]
pub struct InputKey {
    pub scan_code: u16,    // 0: код специальной клавиши UEFI, например стрелки.
    pub unicode_char: u16, // 2: 16-битный код символа, если у клавиши есть символ.
}

/// Протокол ввода: два адреса функций и событие, всего 24 байта, выравнивание 8.
#[repr(C)]
pub struct TextInput {
    pub reset: usize, // 0: Reset не вызываем, сохраняя очередь уже набранных клавиш.
    // 8: This указывает на протокол, второй аргумент на доступный для записи InputKey.
    pub read_key_stroke: unsafe extern "efiapi" fn(*mut Self, *mut InputKey) -> Status,
    pub wait_for_key: Event, // 16: событие готовности ввода, не адрес функции.
}

/// Начало таблицы загрузочных служб до SetWatchdogTimer, всего 264 байта.
/// Невызываемые адреса функций храним как usize, сохраняя их 8-байтовые позиции.
#[repr(C)]
pub struct BootServices {
    pub header: Header,
    // Следующие адреса сохраняют позиции служб приоритетов и работы с памятью.
    pub raise_tpl: usize,
    pub restore_tpl: usize,
    pub allocate_pages: usize,
    pub free_pages: usize,
    pub get_memory_map: usize,
    pub allocate_pool: usize,
    pub free_pool: usize,
    // Те же шесть 8-байтовых позиций, которые в главе 01 занимал массив events.
    pub create_event: usize, // 80: создание события, здесь не вызываем.
    pub set_timer: usize,    // 88: настройка события-таймера, здесь не вызываем.
    // 96: число событий, адрес массива событий и адрес для записи индекса готового.
    // Службе не нужен This. Она допустима на обычном уровне приложения UEFI.
    pub wait_for_event: unsafe extern "efiapi" fn(usize, *mut Event, *mut usize) -> Status,
    pub signal_event: usize, // 104: установка сигнала.
    pub close_event: usize,  // 112: закрытие события.
    pub check_event: usize,  // 120: проверка события.
    // Сохраняем все позиции до SetWatchdogTimer, даже если соответствующие службы не вызываем.
    pub install_protocol: usize,
    pub reinstall_protocol: usize,
    pub uninstall_protocol: usize,
    // 152: дескриптор объекта, адрес GUID и адрес переменной для результата.
    // This не нужен; указатель интерфейса записывает прошивка.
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
    // Смещение Stall: 24 байта заголовка + 28 позиций * 8 байт = 248 байт.
    // Единственный аргумент задаёт микросекунды; указатель This не передаётся.
    pub stall: unsafe extern "efiapi" fn(usize) -> Status,
    // 256: таймаут в секундах, код причины, размер данных в байтах, адрес строки u16.
    // Нулевой таймаут отключает сторожевой таймер; остальные параметры не используем.
    pub watchdog: unsafe extern "efiapi" fn(usize, u64, usize, *const u16) -> Status,
}

// Проверяем при компиляции смещение поля, по которому читаем адрес загрузочных служб.
// Изменение раскладки остановит сборку, но содержимое памяти этот assert не проверяет.
const _: () = {
    assert!(core::mem::offset_of!(SystemTable, boot) == 96);
};

/// Начало LoadedImage до DeviceHandle включительно, 32 байта, выравнивание 8.
/// Остальные поля не читаем. Объявление адаптировано из существующего загрузчика.
#[repr(C)]
pub struct LoadedImage {
    pub revision: u32,            // 0: версия протокола; далее 4 байта выравнивания.
    pub parent: Handle,           // 8: дескриптор приложения, запустившего нас.
    pub system: *mut SystemTable, // 16: системная таблица прошивки.
    pub device: Handle,           // 24: устройство, с которого загружен наш EFI-файл.
}

/// Simple File System: версия и функция получения корневого каталога, 16 байт.
#[repr(C)]
pub struct FileSystem {
    pub revision: u64, // 0: версия протокола, не адрес функции.
    // 8: This и адрес переменной для указателя на открытый корневой каталог.
    pub open_volume: unsafe extern "efiapi" fn(*mut Self, *mut *mut File) -> Status,
}

/// Начало File Protocol до Read включительно, 40 байт, выравнивание 8.
/// Один интерфейс представляет открытый файл или открытый каталог.
#[repr(C)]
pub struct File {
    pub revision: u64, // 0: версия протокола.
    // 8: This каталога, результат, путь u16 с нулём, режим u64, атрибуты u64.
    pub open: unsafe extern "efiapi" fn(*mut Self, *mut *mut Self, *const u16, u64, u64) -> Status,
    // 16: закрывает именно этот открытый файл или каталог; далее указатель недействителен.
    pub close: unsafe extern "efiapi" fn(*mut Self) -> Status,
    pub delete: usize, // 24: не вызываем, но сохраняем место перед Read.
    // 32: This, адрес размера usize в байтах и доступный для записи буфер.
    // Размер перед вызовом задаёт вместимость; после успеха содержит число прочитанных байтов.
    pub read: unsafe extern "efiapi" fn(*mut Self, *mut usize, *mut u8) -> Status,
}
