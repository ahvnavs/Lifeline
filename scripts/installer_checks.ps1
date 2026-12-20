$ErrorActionPreference = 'Stop'
$root = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
$bin = Join-Path $root 'bin'
$target = Join-Path $bin 'lifeline.exe'
$archive = Join-Path $root 'lifeline-windows-x86_64.zip'
New-Item -ItemType Directory -Path $root | Out-Null
function Invoke-WebRequest($Uri, $OutFile, $TimeoutSec) {
    Copy-Item -LiteralPath (Join-Path $root ($Uri.Split('/')[-1])) -Destination $OutFile
}
function Test-Install([bool]$success) {
    $ok = $true
    try { & "$PSScriptRoot/install.ps1" -Version v0.1.2 -InstallDir $bin }
    catch { $ok = $false; Write-Host $_ }
    if ($ok -ne $success) { throw 'Unexpected installer outcome' }
}
function Set-Checksum {
    $hash = (Get-FileHash $archive -Algorithm SHA256).Hash
    "$hash  lifeline-windows-x86_64.zip" | Set-Content "$archive.sha256" -Encoding ascii
}
try {
    Test-Install $false
    Set-Content $archive 'truncated'
    Test-Install $false
    Set-Checksum
    Test-Install $false
    foreach ($name in @('../outside','C:/outside','unexpected','lifeline.exe')) {
        Remove-Item $archive
        $zip = [IO.Compression.ZipFile]::Open($archive,'Create')
        $entry = $zip.CreateEntry($name)
        $stream = $entry.Open()
        $stream.WriteByte(42)
        $stream.Dispose()
        $zip.Dispose()
        Set-Checksum
        if ($name -ne 'lifeline.exe') { Test-Install $false }
    }
    if (Test-Path (Join-Path $root 'outside')) { throw 'Unexpected extraction' }
    'bad' | Set-Content "$archive.sha256"
    Test-Install $false
    Set-Checksum
    Test-Install $true
    Set-Content $target 'working'
    Test-Install $false
    if ((Get-Content $target) -ne 'working') { throw 'Existing install changed' }
    Remove-Item $target
    Test-Install $true
} finally { Remove-Item -Recurse -Force -LiteralPath $root }
