param(
    [Parameter(Mandatory)][string]$OutputDirectory,
    [switch]$SnapshotInputs,
    [switch]$PassThru
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
$out = [IO.Path]::GetFullPath($OutputDirectory)
$work = Join-Path $repo 'work'
if (!$out.StartsWith($work + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Choose an output directory under the repository work directory.'
}
New-Item -ItemType Directory -Force $out | Out-Null
$run = Join-Path $out ("build-" + (Get-Date -Format 'yyyyMMdd-HHmmss-ffff'))
$backend = Join-Path $run 'backend'
$frontend = Join-Path $run 'dist'
$env:TEMP = Join-Path $run 'tmp'
$env:TMP = $env:TEMP
$env:CARGO_TARGET_DIR = Join-Path $out 'target'
New-Item -ItemType Directory $backend, $env:TEMP | Out-Null

function Invoke-Checked([string]$Program, [string[]]$Arguments) {
    Write-Host "$Program $($Arguments -join ' ')"
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program failed ($LASTEXITCODE)" }
}

function Get-InputManifest([string]$Root, [string[]]$Entries) {
    foreach ($entry in $Entries) {
        Get-ChildItem -LiteralPath (Join-Path $Root $entry) -Recurse -File -Force | ForEach-Object {
            $relative = $_.FullName.Substring($Root.Length + 1)
            "$relative $((Get-FileHash -LiteralPath $_.FullName).Hash)"
        }
    }
}

function Assert-SameManifest([string[]]$Expected, [string[]]$Actual, [string]$Label) {
    if (Compare-Object $Expected $Actual -CaseSensitive) { throw "$Label changed during packaging." }
}

function Assert-NoSourceTarget([string]$SourceRoot) {
    if (Test-Path -LiteralPath (Join-Path $SourceRoot 'target')) {
        throw 'src-tauri/target must be absent during packaging.'
    }
}

function Assert-Packages([string]$Run, [string]$Release) {
    $setup = Join-Path $Run 'AgentDeck-Setup.exe'
    $zip = Join-Path $Run 'AgentDeck-Portable.zip'
    foreach ($package in Get-Item -LiteralPath $setup, $zip) {
        if ($package.Length -ge 30000000) { throw "$($package.Name) must be smaller than 30,000,000 bytes." }
    }

    $verify = Join-Path $Run 'verify'
    $installed = Join-Path $verify 'Installed'
    $portable = Join-Path $verify 'Portable'
    New-Item -ItemType Directory $verify | Out-Null
    Invoke-Checked $setup @('--install-dir', $installed)
    Expand-Archive -LiteralPath $zip -DestinationPath $portable
    $expected = (Get-FileHash -LiteralPath $Release).Hash
    foreach ($directory in @($installed, $portable)) {
        $files = @(Get-ChildItem -LiteralPath $directory -Force)
        if ($files.Count -ne 1 -or $files[0].Name -cne 'AgentDeck.exe' -or
            (Get-FileHash -LiteralPath $files[0].FullName).Hash -ne $expected) {
            throw "Packaged payload differs from Release in $directory."
        }
    }
    Write-Host "Setup and ZIP both contain Release SHA-256 $expected"
}

$toolchain = "$env:USERPROFILE\.msvc-toolchain\MSVC\14.44.35207"
$sdk = 'C:\Program Files (x86)\Windows Kits\10'
$sdkVersion = '10.0.26100.0'
$env:PATH = "$env:USERPROFILE\.cargo\bin;$toolchain\bin\Hostx64\x64;$sdk\bin\$sdkVersion\x64;" + $env:PATH
$env:INCLUDE = "$toolchain\include;$sdk\Include\$sdkVersion\ucrt;$sdk\Include\$sdkVersion\um;$sdk\Include\$sdkVersion\shared"
$env:LIB = "$toolchain\lib\x64;$sdk\Lib\$sdkVersion\ucrt\x64;$sdk\Lib\$sdkVersion\um\x64"
$env:CC = 'cl.exe'
$env:RUSTFLAGS = '-C target-feature=+crt-static -C linker=rust-lld'
$env:TAURI_CONFIG = $null

Write-Host "Packaging run: $run"
Assert-NoSourceTarget $PSScriptRoot
$frontendRoot = Join-Path $repo 'src'
$frontendInputs = @('app', 'features', 'generated', 'shared', 'index.html', 'overlay.html', 'news.html', 'package.json', 'package-lock.json', 'tsconfig.json', 'vite.config.ts')
$backendInputs = @('src', 'icons', 'Cargo.toml', 'Cargo.lock', 'build.rs', 'rust-toolchain.toml', 'tauri.conf.json')
$setupInput = 'packaging\setup.cpp'
$packagingInputs = @('packaging.ps1', $setupInput)
$frontendBefore = @(Get-InputManifest $frontendRoot $frontendInputs)
$backendBefore = @(Get-InputManifest $PSScriptRoot $backendInputs)
$packagingBefore = @(Get-InputManifest $PSScriptRoot $packagingInputs)

foreach ($entry in $backendInputs) {
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot $entry) -Destination $backend -Recurse
}
Assert-SameManifest $backendBefore @(Get-InputManifest $backend $backendInputs) 'Backend snapshot'
Copy-Item -LiteralPath (Join-Path $PSScriptRoot $setupInput) -Destination $run
Assert-SameManifest $packagingBefore @(Get-InputManifest $PSScriptRoot $packagingInputs) 'Packaging inputs'
$frontendBefore | Sort-Object | Set-Content (Join-Path $run 'frontend-inputs.sha256')
$backendBefore | Sort-Object | Set-Content (Join-Path $run 'backend-inputs.sha256')
$packagingBefore | Sort-Object | Set-Content (Join-Path $run 'packaging-inputs.sha256')

if ($SnapshotInputs) {
    $frontendSnapshot = Join-Path $run 'frontend'
    New-Item -ItemType Directory $frontendSnapshot | Out-Null
    foreach ($entry in $frontendInputs) {
        Copy-Item -LiteralPath (Join-Path $frontendRoot $entry) -Destination $frontendSnapshot -Recurse
    }
    Assert-SameManifest $frontendBefore @(Get-InputManifest $frontendSnapshot $frontendInputs) 'Frontend snapshot'
    $frontendRoot = $frontendSnapshot
    Invoke-Checked 'npm.cmd' @('--prefix', $frontendRoot, 'ci')
}

Push-Location $frontendRoot
try {
    Invoke-Checked '.\node_modules\.bin\vite.cmd' @('build', '--configLoader', 'runner', '--outDir', $frontend)
} finally { Pop-Location }
Assert-SameManifest $frontendBefore @(Get-InputManifest $frontendRoot $frontendInputs) 'Frontend inputs'

$config = Get-Content -LiteralPath (Join-Path $backend 'tauri.conf.json') -Raw | ConvertFrom-Json
$config.productName = 'AgentDeck'
$config.identifier = 'dev.agentdeck.app'
$config.app.windows[0].title = 'AgentDeck'
$config.app | Add-Member -NotePropertyName appDirectoriesOverride -NotePropertyValue @{ localData = '$LOCALDATA/AgentDeck-v2' } -Force
$config.build.frontendDist = '../dist'
$config.build.PSObject.Properties.Remove('devUrl')
[IO.File]::WriteAllText((Join-Path $backend 'tauri.conf.json'), ($config | ConvertTo-Json -Depth 20))

& "$repo/extensions/native-proof/prepare-wry.ps1" -Backend $backend -Stage $run
Invoke-Checked 'node.exe' @("$repo/extensions/news/build.mjs", '--desktop', "$backend/news.adext")
Push-Location $backend
try {
    Invoke-Checked 'cargo.exe' @('build', '--offline', '--locked', '--release', '--features', 'custom-protocol,news-panel')
} finally { Pop-Location }

$release = Join-Path $run 'AgentDeck.exe'
Copy-Item -LiteralPath (Join-Path $env:CARGO_TARGET_DIR 'release\agentdeck-p0.exe') -Destination $release
Push-Location $run
try {
    '101 RCDATA "AgentDeck.exe"' | Set-Content -LiteralPath 'payload.rc' -Encoding ASCII
    Invoke-Checked 'rc.exe' @('/nologo', '/fo', 'payload.res', 'payload.rc')
    $expectedSetupHash = ($packagingBefore -clike "$setupInput *").Split(' ')[-1]
    $actualSetupHash = (Get-FileHash -LiteralPath 'setup.cpp').Hash
    if ($actualSetupHash -cne $expectedSetupHash) { throw 'Installer source copy differs from the recorded SHA-256.' }
    Write-Host "Installer compiler input setup.cpp SHA-256 $actualSetupHash matches snapshot"
    Invoke-Checked 'cl.exe' @('/nologo', '/EHsc', '/std:c++17', '/O2', '/MT', 'setup.cpp', 'payload.res', 'shell32.lib', 'ole32.lib', '/Fe:AgentDeck-Setup.exe', 'uuid.lib')
    Compress-Archive -LiteralPath 'AgentDeck.exe' -DestinationPath 'AgentDeck-Portable.zip' -CompressionLevel Optimal
} finally { Pop-Location }

Assert-Packages $run $release
Assert-SameManifest $frontendBefore @(Get-InputManifest $frontendRoot $frontendInputs) 'Frontend inputs'
if (!$SnapshotInputs) {
    Assert-SameManifest $backendBefore @(Get-InputManifest $PSScriptRoot $backendInputs) 'Backend inputs'
    Assert-SameManifest $packagingBefore @(Get-InputManifest $PSScriptRoot $packagingInputs) 'Packaging inputs'
}
Assert-NoSourceTarget $PSScriptRoot

Get-Item -LiteralPath @($release, (Join-Path $run 'AgentDeck-Setup.exe'), (Join-Path $run 'AgentDeck-Portable.zip')) |
    ForEach-Object { [PSCustomObject]@{ File = $_.FullName; Bytes = $_.Length; SHA256 = (Get-FileHash -LiteralPath $_.FullName).Hash } } |
    Export-Csv -LiteralPath (Join-Path $run 'artifacts.csv') -NoTypeInformation

if ($PassThru) {
    Get-Item -LiteralPath $release
}
