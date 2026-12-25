# Учебная ОС на Rust

[English](README.md) | **Русский**

Код пошаговой серии Алексея Безрукова об устройстве загрузки x86-64 через UEFI.
Для разработчиков, которые знают основы Rust и хотят проследить путь от вызова
прошивки до проверки исполняемого файла ядра, читая и запуская небольшой проект.
Каждая глава объясняет используемые интерфейсы и связывает их с наблюдаемым
результатом в QEMU.

## С чего начать

Нужны базовые знания Rust (типы, указатели, `Result`, `unsafe`), Git и терминала.
Команды статей рассчитаны на Ubuntu 26.04 x86-64 с графическим рабочим столом.
QEMU моделирует отдельный компьютер, OVMF предоставляет ему прошивку UEFI.
Rust 1.94.1 и цели компиляции зафиксированы в `rust-toolchain.toml`.
[Глава 00](https://alexbezrukov.com/blog/gotovim-okruzhenie-dlya-razrabotki-os-na-rust)
содержит установку инструментов; при первом знакомстве начните с неё.

Это учебный проект для виртуальной машины. Главы 00–05 доводят загрузчик
до проверки заголовков ELF, но ещё не размещают сегменты и не запускают ядро.
Управление памятью, пользовательские программы, драйверы и сеть не реализованы
в этих ветках. Не используйте проект как готовую ОС или инструкцию по замене
загрузки основного компьютера.

## Главы и код

Каждая ветка содержит готовое состояние к концу своей главы. Для чтения серии
переходите по порядку; для отдельного примера выбирайте его ветку.
Комментарии к общему дереву кода написаны по-английски; статьи и это руководство
доступны на обоих языках.

| Глава и ветка | Результат | Статьи |
| --- | --- | --- |
| [00 — Окружение](https://github.com/alexbezrukov/os-dev/tree/00-environment) | Запустить OVMF в QEMU с пустым загрузочным диском. | [EN](https://alexbezrukov.com/en/blog/rust-os-environment) · [RU](https://alexbezrukov.com/blog/gotovim-okruzhenie-dlya-razrabotki-os-na-rust) |
| [01 — Первое UEFI-приложение](https://github.com/alexbezrukov/os-dev/tree/01-uefi-hello-world) | Вывести текст, подождать пять секунд и вернуться в прошивку. | [EN](https://alexbezrukov.com/en/blog/rust-uefi-hello-world) · [RU](https://alexbezrukov.com/blog/uefi-hello-world) |
| [02 — Клавиатура и события](https://github.com/alexbezrukov/os-dev/tree/02-uefi-keyboard-events) | Дождаться клавиши через событие прошивки. | [EN](https://alexbezrukov.com/en/blog/uefi-keyboard-events) · [RU](https://alexbezrukov.com/blog/uefi-keyboard-events) |
| [03 — Чтение файла через UEFI](https://github.com/alexbezrukov/os-dev/tree/03-uefi-file-reading) | Прочитать и показать BOOT.CFG с загрузочного тома. | [EN](https://alexbezrukov.com/en/blog/uefi-file-reading) · [RU](https://alexbezrukov.com/blog/uefi-file-reading) |
| [04 — Сборка ELF-ядра](https://github.com/alexbezrukov/os-dev/tree/04-kernel-elf-build) | Собрать отдельное ELF-ядро и прочитать его байты. | [EN](https://alexbezrukov.com/en/blog/kernel-elf-build) · [RU](https://alexbezrukov.com/blog/kernel-elf-build) |
| [05 — Проверка заголовков ELF](https://github.com/alexbezrukov/os-dev/tree/05-elf-headers) | Проверить заголовки ELF64 и вывести план сегментов. | [EN](https://alexbezrukov.com/en/blog/elf-headers) · [RU](https://alexbezrukov.com/blog/elf-headers) |

## Скачать и выбрать главу

```sh
git clone https://github.com/alexbezrukov/os-dev.git
cd os-dev
git switch 02-uefi-keyboard-events
```

Скачайте репозиторий один раз. В этой копии переключайте `git switch` на ветку
нужной статьи, сохранив собственные правки перед переключением.
Эта ветка: `02-uefi-keyboard-events`. Команды ниже выполняйте из корня проекта.

## Статья 02: клавиатура и события UEFI

Ветка `02-uefi-keyboard-events` продолжает `01-uefi-hello-world`. Для сборки нужны
Rust 1.94.1 с целью `x86_64-unknown-uefi` и Cargo. Для запуска нужны QEMU и OVMF
из статьи 00. Внешних зависимостей у загрузчика нет.

Из корня проекта, при остановленной виртуальной машине:

```sh
./build.sh
./run.sh
```

Скрипт сборки создаёт `bootloader.efi` и копирует его в
`build/esp/EFI/BOOT/BOOTX64.EFI`. Приложение выводит `Hello, world!` и
`Press a key to return to firmware.`. Нажмите, например, `A` в окне QEMU:
приложение прочитает клавишу и вернёт управление прошивке. До нажатия оно ожидает
события ввода вместо пятисекундной задержки. Отдельное нажатие Shift или Ctrl
может не дать символа и не завершить ожидание.

Используются собственные объявления `TextInput`, `InputKey`, `WaitForEvent` и
`SetWatchdogTimer`. Сторожевой таймер отключён перед ожиданием. Ввод по-прежнему
обрабатывает прошивка, собственного драйвера клавиатуры и ядра пока нет.
Очередь уже набранных клавиш не очищается: накопленное нажатие тоже завершит
приложение. Не меняйте `build/esp/`, пока QEMU работает. Для остановки закройте
окно QEMU; если приложение попало в аварийный цикл, также остановите гостя вручную.
