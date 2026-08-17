#!/usr/bin/env node
/**
 * Scenario G — direct file:// durability (Chromium + Firefox, no debounce wait).
 *
 * Opens packed master-task-list.html via file://, mutates, reloads immediately,
 * and asserts UI + persisted snapshot bytes across cycles.
 */
import { chromium, firefox } from 'playwright';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(__dirname, '..');
const HTML_SRC = path.join(REPO_ROOT, 'master-task-list.html');
const CYCLES = Number(process.env.CYCLES || '3');
const ENGINES = (process.env.FILE_ENGINES || 'chromium,firefox').split(',').map((s) => s.trim());

function die(msg) {
  console.error(`FAIL: ${msg}`);
  process.exit(1);
}

function pass(msg) {
  console.log(`PASS: ${msg}`);
}

function info(msg) {
  console.log(`  ${msg}`);
}

async function waitApp(page) {
  await page.waitForSelector('#peerStatus', { timeout: 30_000 });
  await page.waitForFunction(
    () => document.getElementById('storageStatus') && !document.getElementById('storageStatus').classList.contains('hidden'),
    { timeout: 30_000 },
  );
}

async function addTask(page, text) {
  await page.fill('#addText', text);
  await page.click('#addBtn');
  await page.waitForFunction(
    (t) => Array.from(document.querySelectorAll('.task label[contenteditable]')).some((el) => (el.textContent || '').trim() === t),
    text,
    { timeout: 10_000 },
  );
}

async function addTopic(page, name) {
  await page.locator('details:has(#newTopicName) summary').click();
  await page.fill('#newTopicName', name);
  await page.click('#createTopic');
  await page.waitForFunction(
    (n) => Array.from(document.querySelectorAll('#topicFilter option')).some((o) => o.textContent === n),
    name,
    { timeout: 10_000 },
  );
}

async function taskTexts(page) {
  return page.evaluate(() =>
    Array.from(document.querySelectorAll('.task label[contenteditable]'))
      .map((el) => (el.textContent || '').trim())
      .filter(Boolean)
      .sort(),
  );
}

async function storageStatusText(page) {
  return page.evaluate(() => {
    const el = document.getElementById('storageStatus');
    if (!el || el.classList.contains('hidden')) return '';
    return (el.textContent || '').trim();
  });
}

async function persistedSnapshotBytes(page) {
  return page.evaluate(async () => {
    const pathname = window.location.pathname;
    const hashKey = (() => {
      let hash = 0xcbf29ce484222325n;
      for (const byte of new TextEncoder().encode(pathname)) {
        hash ^= BigInt(byte);
        hash = (hash * 0x100000001b3n) & 0xffffffffffffffffn;
      }
      return `master-task-list:v1:${hash.toString(16).padStart(16, '0')}`;
    })();

    const ls = localStorage.getItem(hashKey);
    if (ls) {
      try {
        const payload = JSON.parse(ls);
        const cur = payload.current_snapshot ? atob(payload.current_snapshot).length : 0;
        const prev = payload.previous_snapshot ? atob(payload.previous_snapshot).length : 0;
        return { backend: 'localStorage', current: cur, previous: prev };
      } catch {
        return { backend: 'localStorage', current: 0, previous: 0 };
      }
    }

    return new Promise((resolve) => {
      const req = indexedDB.open('master-task-list');
      req.onerror = () => resolve({ backend: 'indexedDB', current: 0, previous: 0 });
      req.onsuccess = () => {
        const db = req.result;
        const get = db.transaction('local_store', 'readonly').objectStore('local_store').get('local');
        get.onerror = () => resolve({ backend: 'indexedDB', current: 0, previous: 0 });
        get.onsuccess = () => {
          const r = get.result;
          const cur = r?.current_snapshot?.byteLength || 0;
          const prev = r?.previous_snapshot?.byteLength || 0;
          resolve({ backend: 'indexedDB', current: cur, previous: prev });
        };
      };
    });
  });
}

async function runDurabilityCycle(page, cycle) {
  const t1 = `G${cycle}-Task-A`;
  const t2 = `G${cycle}-Task-B`;
  const topic = `G${cycle}-Topic`;
  await addTask(page, t1);
  await addTask(page, t2);
  await addTopic(page, topic);

  const status = await storageStatusText(page);
  if (status.includes('not saved') || status.includes('not durable')) {
    die(`cycle ${cycle}: storage status shows failure: ${status}`);
  }

  const snap = await persistedSnapshotBytes(page);
  if (snap.current <= 0) {
    die(`cycle ${cycle}: persisted current snapshot empty (${JSON.stringify(snap)})`);
  }

  // Immediate reload — no debounce wait.
  await page.reload({ waitUntil: 'domcontentloaded' });
  await waitApp(page);

  const notice = await page.evaluate(() => {
    const el = document.getElementById('recoveryNotice');
    if (!el || el.classList.contains('hidden')) return '';
    return (el.textContent || '').trim();
  });
  if (notice) die(`cycle ${cycle}: unexpected recovery notice: ${notice}`);

  const tasks = await taskTexts(page);
  for (const t of [t1, t2]) {
    if (!tasks.includes(t)) die(`cycle ${cycle}: task '${t}' missing after reload`);
  }

  const topics = await page.evaluate(() =>
    Array.from(document.querySelectorAll('#topicFilter option')).map((o) => o.textContent),
  );
  if (!topics.includes(topic)) die(`cycle ${cycle}: topic '${topic}' missing after reload`);

  const snapAfter = await persistedSnapshotBytes(page);
  if (snapAfter.current <= 0) {
    die(`cycle ${cycle}: snapshot empty after reload (${JSON.stringify(snapAfter)})`);
  }

  pass(`cycle ${cycle}: tasks/topic survived immediate reload (${snapAfter.backend})`);
}

async function runEngine(engineName, htmlPath, userDataDir) {
  info(`engine ${engineName}: ${htmlPath}`);
  const url = `file://${htmlPath}`;
  const launcher = engineName === 'firefox' ? firefox : chromium;
  const context = await launcher.launchPersistentContext(userDataDir, {
    headless: true,
    acceptDownloads: false,
  });
  try {
    const page = await context.newPage();
    await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 60_000 });
    await waitApp(page);
    for (let cycle = 1; cycle <= CYCLES; cycle += 1) {
      await runDurabilityCycle(page, cycle);
    }
  } finally {
    await context.close();
  }
}

async function runIsolationTest(engineName, htmlA, htmlB) {
  info(`isolation ${engineName}: two file paths must not share storage`);
  const launcher = engineName === 'firefox' ? firefox : chromium;
  const dirA = fs.mkdtempSync(path.join(os.tmpdir(), 'mtl-file-a-'));
  const dirB = fs.mkdtempSync(path.join(os.tmpdir(), 'mtl-file-b-'));
  const ctxA = await launcher.launchPersistentContext(dirA, { headless: true });
  const ctxB = await launcher.launchPersistentContext(dirB, { headless: true });
  try {
    const pageA = await ctxA.newPage();
    const pageB = await ctxB.newPage();
    await pageA.goto(`file://${htmlA}`, { waitUntil: 'domcontentloaded' });
    await pageB.goto(`file://${htmlB}`, { waitUntil: 'domcontentloaded' });
    await waitApp(pageA);
    await waitApp(pageB);
    await addTask(pageA, 'Only-On-A');
    await pageA.reload({ waitUntil: 'domcontentloaded' });
    await waitApp(pageA);
    const tasksA = await taskTexts(pageA);
    if (!tasksA.includes('Only-On-A')) die('isolation: task missing on copy A after reload');
    const tasksB = await taskTexts(pageB);
    if (tasksB.includes('Only-On-A')) die('isolation: copy B incorrectly saw copy A task');
    pass(`isolation ${engineName}: separate file paths keep separate stores`);
  } finally {
    await ctxA.close();
    await ctxB.close();
  }
}

async function runFallbackTest(engineName, htmlPath) {
  info(`fallback ${engineName}: IndexedDB blocked → localStorage backend`);
  const launcher = engineName === 'firefox' ? firefox : chromium;
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'mtl-fallback-'));
  const context = await launcher.launchPersistentContext(dir, {
    headless: true,
  });
  try {
    const page = await context.newPage();
    await page.addInitScript(() => {
      Object.defineProperty(window, 'indexedDB', {
        configurable: true,
        get() {
          throw new DOMException('blocked', 'AbortError');
        },
      });
    });
    await page.goto(`file://${htmlPath}`, { waitUntil: 'domcontentloaded' });
    await waitApp(page);
    await addTask(page, 'Fallback-Task');
    const snap = await persistedSnapshotBytes(page);
    if (snap.backend !== 'localStorage' || snap.current <= 0) {
      die(`fallback: expected localStorage snapshot, got ${JSON.stringify(snap)}`);
    }
    await page.reload({ waitUntil: 'domcontentloaded' });
    await waitApp(page);
    const tasks = await taskTexts(page);
    if (!tasks.includes('Fallback-Task')) die('fallback: task lost after reload');
    pass(`fallback ${engineName}: localStorage path durable under blocked IndexedDB`);
  } finally {
    await context.close();
  }
}

async function main() {
  if (!fs.existsSync(HTML_SRC)) {
    die(`missing ${HTML_SRC}; run: cargo xtask pack-html`);
  }

  const workDir = fs.mkdtempSync(path.join(os.tmpdir(), 'mtl-file-e2e-'));
  const htmlMain = path.join(workDir, 'main.html');
  const htmlCopyA = path.join(workDir, 'copy-a.html');
  const htmlCopyB = path.join(workDir, 'copy-b.html');
  fs.copyFileSync(HTML_SRC, htmlMain);
  fs.copyFileSync(HTML_SRC, htmlCopyA);
  fs.copyFileSync(HTML_SRC, htmlCopyB);

  for (const engine of ENGINES) {
    if (engine !== 'chromium' && engine !== 'firefox') {
      die(`unknown engine '${engine}'`);
    }
    const profile = fs.mkdtempSync(path.join(os.tmpdir(), `mtl-${engine}-`));
    await runEngine(engine, htmlMain, profile);
    pass(`${engine}: ${CYCLES} immediate-reload durability cycles`);
    await runFallbackTest(engine, htmlMain);
    await runIsolationTest(engine, htmlCopyA, htmlCopyB);
  }

  console.log('=== Scenario G complete ===');
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
