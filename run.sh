#!/usr/bin/env bash

# Start a virtual computer for developing and running our OS.
# This lets us observe booting without changing the host computer's boot process.
# This chapter runs only OVMF firmware. The next one will have it load our code.

# -e stops the script on a failed command, 
# -u stops on an unset variable.
# pipefail detects a failure in any command in a pipeline joined with |.
set -euo pipefail

# BASH_SOURCE[0] holds the script path; dirname extracts its directory.
# Move there so the build/ path works from any directory.
cd -- "$(dirname -- "${BASH_SOURCE[0]}")"

# Create the directory QEMU will present to the firmware as a bootable FAT disk.
# mkdir -p also creates parent directories; chapter 01 will place BOOTX64.EFI here.
mkdir -p build/esp/EFI/BOOT

# Copy the initial firmware settings only if no working copy exists.
# Preserve the virtual machine's modified settings on subsequent runs.
if [[ ! -e build/OVMF_VARS_4M.fd ]]; then
    cp /usr/share/OVMF/OVMF_VARS_4M.fd build/OVMF_VARS_4M.fd
fi

# Start QEMU with the same configuration on every ./run.sh invocation.
# -machine selects the Q35 platform and TCG software emulation.
# -cpu selects the qemu64 processor model; -m allocates 256 MiB of RAM.
# -smp selects one processor; -nic none disables the network device.
# The first -drive attaches OVMF executable code as read-only flash memory.
# The second -drive attaches a writable working copy of the OVMF settings.
# The third -drive presents build/esp as a FAT disk through a virtio-blk device.
# readonly=on prevents the guest from writing files in this directory.
# -serial stdio connects the guest's serial port to our terminal.
# -monitor none disables the QEMU management console in this terminal.
# "$@" passes any extra arguments supplied after ./run.sh to QEMU.
# exec replaces the Bash process with QEMU; the script ends when QEMU exits.
# A trailing backslash continues the same command on the next line.
exec qemu-system-x86_64 \
    -machine q35,accel=tcg \
    -cpu qemu64 \
    -m 256M \
    -smp 1 \
    -nic none \
    -drive if=pflash,unit=0,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
    -drive if=pflash,unit=1,format=raw,file=build/OVMF_VARS_4M.fd \
    -drive if=virtio,format=raw,readonly=on,file=fat:build/esp \
    -serial stdio \
    -monitor none \
    "$@"
