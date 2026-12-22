# Compare only the GPU surface, excluding the fixed 288-point control panel.
# Use a regular sampling grid so the checks scale with the Windows display DPI.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
function Assert-CanvasChange {
    param([string]$Before, [string]$After, [switch]$Stable, [double]$Height = 1.0)
    $a = [System.Drawing.Bitmap]::new((Join-Path $PSScriptRoot "../.nsh/$Before.png"))
    try {
        $b = [System.Drawing.Bitmap]::new((Join-Path $PSScriptRoot "../.nsh/$After.png"))
        try {
            if ($a.Size -ne $b.Size) { throw "Screenshot sizes differ for $Before and $After" }
            $changes = 0
            $step = [Math]::Max(1, [int]($a.Width / 260))
            $right = [int]($a.Width * 0.71)
            for ($y = $step; $y -lt $a.Height * $Height; $y += $step) {
                for ($x = $step; $x -lt $right; $x += $step) {
                    if ($a.GetPixel($x, $y).ToArgb() -ne $b.GetPixel($x, $y).ToArgb()) {
                        $changes++
                    }
                }
            }
            Write-Host "$Before -> $After    $changes changed samples"
            if ($Stable -and $changes -gt 5) { throw "Expected a stable image after $Before" }
            if (!$Stable -and $changes -lt 25) { throw "No visible change after $Before" }
        } finally { $b.Dispose() }
    } finally { $a.Dispose() }
}

Assert-CanvasChange studio disassembled
Assert-CanvasChange studio seek
Assert-CanvasChange seek seek-still -Stable
Assert-CanvasChange disassembled paused -Stable
Assert-CanvasChange studio restarted -Stable
Assert-CanvasChange restarted unshadowed
Assert-CanvasChange unshadowed plain
Assert-CanvasChange plain point
Assert-CanvasChange point spot
Assert-CanvasChange field-blue field-green
Assert-CanvasChange field-green field-turn
Assert-CanvasChange lab-result lab-empty
Assert-CanvasChange runtime-raised runtime-lowered
Assert-CanvasChange view-perspective view-ortho -Height 0.8
Assert-CanvasChange view-ortho view-drag -Height 0.8 -Stable
Assert-CanvasChange view-drag view-side -Height 0.8
Assert-CanvasChange view-side view-focus -Height 0.8
Assert-CanvasChange resources-base resources-moved -Height 0.7
Assert-CanvasChange resources-base resources-restored -Height 0.7 -Stable
Assert-CanvasChange resources-restored resources-applied -Height 0.7
Assert-CanvasChange ext-bands ext-fine
Assert-CanvasChange ext-fine ext-turned
Assert-CanvasChange ext-turned ext-side
Assert-CanvasChange ext-side ext-off
Assert-CanvasChange ext-side ext-standard
Assert-CanvasChange ext-side ext-restored -Stable
Assert-CanvasChange ext-restored ext-effect
Assert-CanvasChange ext-effect ext-rebuilt -Stable
Assert-CanvasChange ext-restored ext-clear -Stable
Assert-CanvasChange sim-ready sim-rest
Assert-CanvasChange sim-rest sim-sparks
Assert-CanvasChange sim-sparks sim-moving
Assert-CanvasChange sim-rest sim-off -Stable
Assert-CanvasChange sim-ready sim-reset -Stable
Assert-CanvasChange sim-reset sim-focus
Assert-CanvasChange sim-reset sim-wide -Stable
