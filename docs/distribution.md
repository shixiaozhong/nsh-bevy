# Compatibility & Local Distribution

## Verified Matrix

The project pins NSH `0.12.0`. Bevy and NSH share `wgpu 30.0.2` on Windows and Web. Both platforms passed the Playground regression suite on `0.12.0`. The macOS and consumer smoke test results below are from `0.11.0`.

| Environment | Local Coverage |
| --- | --- |
| Windows 11 x64 (Build 26300, AMD Radeon Graphics, DX12), NSH 0.12.0 | `nsh check`, public TypeScript API checks, `cargo fmt`, Clippy (default and `--no-default-features`), Rust feature-matrix unit tests (45 default tests), separate DX12 device recovery test, 21 headless Playground tests across 18 suites, and all four screenshot pixel-sampling checks |
| Chrome 158 WebGPU on Windows 11 (`wasm32`), NSH 0.12.0 | Locked `wasm32` Cargo checks with and without default features, Web runtime build (`wasm-bindgen 0.2.131`), 21 headless Playground tests across 18 suites, and all four screenshot pixel-sampling checks |
| macOS (Apple Silicon / Metal), NSH 0.11.0 | NSH headless macOS host covering all 18 Playground suites, consumer smoke tests, and screenshot sampling |
| NSH CLI 0.11.0, `nsh-core` / `nsh-gpu` 0.11.0 | Local repo path and extracted local archive; single canvas, dual canvas in one window, explicit rebuild |
| Rust 1.100.x, Bevy 0.20.1 | Locked dependencies, native and `wasm32` builds, Clippy, device-swap recovery tests, optional Cargo features |
| Other NSH / Bevy versions, Linux, mobile, multi-window | Not yet verified. Recovery after real GPU driver resets still depends on the host |

## Full Regression Check

Windows (PowerShell 7 with MSVC, Windows SDK, NSH, and Rust toolchains):

```powershell
.\dev.ps1 verify
```

macOS / POSIX Shell (auto-detects the host target, or pass `--target web` for WebGPU):

```bash
./dev.sh verify
./dev.sh verify --target web --skip-screenshots
```

This runs `nsh check`, locates `tsc` (on `PATH` or bundled by NSH) to type-check public API contract tests, checks `cargo fmt` and Clippy, and then runs Rust unit tests, the DX12 device-recovery test (Windows), all Playground UI suites, and screenshot pixel-sampling checks (`verify-*.ps1` on Windows, `examples/playground/scripts/verify-screenshots.py` on macOS/POSIX). Any failure aborts the script and restores environment variables. Captured images are stored under `examples/playground/.nsh`. Pixel comparisons are not meant to be run across different GPUs. Use `.\dev.ps1 bench` or `./dev.sh bench` for repeatable benchmarks.

## Building a Local Source Archive

Windows (PowerShell 7):

```powershell
.\distribute.ps1 -SmokeTest                   # Windows DX12 consumer smoke test (default)
.\distribute.ps1 -SmokeTest -Target web       # WebGPU (wasm32) consumer smoke test
```

macOS / POSIX Shell:

```bash
./distribute.sh --smoke-test                  # macOS Metal consumer smoke test (auto-detected)
./distribute.sh --smoke-test --target web     # WebGPU (wasm32) consumer smoke test
```

The script archives Git `HEAD` only; working-tree and staged changes are excluded. By default it outputs to a fresh directory under `target/`, or to a new directory passed via `-Destination` / `--destination` (refusing to overwrite an existing path). Each export produces:

- `nsh-bevy.zip` containing only `Cargo.toml`, `Cargo.lock`, `LICENSE`, `nsh.json`, and `src`. Example assets, build caches, and standalone consumer apps are excluded.
- `manifest.json` recording the Git commit SHA and archive SHA-256 hash so recipients can verify integrity with `Get-FileHash` or `shasum -a 256`.
- `nsh-bevy/` extracted from the archive. When `-SmokeTest` / `--smoke-test` is enabled, a sibling `consumer/` app is created to run `nsh add`, `nsh check`, and headless consumer tests (`windows`, `macos`, or `web`) covering scene history, invalid JSON rejection, 3D rendering, overlays, and picking without modifying any existing app.

### Optional Cargo Features

`Cargo.toml` enables `physics` (`bevy_rapier3d`), `particles` (`bevy_sprinkles`), and `text3d` (`meshtext` + `bevy/bevy_text` + `bevy/default_font`) by default. Rust hosts or custom builds can opt out (for example via `default-features = false` or enabling only needed features) to cut compile times and binary size; disabled components return a clear validation error during scene parsing.

For local integration, keep the extracted directory in a stable path rather than inside a cleanable `target/` directory, then run inside your host app:

```bash
nsh add --path /path/to/nsh-bevy-local/nsh-bevy
nsh check
nsh run --target macos   # or --target windows / --target web
```

Import public components from `nsh-bevy`. The host compiles native or WebGPU code and may download Cargo crates on first build. Exported archives do not include third-party dependency caches or prebuilt hosts. Application glTF models, textures, and HDR maps live in the host app's `assets/` directory. The distribution scripts never access remote repositories, create tags, or publish packages.
