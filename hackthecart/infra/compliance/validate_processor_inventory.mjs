#!/usr/bin/env node

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const EXPECTED_REQUIRED_PROCESSOR_IDS = new Set([
  "stripe",
  "cloudflare",
  "resend",
  "postgres-host",
  "backblaze-b2",
  "plausible",
]);

const ALLOWED_DPA_STATUSES = new Set([
  "signed",
  "pending_signature",
  "in_progress",
  "not_required",
  "not_applicable",
]);

const NON_ACTIONABLE_REQUIRED_STATUSES = new Set(["not_required", "not_applicable"]);
const PROCESSOR_ID_RE = /^[a-z0-9][a-z0-9-]{1,62}$/;

function isNonEmptyString(value) {
  return typeof value === "string" && value.trim() !== "";
}

function ensureIsoDate(value, fieldPath, errors) {
  if (!isNonEmptyString(value)) {
    errors.push(`${fieldPath} must be a non-empty YYYY-MM-DD string`);
    return;
  }
  if (!/^\d{4}-\d{2}-\d{2}$/.test(value)) {
    errors.push(`${fieldPath} must match YYYY-MM-DD, got: ${JSON.stringify(value)}`);
    return;
  }
  const parsed = new Date(`${value}T00:00:00Z`);
  if (Number.isNaN(parsed.getTime()) || parsed.toISOString().slice(0, 10) !== value) {
    errors.push(`${fieldPath} must be a valid ISO date, got: ${JSON.stringify(value)}`);
  }
}

function checkRequiredKeys(obj, keys, fieldPath, errors) {
  const missing = keys.filter((key) => !(key in obj));
  if (missing.length > 0) {
    errors.push(`${fieldPath} missing required keys: ${missing.join(", ")}`);
  }
}

function readUtf8(filePath) {
  return fs.readFileSync(filePath, "utf8");
}

function loadJson(filePath) {
  try {
    return JSON.parse(readUtf8(filePath));
  } catch (err) {
    throw new Error(`[processors-lint] invalid JSON at ${filePath}: ${err.message}`);
  }
}

function validateInventory(inventoryPath, privacyPolicyPath, webPrivacyPath) {
  const errors = [];
  const doc = loadJson(inventoryPath);
  if (!doc || typeof doc !== "object" || Array.isArray(doc)) {
    return [`root of ${inventoryPath} must be a JSON object`];
  }

  checkRequiredKeys(doc, ["metadata", "required_processor_ids", "processors", "dpa_status_matrix"], "root", errors);

  const metadata = doc.metadata;
  if (!metadata || typeof metadata !== "object" || Array.isArray(metadata)) {
    errors.push("metadata must be an object");
  } else {
    checkRequiredKeys(metadata, ["owner", "version", "last_updated", "source_documents"], "metadata", errors);
    if (!isNonEmptyString(metadata.owner)) {
      errors.push("metadata.owner must be a non-empty string");
    }
    if (!isNonEmptyString(metadata.version)) {
      errors.push("metadata.version must be a non-empty string");
    }
    ensureIsoDate(metadata.last_updated, "metadata.last_updated", errors);
    if (!Array.isArray(metadata.source_documents) || metadata.source_documents.length === 0) {
      errors.push("metadata.source_documents must be a non-empty array");
    } else {
      metadata.source_documents.forEach((item, idx) => {
        if (!isNonEmptyString(item)) {
          errors.push(`metadata.source_documents[${idx}] must be a non-empty string`);
        }
      });
    }
  }

  const requiredIds = new Set();
  if (!Array.isArray(doc.required_processor_ids) || doc.required_processor_ids.length === 0) {
    errors.push("required_processor_ids must be a non-empty array");
  } else {
    doc.required_processor_ids.forEach((id, idx) => {
      if (!isNonEmptyString(id)) {
        errors.push(`required_processor_ids[${idx}] must be a non-empty string`);
        return;
      }
      if (requiredIds.has(id)) {
        errors.push(`required_processor_ids contains duplicate id: ${id}`);
      }
      requiredIds.add(id);
    });
  }

  const missingExpected = [...EXPECTED_REQUIRED_PROCESSOR_IDS].filter((id) => !requiredIds.has(id));
  const unexpectedRequired = [...requiredIds].filter((id) => !EXPECTED_REQUIRED_PROCESSOR_IDS.has(id));
  if (missingExpected.length > 0) {
    errors.push(
      `required_processor_ids missing checklist-required processors: ${missingExpected.sort().join(", ")}`
    );
  }
  if (unexpectedRequired.length > 0) {
    errors.push(
      `required_processor_ids contains ids not in checklist-required baseline: ${unexpectedRequired.sort().join(", ")}`
    );
  }

  const processorsById = new Map();
  if (!Array.isArray(doc.processors) || doc.processors.length === 0) {
    errors.push("processors must be a non-empty array");
  } else {
    doc.processors.forEach((processor, idx) => {
      const pPath = `processors[${idx}]`;
      if (!processor || typeof processor !== "object" || Array.isArray(processor)) {
        errors.push(`${pPath} must be an object`);
        return;
      }
      checkRequiredKeys(
        processor,
        [
          "id",
          "display_name",
          "purpose",
          "processing_regions",
          "data_categories",
          "service_owner",
          "dpa",
          "sources",
        ],
        pPath,
        errors
      );

      const pid = processor.id;
      if (!isNonEmptyString(pid) || !PROCESSOR_ID_RE.test(pid)) {
        errors.push(`${pPath}.id must match ${PROCESSOR_ID_RE}, got ${JSON.stringify(pid)}`);
        return;
      }
      if (processorsById.has(pid)) {
        errors.push(`duplicate processor id: ${pid}`);
        return;
      }
      processorsById.set(pid, processor);

      if (!isNonEmptyString(processor.display_name)) {
        errors.push(`${pPath}.display_name must be a non-empty string`);
      }
      if (!isNonEmptyString(processor.purpose)) {
        errors.push(`${pPath}.purpose must be a non-empty string`);
      }
      if (!isNonEmptyString(processor.service_owner)) {
        errors.push(`${pPath}.service_owner must be a non-empty string`);
      }

      for (const arrKey of ["processing_regions", "data_categories"]) {
        const arr = processor[arrKey];
        if (!Array.isArray(arr) || arr.length === 0) {
          errors.push(`${pPath}.${arrKey} must be a non-empty array`);
          continue;
        }
        arr.forEach((item, itemIdx) => {
          if (!isNonEmptyString(item)) {
            errors.push(`${pPath}.${arrKey}[${itemIdx}] must be a non-empty string`);
          }
        });
      }

      const dpa = processor.dpa;
      if (!dpa || typeof dpa !== "object" || Array.isArray(dpa)) {
        errors.push(`${pPath}.dpa must be an object`);
      } else {
        checkRequiredKeys(dpa, ["required", "status", "last_reviewed", "evidence_ref"], `${pPath}.dpa`, errors);
        if (typeof dpa.required !== "boolean") {
          errors.push(`${pPath}.dpa.required must be boolean`);
        }
        if (!ALLOWED_DPA_STATUSES.has(dpa.status)) {
          errors.push(
            `${pPath}.dpa.status must be one of ${JSON.stringify([...ALLOWED_DPA_STATUSES].sort())}, got ${JSON.stringify(dpa.status)}`
          );
        }
        ensureIsoDate(dpa.last_reviewed, `${pPath}.dpa.last_reviewed`, errors);
        if (!isNonEmptyString(dpa.evidence_ref)) {
          errors.push(`${pPath}.dpa.evidence_ref must be a non-empty string`);
        }
      }

      const sources = processor.sources;
      if (!sources || typeof sources !== "object" || Array.isArray(sources)) {
        errors.push(`${pPath}.sources must be an object`);
      } else if (!isNonEmptyString(sources.privacy_policy_ref)) {
        errors.push(`${pPath}.sources.privacy_policy_ref must be a non-empty string`);
      }
    });
  }

  for (const requiredId of [...requiredIds].sort()) {
    const processor = processorsById.get(requiredId);
    if (!processor) {
      errors.push(`required processor id ${JSON.stringify(requiredId)} has no matching processors[] entry`);
      continue;
    }
    const dpa = processor.dpa || {};
    if (dpa.required !== true) {
      errors.push(`required processor ${JSON.stringify(requiredId)} must have dpa.required=true`);
    }
    if (NON_ACTIONABLE_REQUIRED_STATUSES.has(dpa.status)) {
      errors.push(
        `required processor ${JSON.stringify(requiredId)} has non-actionable status ${JSON.stringify(dpa.status)}`
      );
    }
  }

  const matrixById = new Map();
  if (!Array.isArray(doc.dpa_status_matrix) || doc.dpa_status_matrix.length === 0) {
    errors.push("dpa_status_matrix must be a non-empty array");
  } else {
    doc.dpa_status_matrix.forEach((row, idx) => {
      const rPath = `dpa_status_matrix[${idx}]`;
      if (!row || typeof row !== "object" || Array.isArray(row)) {
        errors.push(`${rPath} must be an object`);
        return;
      }
      checkRequiredKeys(
        row,
        ["processor_id", "processor_display_name", "dpa_required", "dpa_status", "last_reviewed", "evidence_ref"],
        rPath,
        errors
      );
      const pid = row.processor_id;
      if (!isNonEmptyString(pid) || !PROCESSOR_ID_RE.test(pid)) {
        errors.push(`${rPath}.processor_id must match ${PROCESSOR_ID_RE}, got ${JSON.stringify(pid)}`);
        return;
      }
      if (matrixById.has(pid)) {
        errors.push(`dpa_status_matrix has duplicate processor_id: ${pid}`);
        return;
      }
      matrixById.set(pid, row);

      if (!isNonEmptyString(row.processor_display_name)) {
        errors.push(`${rPath}.processor_display_name must be a non-empty string`);
      }
      if (typeof row.dpa_required !== "boolean") {
        errors.push(`${rPath}.dpa_required must be boolean`);
      }
      if (!ALLOWED_DPA_STATUSES.has(row.dpa_status)) {
        errors.push(
          `${rPath}.dpa_status must be one of ${JSON.stringify([...ALLOWED_DPA_STATUSES].sort())}, got ${JSON.stringify(row.dpa_status)}`
        );
      }
      ensureIsoDate(row.last_reviewed, `${rPath}.last_reviewed`, errors);
      if (!isNonEmptyString(row.evidence_ref)) {
        errors.push(`${rPath}.evidence_ref must be a non-empty string`);
      }
    });
  }

  for (const [pid, processor] of [...processorsById.entries()].sort(([a], [b]) => a.localeCompare(b))) {
    const row = matrixById.get(pid);
    if (!row) {
      errors.push(`processor ${JSON.stringify(pid)} missing from dpa_status_matrix`);
      continue;
    }
    const dpa = processor.dpa || {};
    if (row.processor_display_name !== processor.display_name) {
      errors.push(
        `matrix display name mismatch for ${JSON.stringify(pid)}: ${JSON.stringify(row.processor_display_name)} != ${JSON.stringify(processor.display_name)}`
      );
    }
    if (row.dpa_required !== dpa.required) {
      errors.push(
        `matrix dpa_required mismatch for ${JSON.stringify(pid)}: ${JSON.stringify(row.dpa_required)} != ${JSON.stringify(dpa.required)}`
      );
    }
    if (row.dpa_status !== dpa.status) {
      errors.push(
        `matrix dpa_status mismatch for ${JSON.stringify(pid)}: ${JSON.stringify(row.dpa_status)} != ${JSON.stringify(dpa.status)}`
      );
    }
    if (row.last_reviewed !== dpa.last_reviewed) {
      errors.push(
        `matrix last_reviewed mismatch for ${JSON.stringify(pid)}: ${JSON.stringify(row.last_reviewed)} != ${JSON.stringify(dpa.last_reviewed)}`
      );
    }
    if (row.evidence_ref !== dpa.evidence_ref) {
      errors.push(
        `matrix evidence_ref mismatch for ${JSON.stringify(pid)}: ${JSON.stringify(row.evidence_ref)} != ${JSON.stringify(dpa.evidence_ref)}`
      );
    }
  }

  const privacyPolicyText = readUtf8(privacyPolicyPath);
  const webPrivacyText = readUtf8(webPrivacyPath);
  for (const requiredId of [...requiredIds].sort()) {
    const processor = processorsById.get(requiredId);
    if (!processor) {
      continue;
    }
    const searchableTerms = [processor.display_name, ...(processor.aliases || [])].filter(isNonEmptyString);
    if (!searchableTerms.some((term) => privacyPolicyText.includes(term))) {
      errors.push(
        `privacy policy is missing required processor mention for ${JSON.stringify(requiredId)} (expected one of: ${JSON.stringify(searchableTerms)})`
      );
    }
    if (!searchableTerms.some((term) => webPrivacyText.includes(term))) {
      errors.push(
        `web privacy page is missing required processor mention for ${JSON.stringify(requiredId)} (expected one of: ${JSON.stringify(searchableTerms)})`
      );
    }
  }

  return errors;
}

function parseArgs(argv) {
  let root = null;
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--root") {
      if (i + 1 >= argv.length) {
        throw new Error("--root requires a value");
      }
      root = argv[i + 1];
      i += 1;
    } else {
      throw new Error(`unknown argument: ${arg}`);
    }
  }
  return { root };
}

function main() {
  let parsedArgs;
  try {
    parsedArgs = parseArgs(process.argv.slice(2));
  } catch (err) {
    console.error(`[processors-lint] ${err.message}`);
    console.error("usage: node hackthecart/infra/compliance/validate_processor_inventory.mjs [--root <repo-root>]");
    return 1;
  }

  const scriptFile = fileURLToPath(import.meta.url);
  const scriptDir = path.dirname(scriptFile);
  const defaultRoot = path.resolve(scriptDir, "..", "..", "..");
  const root = path.resolve(parsedArgs.root ?? defaultRoot);

  const inventoryPath = path.join(root, "hackthecart", "legal", "processor_inventory.json");
  const privacyPolicyPath = path.join(root, "hackthecart", "legal", "PRIVACY_POLICY.md");
  const webPrivacyPath = path.join(root, "hackthecart", "web", "src", "pages", "privacy.astro");

  for (const p of [inventoryPath, privacyPolicyPath, webPrivacyPath]) {
    if (!fs.existsSync(p)) {
      console.error(`[processors-lint] missing required file: ${p}`);
      return 1;
    }
  }

  let errors;
  try {
    errors = validateInventory(inventoryPath, privacyPolicyPath, webPrivacyPath);
  } catch (err) {
    console.error(`[processors-lint] ${err.message}`);
    return 1;
  }

  if (errors.length > 0) {
    console.error(`[processors-lint] FAILED (${errors.length} issue(s))`);
    for (const err of errors) {
      console.error(` - ${err}`);
    }
    return 1;
  }

  console.log("[processors-lint] OK: processor inventory + DPA status matrix are consistent");
  return 0;
}

process.exit(main());
