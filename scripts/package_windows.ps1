<#
.SYNOPSIS
  Đóng gói XONE Type cho Windows x64: bản chạy ngay (.zip) kèm tệp SHA-256.

.DESCRIPTION
  - Phiên bản lấy từ [workspace.package] trong Cargo.toml.
  - Build xone-agent (release) và cửa sổ Cài đặt (Tauri, --features custom-protocol).
  - Gói gồm: xone-agent.exe, xone-settings.exe, LICENSE, NOTICE, THIRD_PARTY_NOTICES.md,
    HUONG-DAN.md.
  - Ký Authenticode: chỉ khi đặt biến môi trường XONE_SIGN_CERT_THUMBPRINT (chứng thư đã có
    trong kho chứng thư của người dùng) và có signtool. Không có thì tên tệp mang "-chua-ky".
    Script không tạo chứng thư và không sửa kho tin cậy.
  - Bộ cài .msi (C5) chưa làm: cần WiX Toolset, phải hỏi chủ dự án trước khi cài.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File scripts\package_windows.ps1
#>
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$cargoToml = Get-Content (Join-Path $root 'Cargo.toml') -Raw
if ($cargoToml -notmatch '(?ms)\[workspace\.package\].*?^version\s*=\s*"([^"]+)"') {
    throw 'Không đọc được version trong [workspace.package] của Cargo.toml'
}
$version = $Matches[1]
Write-Host "XONE Type $version"

Write-Host '== Build xone-agent'
cargo build --release -p xone-agent
if ($LASTEXITCODE -ne 0) { throw 'Build xone-agent thất bại' }

Write-Host '== Build cửa sổ Cài đặt'
Push-Location (Join-Path $root 'apps\settings')
npm ci
if ($LASTEXITCODE -ne 0) { throw 'npm ci thất bại' }
npm run build
if ($LASTEXITCODE -ne 0) { throw 'Build giao diện thất bại' }
Push-Location 'src-tauri'
cargo build --release --features custom-protocol
if ($LASTEXITCODE -ne 0) { throw 'Build xone-settings thất bại' }
Pop-Location
Pop-Location

$agentExe = Join-Path $root 'target\release\xone-agent.exe'
$settingsExe = Join-Path $root 'apps\settings\src-tauri\target\release\xone-settings.exe'

$signed = $false
$thumb = $env:XONE_SIGN_CERT_THUMBPRINT
if ($thumb) {
    $signtool = Get-Command signtool.exe -ErrorAction SilentlyContinue
    if (-not $signtool) { throw 'Có XONE_SIGN_CERT_THUMBPRINT nhưng không tìm thấy signtool.exe' }
    foreach ($exe in @($agentExe, $settingsExe)) {
        & $signtool.Source sign /sha1 $thumb /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 $exe
        if ($LASTEXITCODE -ne 0) { throw "Ký thất bại: $exe" }
    }
    $signed = $true
}

$suffix = if ($signed) { '' } else { '-chua-ky' }
$name = "XONE-Type-$version-windows-x64$suffix"
$out = Join-Path $root 'dist\windows'
$stage = Join-Path $out $name
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force $stage | Out-Null

Copy-Item $agentExe, $settingsExe $stage
Copy-Item (Join-Path $root 'LICENSE'), (Join-Path $root 'NOTICE'), (Join-Path $root 'THIRD_PARTY_NOTICES.md') $stage
Copy-Item (Join-Path $root 'docs\windows\HUONG-DAN.md') $stage

$zip = Join-Path $out "$name.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip
$hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
"$hash  $name.zip" | Out-File -Encoding ascii "$zip.sha256"

Write-Host "== Xong: $zip"
Write-Host "   SHA-256: $hash"
if (-not $signed) { Write-Host '   Chưa ký số (đặt XONE_SIGN_CERT_THUMBPRINT để ký).' }
