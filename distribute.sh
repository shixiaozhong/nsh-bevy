#!/usr/bin/env bash
# Export the committed module only. Never publish or edit a caller's app.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DESTINATION=""
SMOKE_TEST=0
TARGET=""
BROWSER=""

usage() {
  cat <<'EOF'
Usage: ./distribute.sh [OPTIONS]

Export the committed nsh-bevy module archive from Git HEAD and optionally run
a consumer smoke test on macOS, Web (WebGPU), or Windows.

Options:
  -d, --destination <DIR>  Output directory (must not exist)
  --smoke-test             Install into a fresh consumer app and run nsh check/test
  -t, --target <TARGET>    Smoke-test target: macos, web, or windows (auto-detected by default)
  --browser <PATH>         Browser executable for --target web
  -h, --help               Show this help message
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    -d|--destination)
      [[ $# -ge 2 ]] || { echo "Missing value for $1" >&2; exit 1; }
      DESTINATION="$2"
      shift 2
      ;;
    --smoke-test)
      SMOKE_TEST=1
      shift
      ;;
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

REVISION="$(git -C "$SCRIPT_DIR" rev-parse --verify HEAD)"

if [[ -z "$DESTINATION" ]]; then
  SUFFIX="$(printf '%04x%04x' "$RANDOM" "$RANDOM")"
  DESTINATION="$SCRIPT_DIR/target/local-${REVISION:0:9}-$SUFFIX"
fi

if [[ -e "$DESTINATION" ]]; then
  echo "Choose a new directory. Output exists: $DESTINATION" >&2
  exit 1
fi

mkdir -p "$DESTINATION"
ROOT="$(cd "$DESTINATION" && pwd)"
ZIP="$ROOT/nsh-bevy.zip"

git -C "$SCRIPT_DIR" archive --format=zip --prefix=nsh-bevy/ --output="$ZIP" "$REVISION" -- \
  Cargo.toml Cargo.lock LICENSE nsh.json src

if command -v shasum >/dev/null 2>&1; then
  HASH="$(shasum -a 256 "$ZIP" | awk '{print toupper($1)}')"
elif command -v sha256sum >/dev/null 2>&1; then
  HASH="$(sha256sum "$ZIP" | awk '{print toupper($1)}')"
else
  echo "Neither shasum nor sha256sum was found on PATH." >&2
  exit 1
fi

cat >"$ROOT/manifest.json" <<EOF
{
  "commit": "$REVISION",
  "sha256": "$HASH",
  "archive": "nsh-bevy.zip"
}
EOF

if command -v unzip >/dev/null 2>&1; then
  unzip -q "$ZIP" -d "$ROOT"
elif command -v python3 >/dev/null 2>&1; then
  python3 -m zipfile -e "$ZIP" "$ROOT"
elif command -v tar >/dev/null 2>&1; then
  tar -xf "$ZIP" -C "$ROOT"
else
  echo "Neither unzip, python3, nor tar was found on PATH." >&2
  exit 1
fi
MODULE="$ROOT/nsh-bevy"
echo "Exported $REVISION to $ZIP"
echo "nsh add --path \"$MODULE\""

if [[ "$SMOKE_TEST" -eq 1 ]]; then
  APP="$ROOT/consumer"
  mkdir -p "$APP"
  for name in nsh.json tsconfig.json App.tsx App.test.tsx; do
    cp "$SCRIPT_DIR/tests/consumer/$name" "$APP/$name"
  done

  (
    cd "$APP"
    export CARGO_TARGET_DIR="$SCRIPT_DIR/target"
    export CARGO_PROFILE_DEV_DEBUG=0
    nsh add --path ../nsh-bevy
    nsh check
    TEST_ARGS=(test App.test.tsx --target "$TARGET" --headless)
    if [[ -n "$BROWSER" ]]; then
      TEST_ARGS+=(--browser "$BROWSER")
    fi
    nsh "${TEST_ARGS[@]}"
  )
fi
