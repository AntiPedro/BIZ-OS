#!/usr/bin/env bash
set -euo pipefail
tmp=$(mktemp -d build/ovmf.XXXXXXXX)
log="$tmp/kernel.log"
touch "$log"
cp /usr/share/OVMF/OVMF_VARS_4M.fd "$tmp/vars.fd"

qemu-system-x86_64 \
  -machine q35,accel=tcg -cpu max -m 256M \
  -nodefaults -nic none -display none -device VGA \
  -serial none -monitor none -no-reboot -boot order=d \
  -drive if=pflash,format=raw,unit=0,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,unit=1,file="$tmp/vars.fd" \
  -drive media=cdrom,format=raw,readonly=on,file=build/biz-os.iso \
  -debugcon file:"$log" -global isa-debugcon.iobase=0xe9 &
pid=$!
cleanup() {
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
  cat "$log"
  rm -f "$tmp/vars.fd" "$log"
  rmdir "$tmp"
}
trap cleanup EXIT
for ((i=0; i<90; i++)); do
  if grep -Fxq 'Bız OS Kernel v0.1 - Hello World' "$log"; then
    exit 0
  fi
  kill -0 "$pid" 2>/dev/null || break
  sleep 1
done
echo 'Kernel boot was not confirmed' >&2
exit 1
