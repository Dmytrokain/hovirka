# Tests and builds the app, then the installer: dist\Hovirka-Setup.exe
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
# WinSparkle, for updates of the app itself: downloaded once and checked.
$ws = 'target\winsparkle-0.9.4'
if (-not (Test-Path "$ws\WinSparkle.dll")) {
    # Also makes target, which a fresh copy of the project doesn't have yet.
    New-Item -ItemType Directory -Force $ws | Out-Null
    $zip = 'target\winsparkle.zip'
    Invoke-WebRequest 'https://github.com/vslavik/winsparkle/releases/download/v0.9.4/WinSparkle-0.9.4.zip' -OutFile $zip
    if ((Get-FileHash $zip -Algorithm SHA256).Hash -ne '6037DF37FC263BD1650A1C4949681A9D40FFE991D01F35892A406CB5D103C976') { throw 'WinSparkle download does not match.' }
    Expand-Archive $zip 'target\winsparkle-zip' -Force
    Copy-Item 'target\winsparkle-zip\WinSparkle-0.9.4\x64\Release\WinSparkle.dll', 'target\winsparkle-zip\WinSparkle-0.9.4\COPYING' $ws
    Remove-Item -Recurse $zip, 'target\winsparkle-zip'
}
# Also the tests that need WinSparkle.
cargo test --release --locked -- --include-ignored
if ($LASTEXITCODE) { throw 'cargo test failed' }
cargo build --release --locked
if ($LASTEXITCODE) { throw 'cargo build failed' }
# The names of the program's functions, for the reports of crashes: see where.ps1.
New-Item -ItemType Directory -Force dist | Out-Null
Compress-Archive target\release\hovirka.pdb dist\hovirka-windows-symbols.zip -Force
& $Iscc /Qp packaging\windows\setup.iss
if ($LASTEXITCODE) { throw 'The installer could not be built.' }
Get-Item dist\Hovirka-Setup.exe
