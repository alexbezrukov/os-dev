//! Отдельное ядро без служб прошивки; загрузчик пока только читает его ELF-файл.

// Для цели без операционной системы доступны core и наши собственные функции.
#![no_std]
// Начало выполнения задаёт linker.ld, стандартного Rust main здесь нет.
#![no_main]

use core::panic::PanicInfo;

// Сохраняем имя символа для ENTRY и помещаем функцию в секцию, которую удержит KEEP.
// extern "C" у x86_64-unknown-none использует System V ABI, а не UEFI efiapi.
// Будущий загрузчик должен подготовить память и стек до передачи управления.
#[no_mangle]
#[link_section = ".text.kernel_main"]
pub extern "C" fn kernel_main() -> ! {
    loop {
        // PAUSE подсказывает процессору, что это ожидание; выполнение не прекращается.
        core::hint::spin_loop();
    }
}

// Без std обработчик паники определяем сами; готового вывода у ядра ещё нет.
#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {
        core::hint::spin_loop();
    }
}
