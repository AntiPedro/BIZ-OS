#!/usr/bin/env bash
set -euo pipefail
tmp=$(mktemp -d build/ovmf.XXXXXXXX)
trap 'rm -f "$tmp/vars.fd" "$tmp/kernel.log" "$tmp/scratch.raw"; rmdir "$tmp"' EXIT
cp /usr/share/OVMF/OVMF_VARS_4M.fd "$tmp/vars.fd"
extra=()
memory=1024M
if [[ "$1" == build/parallel.iso ]]; then
  memory=512M
  extra=(-smp 2 -device virtio-gpu-pci,bus=pcie.0,addr=0x6)
fi
if [[ "$1" == build/storage.iso ]]; then
  [[ "${GITHUB_ACTIONS:-}" == true ]]
  python3 - "$tmp/scratch.raw" <<'PY'
import sys
with open(sys.argv[1], "xb") as disk:
    disk.truncate(8 * 1024 * 1024)
    disk.seek(-512, 2)
    disk.write(b"BIZOS-CI-SCRATCH")
PY
  extra=(-drive "if=none,id=scratch,file=$tmp/scratch.raw,format=raw,cache=writethrough"
         -device virtio-blk-pci,drive=scratch,bus=pcie.0,addr=0x5,disable-modern=on,disable-legacy=off,queue-size=128,num-queues=1,serial=BIZOS-CI-00000000001)
fi
python3 ci/terminal_test.py "$tmp/kernel.log" qemu-system-x86_64 \
  -machine q35,accel=tcg,usb=off -cpu max -m "$memory" \
  -nodefaults -nic none -display none -device VGA,vgamem_mb=64 \
  -serial file:"$tmp/kernel.log" -monitor stdio -boot order=d \
  -drive if=pflash,format=raw,unit=0,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,unit=1,file="$tmp/vars.fd" \
  "${extra[@]}" \
  -drive media=cdrom,format=raw,readonly=on,file="$1"
