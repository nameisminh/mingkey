﻿<#
.SYNOPSIS
  Phát hành bản mới: đổi phiên bản, commit, gắn tag vX.Y.Z và đẩy lên GitHub.

.DESCRIPTION
  Đẩy tag xong, GitHub Actions (.github/workflows/release.yml) tự build bộ cài, ký bằng khoá
  trong GitHub Secrets (TAURI_SIGNING_PRIVATE_KEY) và đăng GitHub Release kèm latest.json.
  Không cần khoá ký trên máy. Xem tiến độ ở tab Actions của repo.

.EXAMPLE
  .\scripts\release.ps1 -Version 0.3.0
#>
param(
    [Parameter(Mandatory)] [ValidatePattern('^\d+\.\d+\.\d+$')] [string] $Version
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Push-Location $root
try {
    # Phiên bản: dòng version đầu tiên trong [workspace.package]
    $cargo = Join-Path $root 'Cargo.toml'
    $text = [IO.File]::ReadAllText($cargo)
    $text = [regex]::Replace($text, '(?ms)(\[workspace\.package\].*?^version\s*=\s*")[^"]*(")', "`${1}$Version`${2}", 1)
    [IO.File]::WriteAllText($cargo, $text, (New-Object Text.UTF8Encoding $false))
    cargo update -p mingkey -p mingkey-engine --offline -q
    git add Cargo.toml Cargo.lock
    # Không có gì đổi (phiên bản đã đúng) thì bỏ qua commit.
    git diff --cached --quiet
    if ($LASTEXITCODE) { git commit -q -m "Release v$Version" }
    git tag "v$Version"
    git push -q
    git push -q origin "v$Version"
    if ($LASTEXITCODE) { throw "Không đẩy được tag v$Version" }
    Write-Host "Đã đẩy v$Version. GitHub đang build và đăng: https://github.com/nameisminh/mingkey/actions"
}
finally { Pop-Location }
