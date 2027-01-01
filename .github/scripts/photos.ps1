# Opens the page of the applications and each page of Personalización, and takes a picture of the screen. Only for the machines of GitHub.
param([string]$Program, [string]$Folder)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class Controls {
    delegate bool Each(IntPtr window, IntPtr data);
    [DllImport("user32")] static extern bool EnumChildWindows(IntPtr window, Each each, IntPtr data);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr window, StringBuilder text, int size);
    [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageW(IntPtr window, int message, IntPtr size, StringBuilder text);
    [DllImport("user32")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32")] static extern bool GetWindowRect(IntPtr window, int[] area);
    [DllImport("user32")] static extern bool EnumWindows(Each each, IntPtr data);
    [DllImport("user32")] static extern int GetWindowThreadProcessId(IntPtr window, out int process);
    // The main window that .NET finds can be another one, such as that of the input methods.
    public static int Write(int process) {
        int count = 0;
        EnumWindows((window, data) => {
            int owner; GetWindowThreadProcessId(window, out owner);
            if (owner != process || !IsWindowVisible(window)) return true;
            count++;
            var name = new StringBuilder(64); GetClassNameW(window, name, 64);
            var area = new int[4]; GetWindowRect(window, area);
            Console.WriteLine(" {0} {1}", name, string.Join(" ", area));
            WriteChildren(window);
            return true;
        }, IntPtr.Zero);
        return count;
    }
    static void WriteChildren(IntPtr window) {
        EnumChildWindows(window, (child, data) => {
            if (!IsWindowVisible(child)) return true;
            var name = new StringBuilder(64); GetClassNameW(child, name, 64);
            var text = new StringBuilder(256); SendMessageW(child, 13, (IntPtr)256, text);
            var area = new int[4]; GetWindowRect(child, area);
            Console.WriteLine("  {0} [{1}] {2}", name, text, string.Join(" ", area));
            return true;
        }, IntPtr.Zero);
    }
}
'@
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
New-Item -ItemType Directory -Force $Folder | Out-Null
foreach ($page in "aplicaciones", "ms-settings:themes", "fondo", "ms-settings:colors", "escritorio", "inicio", "puntero", "ms-settings:taskbar") {
    $process = Start-Process $Program -ArgumentList $page -PassThru
    Start-Sleep 5
    $area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = New-Object System.Drawing.Bitmap $area.Width, $area.Height
    $canvas = [System.Drawing.Graphics]::FromImage($picture)
    $canvas.CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
    $picture.Save((Join-Path $Folder ("{0}.png" -f ($page -replace "ms-settings:", ""))))
    if ($process.HasExited) { throw "$page has closed" }
    Write-Host "== $page"
    if ([Controls]::Write($process.Id) -eq 0) { throw "$page has no window: responds $($process.Responding)" }
    Stop-Process $process
    # The next one would find its window and show the page there.
    $process.WaitForExit()
    Start-Sleep 1
}
