# Render the SVG sources on Windows; small sizes use pixel-aligned USB details.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationCore, WindowsBase
$repoRoot = Split-Path $PSScriptRoot -Parent
$sizes = @(16,20,24,30,32,36,40,48,60,64,72,80,96,128,256)
$frames = @()
foreach ($size in $sizes) {
    $source = if ($size -le 32) { 'app-icon-small.svg' } else { 'app-icon.svg' }
    [xml]$svg = Get-Content -LiteralPath (Join-Path $repoRoot "assets/$source") -Raw
    $grid = [double]($svg.DocumentElement.GetAttribute('viewBox').Split(' ')[2])
    $visual = New-Object System.Windows.Media.DrawingVisual
    $context = $visual.RenderOpen()
    $context.PushTransform((New-Object System.Windows.Media.ScaleTransform ($size / $grid),($size / $grid)))
    foreach ($path in $svg.DocumentElement.ChildNodes) {
        $geometry = [System.Windows.Media.Geometry]::Parse($path.GetAttribute('d'))
        $brush = [System.Windows.Media.BrushConverter]::new().ConvertFromString($path.GetAttribute('fill'))
        $context.DrawGeometry($brush, $null, $geometry)
    }
    $context.Pop()
    $context.Close()
    $bitmap = New-Object System.Windows.Media.Imaging.RenderTargetBitmap $size,$size,96,96,([System.Windows.Media.PixelFormats]::Pbgra32)
    $bitmap.Render($visual)
    $encoder = New-Object System.Windows.Media.Imaging.PngBitmapEncoder
    $encoder.Frames.Add([System.Windows.Media.Imaging.BitmapFrame]::Create($bitmap))
    $stream = New-Object System.IO.MemoryStream
    $encoder.Save($stream)
    $bytes = $stream.ToArray()
    $frames += ,$bytes
    $stream.Dispose()
    if ($size -eq 256) {
        [System.IO.File]::WriteAllBytes((Join-Path $repoRoot 'assets/image/app/icon_fkatool.png'), $bytes)
        [System.IO.File]::WriteAllBytes((Join-Path $repoRoot 'ue/fkatool-icon-f-usb-256.png'), $bytes)
    }
    if ($size -eq 20) {
        [System.IO.File]::WriteAllBytes((Join-Path $repoRoot 'assets/image/app/icon_fkatool_small.png'), $bytes)
    }
    # Verify true transparency and a visible silhouette in each rendered frame.
    $pixels = New-Object byte[] ($size * $size * 4)
    $bitmap.CopyPixels($pixels, $size * 4, 0)
    if ($pixels[3] -ne 0 -or $pixels[($size * $size - 1) * 4 + 3] -ne 0) { throw "Opaque background at $size px" }
    $opaque = 0
    for ($i = 3; $i -lt $pixels.Length; $i += 4) { if ($pixels[$i] -gt 127) { $opaque++ } }
    if ($opaque -lt $size * $size * 0.2) { throw "Missing silhouette at $size px" }
    if ($size -eq 16) {
        if ($pixels[(11 * 16 + 5) * 4 + 3] -ne 0) { throw 'USB opening is closed at 16px' }
        if ($pixels[(12 * 16 + 5) * 4 + 3] -ne 255) { throw 'USB tongue is missing at 16px' }
    }
}
$file = [System.IO.File]::Create((Join-Path $repoRoot 'assets/app.ico'))
$writer = New-Object System.IO.BinaryWriter $file
try {
    $writer.Write([uint16]0)
    $writer.Write([uint16]1)
    $writer.Write([uint16]$sizes.Count)
    $offset = 6 + 16 * $sizes.Count
    for ($i = 0; $i -lt $sizes.Count; $i++) {
        $writer.Write([byte]($sizes[$i] % 256))
        $writer.Write([byte]($sizes[$i] % 256))
        $writer.Write([uint16]0)
        $writer.Write([uint16]1)
        $writer.Write([uint16]32)
        $writer.Write([uint32]$frames[$i].Length)
        $writer.Write([uint32]$offset)
        $offset += $frames[$i].Length
    }
    foreach ($frame in $frames) { $writer.Write([byte[]]$frame) }
} finally { $writer.Dispose() }
Write-Output "Generated and checked $($sizes.Count) icon sizes."
