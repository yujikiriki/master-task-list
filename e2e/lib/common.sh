#!/usr/bin/env bash
# Shared helpers for the root-level e2e suite.
# Peer-parametrized wrappers around the barebrowse CLI so we can drive two
# fully storage-isolated browser sessions (peers "a" and "b") at once.
#
# Sourced by scenario-*.sh and run-e2e.sh — not run directly.
#
# A "peer" is the single letter a|b. Each peer gets:
#   - its own barebrowse working dir (e2e/.peers/<peer>) => own daemon + browser
#     + owned temp --user-data-dir => isolated IndexedDB.
#   - its own origin  http://127.0.0.1:<PORT_?>  (per-origin IndexedDB too).

set -euo pipefail

E2E_LIB_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
E2E_DIR="$(cd "${E2E_LIB_DIR}/.." && pwd)"
REPO_ROOT="$(cd "${E2E_DIR}/.." && pwd)"

PEERS_DIR="${E2E_DIR}/.peers"
PORT_A="${PORT_A:-8801}"
PORT_B="${PORT_B:-8802}"
HTML_FILE="master-task-list.html"
DEBOUNCE_SECS="${DEBOUNCE_SECS:-0.6}"
POLL_TIMEOUT="${POLL_TIMEOUT:-25}"   # seconds for async polls (ICE, sync)

die() { echo "FAIL: $*" >&2; exit 1; }
pass() { echo "PASS: $*"; }
info() { echo "  $*"; }

require_tools() {
  command -v barebrowse >/dev/null 2>&1 || die "barebrowse not found on PATH"
  command -v python3 >/dev/null 2>&1 || die "python3 not found on PATH"
  [[ -f "${REPO_ROOT}/${HTML_FILE}" ]] || die "missing ${REPO_ROOT}/${HTML_FILE}; run: cargo xtask pack-html"
}

peer_dir()  { case "$1" in a) echo "${PEERS_DIR}/a";; b) echo "${PEERS_DIR}/b";; *) die "unknown peer '$1'";; esac; }
peer_port() { case "$1" in a) echo "${PORT_A}";; b) echo "${PORT_B}";; *) die "unknown peer '$1'";; esac; }
peer_url()  { echo "http://127.0.0.1:$(peer_port "$1")/${HTML_FILE}"; }

# Run a barebrowse subcommand for a peer in its own session dir.
bb() {
  local peer="$1"; shift
  local dir; dir="$(peer_dir "${peer}")"
  mkdir -p "${dir}"
  ( cd "${dir}" && barebrowse "$@" )
}

# barebrowse eval prints the JS result to stdout. String results come back
# wrapped in double quotes; strip a single surrounding pair so callers get the
# raw value. (JSON we transport is base64, which never contains a quote.)
_unquote() {
  local s="$1"
  s="${s#\"}"; s="${s%\"}"
  printf '%s' "${s}"
}

bb_eval() { _unquote "$(bb "$1" eval "$2")"; }

bb_open() {
  local peer="$1" url; url="$(peer_url "$peer")"
  info "peer ${peer}: opening ${url}"
  bb "${peer}" open "${url}" --mode=headless --timeout=60000 >/dev/null
  bb "${peer}" wait-idle >/dev/null 2>&1 || sleep 1
  # Wait for the WASM app to actually mount its chrome.
  bb_poll "${peer}" "(() => !!document.getElementById('peerStatus'))()" "true" 30 \
    || die "peer ${peer}: app did not mount (#peerStatus missing)"
}

bb_close() { bb "$1" close >/dev/null 2>&1 || true; }

# Reload a peer (spec-faithful proxy for "close and reopen" — tears down the
# WebRTC session and re-boots the app from its own IndexedDB).
bb_reload() {
  local peer="$1"
  bb "${peer}" reload >/dev/null
  bb "${peer}" wait-idle >/dev/null 2>&1 || sleep 1
  bb_poll "${peer}" "(() => !!document.getElementById('peerStatus'))()" "true" 30 \
    || die "peer ${peer}: app did not remount after reload"
}

close_all_peers() { bb_close a; bb_close b; }

bb_wait_save() { sleep "${DEBOUNCE_SECS}"; }

# Poll an eval expression until its (unquoted) result contains the needle.
# Usage: bb_poll <peer> <js> <needle-substring> [timeout-secs]
bb_poll() {
  local peer="$1" js="$2" needle="$3" timeout="${4:-${POLL_TIMEOUT}}"
  local deadline=$(( SECONDS + timeout )) out
  while (( SECONDS < deadline )); do
    out="$(bb_eval "${peer}" "${js}" 2>/dev/null || true)"
    case "${out}" in *"${needle}"*) return 0;; esac
    sleep 0.4
  done
  echo "    (last value for peer ${peer}: '${out}')" >&2
  return 1
}

# --- DOM / app helpers -------------------------------------------------------

bb_add_task() {
  local peer="$1" text="$2" b64
  b64="$(printf '%s' "${text}" | base64 | tr -d '\n')"
  bb_eval "${peer}" "(() => {
    const t = decodeURIComponent(escape(atob('${b64}')));
    const input = document.getElementById('addText');
    const btn = document.getElementById('addBtn');
    if (!input || !btn) throw new Error('addText/addBtn missing');
    input.value = t; btn.click();
    return 'added';
  })()" >/dev/null
}

bb_peer_status() {
  bb_eval "$1" "(() => (document.getElementById('peerStatus')||{}).textContent || '')()"
}

# base64(JSON.stringify(sorted unique task label texts)) — safe to transport.
bb_task_dump_b64() {
  bb_eval "$1" "(() => {
    const rows = Array.from(document.querySelectorAll('.task'));
    const texts = rows.map(r => {
      const l = r.querySelector('label[contenteditable]');
      return l ? (l.textContent || '').trim() : '';
    }).filter(Boolean);
    const uniq = Array.from(new Set(texts)).sort();
    return btoa(unescape(encodeURIComponent(JSON.stringify(uniq))));
  })()"
}

# Decode a peer's task dump to newline-separated sorted texts.
peer_tasks() { bb_task_dump_b64 "$1" | base64 -d | python3 -c 'import sys,json;print("\n".join(json.load(sys.stdin)))'; }

bb_task_count() {
  bb_eval "$1" "(() => document.querySelectorAll('.task').length)()"
}

# Toggle completion on the first not-yet-done task; returns its text or ''.
bb_toggle_first_open() {
  bb_eval "$1" "(() => {
    const row = Array.from(document.querySelectorAll('.task')).find(r => !r.classList.contains('done'));
    if (!row) return '';
    const cb = row.querySelector('input[type=checkbox]');
    const l = row.querySelector('label[contenteditable]');
    const text = l ? (l.textContent||'').trim() : '';
    if (cb) cb.click();
    return text;
  })()"
}

bb_done_count() {
  bb_eval "$1" "(() => (document.getElementById('doneCount')||{}).textContent || '0')()"
}

# --- Pairing (manual copy-paste SDP dance, automated) ------------------------

# Read a textarea value out as base64 (survives newlines/quotes in transport).
_get_textarea_b64() {
  bb_eval "$1" "(() => btoa(unescape(encodeURIComponent((document.getElementById('$2')||{}).value || ''))))()"
}

_click() { bb_eval "$1" "(() => { const b=document.getElementById('$2'); if(!b) throw new Error('$2 missing'); b.click(); return 'clicked'; })()" >/dev/null; }

# Full offer -> answer -> accept handshake between two peers.
# Usage: pair <offerer> <answerer>   (letters a|b)
pair() {
  local A="$1" B="$2"
  info "pairing ${A} (offer) <-> ${B} (answer)"

  _click "${A}" createOffer
  # Offer is async (createOffer + full ICE gathering). Wait for it to appear.
  bb_poll "${A}" "(() => ((document.getElementById('pair-offer-out')||{}).value||'').length > 40)()" "true" "${POLL_TIMEOUT}" \
    || die "peer ${A}: offer never produced (ICE gathering failed?)"
  local offer_b64; offer_b64="$(_get_textarea_b64 "${A}" pair-offer-out)"
  offer_b64="$(_unquote "${offer_b64}")"

  _put_textarea_b64 "${B}" pair-offer-in "${offer_b64}"
  _click "${B}" acceptOffer
  bb_poll "${B}" "(() => ((document.getElementById('pair-answer-out')||{}).value||'').length > 40)()" "true" "${POLL_TIMEOUT}" \
    || die "peer ${B}: answer never produced"
  local answer_b64; answer_b64="$(_get_textarea_b64 "${B}" pair-answer-out)"
  answer_b64="$(_unquote "${answer_b64}")"

  _put_textarea_b64 "${A}" pair-answer-in "${answer_b64}"
  _click "${A}" acceptAnswer

  # Hard gate: both peers must reach Synced (channel open -> snapshot exchange).
  bb_poll "${A}" "(() => (document.getElementById('peerStatus')||{}).textContent || '')()" "Synced" "${POLL_TIMEOUT}" \
    || die "peer ${A}: did not reach 'Synced' (status: $(bb_peer_status "${A}"))"
  bb_poll "${B}" "(() => (document.getElementById('peerStatus')||{}).textContent || '')()" "Synced" "${POLL_TIMEOUT}" \
    || die "peer ${B}: did not reach 'Synced' (status: $(bb_peer_status "${B}"))"
  pass "paired: both peers Synced"
}

# Put a base64 payload straight into a textarea (no re-encode).
_put_textarea_b64() {
  local peer="$1" id="$2" b64="$3"
  bb_eval "${peer}" "(() => {
    const s = decodeURIComponent(escape(atob('${b64}')));
    const el = document.getElementById('${id}');
    if (!el) throw new Error('${id} missing');
    el.value = s; el.dispatchEvent(new Event('input', { bubbles: true }));
    return 'ok';
  })()" >/dev/null
}

disconnect_peer() { _click "$1" disconnect; }

# --- IndexedDB / recovery / label helpers (single-peer, base64-transported) ---

# Returns "true"/"false" for whether the local record has a (non-empty) field.
_idb_flag() {
  # _idb_flag <peer> <field: current|previous>
  local peer="$1" which="$2" key
  case "${which}" in current) key=current_snapshot;; previous) key=previous_snapshot;; *) die "bad field ${which}";; esac
  bb_eval "${peer}" "(() => new Promise((resolve) => {
    const req = indexedDB.open('master-task-list');
    req.onerror = () => resolve('false');
    req.onsuccess = () => {
      const db = req.result;
      const tx = db.transaction('local_store', 'readonly');
      const get = tx.objectStore('local_store').get('local');
      get.onerror = () => resolve('false');
      get.onsuccess = () => {
        const r = get.result;
        resolve(String(!!(r && r.${key} && r.${key}.byteLength)));
      };
    };
  }))()"
}
bb_has_current()  { _idb_flag "$1" current; }
bb_has_previous() { _idb_flag "$1" previous; }

# device_label stored in IndexedDB (base64-decoded).
bb_stored_label() {
  bb_eval "$1" "(() => new Promise((resolve) => {
    const req = indexedDB.open('master-task-list');
    req.onerror = () => resolve(btoa(''));
    req.onsuccess = () => {
      const db = req.result;
      const get = db.transaction('local_store','readonly').objectStore('local_store').get('local');
      get.onerror = () => resolve(btoa(''));
      get.onsuccess = () => { const r = get.result; resolve(btoa(unescape(encodeURIComponent((r && r.device_label) || '')))); };
    };
  }))()" | base64 -d
}

_idb_corrupt() {
  # _idb_corrupt <peer> <both:0|1>
  local peer="$1" both="$2"
  bb_eval "${peer}" "(() => new Promise((resolve, reject) => {
    const req = indexedDB.open('master-task-list');
    req.onerror = () => reject('idb open failed');
    req.onsuccess = () => {
      const db = req.result;
      const store = db.transaction('local_store','readwrite').objectStore('local_store');
      const get = store.get('local');
      get.onerror = () => reject('idb get failed');
      get.onsuccess = () => {
        const r = get.result; if (!r) { reject('no local record'); return; }
        const bad = new Uint8Array([0xDE,0xAD,0xBE,0xEF]);
        r.current_snapshot = bad;
        if (${both}) r.previous_snapshot = bad;
        const put = store.put(r, 'local');
        put.onerror = () => reject('idb put failed');
        put.onsuccess = () => resolve('corrupted');
      };
    };
  }))()" >/dev/null
}
bb_corrupt_current() { _idb_corrupt "$1" 0; }
bb_corrupt_both()    { _idb_corrupt "$1" 1; }

# Visible text of #recoveryNotice ('' when hidden), base64-decoded.
bb_recovery_notice() {
  bb_eval "$1" "(() => {
    const el = document.getElementById('recoveryNotice');
    if (!el || el.classList.contains('hidden')) return btoa('');
    return btoa(unescape(encodeURIComponent((el.textContent||'').trim())));
  })()" | base64 -d
}

bb_peer_label_wrap_class() {
  bb_eval "$1" "(() => { const el = document.getElementById('peerLabelWrap'); return el ? el.className : 'missing'; })()"
}

bb_device_label_value() {
  bb_eval "$1" "(() => btoa(unescape(encodeURIComponent((document.getElementById('deviceLabel')||{}).value || ''))))()" | base64 -d
}

bb_set_device_label() {
  local peer="$1" label="$2" b64
  b64="$(printf '%s' "${label}" | base64 | tr -d '\n')"
  bb_eval "${peer}" "(() => {
    const el = document.getElementById('deviceLabel');
    if (!el) throw new Error('deviceLabel missing');
    el.value = decodeURIComponent(escape(atob('${b64}')));
    el.dispatchEvent(new Event('change', { bubbles: true }));
    return 'ok';
  })()" >/dev/null
}

# Force the peer-label wrapper visible (used by Scenario D single-device subset,
# where real WebRTC pairing isn't part of the label-persistence check).
bb_force_label_visible() {
  bb_eval "$1" "(() => { const w = document.getElementById('peerLabelWrap'); if (w) w.className = 'peer-label'; return 'ok'; })()" >/dev/null
}
