#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ACTION="run"
TARGET=""
BROWSER=""
SKIP_SCREENSHOTS=0

usage() {
  cat <<'EOF'
Usage: ./dev.sh [run|check|test|bench|verify] [OPTIONS]

Cross-platform POSIX/macOS development workflow script for nsh-bevy.

Actions:
  run     Launch examples/playground on the target platform (default)
  check   Run nsh check in examples/playground
  test    Run Rust feature tests, Playground UI suites, and screenshot checks
  bench   Run Rust picking/update benchmarks and Playground benchmark suites
  verify  Run nsh check, tsc public API checks, rustfmt, clippy, and test

Options:
  -t, --target <TARGET>  Target platform: macos, web, or windows (auto-detected)
  --browser <PATH>       Browser executable for --target web
  --skip-screenshots     Skip PNG pixel-sampling verification after UI tests
  -h, --help             Show this help message
EOF
}

if [[ $# -gt 0 && "$1" != -* ]]; then
  ACTION="$1"
  shift
fi

case "$ACTION" in
  run|check|test|bench|verify) ;;
  *)
    echo "Unknown action: $ACTION" >&2
    usage >&2
    exit 1
    ;;
esac

while [[ $# -gt 0 ]]; do
  case "$1" in
    -t|--target)
      [[ $# -ge 2 ]] || { echo "Missing value for $1" >&2; exit 1; }
      TARGET="$2"
      shift 2
      ;;
    --browser)
      [[ $# -ge 2 ]] || { echo "Missing value for $1" >&2; exit 1; }
      BROWSER="$2"
      shift 2
      ;;
    --skip-screenshots)
      SKIP_SCREENSHOTS=1
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      usage >&2
      exit 1
      ;;
  esac
done

if [[ -z "$TARGET" ]]; then
  case "$(uname -s)" in
    Darwin) TARGET="macos" ;;
    MINGW*|MSYS*|CYGWIN*) TARGET="windows" ;;
    *) TARGET="web" ;;
  esac
fi

case "$TARGET" in
  macos|web|windows) ;;
  *)
    echo "Unsupported target '$TARGET'. Expected macos, web, or windows." >&2
    exit 1
    ;;
esac

export CARGO_TARGET_DIR="$SCRIPT_DIR/target"
export CARGO_PROFILE_DEV_DEBUG=0
export CARGO_PROFILE_TEST_DEBUG=0

find_tsc() {
  if command -v tsc >/dev/null 2>&1; then
    command -v tsc
    return 0
  fi
  local candidate=""
  for base in \
    "$HOME/Library/Application Support/nsh" \
    "$HOME/Library/Caches/nsh" \
    "$HOME/.local/share/nsh" \
    "$HOME/.cache/nsh" \
    "$HOME/.nsh"; do
    if [[ -d "$base" ]]; then
      candidate="$(ls -1t "$base"/typescript-*/package/lib/tsc "$base"/typescript-*/package/bin/tsc 2>/dev/null | head -n 1 || true)"
      if [[ -n "$candidate" && -x "$candidate" ]]; then
        echo "$candidate"
        return 0
      fi
    fi
  done
  return 1
}

run_nsh_test() {
  local args=(test "$@" --target "$TARGET" --headless)
  if [[ -n "$BROWSER" ]]; then
    args+=(--browser "$BROWSER")
  fi
  nsh "${args[@]}"
}

cd "$SCRIPT_DIR/examples/playground"

if [[ "$ACTION" == "verify" ]]; then
  nsh check
  TSC="$(find_tsc || true)"
  if [[ -z "$TSC" ]]; then
    echo "Install TypeScript or run nsh check to prepare tsc." >&2
    exit 1
  fi
  "$TSC" -p "$SCRIPT_DIR/tsconfig.json" --noEmit
  (
    cd "$SCRIPT_DIR"
    cargo fmt --check
    cargo clippy --locked --no-default-features --all-targets -- -D warnings
    cargo clippy --locked --all-targets -- -D warnings
  )
  ACTION="test"
fi

case "$ACTION" in
  run)
    RUN_ARGS=(run --target "$TARGET")
    if [[ -n "$BROWSER" ]]; then
      RUN_ARGS+=(--browser "$BROWSER")
    fi
    nsh "${RUN_ARGS[@]}"
    ;;
  check)
    nsh check
    ;;
  bench)
    cargo test --locked --manifest-path "$SCRIPT_DIR/Cargo.toml" benchmark_picking -- --ignored --nocapture
    cargo test --locked --manifest-path "$SCRIPT_DIR/Cargo.toml" benchmark_instance_updates -- --ignored --nocapture
    run_nsh_test "Performance.test.tsx"
    run_nsh_test "ExtensionBench.test.tsx"
    run_nsh_test "SimulationBench.test.tsx"
    ;;
  test)
    cargo test --locked --manifest-path "$SCRIPT_DIR/Cargo.toml" --no-default-features
    cargo test --locked --manifest-path "$SCRIPT_DIR/Cargo.toml"
    if [[ "$TARGET" == "windows" ]]; then
      cargo test --locked --manifest-path "$SCRIPT_DIR/Cargo.toml" dx12_recovery -- --ignored
    fi
    SUITES=(
      App.test.tsx Lighting.test.tsx Field.test.tsx Performance.test.tsx Compare.test.tsx Workshop.test.tsx
      Twin.test.tsx Editor.test.tsx Inspect.test.tsx Quality.test.tsx Detail.test.tsx Archive.test.tsx
      Runtime.test.tsx Navigation.test.tsx Resources.test.tsx Extensions.test.tsx Simulation.test.tsx Render.test.tsx
    )
    run_nsh_test "${SUITES[@]}"
    if [[ "$SKIP_SCREENSHOTS" -eq 0 ]]; then
      python3 -B "$SCRIPT_DIR/examples/playground/scripts/verify-screenshots.py"
    fi
    ;;
esac
