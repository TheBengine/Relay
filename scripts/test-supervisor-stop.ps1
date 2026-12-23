# Runs the real supervise-stack.ps1 for a stack whose server has ended, and
# checks that it stops the video server and then removes the stack's records.
# A stand-in with much memory plays the video server, because a large program
# takes longer to end. Needs a work folder on C: or D:.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$WorkDirectory,[int]$Rounds=5)
$ErrorActionPreference='Stop'
$shell=Join-Path $PSHOME 'powershell.exe'
if(-not (Test-Path -LiteralPath $shell)){throw 'Run this with Windows PowerShell (powershell.exe), as Relay does.'}
$supervisor=Join-Path $PSScriptRoot 'supervise-stack.ps1'
$root=Join-Path ([IO.Path]::GetFullPath($WorkDirectory)) ('supervisor-stop-'+[guid]::NewGuid().ToString('N'))
$null=New-Item -ItemType Directory -Path $root
function Start-StandIn([string]$Ready,[int]$Megabytes){
    $code='$b=New-Object byte[] ('+$Megabytes+'*1MB);for($i=0;$i -lt $b.Length;$i+=4096){$b[$i]=1};[IO.File]::WriteAllText('''+$Ready+''',''ready'');Start-Sleep -Seconds 300'
    $encoded=[Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($code))
    $process=Start-Process -FilePath $shell -ArgumentList "-NoProfile -EncodedCommand $encoded" -WindowStyle Hidden -PassThru
    $until=[DateTime]::UtcNow.AddSeconds(60)
    while(-not (Test-Path -LiteralPath $Ready)){
        if([DateTime]::UtcNow -gt $until){throw 'A stand-in did not start.'}
        Start-Sleep -Milliseconds 50
    }
    return $process
}
$started=@()
$failed=0
try{
    $other=Start-StandIn (Join-Path $root 'other') 1
    $started+=$other
    for($round=1;$round -le $Rounds;$round++){
        $data=Join-Path $root "data $round"
        $null=New-Item -ItemType Directory -Path $data
        $relay=Start-StandIn (Join-Path $root "relay-$round") 1
        $video=Start-StandIn (Join-Path $root "video-$round") 200
        $started+=$relay,$video
        $record=[ordered]@{stack_id="round-$round";relay_pid=$relay.Id;relay_exe=$relay.Path;relay_started_at=$relay.StartTime.ToUniversalTime().ToString('o');sfu_pid=$video.Id;sfu_exe=$video.Path;sfu_started_at=$video.StartTime.ToUniversalTime().ToString('o');public_mode=$false}
        $record | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $data 'stack-instance.json') -Encoding UTF8
        Stop-Process -Id $relay.Id
        $null=$relay.WaitForExit(5000)
        $arguments='-NoProfile -ExecutionPolicy Bypass -File "{0}" -DataDirectory "{1}"' -f $supervisor,$data
        $run=Start-Process -FilePath $shell -ArgumentList $arguments -WindowStyle Hidden -PassThru -RedirectStandardError (Join-Path $root "error-$round.log") -RedirectStandardOutput (Join-Path $root "output-$round.log")
        $null=$run.Handle # Without it the exit code is lost.
        if(-not $run.WaitForExit(30000)){Stop-Process -Id $run.Id;throw 'The supervisor did not finish.'}
        $left=Test-Path -LiteralPath (Join-Path $data 'stack-instance.json')
        $video.Refresh()
        if($run.ExitCode -ne 0 -or $left -or -not $video.HasExited){
            $failed++
            Write-Output "Round ${round}: exit code $($run.ExitCode), record left behind: $left, video server ended: $($video.HasExited)"
        }
    }
    $other.Refresh()
    if($other.HasExited){throw 'A program outside the stack was stopped.'}
}finally{
    foreach($process in $started){$process.Refresh();if(-not $process.HasExited){Stop-Process -Id $process.Id -ErrorAction SilentlyContinue}}
}
if($failed){throw "The stack's records stayed behind in $failed of $Rounds rounds."}
Write-Output "The video server ended and its records were removed in $Rounds of $Rounds rounds."
