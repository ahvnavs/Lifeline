# Safe user-local installer for Lifeline (Windows PowerShell).
# Does NOT require Administrator privileges and does NOT modify execution policy.
param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^v\d+\.\d+\.\d+$')]
    [string]$Version,
    [string]$InstallDir = "$env:LOCALAPPDATA\Programs\Lifeline"
)

$ErrorActionPreference = "Stop"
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

    $Expected = ((Get-Content $ShaPath -Raw).Trim() -split '\s+')[0].ToLower()
    $Actual = (Get-FileHash -Algorithm SHA256 $ZipPath).Hash.ToLower()
    if ($Expected -ne $Actual) {
        throw "SHA-256 checksum mismatch! Expected $Expected, got $Actual"
    }

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [IO.Compression.ZipFile]::OpenRead($ZipPath)
    try {
        $entry = $zip.GetEntry("lifeline.exe")
        if (!$entry -or !$entry.Length) { throw "Missing executable" }
        New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
        [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $InstallDir "lifeline.exe"), $false)
    } finally { $zip.Dispose() }
    Write-Host "Installed lifeline.exe to $InstallDir\lifeline.exe"
    Write-Host "Add $InstallDir to your user PATH if needed."
} finally {
    Remove-Item -Recurse -Force $TmpDir -ErrorAction SilentlyContinue
}
