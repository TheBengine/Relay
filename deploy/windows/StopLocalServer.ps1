<#
Stops this installation's own local Relay server before Setup replaces its files.

Setup runs this from {tmp} after verifying its hash, with a verified copy of the
new relay-server.exe as -StopBinary (so the installed binary is never locked by
the stop request). Only servers started from this installation's relay.exe or
dist\relay-server.exe are considered, and only when the process, its
server-runtime.json and managed-instance.json all agree on pid, executable,
data folder, server id and instance id. The stop is the server's own graceful
`--stop`; no process is ever killed. Exit 0 = nothing left running.

Dot-source with -FunctionsOnly to load the functions without acting
(scripts\test-installer-server-stop.ps1 does this).
#>
[CmdletBinding()]
param(
    [string]$InstallDirectory,
    [string]$StopBinary,
    [switch]$FunctionsOnly
)
$ErrorActionPreference = 'Stop'

function Get-SetupDirectPath([string]$Path) {
    if ([string]::IsNullOrWhiteSpace($Path)) { throw 'A path is required.' }
    if ($Path.StartsWith('\\')) { throw 'Network and device paths are refused.' }
    $full = [IO.Path]::GetFullPath($Path)
    $root = [IO.Path]::GetPathRoot($full)
    if ($root -notmatch '^[A-Za-z]:\\$') { throw 'Use a direct local drive path.' }
    if ((New-Object IO.DriveInfo $root).DriveType -ne [IO.DriveType]::Fixed) {
        throw 'Mapped, network and removable drives are refused.'
    }
    $cursor = $full
    while ($cursor -and $cursor.Length -gt $root.Length) {
        if (Test-Path -LiteralPath $cursor) {
            $item = Get-Item -LiteralPath $cursor -Force
            if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
                throw 'Redirected paths (links or junctions) are refused.'
            }
        }
        $cursor = [IO.Path]::GetDirectoryName($cursor)
    }
    return $full
}

function Get-SetupComparablePath([string]$Path) {
    if ([string]::IsNullOrWhiteSpace($Path)) { return '' }
    $value = $Path
    if ($value.StartsWith('\\?\')) { $value = $value.Substring(4) }
    return [IO.Path]::GetFullPath($value).TrimEnd('\').ToLowerInvariant()
}

# The single --data argument of a server command line: --data "x", --data x or --data="x".
function Get-SetupServerData([string]$CommandLine) {
    $pattern = '(?:^|\s)--data(?:=|\s+)(?:"([^"]*)"|(\S+))'
    $found = [regex]::Matches([string]$CommandLine, $pattern)
    if ($found.Count -ne 1) { throw 'The server command line must name exactly one data folder.' }
    $match = $found[0]
    $value = if ($match.Groups[1].Success) { $match.Groups[1].Value } else { $match.Groups[2].Value }
    if ([string]::IsNullOrWhiteSpace($value)) { throw 'The server data folder is empty.' }
    return $value
}

function Test-SetupServerIdentity($Process, $Runtime, $Managed, [string]$Data) {
    $exe = Get-SetupComparablePath $Process.ExecutablePath
    $dataPath = Get-SetupComparablePath $Data
    foreach ($record in @($Runtime, $Managed)) {
        if ($null -eq $record) { throw 'A server record is missing.' }
        if ([int64]$record.pid -ne [int64]$Process.ProcessId) { throw 'The server record names another process.' }
        if ((Get-SetupComparablePath ([string]$record.exe)) -ne $exe) { throw 'The server record names another executable.' }
        if ((Get-SetupComparablePath ([string]$record.data)) -ne $dataPath) { throw 'The server record names another data folder.' }
    }
    foreach ($field in @('server_id', 'instance_id')) {
        $a = [string]$Runtime.$field; $b = [string]$Managed.$field
        if ([string]::IsNullOrWhiteSpace($a) -or $a -ne $b) { throw "The server records disagree about $field." }
    }
    return $true
}

function Read-SetupServerRecord([string]$Path) {
    $path = Get-SetupDirectPath $Path
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw 'A server record is missing.' }
    if ((Get-Item -LiteralPath $path).Length -gt 64KB) { throw 'A server record is too large.' }
    return (Get-Content -LiteralPath $path -Raw -Encoding UTF8 | ConvertFrom-Json)
}

# Plans only for servers started from this installation's own binaries.
function Get-SetupServerPlans([string]$InstallDirectory, $Processes) {
    $install = Get-SetupDirectPath $InstallDirectory
    $owned = @(
        (Get-SetupComparablePath (Join-Path $install 'relay-server.exe')),
        (Get-SetupComparablePath (Join-Path $install 'dist\relay-server.exe'))
    )
    foreach ($process in @($Processes)) {
        if ($null -eq $process -or -not $process.ExecutablePath) { continue }
        if ($owned -notcontains (Get-SetupComparablePath $process.ExecutablePath)) { continue }
        $data = Get-SetupDirectPath (Get-SetupServerData $process.CommandLine)
        $runtime = Read-SetupServerRecord (Join-Path $data 'server-runtime.json')
        $managed = Read-SetupServerRecord (Join-Path $data 'managed-instance.json')
        $null = Test-SetupServerIdentity $process $runtime $managed $data
        [pscustomobject]@{ Process = $process; Data = $data }
    }
}

# The app runs its local server as a stack: after the Relay server exits, the
# stack's supervisor stops this installation's video server (livekit-server.exe)
# within about a second and then removes stack-instance.json. Setup refused to
# continue while that video server was still running, so the first Install
# click after a stop usually failed. Wait for it too; nothing is killed here.
function Test-SetupStackClosing([string]$InstallDirectory, [string]$Data) {
    if (-not (Test-Path -LiteralPath (Join-Path $Data 'stack-instance.json'))) { return $false }
    $install = Get-SetupDirectPath $InstallDirectory
    $video = @(
        (Get-SetupComparablePath (Join-Path $install 'livekit-server.exe')),
        (Get-SetupComparablePath (Join-Path $install 'dist\livekit-server.exe'))
    )
    foreach ($process in @(Get-Process -Name 'livekit-server' -ErrorAction SilentlyContinue)) {
        $path = try { $process.Path } catch { $null }
        if ($path -and ($video -contains (Get-SetupComparablePath $path))) { return $true }
    }
    return $false
}

# Setup extracts the verified server copy under a .payload name. PowerShell's
# call operator treats such a file as a document and refused to run it
# ("Cannot run a document in the middle of a pipeline"), so every stop failed.
# CreateProcess runs the program whatever its extension, without a window.
function Invoke-SetupStopRequest([string]$Binary, [string]$Data) {
    $start = New-Object System.Diagnostics.ProcessStartInfo
    $start.FileName = $Binary
    $start.Arguments = '--data "' + $Data.TrimEnd('\') + '" --stop'
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $process = [System.Diagnostics.Process]::Start($start)
    $output = $process.StandardOutput.ReadToEndAsync()
    $errors = $process.StandardError.ReadToEndAsync()
    if (-not $process.WaitForExit(15000)) {
        throw 'The stop request did not finish. No process was killed.'
    }
    $process.WaitForExit()
    if ($process.ExitCode -ne 0) {
        $detail = ($errors.Result + ' ' + $output.Result).Trim()
        throw ('Graceful stop failed. No process was killed. ' + $detail).Trim()
    }
}

function Stop-SetupServers([string]$InstallDirectory, [string]$StopBinary) {
    $binary = Get-SetupDirectPath $StopBinary
    if (-not (Test-Path -LiteralPath $binary -PathType Leaf)) { throw 'The stop helper is missing.' }
    $processes = @(Get-CimInstance Win32_Process -Filter "Name='relay-server.exe'")
    $plans = @(Get-SetupServerPlans $InstallDirectory $processes)
    foreach ($plan in $plans) {
        Invoke-SetupStopRequest $binary $plan.Data
    }
    foreach ($plan in $plans) {
        $id = [int]$plan.Process.ProcessId
        $deadline = (Get-Date).AddSeconds(20)
        while ((Get-Date) -lt $deadline) {
            $running = Get-Process -Id $id -ErrorAction SilentlyContinue
            $record = Test-Path -LiteralPath (Join-Path $plan.Data 'server-runtime.json')
            if (-not $running -and -not $record -and
                -not (Test-SetupStackClosing $InstallDirectory $plan.Data)) { break }
            Start-Sleep -Milliseconds 100
        }
        if (Get-Process -Id $id -ErrorAction SilentlyContinue) {
            throw 'Shutdown was requested but the server is still closing. No process was killed.'
        }
        if (Test-SetupStackClosing $InstallDirectory $plan.Data) {
            throw 'The server stopped but its video server is still closing. No process was killed.'
        }
    }
    return $plans.Count
}

if ($FunctionsOnly) { return }
try {
    $count = Stop-SetupServers $InstallDirectory $StopBinary
    Write-Output "Stopped $count local Relay server(s)."
    exit 0
} catch {
    Write-Error $_.Exception.Message -ErrorAction Continue
    exit 1
}
