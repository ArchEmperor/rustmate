param([bool]$Enable)
$ErrorActionPreference = 'Stop'
$vendor = '*:\Program Files\GIGABYTE\*'

$services = Get-CimInstance Win32_Service | Where-Object PathName -like $vendor | ForEach-Object Name
$tasks = Get-ScheduledTask | Where-Object { $_.Actions.Execute -like $vendor }
$run = Get-Item 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run'
$startup = $run.GetValueNames() | Where-Object { $run.GetValue($_) -like $vendor }

# Same switch Task Manager uses: 2 = enabled, 3 = disabled.
$approved = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32'
[byte[]]$flag = @($(if ($Enable) { 2 } else { 3 })) + @(0) * 11
foreach ($name in $startup) { Set-ItemProperty $approved $name $flag -Type Binary }

if ($Enable) {
    $services | ForEach-Object { Set-Service $_ -StartupType Automatic }
    $tasks | Enable-ScheduledTask | Out-Null
    return
}

# Services go first, they restart the rest.
foreach ($name in $services) {
    Set-Service $name -StartupType Disabled
    Stop-Service $name -Force
}
$tasks | Disable-ScheduledTask | Out-Null
$tasks | Stop-ScheduledTask
Get-Process | Where-Object { $_.Path -like $vendor -or $_.Name -eq 'GiMATE' } |
    Stop-Process -Force -ErrorAction SilentlyContinue
