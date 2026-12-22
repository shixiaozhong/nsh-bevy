param([ValidateSet("run", "check", "test", "bench")][string] $Action = "run")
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
    switch ($Action) {
        "run" { nsh run --target windows }
        "check" { nsh check }
        "bench" {
            cargo test --locked --manifest-path (Join-Path $PSScriptRoot "Cargo.toml") benchmark_picking -- --ignored --nocapture
            if ($LASTEXITCODE -ne 0) { throw "Picking benchmark failed." }
            nsh test Performance.test.tsx --target windows --headless
        }
        "test" {
            cargo test --locked --manifest-path (Join-Path $PSScriptRoot "Cargo.toml")
            if ($LASTEXITCODE -ne 0) { throw "Rust tests failed." }
            cargo test --locked --manifest-path (Join-Path $PSScriptRoot "Cargo.toml") dx12_recovery -- --ignored
            if ($LASTEXITCODE -ne 0) { throw "DX12 recovery test failed." }
            nsh test App.test.tsx --target windows --headless
            if ($LASTEXITCODE -ne 0) { throw "Playground tests failed." }
            nsh test Lighting.test.tsx --target windows --headless
            if ($LASTEXITCODE -ne 0) { throw "Lighting tests failed." }
            nsh test Field.test.tsx --target windows --headless
            if ($LASTEXITCODE -ne 0) { throw "Field tests failed." }
            nsh test Performance.test.tsx --target windows --headless
            if ($LASTEXITCODE -ne 0) { throw "Performance tests failed." }
            nsh test Compare.test.tsx --target windows --headless
            if ($LASTEXITCODE -ne 0) { throw "Multi-canvas tests failed." }
            & (Join-Path $PSScriptRoot "examples/playground/scripts/verify-compare.ps1")
            nsh test Workshop.test.tsx --target windows --headless
            if ($LASTEXITCODE -ne 0) { throw "Mesh and texture tests failed." }
            & (Join-Path $PSScriptRoot "examples/playground/scripts/verify-workshop.ps1")
            nsh test Twin.test.tsx --target windows --headless
            if ($LASTEXITCODE -ne 0) { throw "Twin tests failed." }
            nsh test Editor.test.tsx --target windows --headless
            if ($LASTEXITCODE -ne 0) { throw "Editor tests failed." }
            nsh test Inspect.test.tsx --target windows --headless
            if ($LASTEXITCODE -ne 0) { throw "Inspect tests failed." }
            nsh test Quality.test.tsx --target windows --headless
            if ($LASTEXITCODE -ne 0) { throw "Quality tests failed." }
            nsh test Detail.test.tsx --target windows --headless
            if ($LASTEXITCODE -ne 0) { throw "Detail tests failed." }
            nsh test Archive.test.tsx --target windows --headless
            if ($LASTEXITCODE -ne 0) { throw "Archive tests failed." }
            nsh test Render.test.tsx --target windows --headless
            if ($LASTEXITCODE -ne 0) { throw "Render tests failed." }
            & (Join-Path $PSScriptRoot "examples/playground/scripts/verify-frames.ps1")
        }
    }
    if ($LASTEXITCODE -ne 0) { throw "NSH $Action failed ($LASTEXITCODE)." }
} finally {
    foreach ($key in $original.Keys) {
        [Environment]::SetEnvironmentVariable($key, $original[$key], "Process")
    }
    Pop-Location
}
