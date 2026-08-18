import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(SCRIPT_DIR, '..', '..');
const GP99_DIR = path.join(REPO_ROOT, 'infra', 'scripts', 'target_data', 'gp99');
const BATCH_REGEX = /^meili_batch_(\d+)\.json$/;

const SSH_HOST = getEnv(
  ['TARGET_MEILI_HOST', 'MEILI_HOST'],
  'root@204.168.219.219',
);
const SSH_KEY_PATH = getEnv(
  ['TARGET_MEILI_SSH_KEY', 'MEILI_SSH_KEY'],
  path.join(os.homedir(), '.ssh', 'hackthecart_deploy'),
);
const MEILI_URL = getEnv(
  ['TARGET_MEILI_URL', 'MEILI_URL'],
  'http://127.0.0.1:7700',
).replace(/\/+$/, '');
const MEILI_API_KEY = getEnv(
  ['TARGET_MEILI_KEY', 'MEILI_KEY'],
  'c299deec78c7b31d3d0db75b5aa25c5c',
);
const MEILI_INDEX = getEnv(['TARGET_MEILI_INDEX', 'MEILI_INDEX'], 'products');
const STATE_FILE = path.resolve(
  getEnv(
    ['TARGET_MEILI_STATE_FILE', 'MEILI_STATE_FILE'],
    path.join(GP99_DIR, 'upload_target_gp99_meili.state.json'),
  ),
);
const POLL_MS = getEnvInt(['TARGET_MEILI_POLL_MS', 'MEILI_POLL_MS'], 4000);
const MAX_REMOTE_FAILURES = getEnvInt(
  ['TARGET_MEILI_MAX_REMOTE_FAILURES', 'MEILI_MAX_REMOTE_FAILURES'],
  8,
);

const TERMINAL_STATUSES = new Set(['succeeded', 'failed', 'canceled']);

await main();

async function main() {
  const startedAt = Date.now();
  const batchFiles = getBatchFiles(GP99_DIR);
  if (batchFiles.length === 0) {
    console.error(`No meili batches found in ${GP99_DIR}`);
    process.exit(1);
  }

  const state = loadState(STATE_FILE);
  const pendingByUid = new Map();
  const runStats = {
    totalBatches: batchFiles.length,
    skippedCompleted: 0,
    resumedPending: 0,
    uploadedNow: 0,
    reuploadedChanged: 0,
    reuploadedFailed: 0,
  };

  console.log('=== Upload Target GP99 batches to remote Meilisearch ===');
  console.log(`Batch dir:      ${GP99_DIR}`);
  console.log(`State file:     ${STATE_FILE}`);
  console.log(`SSH host:       ${SSH_HOST}`);
  console.log(`Meili URL:      ${MEILI_URL}`);
  console.log(`Meili index:    ${MEILI_INDEX}`);
  console.log(`Batches found:  ${batchFiles.length}`);
  console.log('');

  for (const file of batchFiles) {
    const previous = state.batches[file.absolutePath];
    const changed = hasChanged(previous, file);

    if (
      previous &&
      !changed &&
      previous.status === 'succeeded' &&
      Number.isFinite(previous.taskUid)
    ) {
      runStats.skippedCompleted += 1;
      continue;
    }

    if (
      previous &&
      !changed &&
      Number.isFinite(previous.taskUid) &&
      !TERMINAL_STATUSES.has(previous.status)
    ) {
      pushPendingUid(pendingByUid, previous.taskUid, file.absolutePath);
      runStats.resumedPending += 1;
      continue;
    }

    const priorStatus = previous?.status;
    const remoteBatchPath = `/tmp/gp99_${safeToken(
      MEILI_INDEX,
    )}_meili_batch_${file.batchNumber}.json`;

    console.log(
      `Upload batch ${file.batchNumber} (${formatBytes(file.sizeBytes)}): ${file.fileName}`,
    );
    scpToRemote(file.absolutePath, remoteBatchPath);
    const task = postDocuments(remoteBatchPath);
    const taskUid = getTaskUid(task);
    if (!Number.isFinite(taskUid)) {
      throw new Error(
        `Missing task UID after upload for ${file.fileName}: ${JSON.stringify(task)}`,
      );
    }

    state.batches[file.absolutePath] = {
      fileName: file.fileName,
      batchNumber: file.batchNumber,
      sizeBytes: file.sizeBytes,
      mtimeMs: file.mtimeMs,
      taskUid,
      remoteBatchPath,
      status: task.status || 'enqueued',
      submittedAt: nowIso(),
      finishedAt: null,
      receivedDocuments: 0,
      indexedDocuments: 0,
      error: null,
    };
    saveState(STATE_FILE, state);
    pushPendingUid(pendingByUid, taskUid, file.absolutePath);
    runStats.uploadedNow += 1;

    if (changed && priorStatus === 'succeeded') {
      runStats.reuploadedChanged += 1;
    } else if (priorStatus === 'failed' || priorStatus === 'canceled') {
      runStats.reuploadedFailed += 1;
    }

    console.log(`  -> taskUid ${taskUid} (${task.status || 'enqueued'})`);
  }

  if (pendingByUid.size > 0) {
    console.log('');
    console.log(`Polling ${pendingByUid.size} task(s) for completion...`);
    await pollTasks(state, pendingByUid);
  } else {
    console.log('');
    console.log('No pending tasks. All batches already completed.');
  }

  const final = summarize(batchFiles, state);
  const indexStats = getIndexStats();
  const elapsedSec = ((Date.now() - startedAt) / 1000).toFixed(1);

  console.log('');
  console.log('=== Final stats ===');
  console.log(`Elapsed:                 ${elapsedSec}s`);
  console.log(`Batches total:           ${runStats.totalBatches}`);
  console.log(`Uploaded this run:       ${runStats.uploadedNow}`);
  console.log(`Resumed pending:         ${runStats.resumedPending}`);
  console.log(`Skipped completed:       ${runStats.skippedCompleted}`);
  console.log(`Reuploaded (changed):    ${runStats.reuploadedChanged}`);
  console.log(`Reuploaded (prev fail):  ${runStats.reuploadedFailed}`);
  console.log(`Succeeded tasks:         ${final.succeeded}`);
  console.log(`Failed tasks:            ${final.failed}`);
  console.log(`Canceled tasks:          ${final.canceled}`);
  console.log(`Docs received (sum):     ${final.receivedDocuments}`);
  console.log(`Docs indexed (sum):      ${final.indexedDocuments}`);
  if (indexStats) {
    if (typeof indexStats.numberOfDocuments === 'number') {
      console.log(`Index documents:         ${indexStats.numberOfDocuments}`);
    }
    if (typeof indexStats.isIndexing === 'boolean') {
      console.log(`Indexing in progress:    ${indexStats.isIndexing}`);
    }
    if (indexStats.fieldDistribution) {
      console.log(
        `Indexed fields:          ${Object.keys(indexStats.fieldDistribution).length}`,
      );
    }
  }

  if (final.failed > 0 || final.canceled > 0) {
    process.exitCode = 2;
  }
}

function pollTasks(state, pendingByUid) {
  return new Promise((resolve, reject) => {
    let consecutiveRemoteFailures = 0;
    const lastStatusByUid = new Map();

    const tick = async () => {
      try {
        for (const [taskUid, filePaths] of pendingByUid.entries()) {
          const task = getTask(taskUid);
          consecutiveRemoteFailures = 0;
          const status = task.status || 'unknown';

          if (lastStatusByUid.get(taskUid) !== status) {
            console.log(`  task ${taskUid} -> ${status}`);
            lastStatusByUid.set(taskUid, status);
          }

          for (const filePath of filePaths) {
            const rec = state.batches[filePath];
            if (!rec) {
              continue;
            }
            rec.status = status;
            rec.finishedAt = TERMINAL_STATUSES.has(status) ? nowIso() : null;
            rec.receivedDocuments =
              task.details?.receivedDocuments ?? rec.receivedDocuments ?? 0;
            rec.indexedDocuments =
              task.details?.indexedDocuments ?? rec.indexedDocuments ?? 0;
            rec.error = task.error || null;
          }
          saveState(STATE_FILE, state);

          if (TERMINAL_STATUSES.has(status)) {
            pendingByUid.delete(taskUid);
          }
        }

        if (pendingByUid.size === 0) {
          resolve();
          return;
        }

        setTimeout(() => {
          tick().catch(reject);
        }, POLL_MS);
      } catch (err) {
        consecutiveRemoteFailures += 1;
        console.error(
          `  polling error (${consecutiveRemoteFailures}/${MAX_REMOTE_FAILURES}): ${err.message}`,
        );
        if (consecutiveRemoteFailures >= MAX_REMOTE_FAILURES) {
          reject(
            new Error(
              `Aborting after ${MAX_REMOTE_FAILURES} consecutive polling failures.`,
            ),
          );
          return;
        }
        setTimeout(() => {
          tick().catch(reject);
        }, POLL_MS);
      }
    };

    tick().catch(reject);
  });
}

function getTask(taskUid) {
  const url = `${MEILI_URL}/tasks/${taskUid}`;
  const output = remoteCurl('GET', url);
  return parseJson(output, `task ${taskUid}`);
}

function getIndexStats() {
  try {
    const url = `${MEILI_URL}/indexes/${encodeURIComponent(MEILI_INDEX)}/stats`;
    const output = remoteCurl('GET', url);
    return parseJson(output, 'index stats');
  } catch (err) {
    console.error(`Index stats unavailable: ${err.message}`);
    return null;
  }
}

function postDocuments(remoteBatchPath) {
  const url = `${MEILI_URL}/indexes/${encodeURIComponent(MEILI_INDEX)}/documents`;
  const output = remoteCurl('POST', url, [
    '-H',
    'Content-Type: application/json',
    '--data-binary',
    `@${remoteBatchPath}`,
  ]);
  return parseJson(output, 'upload response');
}

function remoteCurl(method, url, args = []) {
  const curlArgs = ['curl', '-sS', '-f', '-X', method, url];
  if (MEILI_API_KEY) {
    curlArgs.push('-H', `Authorization: Bearer ${MEILI_API_KEY}`);
  }
  curlArgs.push(...args);
  const remoteCommand = curlArgs.map(quoteForShell).join(' ');
  return runCommand('ssh', [...sshBaseArgs(), SSH_HOST, remoteCommand], {
    label: `ssh ${method} ${url}`,
  });
}

function scpToRemote(localPath, remotePath) {
  runCommand('scp', [...scpBaseArgs(), localPath, `${SSH_HOST}:${remotePath}`], {
    label: `scp ${path.basename(localPath)}`,
  });
}

function runCommand(cmd, args, options = {}) {
  const result = spawnSync(cmd, args, {
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  });

  if (result.error) {
    throw new Error(`${options.label || cmd} failed: ${result.error.message}`);
  }

  if (result.status !== 0) {
    const stderr = (result.stderr || '').trim();
    const stdout = (result.stdout || '').trim();
    const details = stderr || stdout || `exit code ${result.status}`;
    throw new Error(`${options.label || cmd} failed: ${details}`);
  }

  return (result.stdout || '').trim();
}

function getBatchFiles(dir) {
  const files = fs
    .readdirSync(dir, { withFileTypes: true })
    .filter((entry) => entry.isFile() && BATCH_REGEX.test(entry.name))
    .map((entry) => {
      const match = entry.name.match(BATCH_REGEX);
      const absolutePath = path.resolve(dir, entry.name);
      const stats = fs.statSync(absolutePath);
      return {
        fileName: entry.name,
        absolutePath,
        batchNumber: Number(match[1]),
        sizeBytes: stats.size,
        mtimeMs: Math.trunc(stats.mtimeMs),
      };
    })
    .sort((a, b) => a.batchNumber - b.batchNumber);

  return files;
}

function loadState(filePath) {
  if (!fs.existsSync(filePath)) {
    return { version: 1, updatedAt: nowIso(), batches: {} };
  }

  try {
    const parsed = JSON.parse(fs.readFileSync(filePath, 'utf8'));
    if (!parsed || typeof parsed !== 'object' || !parsed.batches) {
      return { version: 1, updatedAt: nowIso(), batches: {} };
    }
    if (typeof parsed.batches !== 'object') {
      parsed.batches = {};
    }
    return parsed;
  } catch (err) {
    throw new Error(`Could not parse state file ${filePath}: ${err.message}`);
  }
}

function saveState(filePath, state) {
  state.updatedAt = nowIso();
  fs.writeFileSync(filePath, JSON.stringify(state, null, 2));
}

function summarize(batchFiles, state) {
  let succeeded = 0;
  let failed = 0;
  let canceled = 0;
  let receivedDocuments = 0;
  let indexedDocuments = 0;

  for (const file of batchFiles) {
    const rec = state.batches[file.absolutePath];
    if (!rec) {
      continue;
    }
    if (rec.status === 'succeeded') {
      succeeded += 1;
    } else if (rec.status === 'failed') {
      failed += 1;
    } else if (rec.status === 'canceled') {
      canceled += 1;
    }
    receivedDocuments += Number(rec.receivedDocuments || 0);
    indexedDocuments += Number(rec.indexedDocuments || 0);
  }

  return { succeeded, failed, canceled, receivedDocuments, indexedDocuments };
}

function hasChanged(previous, file) {
  if (!previous) {
    return true;
  }
  return previous.sizeBytes !== file.sizeBytes || previous.mtimeMs !== file.mtimeMs;
}

function pushPendingUid(map, taskUid, filePath) {
  if (!map.has(taskUid)) {
    map.set(taskUid, []);
  }
  map.get(taskUid).push(filePath);
}

function getTaskUid(task) {
  const raw = task.taskUid ?? task.uid;
  if (raw === null || raw === undefined) {
    return NaN;
  }
  const num = Number(raw);
  return Number.isFinite(num) ? num : NaN;
}

function parseJson(text, context) {
  try {
    return JSON.parse(text);
  } catch (err) {
    throw new Error(`Unable to parse ${context}: ${err.message}. Raw: ${text}`);
  }
}

function sshBaseArgs() {
  const args = ['-o', 'StrictHostKeyChecking=no', '-o', 'BatchMode=yes'];
  if (SSH_KEY_PATH) {
    args.unshift(SSH_KEY_PATH);
    args.unshift('-i');
  }
  return args;
}

function scpBaseArgs() {
  const args = ['-o', 'StrictHostKeyChecking=no', '-o', 'BatchMode=yes'];
  if (SSH_KEY_PATH) {
    args.unshift(SSH_KEY_PATH);
    args.unshift('-i');
  }
  return args;
}

function quoteForShell(value) {
  const str = String(value);
  return `'${str.replace(/'/g, `'\"'\"'`)}'`;
}

function getEnv(names, fallback = '') {
  for (const name of names) {
    const value = process.env[name];
    if (typeof value === 'string' && value.trim() !== '') {
      return value.trim();
    }
  }
  return fallback;
}

function getEnvInt(names, fallback) {
  const raw = getEnv(names, '');
  if (!raw) {
    return fallback;
  }
  const parsed = Number(raw);
  if (!Number.isFinite(parsed) || parsed <= 0) {
    return fallback;
  }
  return Math.trunc(parsed);
}

function formatBytes(bytes) {
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  let value = bytes;
  let unitIdx = 0;
  while (value >= 1024 && unitIdx < units.length - 1) {
    value /= 1024;
    unitIdx += 1;
  }
  return `${value.toFixed(unitIdx === 0 ? 0 : 1)} ${units[unitIdx]}`;
}

function safeToken(input) {
  return String(input)
    .toLowerCase()
    .replace(/[^a-z0-9._-]+/g, '_')
    .replace(/^_+|_+$/g, '');
}

function nowIso() {
  return new Date().toISOString();
}
