$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
$output = Join-Path $repo 'work/windows-local'

$executable = $null
& (Join-Path $PSScriptRoot 'packaging.ps1') -OutputDirectory $output -SnapshotInputs -PassThru | ForEach-Object {
    if ($_ -is [IO.FileInfo]) {
        $executable = $_
    } else {
        Write-Host $_
    }
}
if ($null -eq $executable) {
    throw '打包未返回 AgentDeck.exe。'
}

$configPath = Join-Path $executable.DirectoryName 'backend/tauri.conf.json'
$version = (Get-Content -LiteralPath $configPath -Raw | ConvertFrom-Json).version
$probe = Start-Process -FilePath $executable.FullName -ArgumentList '--verify-install', $version `
    -WindowStyle Hidden -Wait -PassThru
if ($probe.ExitCode -ne 0) {
    throw "AgentDeck $version 自检失败（退出码 $($probe.ExitCode)）。"
}

$running = @(Get-Process -Name AgentDeck -ErrorAction SilentlyContinue)
if ($running.Count) {
    Write-Host '新版构建完成。请保存草稿，再从 AgentDeck 的设置或托盘菜单退出。退出后会自动启动新版。'
    Wait-Process -InputObject $running
}

$client = Start-Process -FilePath $executable.FullName -WorkingDirectory $executable.DirectoryName -PassThru
$deadline = [DateTime]::UtcNow.AddSeconds(20)
do {
    Start-Sleep -Milliseconds 250
    $client.Refresh()
} until ($client.HasExited -or ($client.MainWindowHandle -ne 0 -and $client.Responding) -or [DateTime]::UtcNow -ge $deadline)
if ($client.HasExited -or $client.MainWindowHandle -eq 0 -or !$client.Responding) {
    throw "AgentDeck 启动失败。程序路径：$($executable.FullName)"
}
Write-Host "已启动 AgentDeck $version（PID $($client.Id)）。$($executable.FullName)"
