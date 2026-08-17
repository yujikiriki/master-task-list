# Chrome DevTools MCP playbook — two-peer CRDT sync (Scenario C)

Agent-driven counterpart to `scenario-c-sync.sh`. Where the bash script drives
**two separate browser processes** via `barebrowse`, this playbook drives **one
browser with two pages** via the **chrome-devtools MCP server** — the two pages
sit on two loopback origins (`:8801`, `:8802`), so their IndexedDB is isolated
and WebRTC runs intra-process (the most reliable headless path).

The `chrome-devtools` server is registered in the repo `.mcp.json`
(`--headless --isolated --experimentalPageIdRouting`). Restart Claude Code /
your MCP client after adding it so the tools load.

## Prerequisites

```bash
cargo xtask pack-html                 # -> master-task-list.html
bash e2e/serve.sh start               # serves it on http://127.0.0.1:8801 and :8802
```

Peer A = `http://127.0.0.1:8801/master-task-list.html`
Peer B = `http://127.0.0.1:8802/master-task-list.html`

DOM ids: `#addText` `#addBtn` `#peerStatus` `#createOffer` `#pair-offer-out`
`#pair-offer-in` `#acceptOffer` `#pair-answer-out` `#pair-answer-in`
`#acceptAnswer` `#disconnect` `.task label[contenteditable]`.

`#peerStatus` text is `Peer: <state>` where state ∈
`Disconnected → Pairing → Connecting → Connected → Syncing → Synced`.

## Tools used

`new_page`, `list_pages`/`select_page` (route by pageId — that's what
`--experimentalPageIdRouting` is for), `evaluate_script`, `take_snapshot`,
`navigate_page` (reload), `list_console_messages`.

## Shared snippets (evaluate_script)

Add a task:
```javascript
() => { const i=document.getElementById('addText'), b=document.getElementById('addBtn');
        i.value='__TEXT__'; b.click(); return 'added'; }
```
Peer status:
```javascript
() => (document.getElementById('peerStatus')||{}).textContent || ''
```
All task texts:
```javascript
() => Array.from(document.querySelectorAll('.task label[contenteditable]'))
        .map(l => (l.textContent||'').trim()).filter(Boolean).sort()
```
Read a textarea / set a textarea (offer/answer transport):
```javascript
() => (document.getElementById('pair-offer-out')||{}).value || ''            // read
(v) => { const t=document.getElementById('pair-offer-in'); t.value=v;         // set
         t.dispatchEvent(new Event('input',{bubbles:true})); return 'ok'; }
```

## Steps

1. `new_page` A → `:8801`; `new_page` B → `:8802`. `take_snapshot` each — confirm
   the task list rendered and `#peerStatus` reads `Peer: Disconnected` on both.
2. **Pair.** On A: `evaluate_script` click `#createOffer`. Poll A's
   `#pair-offer-out` value until length > 40 (ICE gathering done). Read it.
   On B: set `#pair-offer-in` to that value, click `#acceptOffer`. Poll B's
   `#pair-answer-out` until non-empty; read it. On A: set `#pair-answer-in`,
   click `#acceptAnswer`. Poll **both** `#peerStatus` until `Synced`. *(Hard gate.)*
3. **Live sync.** On A add `C-live-from-A`; poll B's task list until it appears.
   On B toggle a task's checkbox (`row.querySelector('input[type=checkbox]').click()`);
   poll A until that row has class `task done`.
4. **Go offline (spec close/reopen).** `navigate_page type=reload` on A, then B.
   Confirm each reads `Peer: Disconnected` and still lists the live-synced task
   (durability across reopen).
5. **Diverge.** On A add `C-offline-A`; on B add `C-offline-B`; wait ~600 ms.
   Confirm each has only its own new task, not the other's.
6. **Reconnect.** Repeat the pairing dance (step 2) — a fresh offer/answer.
7. **Converge.** Poll until A's and B's task lists are identical **and** both
   contain `C-offline-A` and `C-offline-B`. That's the CRDT convergence proof.

## Completion report

- Peer status timeline for both pages (expect it to end `Synced`/`Synced`).
- Pass/fail for: pairing, live A→B, live B→A, durability across reopen,
  offline divergence, reconnect convergence (identical task sets).
- Any `list_console_messages` errors.
- Manual leftovers: FR-008 "other device shows its own nickname" (needs two
  real devices).

## Failure triage

| Symptom | Check |
|---|---|
| `#peerStatus` stuck at `Connecting` | ICE never connected — confirm both pages are loopback origins; check `list_console_messages`. |
| Offerer stuck at `Connected`, answerer at `Syncing` | The offerer's `on_channel_open` didn't run — this is the zero-latency `accept_answer` ownership race fixed in `crates/app/src/lib.rs` (`accept_answer` must not `take()` the peer across the await). Rebuild with `cargo xtask pack-html`. |
| Empty IndexedDB | Confirm the page origin is `http://127.0.0.1:*`, not `file://`. |
| Tasks missing after reload | Increase the post-edit wait to ~1000 ms (save debounce is 300 ms). |
