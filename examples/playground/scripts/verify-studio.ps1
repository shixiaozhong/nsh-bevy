# Compare only the 3D viewport, leaving out controls and status messages.
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
function Assert-SurfaceChange {
    param([string]$Before, [string]$After, [switch]$Stable)
    $a = [System.Drawing.Bitmap]::new((Join-Path $PSScriptRoot "../.nsh/studio-$Before.png"))
    try {
        $b = [System.Drawing.Bitmap]::new((Join-Path $PSScriptRoot "../.nsh/studio-$After.png"))
        try {
            if ($a.Size -ne $b.Size) { throw "Screenshot sizes differ" }
            $changes = 0
            $step = [Math]::Max(1, [int]($a.Width / 320))
            for ($y = [int]($a.Height * 0.16); $y -lt $a.Height * 0.91; $y += $step) {
                for ($x = $step; $x -lt $a.Width * 0.68; $x += $step) {
                    if ($a.GetPixel($x,$y).ToArgb() -ne $b.GetPixel($x,$y).ToArgb()) { $changes++ }
                }
            }
            Write-Host "$Before -> $After   $changes changed samples"
            if ($Stable -and $changes -gt 5) { throw "Unstable viewport after $Before" }
            if (!$Stable -and $changes -lt 25) { throw "No visible change after $Before" }
        } finally { $b.Dispose() }
    } finally { $a.Dispose() }
}

Assert-SurfaceChange measure hidden
Assert-SurfaceChange edit drag
Assert-SurfaceChange assembly cut
Assert-SurfaceChange cut offset
Assert-SurfaceChange assembly explode
Assert-SurfaceChange explode isolate
Assert-SurfaceChange isolate xray
Assert-SurfaceChange original aces
Assert-SurfaceChange aces bloom
Assert-SurfaceChange bloom fxaa
Assert-SurfaceChange fxaa ssao
Assert-SurfaceChange original restored -Stable
Assert-SurfaceChange near outside
Assert-SurfaceChange mid far
Assert-SurfaceChange far limit -Stable
Assert-SurfaceChange near back -Stable
Assert-SurfaceChange start moved
Assert-SurfaceChange start undo -Stable
Assert-SurfaceChange moved redo -Stable
Assert-SurfaceChange start imported -Stable
Assert-SurfaceChange moved loaded -Stable
