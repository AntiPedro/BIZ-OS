#!/usr/bin/env bash
set -euo pipefail
tmp=$(mktemp -d build/ovmf.XXXXXXXX)
trap 'rm -f "$tmp/com.sock" "$tmp/vars.fd" "$tmp/kernel.log" "$tmp/scratch.raw"; rmdir "$tmp"' EXIT
cp /usr/share/OVMF/OVMF_VARS_4M.fd "$tmp/vars.fd"
extra=()
net=(-nic none)
if [[ "$1" == build/network.iso ]]; then
  [[ "${GITHUB_ACTIONS:-}" == true ]]
  net=(-netdev user,id=lab,ipv6=off -device rtl8139,netdev=lab,bus=pcie.0,addr=0x7,mac=52:54:00:12:34:56,romfile=)
fi
cpu=max
memory=1024M
if [[ "$1" == build/pcm.iso ]]; then
  extra=(-audiodev wav,id=pcm,path=build/pcm.wav -device AC97,audiodev=pcm,bus=pcie.0,addr=0x8)
fi
if [[ "$1" == build/parallel4.iso ]]; then
  cpu=max,x2apic=off,hypervisor=on
  extra=(-smp 4)
fi
if [[ "$1" == build/parallel.iso ]]; then
  memory=512M
  cpu=max,x2apic=off,hypervisor=on
  extra=(-audiodev wav,id=audio,path=build/speaker.wav -machine pcspk-audiodev=audio -smp 2 -device virtio-gpu-pci,bus=pcie.0,addr=0x6)
fi
if [[ "$1" == build/storage.iso ]]; then
  [[ "${GITHUB_ACTIONS:-}" == true ]]
  python3 ci/volume.py "$tmp/scratch.raw"
  extra=(-drive "if=none,id=scratch,file=$tmp/scratch.raw,format=raw,cache=writethrough"
         -device virtio-blk-pci,drive=scratch,bus=pcie.0,addr=0x5,disable-modern=on,disable-legacy=off,queue-size=128,num-queues=1,serial=BIZOS-CI-00000000001)
fi
boot_guest() {
local machine=q35,accel=tcg,usb=off
local uart=(-serial "file:$tmp/kernel.log")
if [[ "$1" == build/serial.iso ]]; then
  machine+=,i8042=off
  uart=(-chardev "socket,id=uart,path=$tmp/com.sock,server=on,wait=on" -serial chardev:uart)
fi
python3 ci/terminal_test.py "$tmp/kernel.log" qemu-system-x86_64 \
  -machine "$machine" -cpu "$cpu" -m "$memory" \
  -nodefaults "${net[@]}" -display none -device VGA,vgamem_mb=64 \
  "${uart[@]}" -monitor stdio -boot order=d \
  -drive if=pflash,format=raw,unit=0,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd \
  -drive if=pflash,format=raw,unit=1,file="$tmp/vars.fd" \
  "${extra[@]}" \
  -drive media=cdrom,format=raw,readonly=on,file="$1"
}
boot_guest "$1"
if [[ "$1" == build/storage.iso ]]; then
  python3 ci/volume.py "$tmp/scratch.raw" damage
  cp /usr/share/OVMF/OVMF_VARS_4M.fd "$tmp/vars.fd"
  : > "$tmp/kernel.log"
  BIZ_RECOVERY=1 boot_guest "$1"
fi
