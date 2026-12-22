# Compares two still visits (`sovngarde test --world --visit <place> --still`), view by view: the pictures have the
# same names in both runs. Prints each view's average brightness (0 to 1) before and after, and how far apart the two
# pictures are once their brightness is set equal. The same view twice gives 0 to 0.03 (fire, dust); two views a bump
# of the mouse had turned gave 0.16 and 0.36.
# With -Out, also saves each pair side by side there.
#   powershell -ExecutionPolicy Bypass -File scripts/compare-shots.ps1 -Before <run folder> -After <run folder> -Out <folder>
param(
    [Parameter(Mandatory)][string]$Before,
    [Parameter(Mandatory)][string]$After,
    [string]$Out
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

# A small gray copy: fine grain and flickering dust don't count.
function Read-Gray($image) {
    $small = New-Object Drawing.Bitmap 96, 54
    $g = [Drawing.Graphics]::FromImage($small)
    $g.InterpolationMode = 'HighQualityBicubic'
    $g.DrawImage($image, 0, 0, 96, 54)
    $g.Dispose()
    $gray = New-Object 'double[]' (96 * 54)
    for ($y = 0; $y -lt 54; $y++) {
        for ($x = 0; $x -lt 96; $x++) {
            $p = $small.GetPixel($x, $y)
            $gray[$y * 96 + $x] = ($p.R + $p.G + $p.B) / 765
        }
    }
    $small.Dispose()
    , $gray
}

# One minus the correlation of the two pictures.
function Measure-Difference($a, $b) {
    $ma = ($a | Measure-Object -Average).Average
    $mb = ($b | Measure-Object -Average).Average
    $ab = 0.0; $aa = 0.0; $bb = 0.0
    for ($i = 0; $i -lt $a.Length; $i++) {
        $da = $a[$i] - $ma; $db = $b[$i] - $mb
        $ab += $da * $db; $aa += $da * $da; $bb += $db * $db
    }
    if ($aa * $bb -eq 0) { return 1 }
    1 - $ab / [math]::Sqrt($aa * $bb)
}

$names = Get-ChildItem $Before -Filter 'still-*.jpg' | Where-Object { Test-Path (Join-Path $After $_.Name) } | Sort-Object Name
if (-not $names) { throw 'The two runs have no still view in common.' }
if ($Out) { New-Item -ItemType Directory -Force $Out | Out-Null }
foreach ($file in $names) {
    $a = [Drawing.Image]::FromFile($file.FullName)
    $b = [Drawing.Image]::FromFile((Join-Path $After $file.Name))
    $ga = Read-Gray $a
    $gb = Read-Gray $b
    [pscustomobject]@{
        Before     = [math]::Round(($ga | Measure-Object -Average).Average, 3)
        After      = [math]::Round(($gb | Measure-Object -Average).Average, 3)
        Difference = [math]::Round((Measure-Difference $ga $gb), 3)
        View       = $file.BaseName.Substring(6)
    }
    if ($Out) {
        $pair = New-Object Drawing.Bitmap ($a.Width + $b.Width), $a.Height
        $g = [Drawing.Graphics]::FromImage($pair)
        $g.DrawImage($a, 0, 0, $a.Width, $a.Height)
        $g.DrawImage($b, $a.Width, 0, $b.Width, $a.Height)
        $pair.Save((Join-Path $Out $file.Name), [Drawing.Imaging.ImageFormat]::Jpeg)
        $g.Dispose(); $pair.Dispose()
    }
    $a.Dispose(); $b.Dispose()
}
