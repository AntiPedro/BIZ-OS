# Run with pwsh. No host shares, passthrough or physical storage.
param(
    [Parameter(Mandatory)][ValidatePattern('^[a-f0-9]{7,40}$')][string]$Revision,
    [Parameter(Mandatory)][ValidatePattern('^[a-f0-9]{64}$')][string]$Sha256,
    [switch]$Internet,
    [switch]$Persistent,
    [ValidatePattern('^[a-f0-9]{64}$')][string]$HomeTemplateSha256,
    [ValidateSet("Off","Speakers","Duplex")][string]$Audio = "Speakers",
    [switch]$Performance,
    [switch]$Graphics3D,
    [switch]$ShowOptions
)
$ErrorActionPreference = 'Stop'
$vm = Join-Path $PSScriptRoot '../build/vm'
$iso = "../Golden-Gate-3.0-$Revision/biz-linux.iso"
$vars = [guid]::NewGuid().ToString('N')+'.fd'
# Boot only from the ISO. The portable QEMU bundle omits the NIC's PXE ROM.
$net = if ($Internet) {'-netdev user,id=nat0 -device virtio-net-pci,netdev=nat0,romfile='} else {'-nic none'}
# Leave headroom for the Windows compositor and QEMU overhead.
$cpu = 2
$ram = 2048
if ($Performance) {
    $cpu = 4
    $ram = 4096
    if (!$ShowOptions) {
        $available = [math]::Floor((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory / 1024)
        if ($available -lt 6144) { $ram = 3072 }
        if ($available -lt 5120) { $ram = 2048 }
        $cpu = [math]::Max(1,[math]::Min(4,[Environment]::ProcessorCount - 2))
        Write-Host "WHPX: $cpu vCPU, $ram MiB"
    }
}
$stats = "../Golden-Gate-3.0-$Revision/perf-$vars.log"
# Opt-in only. Never forward a physical PCI device or assume host GL support.
$display = if ($Graphics3D) { 'sdl,gl=on' } else { 'sdl' }
$adapter = if ($Graphics3D) { 'virtio-vga-gl' } else { 'VGA,vgamem_mb=64' }
# Keep the host input unavailable unless duplex audio was explicitly requested.
$sound = switch ($Audio) {
    'Off' { '-audiodev none,id=bizsound' }
    'Speakers' { '-audiodev dsound,id=bizsound,out.frequency=48000 -device ich9-intel-hda,id=audio0 -device hda-output,bus=audio0.0,audiodev=bizsound' }
    'Duplex' { '-audiodev dsound,id=bizsound,in.frequency=48000,out.frequency=48000 -device ich9-intel-hda,id=audio0 -device hda-micro,bus=audio0.0,audiodev=bizsound' }
}
$options = @(
    "-name Bız-OS-Golden-Gate -display $display -full-screen -L app/share",
    "-machine q35,accel=whpx,usb=off -smp $cpu,sockets=1,cores=$cpu,threads=1 -m ${ram}M -nodefaults",
    "-device virtio-serial-pci -chardev file,id=stats,path=$stats -device virtserialport,chardev=stats,name=org.biz.performance",
    "$net -monitor none -boot order=d",
    if ($Persistent) {
        '-drive file=biz-home.qcow2,format=qcow2,if=virtio,cache=writeback'
    }
    $sound,
    "-device $adapter,edid=on,xres=1920,yres=1080 -device virtio-tablet-pci",
    '-drive if=pflash,format=raw,unit=0,readonly=on,file=app/share/edk2-x86_64-code.fd',
    "-drive if=pflash,format=raw,unit=1,file=$vars",
    "-drive media=cdrom,format=raw,readonly=on,file=$iso"
)
if ($ShowOptions) { return $options -join ' ' }
if ((Get-FileHash -LiteralPath (Join-Path $vm $iso) -Algorithm SHA256).Hash -ne $Sha256) {
    throw 'ISO SHA-256 mismatch'
}
if ($Persistent) {
    $homeDisk = Join-Path $vm 'biz-home.qcow2'
    if (!(Test-Path -LiteralPath $homeDisk)) {
        $seed = Join-Path $vm 'biz-home-template.qcow2'
        if (!$HomeTemplateSha256 -or (Get-FileHash -LiteralPath $seed -Algorithm SHA256).Hash -ne $HomeTemplateSha256) {
            throw 'Verify the template from biz-personal-disk with -HomeTemplateSha256 before first use.'
        }
        # Copy atomically without overwriting a previous session, even on simultaneous launches.
        $tempDisk = Join-Path $vm ($vars+'.qcow2')
        try {
            [IO.File]::Copy($seed,$tempDisk,$false)
            [IO.File]::Move($tempDisk,$homeDisk)
        } finally {
            if (Test-Path -LiteralPath $tempDisk) { Remove-Item -LiteralPath $tempDisk }
        }
    }
}
$copy = Join-Path $vm $vars
Copy-Item -LiteralPath (Join-Path $vm 'template.fd') -Destination $copy
try {
    $info = [System.Diagnostics.ProcessStartInfo]::new()
    $info.FileName = [IO.Path]::GetFullPath((Join-Path $vm 'app/qemu-system-x86_64.exe'))
    $info.WorkingDirectory = [IO.Path]::GetFullPath($vm)
    $info.UseShellExecute = $false
    $info.Environment['SDL_WINDOWS_DPI_AWARENESS'] = 'permonitorv2'
    $info.Environment['SDL_WINDOWS_DPI_SCALING'] = '0'
    $info.Arguments = $options -join ' '
    $qemu = [System.Diagnostics.Process]::Start($info)
    $qemu.WaitForExit()
    if ($qemu.ExitCode -ne 0) { throw "QEMU exited with code $($qemu.ExitCode)" }
} finally {
    Remove-Item -LiteralPath $copy
}
