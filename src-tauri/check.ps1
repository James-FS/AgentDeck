$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
function Invoke-Checked {
    $exe, $parameters = $args
    & $exe @parameters
    if ($LASTEXITCODE) { throw "$exe failed ($LASTEXITCODE)" }
}
Invoke-Checked cargo fmt --check
Invoke-Checked cargo test --locked
Invoke-Checked cargo clippy --locked --all-targets '--' -D warnings
$bindings = '../src/generated/bindings.ts'
$before = (Get-FileHash $bindings).Hash
Invoke-Checked cargo run --locked '--' --export
if ($before -ne (Get-FileHash $bindings).Hash) { throw 'Bindings changed. Review and commit regenerated output.' }
Invoke-Checked npm.cmd --prefix ../src ci
Invoke-Checked npm.cmd --prefix ../src run build
Invoke-Checked cargo build --locked --release --features custom-protocol
