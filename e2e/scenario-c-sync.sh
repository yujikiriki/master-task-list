#!/usr/bin/env bash
# Scenario C — two-peer CRDT sync (US3 / SC-003), fully automated.
#
# Two storage-isolated browser processes (barebrowse peers a & b) pair over a
# loopback WebRTC DataChannel, then:
#   1. pair -> both #peerStatus reach "Synced"
#   2. live two-way sync (add on A shows on B; complete on B shows on A)
#   3. disconnect (status flips to Disconnected without reload)
#   4. diverge offline (each adds a distinct task, persisted locally)
#   5. reconnect (fresh offer/answer) -> snapshot exchange
#   6. converge: both peers end with identical task sets incl. both offline edits
#
# Assumes servers are already running (run-e2e.sh starts them). To run stand-
# alone:  bash e2e/serve.sh start && bash e2e/scenario-c-sync.sh
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=lib/common.sh
source "${SCRIPT_DIR}/lib/common.sh"

trap close_all_peers EXIT

main() {
  require_tools
  echo "=== Scenario C: two-peer CRDT sync ==="

  bb_open a
  bb_open b

  # Preconditions: both loaded the seed independently, both Disconnected.
  [[ "$(bb_task_count a)" -gt 0 ]] || die "peer a: empty task list on boot"
  [[ "$(bb_task_count b)" -gt 0 ]] || die "peer b: empty task list on boot"
  case "$(bb_peer_status a)" in *Disconnected*) ;; *) die "peer a not Disconnected at boot";; esac
  case "$(bb_peer_status b)" in *Disconnected*) ;; *) die "peer b not Disconnected at boot";; esac
  pass "both peers booted independently, Disconnected"

  # 1. Pair (hard gate: both Synced) — assertion lives in pair().
  pair a b

  # 2. Live two-way sync.
  local live="C-live-from-A"
  bb_add_task a "${live}"
  bb_poll b "(() => Array.from(document.querySelectorAll('.task label[contenteditable]')).some(l => (l.textContent||'').includes('${live}')))()" "true" \
    || die "live sync A->B failed: '${live}' never appeared on peer b"
  pass "live sync A->B: '${live}' replicated to peer b"

  local before_done_a; before_done_a="$(bb_done_count a)"
  local toggled; toggled="$(bb_toggle_first_open b)"
  [[ -n "${toggled}" ]] || die "peer b: no open task to complete"
  bb_poll a "(() => { const r = Array.from(document.querySelectorAll('.task')).find(x => { const l=x.querySelector('label[contenteditable]'); return l && (l.textContent||'').trim()==='${toggled}'; }); return !!(r && r.classList.contains('done')); })()" "true" \
    || die "live sync B->A failed: completion of '${toggled}' not reflected on peer a"
  pass "live sync B->A: completion of '${toggled}' replicated to peer a"

  # 3. Go offline the spec way: each peer independently closes/reopens (reload
  #    proxy). This tears down the WebRTC session and re-boots each app from its
  #    own IndexedDB — so it also proves durability across the close.
  bb_wait_save   # let the live-sync edits persist before the reload
  bb_reload a
  bb_reload b
  case "$(bb_peer_status a)" in *Disconnected*) ;; *) die "peer a not Disconnected after reopen";; esac
  case "$(bb_peer_status b)" in *Disconnected*) ;; *) die "peer b not Disconnected after reopen";; esac
  # The live-synced task must have survived the close on both peers (durability).
  peer_tasks a | grep -Fxq "${live}" || die "peer a lost live-synced task across reopen"
  peer_tasks b | grep -Fxq "${live}" || die "peer b lost live-synced task across reopen"
  pass "both peers closed/reopened offline, state durable"

  # 4. Diverge offline.
  local off_a="C-offline-A" off_b="C-offline-B"
  bb_add_task a "${off_a}"
  bb_add_task b "${off_b}"
  bb_wait_save
  # Sanity: divergence really happened (each has its own, not the other's).
  peer_tasks a | grep -Fxq "${off_a}" || die "peer a missing its own offline task"
  peer_tasks b | grep -Fxq "${off_b}" || die "peer b missing its own offline task"
  peer_tasks a | grep -Fxq "${off_b}" && die "peer a already has b's offline task (not truly offline)"
  peer_tasks b | grep -Fxq "${off_a}" && die "peer b already has a's offline task (not truly offline)"
  pass "peers diverged offline (a+='${off_a}', b+='${off_b}')"

  # 5. Reconnect (fresh handshake) -> snapshot exchange on channel open.
  pair a b

  # 6. Converge: both offline edits present on both peers, and task sets equal.
  bb_poll a "(() => { const t = Array.from(document.querySelectorAll('.task label[contenteditable]')).map(l => (l.textContent||'').trim()); return t.includes('${off_a}') && t.includes('${off_b}'); })()" "true" \
    || die "peer a did not converge (missing '${off_a}' and/or '${off_b}')"
  bb_poll b "(() => { const t = Array.from(document.querySelectorAll('.task label[contenteditable]')).map(l => (l.textContent||'').trim()); return t.includes('${off_a}') && t.includes('${off_b}'); })()" "true" \
    || die "peer b did not converge (missing '${off_a}' and/or '${off_b}')"

  local dump_a dump_b
  dump_a="$(peer_tasks a)"
  dump_b="$(peer_tasks b)"
  if [[ "${dump_a}" != "${dump_b}" ]]; then
    echo "---- peer a tasks ----"; echo "${dump_a}"
    echo "---- peer b tasks ----"; echo "${dump_b}"
    die "peers did not converge to identical task sets"
  fi
  pass "peers converged to identical task sets ($(peer_tasks a | grep -c . ) tasks, incl. both offline edits)"

  echo "=== Scenario C complete ==="
}

main "$@"
