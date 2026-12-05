# Разработка ОС на Rust

Код серии о создании учебной ОС для x86-64 с загрузкой через UEFI.
Репозиторий: [alexbezrukov/os-dev](https://github.com/alexbezrukov/os-dev).
Каждой статье соответствует отдельная ветка с кодом.

## Требования

- Linux x86-64; окружение подготовлено на Ubuntu 26.04.1 LTS.
- Git и rustup.
- Rust 1.94.1, target `x86_64-unknown-uefi`.
- QEMU 10.2.1 с графическим интерфейсом.
- Пакет OVMF `2025.11-3ubuntu7.4` с файлами
  `/usr/share/OVMF/OVMF_CODE_4M.fd` и `/usr/share/OVMF/OVMF_VARS_4M.fd`.

Для Ubuntu 26.04:

```sh
sudo apt-get update
sudo apt-get install git curl ca-certificates qemu-system-x86 qemu-system-gui ovmf=2025.11-3ubuntu7.4
```

Rustup устанавливается по [официальной инструкции Rust](https://rust-lang.org/tools/install/).

## Скачать код статьи 00

В каталоге, где хотите хранить проект:

```sh
git clone https://github.com/alexbezrukov/os-dev.git
cd os-dev
git switch 00-environment
```

`git clone` скачивает репозиторий и создаёт каталог `os-dev`.
`cd` открывает его, а `git switch` выбирает код подготовительной статьи.
Далее команды выполняются из корня `os-dev`.

В этой ветке подготовлен запуск UEFI-прошивки в QEMU.
Собственный загрузчик и ядро появятся в следующих главах.

## Подготовить Rust

```sh
rustup toolchain install 1.94.1 --profile minimal --component rustfmt --target x86_64-unknown-uefi
```

Версия Rust закреплена в `rust-toolchain.toml`. Rust-пакетов и команды сборки
в этой главе ещё нет.

## Запуск

```sh
./run.sh
```

Скрипт сверяет файлы прошивки с `firmware.sha256`, создаёт пустой каталог
`build/esp/EFI/BOOT/` и копирует переменные прошивки в `build/OVMF_VARS_4M.fd`.
Системный файл CODE подключается только для чтения.

Машина использует `pc-q35-10.2`, программную эмуляцию TCG, один CPU `qemu64`
и 256 MiB памяти. Сеть отключена, serial направлен в терминал.

Поскольку `BOOTX64.EFI` пока отсутствует, OVMF сообщает
`No bootable option or device was found`. Нажмите любую клавишу, чтобы открыть
меню выбора загрузки. Для остановки закройте окно QEMU.

Рабочая копия VARS сохраняется между запусками. Для сброса настроек
после остановки QEMU:

```sh
rm build/OVMF_VARS_4M.fd
```

Не изменяйте содержимое `build/esp/`, пока QEMU работает.
Дополнительные аргументы передаются QEMU, например `./run.sh -display none`
для запуска без графического окна.
