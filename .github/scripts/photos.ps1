# Opens each page of Personalización and takes a picture of the screen. Only for the machines of GitHub.
param([string]$Program, [string]$Folder)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
New-Item -ItemType Directory -Force $Folder | Out-Null
foreach ($page in "ms-settings:themes", "fondo", "ms-settings:colors", "escritorio", "inicio", "puntero", "ms-settings:taskbar") {
    $process = Start-Process $Program -ArgumentList $page -PassThru
    Start-Sleep 5
    $area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = New-Object System.Drawing.Bitmap $area.Width, $area.Height
    $canvas = [System.Drawing.Graphics]::FromImage($picture)
    $canvas.CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
    $picture.Save((Join-Path $Folder ("{0}.png" -f ($page -replace "ms-settings:", ""))))
    if ($process.HasExited) { throw "$page has closed" }
    Stop-Process $process
}
