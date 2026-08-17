#!/usr/bin/env bash
# Scenario D — peer nickname / device label, single-device subset (US4, SC-004/5).
# FR-008 "other device unaffected" needs two real devices and stays manual.
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=lib/common.sh
source "${SCRIPT_DIR}/lib/common.sh"
trap 'bb_close a' EXIT

main() {
  require_tools
  echo "=== Scenario D: peer label (single-device subset) ==="
  bb_open a

  # Part 1: label hidden while Disconnected.
  local cls; cls="$(bb_peer_label_wrap_class a)"
  grep -q hidden <<<"${cls}" || die "expected #peerLabelWrap hidden while Disconnected, got: ${cls}"
  pass "device label hidden while Disconnected"

  # Part 2: label persistence. Real WebRTC pairing isn't needed to verify the
  # persistence path, so force the wrapper visible then drive #deviceLabel.
  bb_force_label_visible a
  local nickname="Test-Device-42"
  bb_set_device_label a "${nickname}"
  bb_wait_save
  [[ "$(bb_stored_label a)" == "${nickname}" ]] || die "device_label not persisted in IndexedDB (got '$(bb_stored_label a)')"
  bb_reload a
  [[ "$(bb_device_label_value a)" == "${nickname}" ]] || die "deviceLabel after reopen: expected '${nickname}', got '$(bb_device_label_value a)'"
  pass "device label persisted across reopen: ${nickname}"

  echo "=== Scenario D automated subset complete (FR-008 two-device check remains manual) ==="
}
main "$@"
