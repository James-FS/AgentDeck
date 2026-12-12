param(
  [Parameter(Mandatory = $true)]
  [string]$SetupPath
)

$ErrorActionPreference = 'Stop'
$setup = (Get-Item -LiteralPath $SetupPath).FullName
$installRoot = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'AgentDeckDesktop'
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\AgentDeckDesktop'
$update = Join-Path $installRoot 'Update.exe'
$programs = [Environment]::GetFolderPath('Programs')
$desktopLink = Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'AgentDeck.lnk'

function Get-StartMenuLink {
  Get-ChildItem -LiteralPath $programs -Recurse -Filter 'AgentDeck.lnk' -File -ErrorAction SilentlyContinue
}

$activeUpdater = (Test-Path -LiteralPath $update) -and -not (Test-Path -LiteralPath (Join-Path $installRoot '.dead'))
if ($activeUpdater -or (Test-Path -LiteralPath $uninstallKey) -or
    (Get-StartMenuLink) -or (Test-Path -LiteralPath $desktopLink)) {
  throw 'Installer verification needs a user profile without an existing AgentDeck desktop installation.'
}

$validation = Join-Path ([IO.Path]::GetTempPath()) ("AgentDeck-installer-" + [guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $validation
$isolatedSetup = Join-Path $validation 'AgentDeck-Setup-x64.exe'
$data = Join-Path $validation 'data'
$database = Join-Path $data 'state.sqlite'
$result = Join-Path $validation 'result.json'
Copy-Item -LiteralPath $setup -Destination $isolatedSetup

function Invoke-CheckedProcess([string]$Path, [string[]]$ProcessArguments) {
  $process = Start-Process -FilePath $Path -ArgumentList $ProcessArguments -WorkingDirectory $validation -WindowStyle Hidden -PassThru
  if (-not $process.WaitForExit(120000)) {
    Stop-Process -Id $process.Id -ErrorAction SilentlyContinue
    throw "Process timed out: $Path"
  }
  if ($process.ExitCode -ne 0) {
    $detail = if (Test-Path -LiteralPath $result) { Get-Content -LiteralPath $result -Raw } else { '' }
    throw "Process exited with code $($process.ExitCode): $Path $detail"
  }
}

function Install-TestApp {
  Invoke-CheckedProcess $isolatedSetup @('--silent')
  $entry = Get-ItemProperty -LiteralPath $uninstallKey
  $executable = Join-Path $installRoot ("app-" + $entry.DisplayVersion + '\AgentDeck.exe')
  if (-not (Test-Path -LiteralPath $executable -PathType Leaf)) { throw 'Installed executable is missing.' }

  $prefix = $installRoot + [IO.Path]::DirectorySeparatorChar
  $shell = New-Object -ComObject WScript.Shell
  $deadline = [DateTime]::UtcNow.AddSeconds(10)
  do {
    foreach ($link in Get-StartMenuLink) {
      $target = $shell.CreateShortcut($link.FullName).TargetPath
      if ($target.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase) -and (Test-Path -LiteralPath $target -PathType Leaf)) {
        return $executable
      }
    }
    Start-Sleep -Milliseconds 250
  } while ([DateTime]::UtcNow -lt $deadline)
  throw 'Start menu shortcut does not point to the AgentDeck installation.'
}

function Test-InstalledApp([string]$Executable, [string]$Phase, [switch]$ExpectExistingData) {
  $arguments = @('--agentdeck-packaging-smoke')
  if ($ExpectExistingData) { $arguments += '--agentdeck-smoke-existing-data' }
  if (Test-Path -LiteralPath $result) { Remove-Item -LiteralPath $result }
  Invoke-CheckedProcess $Executable $arguments
  $report = Get-Content -LiteralPath $result -Raw | ConvertFrom-Json
  if ($report.arch -ne 'x64' -or -not (Test-Path -LiteralPath $database)) { throw "Installed app smoke check failed: $Phase" }
  Copy-Item -LiteralPath $result -Destination (Join-Path $validation "$Phase.json")
  Write-Host "Passed: $Phase"
}

function Assert-DatabaseHash([string]$Expected, [string]$Phase) {
  if ((Get-FileHash -LiteralPath $database -Algorithm SHA256).Hash -ne $Expected) {
    throw "Installer changed the isolated data: $Phase"
  }
}

$environment = @{
  Path = "$env:SystemRoot\System32;$env:SystemRoot"
  AGENTDECK_HOME = $data
  AGENTDECK_USER_HOME = Join-Path $validation 'home'
  AGENTDECK_DESKTOP_SMOKE_DIR = $validation
  NODE_PATH = $null
}
$previous = @{}
foreach ($name in $environment.Keys) {
  $previous[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
  [Environment]::SetEnvironmentVariable($name, $environment[$name], 'Process')
}

try {
  $installed = Install-TestApp
  Test-InstalledApp $installed 'first-install'

  $before = (Get-FileHash -LiteralPath $database -Algorithm SHA256).Hash
  $installed = Install-TestApp
  Assert-DatabaseHash $before 'install-over-existing'
  Test-InstalledApp $installed 'install-over-existing' -ExpectExistingData

  $before = (Get-FileHash -LiteralPath $database -Algorithm SHA256).Hash
  Invoke-CheckedProcess $update @('--uninstall', '--silent')
  if ((Test-Path -LiteralPath $uninstallKey) -or (Test-Path -LiteralPath $installed) -or (Get-StartMenuLink)) {
    throw 'Uninstall did not remove the app, uninstall registration, and Start menu shortcut.'
  }
  Assert-DatabaseHash $before 'uninstall'
  $installed = Install-TestApp
  Assert-DatabaseHash $before 'reinstall'
  Test-InstalledApp $installed 'reinstall' -ExpectExistingData
} finally {
  try {
    if (Test-Path -LiteralPath $uninstallKey) { Invoke-CheckedProcess $update @('--uninstall', '--silent') }
  } finally {
    foreach ($name in $previous.Keys) {
      [Environment]::SetEnvironmentVariable($name, $previous[$name], 'Process')
    }
    Remove-Item -LiteralPath $isolatedSetup -ErrorAction SilentlyContinue
    Write-Host "Installer verification files: $validation"
  }
}
