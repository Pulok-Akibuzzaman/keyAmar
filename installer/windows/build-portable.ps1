$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$Stage = Join-Path $Root "dist\BanglaKey-Portable-0.1.0-x64"
$ZipPath = Join-Path $Root "dist\BanglaKey-Portable-0.1.0-x64.zip"

New-Item -ItemType Directory -Force -Path $Stage | Out-Null
Copy-Item (Join-Path $Root "target\release\banglakey-portable.exe") $Stage
Copy-Item (Join-Path $Root "PRIVACY.md") $Stage
Copy-Item (Join-Path $Root "LICENSE-MIT") $Stage
Copy-Item (Join-Path $Root "LICENSE-APACHE") $Stage

@"
BanglaKey Portable (Zero-Install USB Edition)
=============================================
- Run banglakey-portable.exe directly from any folder or USB drive.
- Writes ZERO Windows Registry keys and requires NO administrator privileges.
- 100% offline: zero network connections, zero telemetry. See PRIVACY.md.
"@ | Set-Content -Path (Join-Path $Stage "README.txt") -Encoding UTF8

if (Test-Path $ZipPath) { Remove-Item $ZipPath -Force }
Compress-Archive -Path "$Stage\*" -DestinationPath $ZipPath
Write-Host "Created portable archive: $ZipPath"
