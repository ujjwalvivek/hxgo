<#
.SYNOPSIS
  Start hxgo automatically at logon (hidden), restarting it if it stops. Safe to run again.
  Logs: %LOCALAPPDATA%\hxgo\hxgo.log    Remove: ./tools/uninstall-autostart.ps1
#>
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot
$name = 'hxgo'
$log  = Join-Path $env:LOCALAPPDATA 'hxgo\hxgo.log'
New-Item -ItemType Directory -Force (Split-Path $log) | Out-Null
if (-not (Test-Path "$repo\server\target\release\hxgo.exe")) { throw 'Build first: ./run.ps1 (then Ctrl+C).' }

$pwsh = (Get-Command pwsh).Source
$cmd  = "& '$repo\run.ps1' -SkipBuild *> '$log'"
$action   = New-ScheduledTaskAction -Execute $pwsh -Argument "-NoProfile -WindowStyle Hidden -Command `"$cmd`"" -WorkingDirectory $repo
$trigger  = New-ScheduledTaskTrigger -AtLogOn -User "$env:USERDOMAIN\$env:USERNAME"
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable `
              -ExecutionTimeLimit ([TimeSpan]::Zero) -RestartCount 999 -RestartInterval (New-TimeSpan -Minutes 1) `
              -MultipleInstances IgnoreNew
$principal = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\$env:USERNAME" -LogonType Interactive -RunLevel Limited

if (Get-ScheduledTask -TaskName $name -ErrorAction SilentlyContinue) {
    Stop-ScheduledTask -TaskName $name -ErrorAction SilentlyContinue
    Unregister-ScheduledTask -TaskName $name -Confirm:$false
}
Register-ScheduledTask -TaskName $name -Action $action -Trigger $trigger -Settings $settings -Principal $principal `
    -Description 'hxgo phone code server (tools/install-autostart.ps1)' | Out-Null
Start-ScheduledTask -TaskName $name
Start-Sleep 3
Get-ScheduledTask -TaskName $name | Select-Object TaskName, State | Format-Table -AutoSize
Write-Host "hxgo starts at every logon. Log: $log" -ForegroundColor Green
