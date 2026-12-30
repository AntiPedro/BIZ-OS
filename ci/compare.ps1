param(
    [Parameter(Mandatory)][string]$Design,
    [Parameter(Mandatory)][string]$Screens
)
# Local, read-only references. Only write the comparison index in build.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$rows = foreach ($pair in @(
    'desktop,desktop',
    'finder,files',
    'photos,photos',
    'system-settings,settings',
    'terminal,terminal-window'
)) {
    $ref,$guest = $pair.Split(',')
    $a = (Resolve-Path -LiteralPath (Join-Path $Design "docs/screenshots/golden-gate-$ref.png")).Path
    $mode = if ($guest -in @('desktop','terminal-window','photos')) {'1920x1080'} else {'1280x720'}
    $b = (Resolve-Path -LiteralPath (Join-Path $Screens "$guest-$mode.png")).Path
    $left = [uri]::new($a).AbsoluteUri
    $right = [uri]::new($b).AbsoluteUri
    "<section><h2>$guest</h2><div><a href='$left'><img src='$left'></a><a href='$right'><img src='$right'></a></div></section>"
}
$dest = Join-Path $root 'build'
[void][IO.Directory]::CreateDirectory($dest)
@"
<!doctype html><meta charset="utf-8"><title>Bız OS 0.19.0</title>
<style>body{background:#17191c;color:white;font:16px system-ui;margin:2vw}div{display:grid;grid-template-columns:1fr 1fr;gap:1vw}img{width:100%}</style>
<div><h1>Yerel tasarım</h1><h1>Bız OS v0.19.0 / QEMU</h1></div>
$($rows -join [Environment]::NewLine)
"@ | Set-Content -LiteralPath (Join-Path $dest 'comparison.html') -Encoding utf8
