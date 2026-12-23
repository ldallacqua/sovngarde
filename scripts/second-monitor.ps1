# Keeps the windows of the modding tools off the main monitor while a test or a tool runs, so the
# owner can keep using it. Start it before the command and stop it as soon as the command ends: left running, it
# also moves windows the owner opens. -Minutes is only the safety limit. Not the game: Skyrim puts itself back at 0,0,
# and on 2026-12-22 the owner's own game ended up on the second monitor.
#   powershell -ExecutionPolicy Bypass -File scripts/second-monitor.ps1 -Minutes 15
# It only touches programs started after it, and never gives a window the focus. With one monitor it does nothing.
param(
    [double]$Minutes = 15,
    [string[]]$Names = @('ModOrganizer', 'SSEEdit', 'SSEEdit64', 'PGPatcher', 'FasterNGIO', 'xLODGenx64', 'LODGenx64', 'Texconvx64',
        'TexGenx64', 'DynDOLODx64')
)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class SecondMonitor {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential)] struct INFO { public int Size; public RECT Monitor, Work; public uint Flags; }
    delegate bool WindowProc(IntPtr h, IntPtr l);
    delegate bool MonitorProc(IntPtr m, IntPtr dc, IntPtr r, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(WindowProc p, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumDisplayMonitors(IntPtr dc, IntPtr clip, MonitorProc p, IntPtr l);
    [DllImport("user32.dll")] static extern bool GetMonitorInfo(IntPtr m, ref INFO i);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint f);
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);

    // Real pixels, whatever each monitor's scale is. Per thread, so every call sets it.
    static void RealPixels() { SetThreadDpiAwarenessContext((IntPtr)(-4)); }

    static bool Monitors(out RECT main, out RECT other) {
        RECT m = new RECT(), o = new RECT();
        bool found = false;
        EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, delegate(IntPtr h, IntPtr dc, IntPtr r, IntPtr l) {
            INFO i = new INFO(); i.Size = Marshal.SizeOf(typeof(INFO));
            if (GetMonitorInfo(h, ref i)) {
                if ((i.Flags & 1) != 0) m = i.Monitor; else if (!found) { o = i.Work; found = true; }
            }
            return true;
        }, IntPtr.Zero);
        main = m; other = o;
        return found;
    }

    public static string Describe() {
        RealPixels();
        RECT m, o;
        if (!Monitors(out m, out o)) return null;
        return string.Format("main {0},{1} to {2},{3}; second {4},{5} to {6},{7}", m.L, m.T, m.R, m.B, o.L, o.T, o.R, o.B);
    }

    public static List<string> Move(uint[] pids) {
        RealPixels();
        List<string> moved = new List<string>();
        RECT main, other;
        if (!Monitors(out main, out other)) return moved;
        EnumWindows(delegate(IntPtr h, IntPtr l) {
            uint pid; GetWindowThreadProcessId(h, out pid);
            RECT r;
            if (Array.IndexOf(pids, pid) < 0 || !IsWindowVisible(h) || IsIconic(h) || !GetWindowRect(h, out r)) return true;
            int w = r.R - r.L, t = r.B - r.T;
            if (w <= 0 || t <= 0) return true;
            // On the main monitor, or on none.
            bool onMain = r.L < main.R && r.R > main.L && r.T < main.B && r.B > main.T;
            bool onOther = r.L < other.R && r.R > other.L && r.T < other.B && r.B > other.T;
            if (!onMain && onOther) return true;
            // A window larger than the second monitor hangs over the edge away from the main one.
            int x = other.R <= main.L ? other.R - w : other.L;
            int y = other.B <= main.T ? other.B - t : other.T;
            if (w <= other.R - other.L) x = other.L + (other.R - other.L - w) / 2;
            if (t <= other.B - other.T) y = other.T + (other.B - other.T - t) / 2;
            if (x == r.L && y == r.T) return true;
            // NOSIZE, NOZORDER, NOACTIVATE, ASYNCWINDOWPOS
            if (SetWindowPos(h, IntPtr.Zero, x, y, 0, 0, 0x4015))
                moved.Add(string.Format("process {0}: {1}x{2} from {3},{4} to {5},{6}", pid, w, t, r.L, r.T, x, y));
            return true;
        }, IntPtr.Zero);
        return moved;
    }
}
'@
$where = [SecondMonitor]::Describe()
if (-not $where) { 'Only one monitor: nothing to do.'; exit 0 }
"Watching ($where)"
$old = @(Get-Process -Name $Names -ErrorAction SilentlyContinue | ForEach-Object Id)
$end = (Get-Date).AddMinutes($Minutes)
while ((Get-Date) -lt $end) {
    $ids = @(Get-Process -Name $Names -ErrorAction SilentlyContinue | Where-Object { $old -notcontains $_.Id } | ForEach-Object { [uint32]$_.Id })
    if ($ids.Count) { [SecondMonitor]::Move([uint32[]]$ids) }
    Start-Sleep -Milliseconds 100
}
