#!/usr/bin/env bash
# Scenario E — deliberate IndexedDB corruption & fallback notices (US5, SC-006/7).
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=lib/common.sh
source "${SCRIPT_DIR}/lib/common.sh"
trap 'bb_close a' EXIT

MSG_RECOVERED="Recovered from an earlier snapshot"
MSG_UNRECOVERABLE="No local state could be recovered"

main() {
  require_tools
  echo "=== Scenario E: corruption fallback ==="
  bb_open a

  # Two saves so previous_snapshot exists before corruption.
  bb_add_task a "E-pre-1"; bb_wait_save
  bb_add_task a "E-pre-2"; bb_wait_save
  [[ "$(bb_has_current a)"  == "true" ]] || die "precondition: need current_snapshot"
  [[ "$(bb_has_previous a)" == "true" ]] || die "precondition: need previous_snapshot"

  # Step 1: corrupt current only -> RecoveredFromPrevious (FR-011).
  bb_corrupt_current a
  bb_reload a
  local n1; n1="$(bb_recovery_notice a)"
  grep -Fq "${MSG_RECOVERED}" <<<"${n1}" || die "expected RecoveredFromPrevious notice, got: '${n1}'"
  [[ "$(bb_task_count a)" -gt 0 ]] || die "task list empty after recovery from previous"
  pass "RecoveredFromPrevious notice shown"

  # Step 2: corrupt both -> Unrecoverable, embedded-seed fallback (FR-012).
  bb_corrupt_both a
  bb_reload a
  local n2; n2="$(bb_recovery_notice a)"
  grep -Fq "${MSG_UNRECOVERABLE}" <<<"${n2}" || die "expected Unrecoverable notice, got: '${n2}'"
  [[ "${n2}" != "${n1}" ]] || die "Unrecoverable notice must differ from RecoveredFromPrevious"
  pass "Unrecoverable notice shown (distinct from step 1)"

  echo "=== Scenario E complete ==="
}
main "$@"
