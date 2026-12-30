# Launch the verified release artifact placed in the project's build/vm folder.
param([switch]$Audio, [switch]$Windowed, [ValidateSet('0.18.0','0.19.0')][string]$Version='0.19.0')
$ErrorActionPreference = 'Stop'
$vm = Join-Path $PSScriptRoot 'build/vm'
$release = @("release-v$Version") |
    Where-Object { Test-Path -LiteralPath (Join-Path $vm "$_/biz-os.iso") -PathType Leaf } |
    Sort-Object { (Get-Item -LiteralPath (Join-Path $vm "$_/biz-os.iso")).LastWriteTimeUtc } -Descending |
    Select-Object -First 1
if (-not $release) { throw 'Missing tested Bız OS ISO in build/vm.' }
$iso = Join-Path $vm "$release/biz-os.iso"
if (-not (Test-Path -LiteralPath $iso -PathType Leaf)) {
    throw "Missing build/vm/release-v$Version/biz-os.iso from GitHub Actions."
}
$id = [guid]::NewGuid().ToString('N')
Copy-Item -LiteralPath (Join-Path $vm 'template.fd') -Destination (Join-Path $vm "$id.fd")
$options = @(
    ('-name "Bız OS v{0}" -display sdl -L app/share' -f $Version),
    '-machine q35,accel=whpx,usb=off -smp 2 -m 2048M',
    '-nodefaults -nic none -device VGA,vgamem_mb=64,edid=on,xres=1920,yres=1080 -monitor none -boot order=d',
    "-serial file:$id.log",
    '-drive if=pflash,format=raw,unit=0,readonly=on,file=app/share/edk2-x86_64-code.fd',
    "-drive if=pflash,format=raw,unit=1,file=$id.fd",
    "-drive media=cdrom,format=raw,readonly=on,file=$release/biz-os.iso"
)
if ($Audio) {
    $options += '-audiodev sdl,id=pcm -device AC97,audiodev=pcm,bus=pcie.0,addr=0x8'
}
if (-not $Windowed) { $options += '-full-screen' }
$process = Start-Process -FilePath (Join-Path $vm 'app/qemu-system-x86_64.exe') -WorkingDirectory $vm -ArgumentList $options -RedirectStandardError (Join-Path $vm "$id.err") -PassThru

if (-not $Windowed -and (Get-Command python -ErrorAction SilentlyContinue)) {
    for ($attempt = 0; $attempt -lt 60; $attempt++) {
        Start-Sleep -Milliseconds 500
        $process.Refresh()
        if ($process.HasExited) { break }
        if ($process.MainWindowHandle -and (Test-Path -LiteralPath "$vm/$id.log") -and
            (Select-String -LiteralPath "$vm/$id.log" -Pattern 'DESKTOP READY' -Quiet)) {
            python (Join-Path $PSScriptRoot 'fit-qemu.py') $process.MainWindowHandle $process.Id --fit | Out-Host
            break
        }
    }
}
$process
