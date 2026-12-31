param([ValidateSet("run", "check", "test", "bench", "verify")][string] $Action = "run")
$ErrorActionPreference = "Stop"
$settings = @{
    CARGO_TARGET_DIR = Join-Path $PSScriptRoot "target"
    CARGO_PROFILE_DEV_DEBUG = "0"
    CARGO_PROFILE_TEST_DEBUG = "0"
}
$original = @{}
Push-Location -LiteralPath (Join-Path $PSScriptRoot "examples/playground")
try {
    foreach ($key in $settings.Keys) {
        $original[$key] = [Environment]::GetEnvironmentVariable($key, "Process")
        [Environment]::SetEnvironmentVariable($key, $settings[$key], "Process")
    }
    if ($Action -eq "verify") {
        nsh check
        if ($LASTEXITCODE) { throw "NSH check failed." }
        $tsc = Get-Command tsc -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source
        if (!$tsc) {
            $tsc = Get-ChildItem "$env:LOCALAPPDATA/nsh/typescript-*/package/lib/tsc.exe" |
                Sort-Object LastWriteTime -Descending | Select-Object -First 1 -ExpandProperty FullName
        }
        if (!$tsc) { throw "Install TypeScript or run nsh check to prepare tsc." }
        & $tsc -p (Join-Path $PSScriptRoot "tsconfig.json") --noEmit
        if ($LASTEXITCODE) { throw "Public type tests failed." }
        Push-Location -LiteralPath $PSScriptRoot
        try {
            cargo fmt --check
            if ($LASTEXITCODE) { throw "Formatting failed." }
            cargo clippy --locked --all-targets -- -D warnings
            if ($LASTEXITCODE) { throw "Clippy failed." }
        } finally { Pop-Location }
        $Action = "test"
    }
    switch ($Action) {
        "run" { nsh run --target windows }
        "check" { nsh check }
        "bench" {
            cargo test --locked --manifest-path (Join-Path $PSScriptRoot "Cargo.toml") benchmark_picking -- --ignored --nocapture
            if ($LASTEXITCODE -ne 0) { throw "Picking benchmark failed." }
            cargo test --locked --manifest-path (Join-Path $PSScriptRoot "Cargo.toml") benchmark_instance_updates -- --ignored --nocapture
            if ($LASTEXITCODE -ne 0) { throw "Instance update benchmark failed." }
            nsh test Performance.test.tsx --target windows --headless
            if ($LASTEXITCODE -ne 0) { throw "Performance lab failed." }
            nsh test ExtensionBench.test.tsx --target windows --headless
            if ($LASTEXITCODE -ne 0) { throw "Extension benchmark failed." }
            nsh test SimulationBench.test.tsx --target windows --headless
        }
        "test" {
            cargo test --locked --manifest-path (Join-Path $PSScriptRoot "Cargo.toml")
            if ($LASTEXITCODE -ne 0) { throw "Rust tests failed." }
            cargo test --locked --manifest-path (Join-Path $PSScriptRoot "Cargo.toml") dx12_recovery -- --ignored
            if ($LASTEXITCODE -ne 0) { throw "DX12 recovery test failed." }
            $suites = @(
                "App", "Lighting", "Field", "Performance", "Compare", "Workshop",
                "Twin", "Editor", "Inspect", "Quality", "Detail", "Archive",
                "Runtime", "Navigation", "Resources", "Extensions", "Simulation", "Render"
            ) | ForEach-Object { "$_.test.tsx" }
            nsh test @suites --target windows --headless
            if ($LASTEXITCODE) { throw "Playground tests failed." }
            foreach ($script in "verify-compare", "verify-workshop", "verify-studio", "verify-frames") {
                & (Join-Path $PSScriptRoot "examples/playground/scripts/$script.ps1")
            }

        }
    }
    if ($LASTEXITCODE -ne 0) { throw "NSH $Action failed ($LASTEXITCODE)." }
} finally {
    foreach ($key in $original.Keys) {
        [Environment]::SetEnvironmentVariable($key, $original[$key], "Process")
    }
    Pop-Location
}
