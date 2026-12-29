# Tests and builds the app, then the installer: dist\TinyASR-Dictate-Setup.exe
# Needs Rust with the MSVC build tools, and Inno Setup 7 (https://jrsoftware.org/isdl.php).
param([string]$Iscc)
$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot\..\.."
if (-not $Iscc) {
    $found = Get-Command iscc -ErrorAction SilentlyContinue
    if ($found) { $Iscc = $found.Source }
    else {
        $Iscc = Get-ChildItem "$env:ProgramFiles\Inno Setup*\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup*\ISCC.exe", "$env:LOCALAPPDATA\Programs\Inno Setup*\ISCC.exe" -ErrorAction SilentlyContinue |
            Select-Object -First 1 -ExpandProperty FullName
    }
    if (-not $Iscc) { throw 'Inno Setup was not found. Install it, or pass the path of ISCC.exe with -Iscc.' }
}
foreach ($step in 'test', 'build') {
    cargo $step --release --locked
    if ($LASTEXITCODE) { throw "cargo $step failed" }
}
& $Iscc /Qp packaging\windows\setup.iss
if ($LASTEXITCODE) { throw 'The installer could not be built.' }
Get-Item dist\TinyASR-Dictate-Setup.exe
