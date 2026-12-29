# Launch the verified release artifact placed in the project's build/vm folder.
param([switch]$Audio)
$ErrorActionPreference = 'Stop'
$vm = Join-Path $PSScriptRoot 'build/vm'
$iso = Join-Path $vm 'release-v0.15.0/biz-os.iso'
if (-not (Test-Path -LiteralPath $iso -PathType Leaf)) {
    throw 'Missing build/vm/release-v0.15.0/biz-os.iso from GitHub Actions.'
}
$id = [guid]::NewGuid().ToString('N')
Copy-Item -LiteralPath (Join-Path $vm 'template.fd') -Destination (Join-Path $vm "$id.fd")
$options = @(
    '-name "Bız OS v0.15.0" -full-screen -display sdl -L app/share',
    '-machine q35,accel=whpx,usb=off -smp 2 -m 1024M',
    '-nodefaults -nic none -device VGA,vgamem_mb=64 -monitor none -boot order=d',
    "-serial file:$id.log",
    '-drive if=pflash,format=raw,unit=0,readonly=on,file=app/share/edk2-x86_64-code.fd',
    "-drive if=pflash,format=raw,unit=1,file=$id.fd",
    '-drive media=cdrom,format=raw,readonly=on,file=release-v0.15.0/biz-os.iso'
)
if ($Audio) {
    $options += '-audiodev sdl,id=pcm -device AC97,audiodev=pcm,bus=pcie.0,addr=0x8'
}
Start-Process -FilePath (Join-Path $vm 'app/qemu-system-x86_64.exe') -WorkingDirectory $vm -ArgumentList $options -RedirectStandardError (Join-Path $vm "$id.err") -PassThru
