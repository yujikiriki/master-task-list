#!/usr/bin/env bash
# Scenario F — rejected empty in-place edit shows error banner and restores label.
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=lib/common.sh
source "${SCRIPT_DIR}/lib/common.sh"
trap 'bb_close a' EXIT

main() {
  require_tools
  echo "=== Scenario F: validation banner on empty edit ==="
  bb_open a
  local label="Validation-Target-F"
  bb_add_task a "${label}"
  bb_wait_save

  bb_eval a "(() => {
    const row = [...document.querySelectorAll('.task')].find(r =>
      (r.querySelector('label[contenteditable]')||{}).textContent === '${label}'
    );
    if (!row) throw new Error('task row not found');
    const labelEl = row.querySelector('label[contenteditable]');
    labelEl.focus();
    labelEl.textContent = '';
    const search = document.getElementById('search');
    if (!search) throw new Error('search missing');
    search.focus();
    return 'blurred';
  })()" >/dev/null

  bb_poll a "(() => !document.getElementById('error').classList.contains('hidden'))()" "true" 10 \
    || die "error banner should be visible"

  local restored
  restored="$(bb_eval a "(() => {
    const row = [...document.querySelectorAll('.task')].find(r =>
      (r.querySelector('label[contenteditable]')||{}).textContent === '${label}'
    );
    return row ? row.querySelector('label[contenteditable]').textContent : '';
  })()")"
  [[ "${restored}" == "${label}" ]] || die "label not restored: '${restored}'"

  pass "empty edit shows error and restores authoritative label"
  echo "=== Scenario F complete ==="
}
main "$@"
