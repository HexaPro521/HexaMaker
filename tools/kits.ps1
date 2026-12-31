# Makes the kits that HexaMaker needs to make apps for other systems, from the programs of this version:
#   ..\release.ps1 HexaMaker -For windows-x64,windows-x86,linux-x64     and macOS from GitHub, into the same folder
#   tools\kits.ps1
#   ..\release.ps1 HexaMaker -For web,android                           which take the kits with them
$ErrorActionPreference = 'Stop'
$here = Split-Path $PSScriptRoot
$v = [regex]::Match((Get-Content -Raw "$here\Cargo.toml"), '(?m)^version = "([^"]+)"').Groups[1].Value
$from = "$(Split-Path $here)\Releases\HexaMaker\$v\HexaMaker-$v"
$kits = "$here\kits"
if (Test-Path $kits) { Remove-Item $kits -Recurse -Force }
New-Item -ItemType Directory $kits | Out-Null
function Compress-Kit($file, $name) {
    $in = [IO.File]::OpenRead($file); $out = [IO.File]::Create("$kits\$name")
    $z = New-Object IO.Compression.GZipStream $out, ([IO.Compression.CompressionLevel]::Optimal)
    try { $in.CopyTo($z) } finally { $z.Dispose(); $out.Dispose(); $in.Dispose() }
}
foreach ($c in 'x64', 'x86') { Compress-Kit "$from-windows-$c.exe" "windows-$c.kit" }

$tmp = Join-Path ([IO.Path]::GetTempPath()) "hexamaker-kits-$PID"
New-Item -ItemType Directory "$tmp\site" | Out-Null
try {
    & "$env:SystemRoot\System32\tar.exe" -xzf "$from-linux-x64.tar.gz" -C $tmp
    if ($LASTEXITCODE) { throw 'Unpacking the Linux program failed' }
    Compress-Kit "$tmp\HexaMaker\hexamaker" 'linux-x64.kit'
    # A small app that shows a page. make/apk.rs replaces the page, the name and the id, and signs it.
    [IO.File]::WriteAllText("$tmp\site\index.html", "<!DOCTYPE html>`n<title>HexaKit</title>`n")
    if (-not $env:ANDROID_HOME) { $env:ANDROID_HOME = "$env:LOCALAPPDATA\Android\Sdk" }
    & "$(Split-Path $here)\Shared\android\build.ps1" -App HexaKit -Version 1.0.0 -Site "$tmp\site" -Icon "$here\assets\phone\front.png" -Out "$kits\android.kit"
} finally { Remove-Item $tmp -Recurse -Force }
if (Test-Path "$from-macos-universal.zip") { Copy-Item "$from-macos-universal.zip" "$kits\macos.kit" }
else { Write-Warning "There is no macOS program of version $v, so no apps for macOS can be made" }
Get-ChildItem $kits | ForEach-Object { '  {0} ({1:n1} MB)' -f $_.Name, ($_.Length / 1MB) }
