# Measures switches on this PC with nobody at the controls: runs scripts\bench-unattended.ps1 (the save's
# opening scene) as it is and with each candidate, in rounds that change the order, then prints a table and
# writes it to VIctoryData\logs\tune-<time>.txt. About 7 minutes a run: 2 rounds of 4 candidates and the plain
# run are 10 runs, a bit over an hour. Leave the PC alone while it runs (no other games, no browser videos).
#   powershell -File scripts\tune-rig.ps1
#   powershell -File scripts\tune-rig.ps1 -Rounds 3 -Candidates 'VICTORY_WIDE_NESTED=1','VICTORY_X=1,VICTORY_Y=2'
# A candidate wins when its steady fps is higher than the plain runs' in EVERY round and its stutters are not
# worse; add the winners to the launcher's SETTINGS > Launch arguments.
param(
    [int]$Seconds = 300,
    [int]$Rounds = 2,
    [string[]]$Candidates = @(
        # A pass begun inside a pass offers its pieces to idle threads (flat on a 16 GB PC that pages).
        'VICTORY_WIDE_NESTED=1',
        # A big texture's read and hash in 1 MiB pieces on several threads (the same).
        'VICTORY_WIDE_TEXTURE_READ=1',
        # The copies' CPU sides back in a file sent through upload snapshots (the Radeon profile has them in
        # shared memory: +9 % steady fps on the 16 GB PC; this checks it holds here).
        'VICTORY_CARD_CPU_FILE=1',
        # The submitting thread without a core of its own (the profile gives it one).
        'VICTORY_SUBMIT_CORE_ALONE=0'
    )
)
$ErrorActionPreference = 'Stop'
$bench = Join-Path $PSScriptRoot 'bench-unattended.ps1'
$fields = [ordered]@{
    steady = 'FPS, steady stretches'
    median = 'FPS median while playing'
    low = 'FPS low \(10th percentile'
    submit = 'Submitting thread per frame'
    stutter = 'Stutters per minute of play'
    longest = 'Longest frame'
    card = 'Graphics card busy'
}
function Measure-Run([string]$name, [string]$more) {
    $argv = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $bench, '-Seconds', $Seconds, '-Tag', ("tune-" + ($name -replace '[^A-Za-z0-9]', '')))
    if ($more) { $argv += @('-More', $more) }
    Write-Host ("{0:HH:mm} {1}" -f (Get-Date), $name)
    $out = & powershell.exe @argv 2>&1 | ForEach-Object { "$_" }
    $row = [ordered]@{ run = $name }
    foreach ($k in $fields.Keys) {
        $line = $out | Where-Object { $_ -match "^$($fields[$k])" } | Select-Object -First 1
        $row[$k] = if ($line -match '(-?[0-9.]+)\s*$') { [double]$Matches[1] } else { $null }
    }
    $row.log = ($out | Where-Object { $_ -like 'log:*' } | Select-Object -First 1) -replace '^log:\s*', ''
    [pscustomobject]$row
}
$results = @()
for ($r = 1; $r -le $Rounds; $r++) {
    $order = if ($r % 2) { $Candidates } else { $Candidates[($Candidates.Count - 1)..0] }
    $results += Measure-Run "plain #$r" ''
    foreach ($c in $order) {
        try { $results += Measure-Run "$c #$r" $c } catch { Write-Host "  failed: $_" }
    }
}
$results += Measure-Run "plain #$($Rounds + 1)" ''
$table = $results | Format-Table run, steady, median, low, submit, stutter, longest, card -AutoSize | Out-String -Width 200
$plain = @($results | Where-Object { $_.run -like 'plain*' -and $_.steady })
$base = if ($plain) { ($plain | Measure-Object steady -Average).Average } else { 0 }
$baseStutter = if ($plain) { ($plain | Measure-Object stutter -Average).Average } else { 0 }
$verdicts = foreach ($c in $Candidates) {
    $mine = @($results | Where-Object { $_.run -like "$c #*" -and $_.steady })
    if (-not $mine) { "$c : no result"; continue }
    $fps = ($mine | Measure-Object steady -Average).Average
    $st = ($mine | Measure-Object stutter -Average).Average
    $wins = @($mine | Where-Object { $_.steady -gt ($plain | Measure-Object steady -Maximum).Maximum }).Count
    $verdict = if ($wins -eq $mine.Count -and $st -le $baseStutter * 1.1) { 'KEEP' } elseif ($fps -lt $base * 0.97) { 'worse' } else { 'no clear difference' }
    '{0,-40} steady {1,5:N1} fps against {2,5:N1} plain ({3:+0.0;-0.0} %), stutters/min {4:N0} against {5:N0}: {6}' -f $c, $fps, $base, (100 * ($fps / [math]::Max($base, 0.01) - 1)), $st, $baseStutter, $verdict
}
$text = $table + "`r`n" + ($verdicts -join "`r`n") + "`r`n`r`nLogs:`r`n" + (($results | ForEach-Object { "$($_.run): $($_.log)" }) -join "`r`n")
$logDir = @($results | Where-Object { $_.log } | ForEach-Object { Split-Path $_.log })[0]
if (-not $logDir) { $logDir = Split-Path $PSScriptRoot }
$file = Join-Path $logDir ("tune-{0:yyyyMMdd-HHmm}.txt" -f (Get-Date))
Set-Content -Path $file -Value $text -Encoding utf8
Write-Host $text
Write-Host "written to $file"
