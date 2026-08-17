#!/usr/bin/env bash
# Start/stop two loopback static servers so the packed HTML is reachable at two
# distinct origins (=> two isolated IndexedDB partitions => two peers).
#
#   e2e/serve.sh start   # launch servers on PORT_A/PORT_B (default 8801/8802)
#   e2e/serve.sh stop    # kill them
#   e2e/serve.sh status  # report
#
# PIDs are recorded under e2e/.peers/ so start/stop survive across processes.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
PEERS_DIR="${SCRIPT_DIR}/.peers"
PORT_A="${PORT_A:-8801}"
PORT_B="${PORT_B:-8802}"

mkdir -p "${PEERS_DIR}"

_pidfile() { echo "${PEERS_DIR}/serve-$1.pid"; }

_start_one() {
  local port="$1" pidfile; pidfile="$(_pidfile "${port}")"
  if [[ -f "${pidfile}" ]] && kill -0 "$(cat "${pidfile}")" 2>/dev/null; then
    echo "  server on :${port} already running (pid $(cat "${pidfile}"))"
    return 0
  fi
  python3 -m http.server "${port}" --bind 127.0.0.1 --directory "${REPO_ROOT}" \
    >"${PEERS_DIR}/serve-${port}.log" 2>&1 &
  echo "$!" >"${pidfile}"
  echo "  started static server on http://127.0.0.1:${port} (pid $!)"
}

_wait_ready() {
  local port="$1" deadline=$(( SECONDS + 15 ))
  while (( SECONDS < deadline )); do
    if curl -sf "http://127.0.0.1:${port}/master-task-list.html" -o /dev/null 2>/dev/null; then
      return 0
    fi
    sleep 0.3
  done
  echo "FAIL: server on :${port} did not become ready" >&2
  return 1
}

_stop_one() {
  local port="$1" pidfile; pidfile="$(_pidfile "${port}")"
  if [[ -f "${pidfile}" ]]; then
    local pid; pid="$(cat "${pidfile}")"
    if kill -0 "${pid}" 2>/dev/null; then kill "${pid}" 2>/dev/null || true; fi
    rm -f "${pidfile}"
    echo "  stopped server on :${port}"
  fi
}

case "${1:-start}" in
  start)
    [[ -f "${REPO_ROOT}/master-task-list.html" ]] || { echo "FAIL: master-task-list.html missing; run cargo xtask pack-html" >&2; exit 1; }
    _start_one "${PORT_A}"; _start_one "${PORT_B}"
    _wait_ready "${PORT_A}"; _wait_ready "${PORT_B}"
    echo "  serving ${REPO_ROOT}/master-task-list.html on :${PORT_A} and :${PORT_B}"
    ;;
  stop)
    _stop_one "${PORT_A}"; _stop_one "${PORT_B}"
    ;;
  status)
    for p in "${PORT_A}" "${PORT_B}"; do
      pf="$(_pidfile "${p}")"
      if [[ -f "${pf}" ]] && kill -0 "$(cat "${pf}")" 2>/dev/null; then
        echo "  :${p} running (pid $(cat "${pf}"))"
      else
        echo "  :${p} not running"
      fi
    done
    ;;
  *) echo "usage: $0 {start|stop|status}" >&2; exit 2;;
esac
