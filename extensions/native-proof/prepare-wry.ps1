param([string]$Backend,[string]$Stage)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path "$PSScriptRoot/../..").Path
$version = '0.58.2'
$crate = "wry-$version"
$expected = 'a9fadb3ce0a4ec6f7acddf364af8bbf14f5a1e532e5d5eed3b8141cdd3b3a774'
Push-Location "$repo/src-tauri"
try {
    $metadata = cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc --features news-panel
    if ($LASTEXITCODE) { throw 'Cannot resolve locked native proof dependencies' }
    $package = ($metadata | ConvertFrom-Json).packages | Where-Object name -eq wry
    if ($package.version -ne $version) { throw 'Review the WebView2 patch for the locked Wry version' }
    $registry = Split-Path (Split-Path $package.manifest_path)
    $cache = Split-Path (Split-Path $registry)
    $archive = Join-Path $cache "cache/$(Split-Path $registry -Leaf)/$crate.crate"
    if ((Get-FileHash -LiteralPath $archive).Hash -ne $expected) { throw 'Unexpected Wry archive' }
    New-Item -ItemType Directory -Force $stage | Out-Null
    tar.exe -xf $archive -C $stage
    if ($LASTEXITCODE) { throw 'Cannot unpack Wry' }
    $source = Join-Path $stage $crate
    $patch = Join-Path $PSScriptRoot 'wry-webview2.patch'
    git -C $repo apply "--directory=$([IO.Path]::GetRelativePath($repo,$source).Replace('\','/'))" $patch
    if ($LASTEXITCODE) { throw 'WebView2 isolation patch did not apply' }
    Set-Location $Backend
    $relative = [IO.Path]::GetRelativePath($Backend,$source).Replace('\','/')
    Add-Content Cargo.toml "`n[patch.crates-io]`nwry = { path = '$relative' }"
    $lock = Get-Content Cargo.lock -Raw
    $record = '(?m)(^name = "wry"\r?\nversion = "' + [regex]::Escape($version) + '"\r?\n)source = "[^"]+"\r?\nchecksum = "' + $expected + '"\r?\n'
    if ($lock -notmatch $record) { throw 'Wry lock entry does not match the reviewed package' }
    ($lock -replace $record, '$1') | Set-Content Cargo.lock -NoNewline
 } finally {
    Pop-Location
}
