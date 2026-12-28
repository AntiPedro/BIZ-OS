#!/usr/bin/env bash
set -euo pipefail
tmp=$(mktemp -d build/ovmf.XXXXXXXX)
trap 'rm -f "$tmp/vars.fd" "$tmp/kernel.log"; rmdir "$tmp"' EXIT
cp /usr/share/OVMF/OVMF_VARS_4M.fd "$tmp/vars.fd"
python3 ci/terminal_test.py "$tmp/kernel.log" qemu-system-x86_64 \
  -machine q35,accel=tcg,usb=off -cpu max -m 256M \
  -nodefaults -nic none -display none -device VGA \
  -serial file:"$tmp/kernel.log" -monitor stdio -boot order=d \
  -drive if=pflash,format=raw,unit=0,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,unit=1,file="$tmp/vars.fd" \
  -drive media=cdrom,format=raw,readonly=on,file=build/biz-os.iso
