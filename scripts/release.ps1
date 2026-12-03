<#
.SYNOPSIS
  Build bộ cài MingKey đã ký và (tuỳ chọn) đăng lên GitHub Releases để app tự cập nhật.

.DESCRIPTION
  1. Đổi phiên bản trong Cargo.toml (workspace).
  2. Build bộ cài NSIS, ký bằng khoá riêng ở %USERPROFILE%\.tauri\mingkey.key.
  3. Tạo latest.json (file mà app đọc để biết có bản mới).
  4. Với -Publish: commit, gắn tag vX.Y.Z, push, tạo GitHub Release kèm bộ cài, .sig và latest.json.

  App kiểm tra: https://github.com/nameisminh/mingkey/releases/latest/download/latest.json

.EXAMPLE
  .\scripts\release.ps1 -Version 0.2.0 -Notes "Sửa lỗi gõ uw"            # chỉ build, xem trước
  .\scripts\release.ps1 -Version 0.2.0 -Notes "Sửa lỗi gõ uw" -Publish   # build và đăng
#>
param(
    [Parameter(Mandatory)] [ValidatePattern('^\d+\.\d+\.\d+$')] [string] $Version,
    [string] $Notes = "",
    [switch] $Publish
)
$ErrorActionPreference = 'Stop'

# Chạy lệnh ngoài (cargo, git, gh): dòng in ra stderr không phải lỗi, chỉ mã thoát khác 0 mới là lỗi.
function Invoke-Native([string] $Exe, [string[]] $Args_) {
    $old = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        & $Exe @Args_ 2>&1 | ForEach-Object {
            if ($_ -is [System.Management.Automation.ErrorRecord]) { $_.Exception.Message } else { "$_" }
        } | Out-Host
    }
    finally { $ErrorActionPreference = $old }
    if ($LASTEXITCODE) { throw "$Exe $($Args_ -join ' ') lỗi (mã $LASTEXITCODE)" }
}
$root = Split-Path $PSScriptRoot -Parent
$repo = 'nameisminh/mingkey'
$keyPath = Join-Path $HOME '.tauri\mingkey.key'
if (-not (Test-Path $keyPath)) { throw "Không thấy khoá ký $keyPath. Tạo bằng: cargo tauri signer generate -w `"$keyPath`"" }

# 1. Phiên bản: dòng version đầu tiên trong [workspace.package]
$cargo = Join-Path $root 'Cargo.toml'
$text = [IO.File]::ReadAllText($cargo)
$text = [regex]::Replace($text, '(?ms)(\[workspace\.package\].*?^version\s*=\s*")[^"]*(")', "`${1}$Version`${2}", 1)
[IO.File]::WriteAllText($cargo, $text, (New-Object Text.UTF8Encoding $false))
Write-Host "Phiên bản: $Version"

# 2. Build có ký
$env:TAURI_SIGNING_PRIVATE_KEY = [IO.File]::ReadAllText($keyPath)
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ''
Push-Location (Join-Path $root 'app')
try { Invoke-Native cargo @('tauri', 'build') }
finally { Pop-Location; Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY, Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD -ErrorAction SilentlyContinue }

$bundle = Join-Path $root 'target\release\bundle\nsis'
$setupName = "MingKey_${Version}_x64-setup.exe"
$setup = Join-Path $bundle $setupName
$sig = "$setup.sig"
if (-not (Test-Path $sig)) { throw "Không thấy chữ ký $sig" }

# 3. latest.json
$latest = [ordered]@{
    version   = $Version
    notes     = $Notes
    pub_date  = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    platforms = [ordered]@{
        'windows-x86_64' = [ordered]@{
            signature = [IO.File]::ReadAllText($sig).Trim()
            url       = "https://github.com/$repo/releases/download/v$Version/$setupName"
        }
    }
}
$latestPath = Join-Path $bundle 'latest.json'
[IO.File]::WriteAllText($latestPath, ($latest | ConvertTo-Json -Depth 5), (New-Object Text.UTF8Encoding $false))
Write-Host "Đã tạo:`n  $setup`n  $sig`n  $latestPath"

if (-not $Publish) {
    Write-Host "`nChưa đăng. Chạy lại với -Publish để commit, gắn tag v$Version và tạo GitHub Release."
    return
}

# 4. Đăng
Push-Location $root
try {
    Invoke-Native git @('add', 'Cargo.toml', 'Cargo.lock')
    # Không có gì đổi (vd. phát hành lại đúng phiên bản đang có) thì bỏ qua commit.
    git diff --cached --quiet
    if ($LASTEXITCODE) { Invoke-Native git @('commit', '-m', "Release v$Version") }
    Invoke-Native git @('tag', "v$Version")
    Invoke-Native git @('push')
    Invoke-Native git @('push', 'origin', "v$Version")
    Invoke-Native gh @('release', 'create', "v$Version", $setup, $sig, $latestPath, '--repo', $repo, '--title', "MingKey $Version", '--notes', $Notes)
    Write-Host "Đã đăng v$Version. Các máy đang chạy MingKey sẽ tự nhận bản mới."
}
finally { Pop-Location }
