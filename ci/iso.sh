#!/usr/bin/env bash
set -euo pipefail
mkdir -p build/root/{boot,EFI/BOOT}
rm -f build/root/boot/noise.wav build/root/boot/clip.y4m
cp /usr/share/doc/fonts-dejavu-core/copyright build/root/DejaVu-LICENSE.txt
cp LICENSE assets/tahoe/NOTICE.md assets/Baker-Beach.md build/root/
cp third_party/GoldenGate/Licence.md build/root/GoldenGate-Licence.md
cp third_party/GoldenGate/README.md build/root/GoldenGate.md
python3 ci/notices.py
cp build/sum.biz build/factor.biz build/root/boot/
cp build/Inter-OFL.txt build/root/
cp target/x86_64-unknown-none/release/biz-os build/root/boot/
mode=${2:-1280x720x32}
if [[ "$1" == build/biz-os.iso ]]; then mode=1920x1080x32; fi
sed "s/1920x1080x32/$mode/" limine.conf > build/root/limine.conf
if [[ "$1" == build/pcm.iso ]]; then
  cp build/noise.wav build/clip.y4m build/root/boot/
  printf '\n    module_path: boot():/boot/clip.y4m\n' >> build/root/limine.conf
  printf '\n    module_path: boot():/boot/noise.wav\n' >> build/root/limine.conf
fi
# Keep diagnostic images unattended. Offer the same tested boot parameters
# in the release menu without claiming that firmware provides every mode.
if [[ "$1" == build/biz-os.iso ]]; then
  sed -i 's/^timeout: 0/timeout: 3/;s|^/Bız OS$|/Bız OS 1920x1080|' build/root/limine.conf
  for mode in 1024x768 1366x768 1600x900 1280x720 2560x1440 3840x2160; do
    printf '\n' >> build/root/limine.conf
    sed -n '/^\//,$p' limine.conf | sed "s|^/Bız OS$|/Bız OS $mode|;s/1920x1080x32/${mode}x32/" >> build/root/limine.conf
  done
fi
base=https://raw.githubusercontent.com/limine-bootloader/limine/ee5d29cd0a8034612dcd1df3f00052480db785c5
curl -fsSL --retry 3 "$base/BOOTX64.EFI" -o build/root/EFI/BOOT/BOOTX64.EFI
curl -fsSL --retry 3 "$base/limine-uefi-cd.bin" -o build/root/boot/limine-uefi-cd.bin
xorriso -as mkisofs -R -r -J -V BIZ_OS \
  --efi-boot boot/limine-uefi-cd.bin -no-emul-boot \
  -efi-boot-part --efi-boot-image --protective-msdos-label \
  -o "$1" build/root
