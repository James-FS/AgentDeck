$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
function Invoke-Checked {
    $exe, $parameters = $args
    & $exe @parameters
    if ($LASTEXITCODE) { throw "$exe failed ($LASTEXITCODE)" }
}

# Keep the local and CI gates identical. Timings still appear locally; Actions
# gets collapsible logs and a summary (including the first failing stage).
if ($env:GITHUB_STEP_SUMMARY) {
    @('## P0 check timings', '', '| Stage | Result | Seconds |', '| --- | --- | ---: |') |
        Add-Content -LiteralPath $env:GITHUB_STEP_SUMMARY
}
function Invoke-Stage([string]$Name, [scriptblock]$Check) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $result = 'failed'
    if ($env:GITHUB_ACTIONS -eq 'true') { Write-Host "::group::$Name" }
    try {
        & $Check
        $result = 'passed'
    } finally {
        $timer.Stop()
        $seconds = $timer.Elapsed.TotalSeconds.ToString('F2', [Globalization.CultureInfo]::InvariantCulture)
        if ($env:GITHUB_ACTIONS -eq 'true') { Write-Host '::endgroup::' }
        Write-Host "${Name}: $result (${seconds}s)"
        if ($env:GITHUB_STEP_SUMMARY) {
            "| $Name | $result | $seconds |" | Add-Content -LiteralPath $env:GITHUB_STEP_SUMMARY
        }
    }
}

Invoke-Stage 'Rust fmt' { Invoke-Checked cargo fmt --check }
Invoke-Stage 'Rust tests' { Invoke-Checked cargo test --locked }
Invoke-Stage 'Rust clippy' { Invoke-Checked cargo clippy --locked --all-targets '--' -D warnings }
Invoke-Stage 'Bindings export and drift check' {
    $bindings = '../src/generated/bindings.ts'
    $before = (Get-FileHash $bindings).Hash
    Invoke-Checked cargo run --locked '--' --export
    if ($before -ne (Get-FileHash $bindings).Hash) { throw 'Bindings changed. Review and commit regenerated output.' }
}
Invoke-Stage 'Frontend install and build' {
    Invoke-Checked npm.cmd --prefix ../src ci
    Invoke-Checked npm.cmd --prefix ../src run build
}
Invoke-Stage 'Rust release (custom-protocol)' { Invoke-Checked cargo build --locked --release --features custom-protocol }
