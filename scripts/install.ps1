# Safe user-local installer for Lifeline (Windows PowerShell).
# Does NOT require Administrator privileges and does NOT modify execution policy.
param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^v\d+\.\d+\.\d+$')]
    [string]$Version,
    [string]$InstallDir = "$env:LOCALAPPDATA\Programs\Lifeline"
)

$ErrorActionPreference = "Stop"
if ($env:OS -ne "Windows_NT" -or $env:PROCESSOR_ARCHITECTURE -ne "AMD64") { throw "Requires Windows x86_64" }
$Repo = "ahvnavs/Lifeline"
$Archive = "lifeline-windows-x86_64.zip"
$BaseUrl = "https://github.com/$Repo/releases/download/$Version"
$TmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("lifeline-" + [System.Guid]::NewGuid().ToString("N"))

New-Item -ItemType Directory -Force -Path $TmpDir | Out-Null
try {
    $ZipPath = Join-Path $TmpDir $Archive
    $ShaPath = "$ZipPath.sha256"
    Write-Host "Downloading $Archive ($Version)..."
    Invoke-WebRequest -Uri "$BaseUrl/$Archive" -OutFile $ZipPath -TimeoutSec 60
    Invoke-WebRequest -Uri "$BaseUrl/$Archive.sha256" -OutFile $ShaPath -TimeoutSec 30

    if ((Get-Content $ShaPath -Raw).Trim() -cnotmatch '^[a-fA-F0-9]{64}  lifeline-windows-x86_64\.zip$') { throw "Malformed checksum" }
    $Expected = ((Get-Content $ShaPath -Raw).Trim() -split '\s+')[0].ToLower()
    $Actual = (Get-FileHash -Algorithm SHA256 $ZipPath).Hash.ToLower()
    if ($Expected -ne $Actual) {
        throw "SHA-256 checksum mismatch! Expected $Expected, got $Actual"
    }

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [IO.Compression.ZipFile]::OpenRead($ZipPath)
    try {
        $entry = $zip.GetEntry("lifeline.exe")
        if (@($zip.Entries | Where-Object { $_.FullName -ceq "lifeline.exe" }).Count -ne 1) { throw "Unexpected executable count" }
        if (!$entry -or !$entry.Length -or $entry.Length -gt 134217728 -or (($entry.ExternalAttributes -shr 16) -band 0xf000) -notin @(0,32768)) { throw "Missing executable" }
        New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
        $Stage = Join-Path $InstallDir ([Guid]::NewGuid().ToString("N") + ".tmp")
        try {
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $Stage, $false)
            [IO.File]::Move($Stage, (Join-Path $InstallDir "lifeline.exe"))
        } finally { Remove-Item -LiteralPath $Stage -ErrorAction SilentlyContinue }
    } finally { $zip.Dispose() }
    Write-Host "Installed lifeline.exe to $InstallDir\lifeline.exe"
    Write-Host "Add $InstallDir to your user PATH if needed."
} finally {
    Remove-Item -Recurse -Force $TmpDir -ErrorAction SilentlyContinue
}
