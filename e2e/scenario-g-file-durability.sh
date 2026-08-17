#!/usr/bin/env bash
# Scenario G — direct file:// durability (Chromium + Firefox).
# Uses Playwright persistent profiles; reloads immediately (no debounce wait).
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

die() { echo "FAIL: $*" >&2; exit 1; }
info() { echo "  $*"; }

require_tools() {
  command -v node >/dev/null 2>&1 || die "node not found"
  command -v npm >/dev/null 2>&1 || die "npm not found"
  [[ -f "${REPO_ROOT}/master-task-list.html" ]] || {
    echo "master-task-list.html missing — building…"
    ( cd "${REPO_ROOT}" && cargo xtask pack-html ) || die "pack-html failed"
  }
  if [[ ! -d "${SCRIPT_DIR}/node_modules/playwright" ]]; then
    info "installing playwright (first run)…"
    ( cd "${SCRIPT_DIR}" && npm install --silent )
  fi
}

main() {
  require_tools
  echo "=== Scenario G: file:// durability (Chromium + Firefox) ==="
  ( cd "${SCRIPT_DIR}" && npx playwright install chromium firefox >/dev/null 2>&1 || true )
  ( cd "${SCRIPT_DIR}" && node scenario-g-file-durability.mjs )
}
main "$@"
