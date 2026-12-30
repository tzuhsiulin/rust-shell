# Compare explorer and rust-shell on the same metrics.
# Does not replace the shell. Safe on windows-latest CI.
# A metric that cannot run is written as unmeasured. Never invent numbers.
# Keep this script ASCII. CI and the VM runner invoke Windows PowerShell 5.1,
# which reads a BOM-less file as the system ANSI code page and fails to parse UTF-8.

param(
    [string]$RustShellExe = '',
    [string]$ExplorerExe = '',
    [int]$Runs = 10,
    [int]$IdleSeconds = 60,
    [string]$OutDir = '',
    [switch]$SkipExplorerRestart,
    [switch]$DropWarmup
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

if ([string]::IsNullOrWhiteSpace($RustShellExe)) {
    $RustShellExe = Join-Path $PSScriptRoot '..\target\release\rust-shell.exe'
}
if ([string]::IsNullOrWhiteSpace($ExplorerExe)) {
    $ExplorerExe = Join-Path $env:SystemRoot 'explorer.exe'
}
if ([string]::IsNullOrWhiteSpace($OutDir)) {
    $OutDir = Join-Path $env:TEMP 'explorer-compare'
}
if ($Runs -lt 1) { throw 'Runs must be at least 1' }
if ($IdleSeconds -lt 1) { throw 'IdleSeconds must be at least 1' }
if (-not (Test-Path -LiteralPath $RustShellExe)) { throw "missing $RustShellExe" }
if (-not (Test-Path -LiteralPath $ExplorerExe)) { throw "missing $ExplorerExe" }

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

Add-Type @"
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public static class CompareNative {
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT {
        public int Left;
        public int Top;
        public int Right;
        public int Bottom;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct POINT {
        public int X;
        public int Y;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct MSG {
        public IntPtr hwnd;
        public uint message;
        public IntPtr wParam;
        public IntPtr lParam;
        public uint time;
        public POINT pt;
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    public struct WNDCLASSW {
        public uint style;
        public WndProcDelegate lpfnWndProc;
        public int cbClsExtra;
        public int cbWndExtra;
        public IntPtr hInstance;
        public IntPtr hIcon;
        public IntPtr hCursor;
        public IntPtr hbrBackground;
        public string lpszMenuName;
        public string lpszClassName;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct BITMAPINFOHEADER {
        public uint biSize;
        public int biWidth;
        public int biHeight;
        public ushort biPlanes;
        public ushort biBitCount;
        public uint biCompression;
        public uint biSizeImage;
        public int biXPelsPerMeter;
        public int biYPelsPerMeter;
        public uint biClrUsed;
        public uint biClrImportant;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct BITMAPINFO {
        public BITMAPINFOHEADER bmiHeader;
        public uint bmiColors;
    }

    [StructLayout(LayoutKind.Sequential, Pack = 4)]
    public struct PROPERTYKEY {
        public Guid fmtid;
        public uint pid;
    }

    [StructLayout(LayoutKind.Explicit)]
    public struct PROPVARIANT {
        [FieldOffset(0)] public ushort vt;
        [FieldOffset(8)] public IntPtr ptr;
    }

    [ComImport, Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    public interface IPropertyStore {
        int GetCount(out uint cProps);
        int GetAt(uint iProp, out PROPERTYKEY pkey);
        int GetValue(ref PROPERTYKEY key, out PROPVARIANT pv);
        int SetValue(ref PROPERTYKEY key, ref PROPVARIANT pv);
        int Commit();
    }

    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);
    public delegate IntPtr WndProcDelegate(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindow(string lpClassName, string lpWindowName);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr FindWindowEx(IntPtr hwndParent, IntPtr hwndChildAfter, string lpszClass, string lpszWindow);
    [DllImport("user32.dll")]
    public static extern bool EnumWindows(EnumWindowsProc lpEnumFunc, IntPtr lParam);
    [DllImport("user32.dll")]
    public static extern bool IsWindow(IntPtr hWnd);
    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);
    [DllImport("user32.dll")]
    public static extern bool GetClientRect(IntPtr hWnd, out RECT lpRect);
    [DllImport("user32.dll")]
    public static extern bool ClientToScreen(IntPtr hWnd, ref POINT lpPoint);
    [DllImport("user32.dll")]
    public static extern uint GetDpiForWindow(IntPtr hWnd);
    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetClassName(IntPtr hWnd, StringBuilder lpClassName, int nMaxCount);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetWindowTextLength(IntPtr hWnd);
    [DllImport("user32.dll", EntryPoint = "GetWindowLongPtrW")]
    public static extern IntPtr GetWindowLongPtr64(IntPtr hWnd, int nIndex);
    [DllImport("user32.dll", EntryPoint = "GetWindowLongW")]
    public static extern int GetWindowLong32(IntPtr hWnd, int nIndex);
    [DllImport("user32.dll")]
    public static extern IntPtr GetWindow(IntPtr hWnd, uint uCmd);
    [DllImport("user32.dll")]
    public static extern IntPtr GetAncestor(IntPtr hWnd, uint gaFlags);
    [DllImport("user32.dll")]
    public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")]
    public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
    [DllImport("user32.dll")]
    public static extern bool UpdateWindow(IntPtr hWnd);
    [DllImport("user32.dll")]
    public static extern bool InvalidateRect(IntPtr hWnd, IntPtr lpRect, bool bErase);
    [DllImport("user32.dll")]
    public static extern bool DestroyWindow(IntPtr hWnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern ushort RegisterClassW(ref WNDCLASSW lpWndClass);
    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern IntPtr CreateWindowExW(
        uint dwExStyle, string lpClassName, string lpWindowName, uint dwStyle,
        int x, int y, int nWidth, int nHeight,
        IntPtr hWndParent, IntPtr hMenu, IntPtr hInstance, IntPtr lpParam);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr DefWindowProcW(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern bool PeekMessageW(out MSG lpMsg, IntPtr hWnd, uint wMsgFilterMin, uint wMsgFilterMax, uint wRemoveMsg);
    [DllImport("user32.dll")]
    public static extern bool TranslateMessage(ref MSG lpMsg);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr DispatchMessageW(ref MSG lpMsg);
    [DllImport("user32.dll")]
    public static extern bool PostMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll", SetLastError = true)]
    public static extern IntPtr SendMessageTimeout(
        IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam,
        uint fuFlags, uint uTimeout, out IntPtr lpdwResult);
    [DllImport("user32.dll")]
    public static extern bool SetCursorPos(int X, int Y);
    [DllImport("user32.dll")]
    public static extern void mouse_event(int dwFlags, int dx, int dy, int dwData, UIntPtr dwExtraInfo);
    [DllImport("user32.dll")]
    public static extern void keybd_event(byte bVk, byte bScan, uint dwFlags, UIntPtr dwExtraInfo);
    [DllImport("user32.dll")]
    public static extern IntPtr GetDC(IntPtr hWnd);
    [DllImport("user32.dll")]
    public static extern int ReleaseDC(IntPtr hWnd, IntPtr hDC);

    [DllImport("gdi32.dll")]
    public static extern IntPtr CreateCompatibleDC(IntPtr hdc);
    [DllImport("gdi32.dll")]
    public static extern bool DeleteDC(IntPtr hdc);
    [DllImport("gdi32.dll")]
    public static extern IntPtr CreateDIBSection(IntPtr hdc, ref BITMAPINFO pbmi, uint usage, out IntPtr ppvBits, IntPtr hSection, uint offset);
    [DllImport("gdi32.dll")]
    public static extern IntPtr SelectObject(IntPtr hdc, IntPtr h);
    [DllImport("gdi32.dll")]
    public static extern bool DeleteObject(IntPtr ho);
    [DllImport("gdi32.dll")]
    public static extern bool BitBlt(IntPtr hdc, int x, int y, int cx, int cy, IntPtr hdcSrc, int x1, int y1, uint rop);

    [DllImport("dwmapi.dll")]
    public static extern int DwmGetWindowAttribute(IntPtr hwnd, uint dwAttribute, out uint pvAttribute, uint cbAttribute);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr GetModuleHandleW(string lpModuleName);

    [DllImport("shell32.dll")]
    public static extern int SHGetPropertyStoreForWindow(
        IntPtr hwnd, ref Guid riid, [MarshalAs(UnmanagedType.Interface)] out IPropertyStore ppv);

    [DllImport("ole32.dll")]
    public static extern int PropVariantClear(ref PROPVARIANT pvar);

    private static bool s_probeClassRegistered = false;
    private static WndProcDelegate s_wndProc = new WndProcDelegate(ProbeWndProc);
    private const string ProbeClassName = "RustShellCompareProbeWindow";

    private static IntPtr ProbeWndProc(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam) {
        return DefWindowProcW(hWnd, msg, wParam, lParam);
    }

    public static void PumpMessages() {
        MSG msg;
        while (PeekMessageW(out msg, IntPtr.Zero, 0, 0, 1)) {
            TranslateMessage(ref msg);
            DispatchMessageW(ref msg);
        }
    }

    public static long GetExStyle(IntPtr hWnd) {
        if (IntPtr.Size == 8) {
            return GetWindowLongPtr64(hWnd, -20).ToInt64();
        }
        return GetWindowLong32(hWnd, -20);
    }

    public static string WindowClass(IntPtr hWnd) {
        var sb = new StringBuilder(256);
        int len = GetClassName(hWnd, sb, sb.Capacity);
        return len > 0 ? sb.ToString() : string.Empty;
    }

    public static bool IsWindowCloaked(IntPtr hWnd) {
        uint cloaked = 0;
        int hr = DwmGetWindowAttribute(hWnd, 14, out cloaked, 4);
        return hr == 0 && cloaked != 0;
    }

    public static bool IsWindowResponsive(IntPtr hWnd, uint timeoutMs) {
        if (hWnd == IntPtr.Zero || !IsWindow(hWnd)) return false;
        IntPtr result;
        IntPtr ok = SendMessageTimeout(hWnd, 0x0000, IntPtr.Zero, IntPtr.Zero, 0x0002 | 0x0001, timeoutMs, out result);
        return ok != IntPtr.Zero;
    }

    public static int ScalePx(int px, uint dpi) {
        uint d = dpi == 0 ? 96u : dpi;
        return (int)((px * (int)d + 48) / 96);
    }

    public static bool IsUsableTaskbar(IntPtr hWnd) {
        if (hWnd == IntPtr.Zero || !IsWindow(hWnd) || !IsWindowVisible(hWnd)) return false;
        if (IsWindowCloaked(hWnd)) return false;
        RECT r;
        if (!GetWindowRect(hWnd, out r)) return false;
        if ((r.Right - r.Left) < 200 || (r.Bottom - r.Top) < 24) return false;
        return IsWindowResponsive(hWnd, 250);
    }

    public static int WaitUsableTaskbarFromClock(string className, Stopwatch clock, int timeoutMs) {
        while (clock.ElapsedMilliseconds < timeoutMs) {
            IntPtr hWnd = FindWindow(className, null);
            if (IsUsableTaskbar(hWnd)) {
                return (int)clock.ElapsedMilliseconds;
            }
            Thread.Sleep(2);
        }
        return -1;
    }

    private static bool IsStartHostPid(uint pid, HashSet<uint> startPids) {
        return pid != 0 && startPids.Contains(pid);
    }

    private static HashSet<uint> CollectStartHostPids() {
        var pids = new HashSet<uint>();
        foreach (var p in Process.GetProcessesByName("StartMenuExperienceHost")) {
            try { pids.Add((uint)p.Id); } catch { }
            p.Dispose();
        }
        return pids;
    }

    private static bool IsVisibleSizedUncloaked(IntPtr hWnd, int minW, int minH) {
        if (hWnd == IntPtr.Zero || !IsWindow(hWnd) || !IsWindowVisible(hWnd)) return false;
        if (IsWindowCloaked(hWnd)) return false;
        RECT r;
        if (!GetWindowRect(hWnd, out r)) return false;
        return (r.Right - r.Left) >= minW && (r.Bottom - r.Top) >= minH;
    }

    public static IntPtr FindVisibleExplorerStartWindow() {
        var startPids = CollectStartHostPids();
        IntPtr cur = IntPtr.Zero;
        while (true) {
            cur = FindWindowEx(IntPtr.Zero, cur, "Windows.UI.Core.CoreWindow", null);
            if (cur == IntPtr.Zero) break;
            if (!IsVisibleSizedUncloaked(cur, 200, 200)) continue;
            uint pid;
            GetWindowThreadProcessId(cur, out pid);
            if (IsStartHostPid(pid, startPids)) {
                return cur;
            }
        }
        IntPtr classic = FindWindow("DV2ControlHost", null);
        if (IsVisibleSizedUncloaked(classic, 200, 200)) {
            return classic;
        }
        IntPtr found = IntPtr.Zero;
        EnumWindows((hWnd, lParam) => {
            if (!IsVisibleSizedUncloaked(hWnd, 200, 200)) return true;
            uint pid;
            GetWindowThreadProcessId(hWnd, out pid);
            if (IsStartHostPid(pid, startPids)) {
                found = hWnd;
                return false;
            }
            if (WindowClass(hWnd) == "ApplicationFrameWindow") {
                IntPtr child = FindWindowEx(hWnd, IntPtr.Zero, "Windows.UI.Core.CoreWindow", null);
                if (child != IntPtr.Zero && IsVisibleSizedUncloaked(child, 200, 200)) {
                    uint childPid;
                    GetWindowThreadProcessId(child, out childPid);
                    if (IsStartHostPid(childPid, startPids)) {
                        found = child;
                        return false;
                    }
                }
            }
            return true;
        }, IntPtr.Zero);
        return found;
    }

    public static IntPtr FindVisibleRustStartWindow() {
        IntPtr hWnd = FindWindow("RustShellStart", null);
        if (!IsVisibleSizedUncloaked(hWnd, 200, 200)) return IntPtr.Zero;
        return hWnd;
    }

    public static int CountRustShellTaskbarWindows() {
        int count = 0;
        EnumWindows((hWnd, lParam) => {
            if (!IsWindowVisible(hWnd)) return true;
            if (IsWindowCloaked(hWnd)) return true;
            string cls = WindowClass(hWnd);
            if (cls == "RustShellDesktop" || cls == "RustShellTaskbar" || cls == "RustShellStart" || cls == "RustShellTrayOverflow") {
                return true;
            }
            if (GetAncestor(hWnd, 2) != hWnd) return true;
            if (GetWindowTextLength(hWnd) <= 0) return true;
            long ex = GetExStyle(hWnd);
            bool appWin = (ex & 0x00040000L) != 0;
            bool toolWin = (ex & 0x00000080L) != 0;
            bool noActivate = (ex & 0x08000000L) != 0;
            bool owned = GetWindow(hWnd, 4) != IntPtr.Zero;
            if (noActivate && !appWin) return true;
            if (owned && !appWin) return true;
            if (toolWin && !appWin) return true;
            count++;
            return true;
        }, IntPtr.Zero);
        return count;
    }

    public static bool GetRustShellStartButtonPoint(IntPtr taskbarHwnd, out POINT screenPt) {
        screenPt = new POINT();
        RECT client;
        if (!GetClientRect(taskbarHwnd, out client)) return false;
        uint dpi = GetDpiForWindow(taskbarHwnd);
        if (dpi == 0) dpi = 96;
        int width = client.Right - client.Left;
        int height = client.Bottom - client.Top;
        int button = ScalePx(40, dpi);
        int gap = ScalePx(8, dpi);
        int padding = ScalePx(12, dpi);
        int showDesktopW = ScalePx(8, dpi);
        int clockPad = ScalePx(12, dpi);
        int clockW = ScalePx(96, dpi);
        int clockLeft = width - showDesktopW - clockPad - clockW;
        int sysIcon = ScalePx(16, dpi);
        int pillPad = ScalePx(8, dpi);
        int pillGap = ScalePx(8, dpi);
        int pillW = pillPad * 2 + 3 * sysIcon + 2 * pillGap;
        int trayLeft = clockLeft - gap - pillW;
        int windowsRight = trayLeft >= padding ? (trayLeft - gap) : (clockLeft - gap);

        int taskWindows = CountRustShellTaskbarWindows();
        int groupW = button + gap + button + gap + button;
        for (int i = 0; i < taskWindows; i++) {
            int next = groupW + gap + button;
            if (padding + next > windowsRight) break;
            groupW = next;
        }
        int groupLeft = (width - groupW) / 2;
        if (groupLeft + groupW > windowsRight) groupLeft = windowsRight - groupW;
        if (groupLeft < padding) groupLeft = padding;

        int y = (height - button) / 2;
        screenPt.X = groupLeft + button / 2;
        screenPt.Y = y + button / 2;
        return ClientToScreen(taskbarHwnd, ref screenPt);
    }

    public static void ClickScreenPoint(int x, int y) {
        SetCursorPos(x, y);
        mouse_event(0x0002, 0, 0, 0, UIntPtr.Zero);
        mouse_event(0x0004, 0, 0, 0, UIntPtr.Zero);
    }

    public static byte[] CaptureScreenRect(RECT r) {
        int w = r.Right - r.Left;
        int h = r.Bottom - r.Top;
        if (w <= 0 || h <= 0) return null;
        IntPtr screenDc = GetDC(IntPtr.Zero);
        if (screenDc == IntPtr.Zero) return null;
        IntPtr memDc = CreateCompatibleDC(screenDc);
        if (memDc == IntPtr.Zero) {
            ReleaseDC(IntPtr.Zero, screenDc);
            return null;
        }
        try {
            var bmi = new BITMAPINFO();
            bmi.bmiHeader.biSize = (uint)Marshal.SizeOf(typeof(BITMAPINFOHEADER));
            bmi.bmiHeader.biWidth = w;
            bmi.bmiHeader.biHeight = -h;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = 0;
            IntPtr bits;
            IntPtr dib = CreateDIBSection(screenDc, ref bmi, 0, out bits, IntPtr.Zero, 0);
            if (dib == IntPtr.Zero || bits == IntPtr.Zero) return null;
            IntPtr old = SelectObject(memDc, dib);
            byte[] buf = null;
            try {
                if (BitBlt(memDc, 0, 0, w, h, screenDc, r.Left, r.Top, 0x00CC0020)) {
                    buf = new byte[w * h * 4];
                    Marshal.Copy(bits, buf, 0, buf.Length);
                }
            } finally {
                SelectObject(memDc, old);
                DeleteObject(dib);
            }
            return buf;
        } finally {
            DeleteDC(memDc);
            ReleaseDC(IntPtr.Zero, screenDc);
        }
    }

    public static int CountChangedPixels(byte[] a, byte[] b) {
        if (a == null || b == null || a.Length != b.Length) return -1;
        int changed = 0;
        for (int i = 0; i < a.Length; i += 4) {
            int db = Math.Abs(a[i] - b[i]);
            int dg = Math.Abs(a[i + 1] - b[i + 1]);
            int dr = Math.Abs(a[i + 2] - b[i + 2]);
            if (dr + dg + db >= 24) changed++;
        }
        return changed;
    }

    public static bool GetTaskbarButtonBand(IntPtr taskbarHwnd, out RECT band) {
        band = new RECT();
        RECT r;
        if (!GetWindowRect(taskbarHwnd, out r)) return false;
        uint dpi = GetDpiForWindow(taskbarHwnd);
        if (dpi == 0) dpi = 96;
        int trayReserve = ScalePx(230, dpi);
        band.Left = r.Left + 4;
        band.Right = Math.Max(band.Left + 120, r.Right - trayReserve);
        if (band.Right > r.Right - 4) band.Right = r.Right - 4;
        band.Top = r.Top + 2;
        band.Bottom = r.Bottom - 2;
        return (band.Right - band.Left) >= 80 && (band.Bottom - band.Top) >= 16;
    }

    private static void SetWindowAppUserModelId(IntPtr hWnd, string appId) {
        Guid iid = new Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99");
        IPropertyStore store;
        if (SHGetPropertyStoreForWindow(hWnd, ref iid, out store) != 0 || store == null) return;
        var key = new PROPERTYKEY {
            fmtid = new Guid("9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3"),
            pid = 5
        };
        var pv = new PROPVARIANT();
        if (string.IsNullOrEmpty(appId)) {
            pv.vt = 0;
            pv.ptr = IntPtr.Zero;
            store.SetValue(ref key, ref pv);
            store.Commit();
        } else {
            pv.vt = 31;
            pv.ptr = Marshal.StringToCoTaskMemUni(appId);
            try {
                store.SetValue(ref key, ref pv);
                store.Commit();
            } finally {
                PropVariantClear(ref pv);
            }
        }
        Marshal.ReleaseComObject(store);
    }

    private static void EnsureProbeClass() {
        if (s_probeClassRegistered) return;
        var wc = new WNDCLASSW();
        wc.lpfnWndProc = s_wndProc;
        wc.hInstance = GetModuleHandleW(null);
        wc.lpszClassName = ProbeClassName;
        RegisterClassW(ref wc);
        s_probeClassRegistered = true;
    }

    public static int MeasureTaskbarButtonAppear(IntPtr taskbarHwnd, int runIndex, int timeoutMs) {
        if (!IsUsableTaskbar(taskbarHwnd)) return -1;
        SetCursorPos(8, 8);
        Thread.Sleep(150);

        RECT band;
        if (!GetTaskbarButtonBand(taskbarHwnd, out band)) return -1;
        if (band.Top < 250) return -1;

        byte[] baseline = null;
        for (int attempt = 0; attempt < 10; attempt++) {
            byte[] snap1 = CaptureScreenRect(band);
            Thread.Sleep(35);
            byte[] snap2 = CaptureScreenRect(band);
            int noise = CountChangedPixels(snap1, snap2);
            if (noise >= 0 && noise < 12) {
                baseline = snap2;
                break;
            }
        }
        if (baseline == null) return -1;

        EnsureProbeClass();
        string title = "rust-shell-compare-probe-" + runIndex + "-" + Environment.TickCount;
        string appId = "RustShell.CompareProbe." + runIndex + "." + Environment.TickCount;
        IntPtr probe = CreateWindowExW(
            0x00040000u,
            ProbeClassName,
            title,
            0x00CF0000u,
            40, 40, 320, 200,
            IntPtr.Zero, IntPtr.Zero, GetModuleHandleW(null), IntPtr.Zero);
        if (probe == IntPtr.Zero) return -1;

        try {
            SetWindowAppUserModelId(probe, appId);
            baseline = CaptureScreenRect(band);
            if (baseline == null) return -1;

            var clock = Stopwatch.StartNew();
            ShowWindow(probe, 5);
            UpdateWindow(probe);
            SetForegroundWindow(probe);
            PumpMessages();

            while (clock.ElapsedMilliseconds < timeoutMs) {
                PumpMessages();
                byte[] current = CaptureScreenRect(band);
                int diff = CountChangedPixels(baseline, current);
                if (diff >= 48) {
                    int elapsed = (int)clock.ElapsedMilliseconds;
                    Thread.Sleep(4);
                    PumpMessages();
                    byte[] verify = CaptureScreenRect(band);
                    if (CountChangedPixels(baseline, verify) >= 48) {
                        return elapsed;
                    }
                }
                Thread.Sleep(2);
            }
            return -1;
        } finally {
            SetWindowAppUserModelId(probe, null);
            DestroyWindow(probe);
            PumpMessages();
            Thread.Sleep(150);
            PumpMessages();
        }
    }

    public static IntPtr[] GetExplorerFolderWindows() {
        var list = new List<IntPtr>();
        EnumWindows((hWnd, lParam) => {
            string cls = WindowClass(hWnd);
            if (cls == "CabinetWClass" || cls == "ExploreWClass") {
                list.Add(hWnd);
            }
            return true;
        }, IntPtr.Zero);
        return list.ToArray();
    }

    public static IntPtr WaitNewExplorerFolderWindow(IntPtr[] existing, Stopwatch clock, int timeoutMs, out int elapsedMs) {
        elapsedMs = -1;
        var before = new HashSet<long>();
        if (existing != null) {
            foreach (var h in existing) before.Add(h.ToInt64());
        }
        while (clock.ElapsedMilliseconds < timeoutMs) {
            IntPtr candidate = IntPtr.Zero;
            EnumWindows((hWnd, lParam) => {
                if (before.Contains(hWnd.ToInt64())) return true;
                string cls = WindowClass(hWnd);
                if (cls != "CabinetWClass" && cls != "ExploreWClass") return true;
                if (!IsVisibleSizedUncloaked(hWnd, 200, 150)) return true;
                if (!IsWindowResponsive(hWnd, 250)) return true;
                candidate = hWnd;
                return false;
            }, IntPtr.Zero);
            if (candidate != IntPtr.Zero) {
                elapsedMs = (int)clock.ElapsedMilliseconds;
                return candidate;
            }
            Thread.Sleep(5);
        }
        return IntPtr.Zero;
    }

    public static IntPtr FindDescendantByClass(IntPtr root, string targetClass) {
        IntPtr child = IntPtr.Zero;
        while (true) {
            child = FindWindowEx(root, child, null, null);
            if (child == IntPtr.Zero) break;
            if (WindowClass(child) == targetClass && IsWindowVisible(child)) {
                RECT r;
                if (GetWindowRect(child, out r) && (r.Right - r.Left) >= 120 && (r.Bottom - r.Top) >= 80) {
                    return child;
                }
            }
            IntPtr nested = FindDescendantByClass(child, targetClass);
            if (nested != IntPtr.Zero) return nested;
        }
        return IntPtr.Zero;
    }
}
"@

function Get-Median([double[]]$Values) {
    $sorted = @($Values | Sort-Object)
    $mid = [int][math]::Floor(($sorted.Count - 1) / 2)
    if (($sorted.Count % 2) -eq 1) { return $sorted[$mid] }
    return ($sorted[$mid] + $sorted[$mid + 1]) / 2
}

function Stop-NamedProcess([string]$Name) {
    Get-Process -Name $Name -ErrorAction SilentlyContinue | ForEach-Object {
        Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue
    }
}

function Wait-ShellDisappeared([string]$ClassName, [string]$ProcessName, [int]$TimeoutMs) {
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt $TimeoutMs) {
        $hwnd = [CompareNative]::FindWindow($ClassName, [NullString]::Value)
        $procs = @(Get-Process -Name $ProcessName -ErrorAction SilentlyContinue)
        if ($hwnd -eq [IntPtr]::Zero -and $procs.Count -eq 0) {
            return $true
        }
        Start-Sleep -Milliseconds 25
    }
    return $false
}

function Confirm-NoAutoRestart([string]$ClassName, [string]$ProcessName, [int]$QuietMs) {
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt $QuietMs) {
        $hwnd = [CompareNative]::FindWindow($ClassName, [NullString]::Value)
        $procs = @(Get-Process -Name $ProcessName -ErrorAction SilentlyContinue)
        if ($hwnd -ne [IntPtr]::Zero -or $procs.Count -gt 0) {
            return $false
        }
        Start-Sleep -Milliseconds 50
    }
    return $true
}

function Stop-ExplorerCleanly {
    for ($attempt = 0; $attempt -lt 2; $attempt++) {
        $tray = [CompareNative]::FindWindow('Shell_TrayWnd', [NullString]::Value)
        if ($tray -ne [IntPtr]::Zero) {
            [void][CompareNative]::PostMessage($tray, 0x05B4, [IntPtr]::Zero, [IntPtr]::Zero)
            $null = Wait-ShellDisappeared 'Shell_TrayWnd' 'explorer' 2500
        }
        if (@(Get-Process -Name 'explorer' -ErrorAction SilentlyContinue).Count -gt 0 -or
            [CompareNative]::FindWindow('Shell_TrayWnd', [NullString]::Value) -ne [IntPtr]::Zero) {
            Stop-NamedProcess 'explorer'
            if (-not (Wait-ShellDisappeared 'Shell_TrayWnd' 'explorer' 5000)) {
                return $false
            }
        }
        if (Confirm-NoAutoRestart 'Shell_TrayWnd' 'explorer' 1000) {
            return $true
        }
        Write-Host "explorer auto-restart detected on stop attempt $($attempt + 1)"
    }
    return $false
}

function Stop-RustShellCleanly {
    Stop-NamedProcess 'rust-shell'
    if (-not (Wait-ShellDisappeared 'RustShellTaskbar' 'rust-shell' 5000)) {
        return $false
    }
    return (Confirm-NoAutoRestart 'RustShellTaskbar' 'rust-shell' 1000)
}

function Start-ShellCandidate([string]$FilePath, [string[]]$Arguments) {
    if ($null -ne $Arguments -and $Arguments.Count -gt 0) {
        return (Start-Process -FilePath $FilePath -ArgumentList $Arguments -PassThru)
    }
    return (Start-Process -FilePath $FilePath -PassThru)
}

function Restore-ExplorerShell {
    $tray = [CompareNative]::FindWindow('Shell_TrayWnd', [NullString]::Value)
    if ([CompareNative]::IsUsableTaskbar($tray)) { return }
    $null = Start-ShellCandidate $ExplorerExe @()
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $null = [CompareNative]::WaitUsableTaskbarFromClock('Shell_TrayWnd', $clock, 20000)
}

function Get-WindowProcess([string]$ClassName) {
    $hwnd = [CompareNative]::FindWindow($ClassName, [NullString]::Value)
    if ($hwnd -eq [IntPtr]::Zero) { return $null }
    $processId = [uint32]0
    [void][CompareNative]::GetWindowThreadProcessId($hwnd, [ref]$processId)
    if ($processId -eq 0) { return $null }
    return Get-Process -Id $processId -ErrorAction SilentlyContinue
}

function Get-ProcessSample([System.Diagnostics.Process]$Proc) {
    $Proc.Refresh()
    if ($Proc.HasExited) { return $null }
    return [pscustomobject]@{
        WorkingSet = [int64]$Proc.WorkingSet64
        PrivateBytes = [int64]$Proc.PrivateMemorySize64
        CpuMs = [int64]$Proc.TotalProcessorTime.TotalMilliseconds
    }
}

function Measure-Idle([System.Diagnostics.Process]$Proc, [int]$Seconds) {
    $before = Get-ProcessSample $Proc
    if ($null -eq $before) { return $null }
    Start-Sleep -Seconds $Seconds
    $after = Get-ProcessSample $Proc
    if ($null -eq $after) { return $null }
    return [pscustomobject]@{
        WorkingSet = $after.WorkingSet
        PrivateBytes = $after.PrivateBytes
        CpuMs = [math]::Max(0, $after.CpuMs - $before.CpuMs)
        IdleSeconds = $Seconds
    }
}

function Measure-IdleForWindow([string]$ClassName, [int]$Seconds) {
    $proc = Get-WindowProcess $ClassName
    if ($null -eq $proc) { return $null }
    $idle = Measure-Idle $proc $Seconds
    if ($null -ne $idle) { return $idle }
    $proc = Get-WindowProcess $ClassName
    if ($null -eq $proc) { return $null }
    return Measure-Idle $proc $Seconds
}

function Send-EscapeKey {
    [CompareNative]::keybd_event(0x1B, 0, 0, [UIntPtr]::Zero)
    [CompareNative]::keybd_event(0x1B, 0, 2, [UIntPtr]::Zero)
}

function Send-CtrlEsc {
    [CompareNative]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero)
    [CompareNative]::keybd_event(0x1B, 0, 0, [UIntPtr]::Zero)
    [CompareNative]::keybd_event(0x1B, 0, 2, [UIntPtr]::Zero)
    [CompareNative]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero)
}

function Close-ExplorerStartIfOpen([int]$TimeoutMs) {
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt $TimeoutMs) {
        $open = [CompareNative]::FindVisibleExplorerStartWindow()
        if ($open -eq [IntPtr]::Zero) { return $true }
        Send-EscapeKey
        Start-Sleep -Milliseconds 80
    }
    return ([CompareNative]::FindVisibleExplorerStartWindow() -eq [IntPtr]::Zero)
}

function Close-RustStartIfOpen([int]$TimeoutMs) {
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt $TimeoutMs) {
        $open = [CompareNative]::FindWindow('RustShellStart', [NullString]::Value)
        if ($open -eq [IntPtr]::Zero) { return $true }
        [void][CompareNative]::PostMessage($open, 0x0100, [IntPtr]0x1B, [IntPtr]::Zero)
        Start-Sleep -Milliseconds 50
    }
    return ([CompareNative]::FindWindow('RustShellStart', [NullString]::Value) -eq [IntPtr]::Zero)
}

function Measure-ExplorerColdStart {
    $null = Stop-RustShellCleanly
    if (-not (Stop-ExplorerCleanly)) {
        Write-Host 'explorer cold_start baseline_not_stopped=true'
        return $null
    }
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $proc = Start-ShellCandidate $ExplorerExe @()
    $ms = [CompareNative]::WaitUsableTaskbarFromClock('Shell_TrayWnd', $clock, 20000)
    if ($ms -lt 0) {
        if ($null -ne $proc -and -not $proc.HasExited) {
            Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
        }
        return $null
    }
    return $ms
}

function Measure-RustShellColdStart {
    if (-not (Stop-RustShellCleanly)) {
        Write-Host 'rust-shell cold_start baseline_not_stopped=true'
        return $null
    }
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $proc = Start-ShellCandidate $RustShellExe @('--dev')
    $ms = [CompareNative]::WaitUsableTaskbarFromClock('RustShellTaskbar', $clock, 8000)
    if ($ms -lt 0) {
        if ($null -ne $proc -and -not $proc.HasExited) {
            Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
        }
        return $null
    }
    return [pscustomobject]@{ Ms = $ms; Proc = $proc }
}

function Measure-ExplorerStartLatency {
    $tray = [CompareNative]::FindWindow('Shell_TrayWnd', [NullString]::Value)
    if (-not [CompareNative]::IsUsableTaskbar($tray)) { return $null }
    if (-not (Close-ExplorerStartIfOpen 3000)) { return $null }
    Start-Sleep -Milliseconds 120

    $trayRect = New-Object CompareNative+RECT
    [void][CompareNative]::GetWindowRect($tray, [ref]$trayRect)
    $startBtn = [CompareNative]::FindWindowEx($tray, [IntPtr]::Zero, 'Start', [NullString]::Value)
    $btnRect = New-Object CompareNative+RECT
    $useClick = ($startBtn -ne [IntPtr]::Zero) -and
        [CompareNative]::GetWindowRect($startBtn, [ref]$btnRect) -and
        (($btnRect.Right - $btnRect.Left) -ge 16) -and
        (($btnRect.Bottom - $btnRect.Top) -ge 16) -and
        ($btnRect.Bottom -ge $trayRect.Top)

    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    if ($useClick) {
        $cx = [int](($btnRect.Left + $btnRect.Right) / 2)
        $cy = [int](($btnRect.Top + $btnRect.Bottom) / 2)
        [CompareNative]::ClickScreenPoint($cx, $cy)
    } else {
        Send-CtrlEsc
    }

    $foundMs = $null
    while ($clock.ElapsedMilliseconds -lt 5000) {
        $startHwnd = [CompareNative]::FindVisibleExplorerStartWindow()
        if ($startHwnd -ne [IntPtr]::Zero -and [CompareNative]::IsWindowResponsive($startHwnd, 250)) {
            $foundMs = [int]$clock.ElapsedMilliseconds
            break
        }
        Start-Sleep -Milliseconds 5
    }

    $null = Close-ExplorerStartIfOpen 3000
    return $foundMs
}

function Measure-RustShellStartLatency {
    $bar = [CompareNative]::FindWindow('RustShellTaskbar', [NullString]::Value)
    if (-not [CompareNative]::IsUsableTaskbar($bar)) { return $null }
    if (-not (Close-RustStartIfOpen 3000)) { return $null }

    [void][CompareNative]::InvalidateRect($bar, [IntPtr]::Zero, $true)
    [void][CompareNative]::UpdateWindow($bar)
    Start-Sleep -Milliseconds 80

    $pt = New-Object CompareNative+POINT
    if (-not [CompareNative]::GetRustShellStartButtonPoint($bar, [ref]$pt)) { return $null }

    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    [CompareNative]::ClickScreenPoint($pt.X, $pt.Y)

    $foundMs = $null
    while ($clock.ElapsedMilliseconds -lt 5000) {
        $startHwnd = [CompareNative]::FindVisibleRustStartWindow()
        if ($startHwnd -ne [IntPtr]::Zero -and [CompareNative]::IsWindowResponsive($startHwnd, 250)) {
            $foundMs = [int]$clock.ElapsedMilliseconds
            break
        }
        Start-Sleep -Milliseconds 4
    }

    $null = Close-RustStartIfOpen 3000
    return $foundMs
}

function Measure-TaskbarWindowCreate([string]$TaskbarClass, [int]$RunIndex) {
    $bar = [CompareNative]::FindWindow($TaskbarClass, [NullString]::Value)
    if (-not [CompareNative]::IsUsableTaskbar($bar)) { return $null }
    $ms = [CompareNative]::MeasureTaskbarButtonAppear($bar, $RunIndex, 5000)
    if ($ms -lt 0) { return $null }
    return $ms
}

function Close-WindowAndWait([IntPtr]$Hwnd, [int]$TimeoutMs) {
    if ($Hwnd -eq [IntPtr]::Zero -or -not [CompareNative]::IsWindow($Hwnd)) { return }
    [void][CompareNative]::PostMessage($Hwnd, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt $TimeoutMs) {
        if (-not [CompareNative]::IsWindow($Hwnd)) { return }
        Start-Sleep -Milliseconds 25
    }
}

function Measure-ExplorerFileWindowOpen {
    $folder = Join-Path $env:TEMP 'rust-shell-compare-open-folder'
    New-Item -ItemType Directory -Force -Path $folder | Out-Null
    $existing = [CompareNative]::GetExplorerFolderWindows()
    $newHwnd = [IntPtr]::Zero
    try {
        $clock = [System.Diagnostics.Stopwatch]::StartNew()
        Start-Process -FilePath $ExplorerExe -ArgumentList $folder | Out-Null
        $elapsed = -1
        $newHwnd = [CompareNative]::WaitNewExplorerFolderWindow($existing, $clock, 10000, [ref]$elapsed)
        if ($newHwnd -eq [IntPtr]::Zero -or $elapsed -lt 0) { return $null }
        return $elapsed
    } finally {
        if ($newHwnd -ne [IntPtr]::Zero) {
            Close-WindowAndWait $newHwnd 4000
        }
    }
}

function Find-ShellBrowserWindow($ShellCom, [IntPtr]$Hwnd, [int]$TimeoutMs) {
    $target = $Hwnd.ToInt64()
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt $TimeoutMs) {
        try {
            foreach ($win in @($ShellCom.Windows())) {
                try {
                    if ($null -ne $win -and ([int64]$win.HWND) -eq $target) {
                        return $win
                    }
                } catch { }
            }
        } catch { }
        Start-Sleep -Milliseconds 40
    }
    return $null
}

function Wait-ExplorerFolderPath($ShellWin, [string]$ExpectedPath, [int]$ExpectedMinCount, [int]$TimeoutMs) {
    $normExpected = [System.IO.Path]::GetFullPath($ExpectedPath).TrimEnd('\')
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    while ($clock.ElapsedMilliseconds -lt $TimeoutMs) {
        try {
            if (-not $ShellWin.Busy) {
                $doc = $ShellWin.Document
                if ($null -ne $doc -and $null -ne $doc.Folder -and $null -ne $doc.Folder.Self) {
                    $cur = [System.IO.Path]::GetFullPath([string]$doc.Folder.Self.Path).TrimEnd('\')
                    if ($cur -ieq $normExpected) {
                        if ($ExpectedMinCount -le 0) { return $true }
                        $items = $doc.Folder.Items()
                        if ($null -ne $items -and $items.Count -ge $ExpectedMinCount) {
                            return $true
                        }
                    }
                }
            }
        } catch { }
        Start-Sleep -Milliseconds 5
    }
    return $false
}

function Prepare-FolderEnumFixtures {
    $emptyDir = Join-Path $env:TEMP 'rust-shell-compare-empty'
    $enumDir = Join-Path $env:TEMP 'rust-shell-compare-enum-200'
    New-Item -ItemType Directory -Force -Path $emptyDir | Out-Null
    Get-ChildItem -LiteralPath $emptyDir -Force -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force -Path $enumDir | Out-Null
    for ($i = 1; $i -le 200; $i++) {
        $p = Join-Path $enumDir ('item-{0:D3}' -f $i)
        if (-not (Test-Path -LiteralPath $p)) {
            [System.IO.File]::WriteAllText($p, 'x')
        }
    }
    return [pscustomobject]@{
        EmptyDir = $emptyDir
        EnumDir = $enumDir
    }
}

function Measure-ExplorerFolderEnum($Fixtures) {
    $existing = [CompareNative]::GetExplorerFolderWindows()
    $cabinet = [IntPtr]::Zero
    $shellCom = $null
    try {
        $shellCom = New-Object -ComObject Shell.Application
        $openClock = [System.Diagnostics.Stopwatch]::StartNew()
        Start-Process -FilePath $ExplorerExe -ArgumentList $Fixtures.EmptyDir | Out-Null
        $openElapsed = -1
        $cabinet = [CompareNative]::WaitNewExplorerFolderWindow($existing, $openClock, 10000, [ref]$openElapsed)
        if ($cabinet -eq [IntPtr]::Zero) { return $null }

        $shellWin = Find-ShellBrowserWindow $shellCom $cabinet 5000
        if ($null -eq $shellWin) { return $null }
        if (-not (Wait-ExplorerFolderPath $shellWin $Fixtures.EmptyDir 0 5000)) { return $null }

        [void][CompareNative]::SetForegroundWindow($cabinet)
        Start-Sleep -Milliseconds 150
        $viewPane = [CompareNative]::FindDescendantByClass($cabinet, 'DirectUIHWND')
        $viewRect = New-Object CompareNative+RECT
        $baselineView = $null
        if ($viewPane -ne [IntPtr]::Zero -and [CompareNative]::GetWindowRect($viewPane, [ref]$viewRect)) {
            $viewRect.Left += 8
            $viewRect.Top += 8
            $viewRect.Right -= 8
            $viewRect.Bottom -= 8
            $baselineView = [CompareNative]::CaptureScreenRect($viewRect)
        }

        $normTarget = [System.IO.Path]::GetFullPath($Fixtures.EnumDir).TrimEnd('\')
        $clock = [System.Diagnostics.Stopwatch]::StartNew()
        $shellWin.Navigate2($Fixtures.EnumDir)

        while ($clock.ElapsedMilliseconds -lt 10000) {
            $comReady = $false
            try {
                if (-not $shellWin.Busy) {
                    $doc = $shellWin.Document
                    if ($null -ne $doc -and $null -ne $doc.Folder -and $null -ne $doc.Folder.Self) {
                        $cur = [System.IO.Path]::GetFullPath([string]$doc.Folder.Self.Path).TrimEnd('\')
                        if ($cur -ieq $normTarget) {
                            $items = $doc.Folder.Items()
                            if ($null -ne $items -and $items.Count -ge 200) {
                                $comReady = $true
                            }
                        }
                    }
                }
            } catch {
                $comReady = $false
            }

            if ($comReady -and [CompareNative]::IsWindowResponsive($cabinet, 250)) {
                if ($null -ne $baselineView) {
                    $curPane = [CompareNative]::FindDescendantByClass($cabinet, 'DirectUIHWND')
                    $curRect = $viewRect
                    if ($curPane -ne [IntPtr]::Zero -and [CompareNative]::GetWindowRect($curPane, [ref]$curRect)) {
                        $curRect.Left += 8
                        $curRect.Top += 8
                        $curRect.Right -= 8
                        $curRect.Bottom -= 8
                    }
                    $nowView = [CompareNative]::CaptureScreenRect($curRect)
                    if ($null -ne $nowView -and $nowView.Length -eq $baselineView.Length) {
                        if ([CompareNative]::CountChangedPixels($baselineView, $nowView) -ge 80) {
                            return [int]$clock.ElapsedMilliseconds
                        }
                    } else {
                        return [int]$clock.ElapsedMilliseconds
                    }
                } else {
                    return [int]$clock.ElapsedMilliseconds
                }
            }
            Start-Sleep -Milliseconds 5
        }
        return $null
    } catch {
        return $null
    } finally {
        if ($cabinet -ne [IntPtr]::Zero) {
            Close-WindowAndWait $cabinet 4000
        }
    }
}

$results = [ordered]@{
    environment = [ordered]@{
        os = [System.Environment]::OSVersion.VersionString
        rust_shell_exe = [System.IO.Path]::GetFileName($RustShellExe)
        explorer_exe = [System.IO.Path]::GetFileName($ExplorerExe)
        runs = $Runs
        drop_warmup = [bool]$DropWarmup
        idle_seconds = $IdleSeconds
        skip_explorer_restart = [bool]$SkipExplorerRestart
    }
    explorer = [ordered]@{}
    rust_shell = [ordered]@{}
}

$explorerCold = New-Object System.Collections.Generic.List[double]
$rustCold = New-Object System.Collections.Generic.List[double]
$explorerStart = New-Object System.Collections.Generic.List[double]
$rustStart = New-Object System.Collections.Generic.List[double]
$explorerReact = New-Object System.Collections.Generic.List[double]
$rustReact = New-Object System.Collections.Generic.List[double]
$explorerFile = New-Object System.Collections.Generic.List[double]
$explorerEnum = New-Object System.Collections.Generic.List[double]

$enumFixtures = Prepare-FolderEnumFixtures

try {
    Restore-ExplorerShell

    if (-not $SkipExplorerRestart) {
        for ($run = 1; $run -le $Runs; $run++) {
            $ms = Measure-ExplorerColdStart
            if ($null -eq $ms) {
                Write-Host "explorer cold_start run=$run unmeasured"
            } else {
                $explorerCold.Add($ms)
                Write-Host "explorer cold_start run=$run ms=$ms"
            }
        }
        Restore-ExplorerShell
    } else {
        Write-Host 'explorer cold_start skipped'
    }

    Restore-ExplorerShell
    $idle = Measure-IdleForWindow 'Shell_TrayWnd' $IdleSeconds
    if ($null -ne $idle) {
        $results.explorer.working_set_bytes = $idle.WorkingSet
        $results.explorer.private_bytes = $idle.PrivateBytes
        $results.explorer.idle_cpu_ms = $idle.CpuMs
        $results.explorer.idle_seconds = $idle.IdleSeconds
        Write-Host ("explorer idle working_set={0} private={1} cpu_ms={2}" -f $idle.WorkingSet, $idle.PrivateBytes, $idle.CpuMs)
    } else {
        Write-Host 'explorer idle unmeasured'
    }

    for ($run = 1; $run -le $Runs; $run++) {
        $ms = Measure-ExplorerStartLatency
        if ($null -eq $ms) { Write-Host "explorer start_open run=$run unmeasured" }
        else { $explorerStart.Add($ms); Write-Host "explorer start_open run=$run ms=$ms" }

        $react = Measure-TaskbarWindowCreate 'Shell_TrayWnd' $run
        if ($null -eq $react) { Write-Host "explorer window_create run=$run unmeasured" }
        else { $explorerReact.Add($react); Write-Host "explorer window_create run=$run ms=$react" }

        $file = Measure-ExplorerFileWindowOpen
        if ($null -eq $file) { Write-Host "explorer file_window run=$run unmeasured" }
        else { $explorerFile.Add($file); Write-Host "explorer file_window run=$run ms=$file" }

        $enumMs = Measure-ExplorerFolderEnum $enumFixtures
        if ($null -eq $enumMs) { Write-Host "explorer folder_enum run=$run unmeasured" }
        else { $explorerEnum.Add($enumMs); Write-Host "explorer folder_enum run=$run ms=$enumMs" }
    }

    Restore-ExplorerShell

    $lastRust = $null
    for ($run = 1; $run -le $Runs; $run++) {
        $sample = Measure-RustShellColdStart
        if ($null -eq $sample) {
            Write-Host "rust-shell cold_start run=$run unmeasured"
            continue
        }
        $rustCold.Add($sample.Ms)
        Write-Host "rust-shell cold_start run=$run ms=$($sample.Ms)"
        if ($null -ne $lastRust -and -not $lastRust.HasExited) {
            Stop-Process -Id $lastRust.Id -Force -ErrorAction SilentlyContinue
        }
        $lastRust = $sample.Proc

        $startMs = Measure-RustShellStartLatency
        if ($null -eq $startMs) { Write-Host "rust-shell start_open run=$run unmeasured" }
        else { $rustStart.Add($startMs); Write-Host "rust-shell start_open run=$run ms=$startMs" }

        $react = Measure-TaskbarWindowCreate 'RustShellTaskbar' (1000 + $run)
        if ($null -eq $react) { Write-Host "rust-shell window_create run=$run unmeasured" }
        else { $rustReact.Add($react); Write-Host "rust-shell window_create run=$run ms=$react" }

        Write-Host "rust-shell file_window run=$run unmeasured"
        Write-Host "rust-shell folder_enum run=$run unmeasured"
    }

    if ($null -ne $lastRust -and -not $lastRust.HasExited) {
        Start-Sleep -Seconds 2
        $idle = Measure-IdleForWindow 'RustShellTaskbar' $IdleSeconds
        if ($null -ne $idle) {
            $results.rust_shell.working_set_bytes = $idle.WorkingSet
            $results.rust_shell.private_bytes = $idle.PrivateBytes
            $results.rust_shell.idle_cpu_ms = $idle.CpuMs
            $results.rust_shell.idle_seconds = $idle.IdleSeconds
            Write-Host ("rust-shell idle working_set={0} private={1} cpu_ms={2}" -f $idle.WorkingSet, $idle.PrivateBytes, $idle.CpuMs)
        } else {
            Write-Host 'rust-shell idle unmeasured'
        }
        Stop-Process -Id $lastRust.Id -Force -ErrorAction SilentlyContinue
    } else {
        Write-Host 'rust-shell idle unmeasured'
    }
}
finally {
    Stop-NamedProcess 'rust-shell'
    Restore-ExplorerShell
}

function Select-Samples($List) {
    $arr = @($List)
    if ($DropWarmup -and $arr.Count -ge 2) { return $arr[1..($arr.Count - 1)] }
    return $arr
}

function Set-MedianMetric($Bag, [string]$Name, $List) {
    $raw = @($List | ForEach-Object { [double]$_ })
    $Bag["${Name}_raw"] = $raw
    $samples = @(Select-Samples $raw)
    if ($samples.Count -eq 0) {
        $Bag[$Name] = $null
        $Bag["${Name}_samples"] = 0
    } else {
        $Bag[$Name] = [math]::Round((Get-Median $samples), 1)
        $Bag["${Name}_samples"] = $samples.Count
    }
}

Set-MedianMetric $results.explorer 'cold_start_ms' $explorerCold
Set-MedianMetric $results.explorer 'start_open_ms' $explorerStart
Set-MedianMetric $results.explorer 'window_create_ms' $explorerReact
Set-MedianMetric $results.explorer 'file_window_ms' $explorerFile
Set-MedianMetric $results.explorer 'folder_enum_ms' $explorerEnum

Set-MedianMetric $results.rust_shell 'cold_start_ms' $rustCold
Set-MedianMetric $results.rust_shell 'start_open_ms' $rustStart
Set-MedianMetric $results.rust_shell 'window_create_ms' $rustReact
$results.rust_shell.file_window_ms = $null
$results.rust_shell.file_window_ms_raw = @()
$results.rust_shell.file_window_ms_samples = 0
$results.rust_shell.folder_enum_ms = $null
$results.rust_shell.folder_enum_ms_raw = @()
$results.rust_shell.folder_enum_ms_samples = 0

$results.rust_shell.file_window_note = 'unmeasured: rust-shell does not yet have its own file window (currently delegates to explorer.exe)'
$results.rust_shell.folder_enum_note = 'unmeasured: rust-shell does not yet have its own folder enumerator'
$results.explorer.folder_enum_note = 'explorer folder enumeration navigates a live CabinetWClass window via Shell.Application to a 200-file folder and waits for 200 items plus view render'
$results.explorer.wakeup_note = 'idle wakeups unmeasured: this harness records idle CPU ms, not wakeup counts'
$results.rust_shell.wakeup_note = 'idle wakeups unmeasured: this harness records idle CPU ms, not wakeup counts'

$jsonPath = Join-Path $OutDir 'compare.json'
$mdPath = Join-Path $OutDir 'compare.md'
$results | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $jsonPath -Encoding utf8

function Cell($Bag, [string]$Name, [string]$Unit) {
    if (-not $Bag.Contains($Name) -or $null -eq $Bag[$Name]) { return 'unmeasured' }
    return ('{0} {1}' -f $Bag[$Name], $Unit)
}

$md = @()
$md += '# explorer vs rust-shell comparison'
$md += ''
$md += 'Cells that did not run are unmeasured. Do not fill blanks with estimates.'
$md += ''
$md += '| metric | explorer | rust-shell |'
$md += '| --- | --- | --- |'
$md += ('| cold start to usable taskbar | {0} | {1} |' -f (Cell $results.explorer 'cold_start_ms' 'ms'), (Cell $results.rust_shell 'cold_start_ms' 'ms'))
$md += ('| idle working set | {0} | {1} |' -f (Cell $results.explorer 'working_set_bytes' 'bytes'), (Cell $results.rust_shell 'working_set_bytes' 'bytes'))
$md += ('| idle private bytes | {0} | {1} |' -f (Cell $results.explorer 'private_bytes' 'bytes'), (Cell $results.rust_shell 'private_bytes' 'bytes'))
$md += ('| idle CPU ({0}s) | {1} | {2} |' -f $IdleSeconds, (Cell $results.explorer 'idle_cpu_ms' 'ms'), (Cell $results.rust_shell 'idle_cpu_ms' 'ms'))
$md += '| idle wakeups (60s) | unmeasured | unmeasured |'
$md += ('| Start open latency | {0} | {1} |' -f (Cell $results.explorer 'start_open_ms' 'ms'), (Cell $results.rust_shell 'start_open_ms' 'ms'))
$md += ('| taskbar response to window create | {0} | {1} |' -f (Cell $results.explorer 'window_create_ms' 'ms'), (Cell $results.rust_shell 'window_create_ms' 'ms'))
$md += ('| file window open | {0} | {1} |' -f (Cell $results.explorer 'file_window_ms' 'ms'), (Cell $results.rust_shell 'file_window_ms' 'ms'))
$md += ('| folder enumeration | {0} | unmeasured |' -f (Cell $results.explorer 'folder_enum_ms' 'ms'))
$md += ''
$md += ('JSON: `{0}`' -f $jsonPath)
$md -join "`n" | Set-Content -LiteralPath $mdPath -Encoding utf8

Write-Host "wrote $jsonPath"
Write-Host "wrote $mdPath"
Get-Content -LiteralPath $mdPath | ForEach-Object { Write-Host $_ }
