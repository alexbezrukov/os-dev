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
git switch 04-kernel-elf-build
```

Скачайте репозиторий один раз. В этой копии переключайте `git switch` на ветку
нужной статьи, сохранив собственные правки перед переключением.
Эта ветка: `04-kernel-elf-build`. Команды ниже выполняйте из корня проекта.

## Статья 04: сборка ELF-ядра

Ветка `04-kernel-elf-build` продолжает `03-uefi-file-reading`.
Нужны Rust 1.94.1 с целями `x86_64-unknown-uefi` и `x86_64-unknown-none`, Cargo,
QEMU и OVMF из статьи 00. Внешних зависимостей у загрузчика и ядра нет.
Цели перечислены в `rust-toolchain.toml`; rustup устанавливает их при выборе
инструментария проекта.

Из корня проекта, при остановленной виртуальной машине:

```sh
./build.sh
./run.sh
```

Скрипт собирает два отдельных исполняемых файла. EFI-приложение попадает
в `build/esp/EFI/BOOT/BOOTX64.EFI`, а ELF-ядро в `build/esp/KERNEL.ELF`.
Содержимое `BOOT.CFG` по-прежнему копируется в корень `build/esp/`.
Параметры `-Tkernel/linker.ld`, `relocation-model=static` и `code-model=kernel`
применяются только к пакету `kernel`; EFI-приложение сохраняет свою цель сборки.

Загрузчик показывает конфигурацию, затем читает `\KERNEL.ELF` и сообщает число
прочитанных байтов. Ядро ещё не запускается: разбор ELF, размещение сегментов
в памяти и передача управления появятся в следующих главах. После сообщения
приложение ждёт клавишу и возвращает управление прошивке.

Конфигурация ограничена 128 байтами: печатный ASCII, CR и LF; пустой файл допустим.
Для полного ELF-файла выделен отдельный стековый буфер на 16 КиБ; превышение
любого лимита возвращает ошибку, а не усечённый результат. Для ядра пока
проверяется только успешное чтение целиком, не формат или возможность запуска.
Редактируйте исходный `BOOT.CFG`, затем повторяйте сборку только при остановленном
QEMU. Не меняйте `build/esp/`, пока гость работает. Диск подключён только для чтения.
