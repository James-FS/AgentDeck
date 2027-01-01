# Windows-only offline proof. Never change the registry cache or the release build.
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path "$PSScriptRoot/../..").Path
$env:CARGO_TARGET_DIR = Join-Path $repo 'work/exn-native-target'
$stage = Join-Path $repo ('work/exn-wry-' + [guid]::NewGuid().ToString('N'))
Push-Location "$repo/src-tauri"
try {
    # Resolve only Wry from a local path. Keep all other versions locked.
    $backend = Join-Path $stage 'src-tauri'
    New-Item -ItemType Directory $backend, "$stage/extensions/native-proof" | Out-Null
    Copy-Item src,icons,Cargo.toml,Cargo.lock,build.rs,rust-toolchain.toml,tauri.conf.json $backend -Recurse
    Copy-Item "$PSScriptRoot/sample.adext" "$stage/extensions/native-proof/"
    Set-Location $backend
    & "$PSScriptRoot/prepare-wry.ps1" -Backend $backend -Stage $stage
    cargo test --locked --features exn-native-proof grant_is_specific_to_registered_identity_and_exact_bytes
    if ($LASTEXITCODE) { throw 'Registry binding test failed' }
    cargo build --locked --features exn-native-proof
    if ($LASTEXITCODE) { throw 'Offline proof build failed' }
} finally {
    Pop-Location
}
