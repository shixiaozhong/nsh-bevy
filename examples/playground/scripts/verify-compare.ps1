# Sample both halves independently. Exclude labels, controls and the divider.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
function Assert-PaneChange {
    param([string]$Before, [string]$After, [bool]$Left, [bool]$Right)
    $a = [System.Drawing.Bitmap]::new((Join-Path $PSScriptRoot "../.nsh/dual-$Before.png"))
    try {
        $b = [System.Drawing.Bitmap]::new((Join-Path $PSScriptRoot "../.nsh/dual-$After.png"))
        try {
            if ($a.Size -ne $b.Size) { throw "Mismatched sizes" }
            $count = @(0, 0)
            $step = [Math]::Max(1, [int]($a.Width / 300))
            for ($y = [int]($a.Height * 0.21); $y -lt ($a.Height * 0.83); $y += $step) {
                for ($x = $step; $x -lt $a.Width; $x += $step) {
                    if ([Math]::Abs($x - $a.Width / 2) -lt $step * 2) { continue }
                    if ($a.GetPixel($x,$y).ToArgb() -ne $b.GetPixel($x,$y).ToArgb()) {
                        $count[[int]($x -gt $a.Width / 2)]++
                    }
                }
            }
            Write-Host "$Before -> $After   left $($count[0])   right $($count[1])"
            foreach ($i in 0, 1) {
                if (@($Left, $Right)[$i]) {
                    if ($count[$i] -lt 50) { throw "Missing change in pane $i after $Before" }
                } elseif ($count[$i] -gt 5) { throw "Unexpected change in pane $i after $Before" }
            }
        } finally { $b.Dispose() }
    } finally { $a.Dispose() }
}

Assert-PaneChange start focus $true $false
Assert-PaneChange focus recovered $false $false
Assert-PaneChange start reset $false $false
Assert-PaneChange reset single $true $true
Assert-PaneChange start dark $false $false
Assert-PaneChange dark both $false $false
