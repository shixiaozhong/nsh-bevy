# Export the committed module only. Never publish or edit a caller's app.
[CmdletBinding()]
param(
    [string]$Destination,
    [switch]$SmokeTest,
    [ValidateSet("windows", "macos", "web")]
    [string]$Target = "windows",
    [string]$Browser
)
$ErrorActionPreference = "Stop"
$revision = git -C $PSScriptRoot rev-parse --verify HEAD
if ($LASTEXITCODE) { throw "A committed source tree is required." }
if (!$Destination) {
    $Destination = Join-Path $PSScriptRoot ("target/local-" + $revision.Substring(0, 9) + "-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
}
if (Test-Path -LiteralPath $Destination) { throw "Choose a new directory. Output exists: $Destination" }
$root = (New-Item -ItemType Directory -Path $Destination).FullName
$zip = Join-Path $root "nsh-bevy.zip"
git -C $PSScriptRoot archive --format=zip --prefix=nsh-bevy/ "--output=$zip" $revision -- Cargo.toml Cargo.lock LICENSE nsh.json src
if ($LASTEXITCODE) { throw "Module archive failed." }
$hash = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash
@{commit=$revision; sha256=$hash; archive="nsh-bevy.zip"} | ConvertTo-Json |
    Set-Content -LiteralPath (Join-Path $root "manifest.json") -Encoding utf8
Expand-Archive -LiteralPath $zip -DestinationPath $root
$module = Join-Path $root "nsh-bevy"
Write-Host "Exported $revision to $zip"
Write-Host "nsh add --path `"$module`""
if ($SmokeTest) {
    $app = (New-Item -ItemType Directory -Path (Join-Path $root "consumer")).FullName
    foreach ($name in "nsh.json", "tsconfig.json", "App.tsx", "App.test.tsx") {
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot "tests/consumer/$name") -Destination $app
    }
    $oldTarget = $env:CARGO_TARGET_DIR
    $oldDebug = $env:CARGO_PROFILE_DEV_DEBUG
    Push-Location -LiteralPath $app
    try {
        $env:CARGO_TARGET_DIR = Join-Path $PSScriptRoot "target"
        $env:CARGO_PROFILE_DEV_DEBUG = "0"
        nsh add --path ../nsh-bevy
        if ($LASTEXITCODE) { throw "Local installation failed." }
        nsh check
        if ($LASTEXITCODE) { throw "Consumer check failed." }
        $testArgs = @("test", "App.test.tsx", "--target", $Target, "--headless")
        if ($Browser) { $testArgs += @("--browser", $Browser) }
        & nsh @testArgs
        if ($LASTEXITCODE) { throw "Consumer smoke test failed on target '$Target'." }
    } finally {
        Pop-Location
        $env:CARGO_TARGET_DIR = $oldTarget
        $env:CARGO_PROFILE_DEV_DEBUG = $oldDebug
    }
}
