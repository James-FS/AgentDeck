$ErrorActionPreference = 'Stop'
function Measure-Tree($Process, $Stage) {
    $all = Get-CimInstance Win32_Process
    $tree = @($all | Where-Object ProcessId -eq $Process.Id)
    if (!$tree.Count) { throw "App exited at $Stage" }
    $level = $tree
    while ($level.Count) {
        $level = @($all | Where-Object { $_.ParentProcessId -in $level.ProcessId })
        $tree += $level
    }
    $web = @($tree | Where-Object Name -eq msedgewebview2.exe)
    [pscustomobject]@{
        Stage = $Stage
        Time = Get-Date -Format o
        App = $Process.Id
        WebViews = $web.Count
        Pids = $tree.ProcessId -join ','
        WorkingSetMiB = [Math]::Round(($tree | Measure-Object WorkingSetSize -Sum).Sum / 1MB, 2)
        PrivateMiB = [Math]::Round(($tree | Measure-Object PrivatePageCount -Sum).Sum / 1MB, 2)
        Runtime = if ($web.Count) { (Get-Item $web[0].ExecutablePath).VersionInfo.FileVersion }
    }
}
Get-CimInstance Win32_OperatingSystem | Select-Object Caption,Version,BuildNumber
Get-CimInstance Win32_Processor | Select-Object Name,NumberOfLogicalProcessors
Get-CimInstance Win32_ComputerSystem | Select-Object TotalPhysicalMemory
$app = Start-Process "$PSScriptRoot/target/release/agentdeck-p0.exe" -ArgumentList '--cycle' -PassThru -NoNewWindow
Start-Sleep -Seconds 6
$before = Measure-Tree $app open
$before
if (!$app.CloseMainWindow()) { throw 'Cannot close window' }
Start-Sleep -Seconds 4
$closed = Measure-Tree $app resident
$closed
Start-Sleep -Seconds 10
$app.Refresh()
$after = Measure-Tree $app reopened
$after
if (!$app.CloseMainWindow() -or !$app.WaitForExit(10000)) { throw 'Cannot exit' }
if (!$before.WebViews -or $closed.WebViews -or !$after.WebViews) { throw 'Unexpected WebView2 lifetime' }
