# Compare only the 3D viewport, leaving out controls and status messages.
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
function Assert-SurfaceChange {
    param([string]$Before, [string]$After, [switch]$Stable)
    $a = [System.Drawing.Bitmap]::new((Join-Path $PSScriptRoot "../.nsh/surface-$Before.png"))
    try {
        $b = [System.Drawing.Bitmap]::new((Join-Path $PSScriptRoot "../.nsh/surface-$After.png"))
        try {
            if ($a.Size -ne $b.Size) { throw "Screenshot sizes differ" }
            $changes = 0
            $step = [Math]::Max(1, [int]($a.Width / 320))
            for ($y = $step; $y -lt $a.Height * 0.91; $y += $step) {
                for ($x = $step; $x -lt $a.Width * 0.71; $x += $step) {
                    if ($a.GetPixel($x,$y).ToArgb() -ne $b.GetPixel($x,$y).ToArgb()) { $changes++ }
                }
            }
            Write-Host "$Before -> $After   $changes changed samples"
            if ($Stable -and $changes -gt 5) { throw "Unstable viewport after $Before" }
            if (!$Stable -and $changes -lt 25) { throw "No visible change after $Before" }
        } finally { $b.Dispose() }
    } finally { $a.Dispose() }
}

Assert-SurfaceChange weave hover -Stable
Assert-SurfaceChange weave copper
Assert-SurfaceChange copper plain
Assert-SurfaceChange plain sky
Assert-SurfaceChange sky blue
Assert-SurfaceChange blue glow
Assert-SurfaceChange glow hidden
Assert-SurfaceChange hidden ring

Assert-SurfaceChange ring keyboard -Stable
