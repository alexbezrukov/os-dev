# An educational operating system in Rust

**English** | [Русский](README.ru.md)

Code for Alexey Bezrukov's step-by-step series on x86-64 booting through UEFI.
For developers who know basic Rust and want to follow the path from firmware
calls to validating a kernel executable by reading and running a small project.
Each chapter explains the interfaces it uses and connects them to an observable
result in QEMU.

## Start here

You need basic Rust (types, pointers, `Result`, and `unsafe`), Git, and terminal
skills. The articles use Ubuntu 26.04 x86-64 with a graphical desktop.
QEMU models a separate computer; OVMF supplies its UEFI firmware.
Rust 1.94.1 and the compilation targets are pinned in `rust-toolchain.toml`.
[Chapter 00](https://alexbezrukov.com/en/blog/rust-os-environment)
covers tool installation; start there if this is your first visit.

This is an educational virtual-machine project. Chapters 00–05 take the bootloader
to ELF header validation; they do not yet place segments in memory or run the kernel.
Memory management, user programs, drivers, and networking are not implemented in
these branches. This is not a usable operating system or a guide to replacing your
host computer's boot setup.

## Chapters and code

Each branch contains the completed code for its chapter. Follow the articles in
order for the full explanation, or choose the matching branch for a specific example.
The shared code tree has English comments; the articles and this guide are
available in both languages.

| Chapter and branch | Outcome | Articles |
| --- | --- | --- |
| [00 — Environment](https://github.com/alexbezrukov/os-dev/tree/00-environment) | Run OVMF in QEMU with an empty boot disk. | [EN](https://alexbezrukov.com/en/blog/rust-os-environment) · [RU](https://alexbezrukov.com/blog/gotovim-okruzhenie-dlya-razrabotki-os-na-rust) |
| [01 — First UEFI application](https://github.com/alexbezrukov/os-dev/tree/01-uefi-hello-world) | Print text, wait five seconds, and return to firmware. | [EN](https://alexbezrukov.com/en/blog/rust-uefi-hello-world) · [RU](https://alexbezrukov.com/blog/uefi-hello-world) |
| [02 — Keyboard input and events](https://github.com/alexbezrukov/os-dev/tree/02-uefi-keyboard-events) | Wait for keyboard input through a firmware event. | [EN](https://alexbezrukov.com/en/blog/uefi-keyboard-events) · [RU](https://alexbezrukov.com/blog/uefi-keyboard-events) |
| [03 — Reading a file through UEFI](https://github.com/alexbezrukov/os-dev/tree/03-uefi-file-reading) | Read and display BOOT.CFG from the boot volume. | [EN](https://alexbezrukov.com/en/blog/uefi-file-reading) · [RU](https://alexbezrukov.com/blog/uefi-file-reading) |
| [04 — Building a kernel ELF](https://github.com/alexbezrukov/os-dev/tree/04-kernel-elf-build) | Build a separate kernel ELF and read its bytes. | [EN](https://alexbezrukov.com/en/blog/kernel-elf-build) · [RU](https://alexbezrukov.com/blog/kernel-elf-build) |
| [05 — Validating ELF headers](https://github.com/alexbezrukov/os-dev/tree/05-elf-headers) | Validate ELF64 headers and print a segment plan. | [EN](https://alexbezrukov.com/en/blog/elf-headers) · [RU](https://alexbezrukov.com/blog/elf-headers) |

## Get the code and select a chapter

```sh
git clone https://github.com/alexbezrukov/os-dev.git
cd os-dev
git switch 04-kernel-elf-build
```

Clone once, then use `git switch` in the same checkout to select another chapter.
Save your own edits before switching branches.
This branch is `04-kernel-elf-build`. Run the commands below from the project root.

## Chapter 04: building a kernel ELF

This branch continues `03-uefi-file-reading`. You need Rust 1.94.1 with the
`x86_64-unknown-uefi` and `x86_64-unknown-none` targets, Cargo, QEMU, and OVMF
from chapter 00. The bootloader and kernel have no third-party dependencies.
`rust-toolchain.toml` lists both targets; rustup installs them when selecting
the project toolchain.

From the project root, with the virtual machine stopped:

```sh
./build.sh
./run.sh
```

The script builds two separate executables. The EFI application goes to
`build/esp/EFI/BOOT/BOOTX64.EFI`, and the kernel ELF goes to `build/esp/KERNEL.ELF`.
It still copies `BOOT.CFG` to the root of `build/esp/`.
`-Tkernel/linker.ld`, `relocation-model=static`, and `code-model=kernel` apply
only to the `kernel` package; the EFI application keeps its own build target.

The bootloader displays the configuration, reads `\KERNEL.ELF`, and reports its
byte count. It does not run the kernel: ELF parsing, segment placement, and control
transfer are later steps. It then waits for a key and returns to the firmware.

Configuration is limited to 128 bytes: printable ASCII, CR, and LF; an empty file
is valid. A separate 16 KiB stack buffer holds the complete ELF file. Exceeding
either limit returns an error rather than a truncated result. At this stage,
reading the entire kernel file successfully is the only check; its format and
executability are not validated.
Edit the source `BOOT.CFG` and rebuild only while QEMU is stopped. Do not edit
`build/esp/` while the guest is running. The disk is attached read-only.
