#!/usr/bin/env bash
# Root-level end-to-end runner for master-task-list.
#
# Runs the full quickstart matrix (A native + B/C/D/E browser) against the packed
# single-file release, using barebrowse over two loopback origins.
#
#   bash e2e/run-e2e.sh                 # everything
#   bash e2e/run-e2e.sh --only c        # just the two-peer CRDT sync
#   bash e2e/run-e2e.sh --only b,e      # a subset
#   bash e2e/run-e2e.sh --no-native     # skip cargo tests (Scenario A)
#   bash e2e/run-e2e.sh --keep-serving  # leave static servers running afterwards
#
# Exit code is nonzero if any selected scenario fails.
set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
export PORT_A="${PORT_A:-8801}"
export PORT_B="${PORT_B:-8802}"

ONLY=""; RUN_NATIVE=1; KEEP_SERVING=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --only) ONLY="$2"; shift 2;;
    --only=*) ONLY="${1#*=}"; shift;;
    --no-native) RUN_NATIVE=0; shift;;
    --keep-serving) KEEP_SERVING=1; shift;;
    -h|--help) grep '^#' "$0" | sed 's/^# \?//'; exit 0;;
    *) echo "unknown flag: $1" >&2; exit 2;;
  esac
done

selected() { [[ -z "${ONLY}" ]] || [[ ",${ONLY}," == *",$1,"* ]]; }

declare -A RESULT
run_step() {
  local key="$1" label="$2"; shift 2
  if ! selected "${key}"; then RESULT[$key]="skip"; return; fi
  echo ""; echo "############################################################"
  echo "# Scenario ${key^^} — ${label}"
  echo "############################################################"
  if "$@"; then RESULT[$key]="PASS"; else RESULT[$key]="FAIL"; fi
}

# Scenario G (file://) does not need HTTP servers.

cleanup() {
  [[ "${KEEP_SERVING}" == "1" ]] || bash "${SCRIPT_DIR}/serve.sh" stop >/dev/null 2>&1 || true
}
trap cleanup EXIT

# --- Prereqs --------------------------------------------------------------
if [[ ! -f "${REPO_ROOT}/master-task-list.html" ]]; then
  echo "master-task-list.html missing — building via cargo xtask pack-html…"
  ( cd "${REPO_ROOT}" && cargo xtask pack-html ) || { echo "FAIL: pack-html"; exit 1; }
fi

# --- Scenario A: native recovery + convergence tests ----------------------
native_tests() { ( cd "${REPO_ROOT}" && cargo test -p core && cargo test -p shell ); }
if [[ "${RUN_NATIVE}" == "1" ]]; then
  run_step a "native cargo test (core + shell)" native_tests
else
  RESULT[a]="skip"
fi

# --- Browser scenarios need the static servers ----------------------------
if selected b || selected c || selected d || selected e || selected f; then
  bash "${SCRIPT_DIR}/serve.sh" start || { echo "FAIL: could not start servers"; exit 1; }
fi

# Existing single-peer scripts run over http (peer a origin).
export HTML_URL="http://127.0.0.1:${PORT_A}/master-task-list.html"

run_step b "durability (close/reopen)"     bash "${SCRIPT_DIR}/scenario-b-durability.sh"
run_step d "peer label persistence"        bash "${SCRIPT_DIR}/scenario-d-label.sh"
run_step e "corruption fallback notices"   bash "${SCRIPT_DIR}/scenario-e-corruption.sh"
run_step f "validation banner on empty edit" bash "${SCRIPT_DIR}/scenario-f-validation.sh"
run_step c "two-peer CRDT sync"            bash "${SCRIPT_DIR}/scenario-c-sync.sh"
run_step g "file:// durability"            bash "${SCRIPT_DIR}/scenario-g-file-durability.sh"

# --- Summary --------------------------------------------------------------
echo ""; echo "==================== E2E summary ===================="
fail=0
for k in a b c d e f g; do
  r="${RESULT[$k]:-skip}"
  printf "  Scenario %s : %s\n" "${k^^}" "${r}"
  [[ "${r}" == "FAIL" ]] && fail=1
done
echo "===================================================="
if [[ "${fail}" == "1" ]]; then echo "RESULT: FAIL"; exit 1; fi
echo "RESULT: PASS"; exit 0
