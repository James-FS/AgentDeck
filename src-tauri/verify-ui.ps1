$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$env:AGENTDECK_P0_WEBVIEW = "$PSScriptRoot/target/verify-webview"
Add-Type -AssemblyName UIAutomationClient
$env:AGENTDECK_P0_FIXTURE = (New-Item -ItemType Directory "target/notify-$([guid]::NewGuid())").FullName
./measure.ps1 | ForEach-Object {
    if ($_.Stage -in 'open','reopened') {
        $_.Stage
        $root = [Windows.Automation.AutomationElement]::FromHandle((Get-Process -Id $_.App).MainWindowHandle)
        function Read-ProbeText {
            $root.FindAll([Windows.Automation.TreeScope]::Descendants,[Windows.Automation.Condition]::TrueCondition) |
                ForEach-Object { $_.Current.Name } | Where-Object { $_ }
        }
        $before = Read-ProbeText
        $before
        if ($before -notcontains "AgentDeck P0" -or $before -notcontains "收到目录变化通知 0 次") { throw "Initial IPC failed" }
        Set-Content "$env:AGENTDECK_P0_FIXTURE/$($_.Stage)" 'synthetic'
        Start-Sleep -Seconds 1
        $after = Read-ProbeText
        $after
        if (!($after -match "^收到目录变化通知 [1-9][0-9]* 次$")) { throw "Event missing" }
    }
}
