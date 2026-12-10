# Packages a release of VIvid: VIvid-<Tag>.zip beside the repository, holding one folder with the launcher
# (LNX-VI.exe), the port (target\release\victory.exe), its scripts, the default bindings and the docs. Nothing
# of the player's (VIctoryData: caches, logs, saves, keys), no NVIDIA/AMD/Microsoft files (the Get-*.cmd
# scripts fetch those) and nothing of the game's. Build both first:
#   cargo build --locked --release -p victory
#   cd launcher; cargo build --release
# docs\notes\PUBLISHING.md says when and how a release is made.
param(
    [Parameter(Mandatory)][string]$Tag,
    # Where the zip goes (default: the folder that holds the repository).
    [string]$Out
)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
if (-not $Out) { $Out = Split-Path -Parent $repo }

$victory = Join-Path $repo 'target\release\victory.exe'
$launcher = Join-Path $repo 'launcher\target\release\launcher.exe'
foreach ($f in $victory, $launcher) {
    if (-not (Test-Path -LiteralPath $f)) { throw "Not built: $f" }
}
# The launcher says which release it is (launcher\src\update.rs RELEASE): the tag must match it, or the
# launcher would offer this very release as an update.
$release = Select-String -LiteralPath (Join-Path $repo 'launcher\src\update.rs') -Pattern 'pub const RELEASE: &str = "([^"]+)"'
if (-not $release -or $release.Matches[0].Groups[1].Value -ne $Tag) {
    throw "launcher\src\update.rs RELEASE is not $Tag: set it, rebuild the launcher, then package"
}

$name = "VIvid-$Tag"
$stage = Join-Path ([System.IO.Path]::GetTempPath()) $name
if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
New-Item -ItemType Directory -Path (Join-Path $stage 'target\release') -Force | Out-Null

Copy-Item -LiteralPath $launcher -Destination (Join-Path $stage 'LNX-VI.exe')
Copy-Item -LiteralPath $victory -Destination (Join-Path $stage 'target\release\victory.exe')
# Everything a player runs or reads. Play-VIctory.cmd is left out: it starts the game from the folder
# layout of the PC VIvid was tuned on (..\game, ..\VIctoryData); a player starts LNX-VI.exe instead.
$files = @('bindings.ini', 'README.md', 'LICENSE', 'victory.example.toml',
    'Get-AMD-FSR.cmd', 'Get-D3D12.cmd', 'Get-NVIDIA-DLSS.cmd', 'PLAY_FRAMEGEN.cmd', 'PLAY_FACES_FIX.cmd',
    'Play-MyRig.cmd', 'Run-Report.cmd')
foreach ($f in $files) { Copy-Item -LiteralPath (Join-Path $repo $f) -Destination $stage }
Copy-Item -LiteralPath (Join-Path $repo 'scripts') -Destination $stage -Recurse
Copy-Item -LiteralPath (Join-Path $repo 'docs') -Destination $stage -Recurse
# No backups or test folders of the scripts.
Get-ChildItem -LiteralPath (Join-Path $stage 'scripts') -Recurse -File |
    Where-Object { $_.Name -like '*.bak*' -or $_.Name -like '*.orig' } | Remove-Item -Force

$zip = Join-Path $Out "$name.zip"
if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force }
Compress-Archive -LiteralPath $stage -DestinationPath $zip
Remove-Item -LiteralPath $stage -Recurse -Force
$mb = [math]::Round((Get-Item -LiteralPath $zip).Length / 1MB, 1)
Write-Host "Made $zip ($mb MB)"
