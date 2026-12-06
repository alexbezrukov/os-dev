#!/usr/bin/env bash
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")"
cargo build --locked --release --target x86_64-unknown-uefi -p bootloader
mkdir -p build/esp/EFI/BOOT
cp target/x86_64-unknown-uefi/release/bootloader.efi build/esp/EFI/BOOT/BOOTX64.EFI
