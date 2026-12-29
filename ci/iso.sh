#!/usr/bin/env bash
set -euo pipefail
mkdir -p build/root/{boot,EFI/BOOT}
cp /usr/share/doc/fonts-dejavu-core/copyright build/root/DejaVu-LICENSE.txt
cp build/sum.biz build/root/boot/
cp build/Inter-OFL.txt build/root/
cp target/x86_64-unknown-none/release/biz-os build/root/boot/
sed "s/1280x720x32/${2:-1280x720x32}/" limine.conf > build/root/limine.conf
base=https://raw.githubusercontent.com/limine-bootloader/limine/ee5d29cd0a8034612dcd1df3f00052480db785c5
curl -fsSL --retry 3 "$base/BOOTX64.EFI" -o build/root/EFI/BOOT/BOOTX64.EFI
curl -fsSL --retry 3 "$base/limine-uefi-cd.bin" -o build/root/boot/limine-uefi-cd.bin
xorriso -as mkisofs -R -r -J -V BIZ_OS \
  --efi-boot boot/limine-uefi-cd.bin -no-emul-boot \
  -efi-boot-part --efi-boot-image --protective-msdos-label \
  -o "$1" build/root
