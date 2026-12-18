#!/usr/bin/env bash

# env находит Bash через PATH. Скрипту нужны его BASH_SOURCE и pipefail.
# -e останавливает выполнение при ошибке команды, -u при незаданной переменной.
# pipefail позволяет заметить ошибку любой команды конвейера.
# При неудачной сборке не продолжаем копирование загрузочного файла.
set -euo pipefail

# BASH_SOURCE[0] содержит путь к этому скрипту, dirname берёт его каталог.
# Переходим в корень проекта, чтобы относительные пути не зависели от места запуска.
cd -- "$(dirname -- "${BASH_SOURCE[0]}")"

# --locked сохраняет выбор пакетов из Cargo.lock, --release включает оптимизацию.
# --target создаёт приложение прошивки UEFI, а не Linux; -p выбирает bootloader.
cargo build --locked --release --target x86_64-unknown-uefi -p bootloader

# cargo rustc передаёт параметры после -- только выбранному пакету kernel.
# Цель unknown-none собирает ELF без ОС, а -T выбирает наш сценарий компоновки.
# static создаёт код для фиксированных адресов, code-model=kernel допускает
# адреса в верхних 2 ГиБ пространства x86-64, выбранные в kernel/linker.ld.
# Эти параметры не меняют сборку EFI-приложения.
cargo rustc --locked --release --target x86_64-unknown-none -p kernel -- \
    -C link-arg=-Tkernel/linker.ld -C relocation-model=static -C code-model=kernel

# QEMU показывает build/esp гостю как FAT-диск; -p создаёт промежуточные каталоги.
mkdir -p build/esp/EFI/BOOT

# OVMF ищет приложение x86-64 по резервному пути EFI/BOOT/BOOTX64.EFI.
# Менять файлы этого диска можно только при остановленной виртуальной машине.
cp target/x86_64-unknown-uefi/release/bootloader.efi build/esp/EFI/BOOT/BOOTX64.EFI

# Конфигурация лежит в корне тома; загрузчик открывает её по пути \BOOT.CFG.
# Это отдельный файл диска, его содержимое не встраивается в EFI-приложение.
cp BOOT.CFG build/esp/BOOT.CFG

# Обычный ELF-файл кладём рядом с конфигурацией, без преобразования в EFI.
# Загрузчик читает его по пути \KERNEL.ELF, но пока не исполняет.
cp target/x86_64-unknown-none/release/kernel build/esp/KERNEL.ELF
