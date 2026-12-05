#!/usr/bin/env bash
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")"
sha256sum --check firmware.sha256

mkdir -p build/esp/EFI/BOOT
if [[ ! -e build/OVMF_VARS_4M.fd ]]; then
    cp /usr/share/OVMF/OVMF_VARS_4M.fd build/OVMF_VARS_4M.fd
fi

exec qemu-system-x86_64 \
    -machine pc-q35-10.2,accel=tcg \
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
