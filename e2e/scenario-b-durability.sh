#!/usr/bin/env bash
# Scenario B — close/reopen durability, no peer (US1/US2, SC-001/SC-002).
# Reload is the automatable proxy for "close and reopen".
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=lib/common.sh
source "${SCRIPT_DIR}/lib/common.sh"
trap 'bb_close a' EXIT

CYCLES="${CYCLES:-3}"

main() {
  require_tools
  echo "=== Scenario B: durability (${CYCLES} reopen cycles) ==="
  bb_open a
  local cycle
  for cycle in $(seq 1 "${CYCLES}"); do
    local t1="B${cycle}-Task-A" t2="B${cycle}-Task-B" t3="B${cycle}-Task-C"
    bb_add_task a "${t1}"; bb_add_task a "${t2}"; bb_add_task a "${t3}"
    bb_wait_save
    [[ "$(bb_has_current a)" == "true" ]] || die "cycle ${cycle}: current_snapshot not persisted"
    bb_reload a
    [[ -z "$(bb_recovery_notice a)" ]] || die "cycle ${cycle}: unexpected recovery notice"
    local tasks; tasks="$(peer_tasks a)"
    for t in "${t1}" "${t2}" "${t3}"; do
      grep -Fxq "${t}" <<<"${tasks}" || die "cycle ${cycle}: '${t}' missing after reopen"
    done
    pass "cycle ${cycle}: tasks survived reopen, no recovery notice"
  done
  echo "=== Scenario B complete ==="
}
main "$@"
