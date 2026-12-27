<#
.SYNOPSIS
Registers a daily Windows task that keeps Relay's signed update metadata fresh.

.DESCRIPTION
Runs scripts\refresh-update-metadata.py once a day and at logon, as the current
user (the publisher store is DPAPI-protected for this user on this PC). The
script does nothing until less than 14 days remain, then re-signs the live
release's metadata and pushes only those JSON files to gh-pages.

The task runs only while this user is signed in (DPAPI needs the user's logon),
and catches up after a missed run. Output is appended to refresh.log in -Work,
which is trimmed to its last 200 lines on each run.

Remove it with: Unregister-ScheduledTask -TaskName 'Relay update metadata refresh'
#>
param(
    [Parameter(Mandatory)] [string] $Store,
    [Parameter(Mandatory)] [string] $Work,
    [Parameter(Mandatory)] [string] $Pages,
    [string] $Python = (Get-Command python -ErrorAction Stop).Source,
    # With the phones' feed: -Channel beta, android
    [ValidateSet('early', 'beta', 'stable', 'android')] [string[]] $Channel = 'beta'
)
$ErrorActionPreference = 'Stop'
$script = Join-Path $PSScriptRoot 'refresh-update-metadata.py'
foreach ($path in @($Store, $Pages, $script)) {
    if (-not (Test-Path -LiteralPath $path)) { throw "Missing: $path" }
}
New-Item -ItemType Directory -Force -Path $Work | Out-Null
$log = Join-Path $Work 'refresh.log'

# One small wrapper so the log stays bounded instead of growing forever.
$runner = Join-Path $Work 'run-refresh.ps1'
$renew = ($Channel | ForEach-Object {
    "& '$Python' '$script' --store '$Store' --work '$Work' --pages '$Pages' --channel $_ --push *>&1 |`n    Add-Content -LiteralPath `$log"
}) -join "`n"
@"
`$ErrorActionPreference = 'Continue'
`$log = '$log'
"--- `$(Get-Date -Format o)" | Add-Content -LiteralPath `$log
$renew
`$lines = Get-Content -LiteralPath `$log -Tail 200
Set-Content -LiteralPath `$log -Value `$lines
"@ | Set-Content -LiteralPath $runner -Encoding UTF8

# conhost --headless gives powershell, python and git a console that is never
# shown; powershell -WindowStyle Hidden still flashes a window first.
$action = New-ScheduledTaskAction -Execute 'conhost.exe' `
    -Argument "--headless powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File `"$runner`""
$triggers = @(
    (New-ScheduledTaskTrigger -Daily -At 18:00),
    (New-ScheduledTaskTrigger -AtLogOn -User "$env:USERDOMAIN\$env:USERNAME")
)
$settings = New-ScheduledTaskSettingsSet -StartWhenAvailable -RunOnlyIfNetworkAvailable `
    -ExecutionTimeLimit (New-TimeSpan -Minutes 30) -MultipleInstances IgnoreNew
$principal = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\$env:USERNAME" -LogonType Interactive -RunLevel Limited
Register-ScheduledTask -TaskName 'Relay update metadata refresh' -Action $action -Trigger $triggers `
    -Settings $settings -Principal $principal -Force | Out-Null
"Registered 'Relay update metadata refresh' (daily 18:00 and at logon). Log: $log"
