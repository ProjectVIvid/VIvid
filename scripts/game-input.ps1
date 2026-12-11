# For unattended benches: a picture of the game's window, and keys pressed in it.
#   game-input.ps1 -Shot out.png            the window as it is now
#   game-input.ps1 -Keys Enter,Enter,Down   brings the window to the front and presses them, 1.5 s apart
param([string]$Shot = '', [string[]]$Keys = @(), [double]$Gap = 1.5, [int]$HoldMs = 120)
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class GameWin {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, IntPtr pid);
  [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool attach);
  [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
  [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] public static extern uint MapVirtualKey(uint code, uint type);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int dx, int dy, uint d, UIntPtr e);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
}
'@
$p = Get-Process vivid, victory -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "*\target\*" } | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $p) { Write-Host 'no game window'; exit 1 }
$h = $p.MainWindowHandle
$vk = @{ Enter = 0x0D; Esc = 0x1B; Space = 0x20; Up = 0x26; Down = 0x28; Left = 0x25; Right = 0x27; Backspace = 0x08; Tab = 0x09; Shift = 0x10; W = 0x57; A = 0x41; S = 0x53; D = 0x44 }
if ($Keys.Count) {
    # Windows refuses SetForegroundWindow to a process that is not in front (a run started from a
    # background shell: the keys then went to another window and the bench sat on the player screen for
    # its whole 15 minutes, 2026-12-05). A tap of Alt and borrowing the front window's input let it through.
    [void][GameWin]::ShowWindow($h, 9)
    for ($try = 0; $try -lt 5 -and [GameWin]::GetForegroundWindow() -ne $h; $try++) {
        $front = [GameWin]::GetWindowThreadProcessId([GameWin]::GetForegroundWindow(), [IntPtr]::Zero)
        $me = [GameWin]::GetCurrentThreadId()
        [void][GameWin]::AttachThreadInput($me, $front, $true)
        [GameWin]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero); [GameWin]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero)
        [void][GameWin]::BringWindowToTop($h); [void][GameWin]::SetForegroundWindow($h)
        [void][GameWin]::AttachThreadInput($me, $front, $false)
        Start-Sleep -Milliseconds 200
    }
    if ([GameWin]::GetForegroundWindow() -ne $h) { Write-Host 'game window not brought to the front: keys may go elsewhere' }
    Start-Sleep -Milliseconds 400
    foreach ($k in $Keys) {
        if ($k -like 'Hold*') { $parts = $k -split ':'; $code = [byte]$vk[$parts[1]]; $ms = [int]$parts[2] } else { $code = [byte]$vk[$k]; $ms = $HoldMs }
        $scan = [byte][GameWin]::MapVirtualKey($code, 0)
        [GameWin]::keybd_event($code, $scan, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds $ms
        [GameWin]::keybd_event($code, $scan, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds ([int]($Gap * 1000))
    }
}
if ($Shot) {
    $r = New-Object GameWin+RECT; [void][GameWin]::GetWindowRect($h, [ref]$r)
    $w = $r.R - $r.L; $ht = $r.B - $r.T
    $bmp = New-Object Drawing.Bitmap $w, $ht
    $g = [Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($r.L, $r.T, 0, 0, $bmp.Size)
    $small = New-Object Drawing.Bitmap $bmp, ([int]($w / 2)), ([int]($ht / 2))
    $small.Save($Shot, [Drawing.Imaging.ImageFormat]::Png); Write-Host "saved $Shot ($w x $ht)"
}
