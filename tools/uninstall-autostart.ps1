<# Stop hxgo and remove the autostart task made by install-autostart.ps1. #>
$name = 'hxgo'
if (Get-ScheduledTask -TaskName $name -ErrorAction SilentlyContinue) {
    Stop-ScheduledTask -TaskName $name -ErrorAction SilentlyContinue
    Unregister-ScheduledTask -TaskName $name -Confirm:$false
    Get-Process hxgo -ErrorAction SilentlyContinue | Stop-Process -Force
    Write-Host 'hxgo autostart removed and hxgo stopped.' -ForegroundColor Green
} else {
    Write-Host 'No hxgo autostart task found.'
}
