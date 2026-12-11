# Starts the game the way LNX-VI does, lets it run for -Seconds with nobody at the controls (the title plays its
# opening by itself), ends it, and prints the run report. For A/B tests of code changes:
#   powershell -File scripts\bench-unattended.ps1 -Seconds 300 -Tag before
#   powershell -File scripts\bench-unattended.ps1 -Seconds 300 -Tag after -More VICTORY_X=1
param(
    [int]$Seconds = 300,
    [string]$Tag = 'bench',
    [string[]]$More = @(),
    [ValidateSet('release', 'diag')][string]$Build = 'release',
    # series-x: leave out the launcher's -SeriesS (for comparing the two consoles).
    [ValidateSet('', 'series-s', 'series-x')][string]$Console = '',
    # A PowerShell command run -AtSceneSeconds into the scene (a memory dump, a screenshot), with
    # $env:VICTORY_BENCH_PID set to the game's process id.
    [string]$AtScene = '',
    [int]$AtSceneSeconds = 60
)
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot
$cfg = @{}
Get-Content (Join-Path $env:LOCALAPPDATA 'LNX-VI\launcher.cfg') | ForEach-Object { if ($_ -match '^\s*([^=]+?)\s*=\s*(.*)$') { $cfg[$Matches[1]] = $Matches[2].Trim() } }
foreach ($pair in ($cfg['env'] -split '\s+' | Where-Object { $_ -match '=' })) { $k, $v = $pair -split '=', 2; Set-Item "env:$k" $v }
$words = @($cfg['launch_args'] -split '\s+' | Where-Object { $_ })
$flags = @($words | Where-Object { $_ -like '-*' })
if ($Console -eq 'series-x') { $flags = @($flags | Where-Object { $_ -ne '-SeriesS' }) }
if ($Console -eq 'series-s' -and $flags -notcontains '-SeriesS') { $flags += '-SeriesS' }
$pairs = @($words | Where-Object { $_ -notlike '-*' }) + $More
$logs = Join-Path $env:VICTORY_HOME 'logs'
$before = @(Get-ChildItem $logs -Filter 'victory-nvidia-*.log' | ForEach-Object Name)
$argv = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', (Join-Path $repo 'scripts\play-nvidia.ps1'), '-Exe', (Join-Path $cfg['game_dir'] 'game_scarlett_master.exe')) + $flags + @('-Preload', '-NoPreloadWindow', '-Build', $Build)
if ($pairs.Count) { $argv += @('-More', ($pairs -join ',')) }
$t0 = Get-Date
$p = Start-Process powershell.exe -ArgumentList $argv -WorkingDirectory $repo -WindowStyle Hidden -PassThru
# The clock starts when the game's window is up.
while (-not (Get-Process vivid, victory -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "*\target\*" } | Where-Object { $_.MainWindowHandle -ne 0 })) {
    if ($p.HasExited) { throw "the script ended before the game started (exit $($p.ExitCode))" }
    if (((Get-Date) - $t0).TotalMinutes -gt 30) { throw 'no game window after 30 min' }
    Start-Sleep 2
}
$up = Get-Date
Write-Host ("game window after {0:N0} s" -f ($up - $t0).TotalSeconds)
# Past the player screen with Enter (the A button) until the save's opening scene draws (1,000 draws a frame
# or more in the window's title), then -Seconds of it.
$keysScript = Join-Path $PSScriptRoot 'game-input.ps1'
$scene = $null
while (-not $scene) {
    if (((Get-Date) - $up).TotalMinutes -gt 15) { Get-Process vivid, victory -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "*\target\*" } | Stop-Process -Force; throw 'the scene never began' }
    $title = (Get-Process vivid, victory -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "*\target\*" } | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1).MainWindowTitle
    if ($title -match '(\d+) draws/frame' -and [int]$Matches[1] -ge 1000) { $scene = Get-Date; break }
    if ($title -match ' (\d+) draws/frame' -and [int]$Matches[1] -lt 20 -and ((Get-Date) - $up).TotalSeconds -gt 8) {
        & powershell -NoProfile -ExecutionPolicy Bypass -File $keysScript -Keys Enter -Gap 0.2 | Out-Null
    }
    Start-Sleep 4
}
Write-Host ("the scene began {0:N0} s after the window; running {1} s" -f ($scene - $up).TotalSeconds, $Seconds)
if ($AtScene -and $AtSceneSeconds -lt $Seconds) {
    Start-Sleep $AtSceneSeconds
    $env:VICTORY_BENCH_PID = (Get-Process vivid, victory -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "*\target\*" } | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1).Id
    try { Invoke-Expression $AtScene } catch { Write-Host "the -AtScene command failed: $_" }
    Start-Sleep ($Seconds - $AtSceneSeconds)
} else {
    Start-Sleep $Seconds
}
Get-Process vivid, victory -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "*\target\*" } | Stop-Process -Force
$p.WaitForExit(30000) | Out-Null
$log = Get-ChildItem $logs -Filter 'victory-nvidia-*.log' | Where-Object { $before -notcontains $_.Name } | Sort-Object LastWriteTime | Select-Object -Last 1
if (-not $log) { throw 'no new log' }
$named = Join-Path $logs ("bench-{0}-{1}" -f $Tag, $log.Name)
Copy-Item $log.FullName $named
python (Join-Path $repo 'scripts\run-report.py') $named | Out-Null
Write-Host "log: $named"
Get-Content ($named -replace ".log$", ".report.txt") -TotalCount 40
