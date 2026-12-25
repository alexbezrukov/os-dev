#!/usr/bin/env bash

# env finds Bash through PATH. This script needs BASH_SOURCE and pipefail.
# -e stops on a failed command; -u stops on an unset variable.
# pipefail detects a failure in any command in a pipeline.
# Do not continue copying the boot file if the build fails.
set -euo pipefail

# BASH_SOURCE[0] holds this script's path; dirname extracts its directory.
# Move to the project root so relative paths do not depend on the launch directory.
cd -- "$(dirname -- "${BASH_SOURCE[0]}")"

# --locked preserves the package selection in Cargo.lock; --release enables optimization.
# --target builds a UEFI firmware application, not a Linux program; -p selects bootloader.
cargo build --locked --release --target x86_64-unknown-uefi -p bootloader

# QEMU presents build/esp to the guest as a FAT disk; -p creates parent directories.
mkdir -p build/esp/EFI/BOOT

# OVMF looks for an x86-64 application at the fallback path EFI/BOOT/BOOTX64.EFI.
# Change files on this disk only while the virtual machine is stopped.
cp target/x86_64-unknown-uefi/release/bootloader.efi build/esp/EFI/BOOT/BOOTX64.EFI

# The configuration lives at the volume root; the bootloader opens it as \BOOT.CFG.
# This is a separate disk file; its contents are not embedded in the EFI application.
cp BOOT.CFG build/esp/BOOT.CFG
