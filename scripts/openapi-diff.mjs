#!/usr/bin/env node
/**
 * OpenAPI Breaking Change Detector
 *
 * Compares two OpenAPI 3.x specs and detects breaking changes.
 * Zero dependencies — uses only Node.js built-ins.
 *
 * Breaking changes (exit code 1):
 *   - Schema field removed
 *   - Schema field type changed (including enum values)
 *   - Required field added to request schema
 *   - Endpoint or method removed
 *   - Required endpoint parameter added or parameter removed
 *
 * Safe changes (exit code 0):
 *   - New optional field in response/request
 *   - New endpoint
 *   - New schema
 *   - New optional endpoint parameter
 *
 * Usage: node scripts/openapi-diff.mjs <base.json> <new.json>
 */

import { readFileSync } from "node:fs";

const [, , basePath, newPath] = process.argv;

if (!basePath || !newPath) {
  console.error("Usage: node scripts/openapi-diff.mjs <base.json> <new.json>");
  process.exit(2);
}

const base = JSON.parse(readFileSync(basePath, "utf-8"));
const next = JSON.parse(readFileSync(newPath, "utf-8"));

const breaking = [];
const safe = [];

// ─── Schema diffing ──────────────────────────────────────────────

const baseSchemas = base.components?.schemas ?? {};
const nextSchemas = next.components?.schemas ?? {};

for (const [name, baseSchema] of Object.entries(baseSchemas)) {
  const nextSchema = nextSchemas[name];

  if (!nextSchema) {
    breaking.push(`Schema '${name}' was removed`);
    continue;
  }

  // Compare top-level schema type (catches standalone enum changes, type changes)
  const baseSchemaType = resolveType(baseSchema);
  const nextSchemaType = resolveType(nextSchema);
  if (baseSchemaType !== nextSchemaType) {
    breaking.push(
      `Schema '${name}' type changed: ${baseSchemaType} -> ${nextSchemaType}`
    );
  }

  // Compare properties
  const baseProps = baseSchema.properties ?? {};
  const nextProps = nextSchema.properties ?? {};

  for (const [field, baseProp] of Object.entries(baseProps)) {
    const nextProp = nextProps[field];

    if (!nextProp) {
      breaking.push(`Schema '${name}' field '${field}' was removed`);
      continue;
    }

    // Type change detection
    const baseType = resolveType(baseProp);
    const nextType = resolveType(nextProp);
    if (baseType !== nextType) {
      breaking.push(
        `Schema '${name}' field '${field}' type changed: ${baseType} -> ${nextType}`
      );
    }
  }

  // New fields
  for (const field of Object.keys(nextProps)) {
    if (!(field in baseProps)) {
      const isRequired = (nextSchema.required ?? []).includes(field);
      const isRequest = name.endsWith("Request");
      if (isRequired && isRequest) {
        breaking.push(
          `Schema '${name}' added required field '${field}' (breaks existing clients)`
        );
      } else {
        safe.push(`Schema '${name}' added field '${field}'`);
      }
    }
  }

  // Required field additions on request schemas
  const baseRequired = new Set(baseSchema.required ?? []);
  const nextRequired = new Set(nextSchema.required ?? []);
  for (const field of nextRequired) {
    if (!baseRequired.has(field) && field in baseProps) {
      // Existing optional field became required
      const isRequest = name.endsWith("Request");
      if (isRequest) {
        breaking.push(
          `Schema '${name}' field '${field}' changed from optional to required`
        );
      }
    }
  }
}

// New schemas
for (const name of Object.keys(nextSchemas)) {
  if (!(name in baseSchemas)) {
    safe.push(`New schema '${name}'`);
  }
}

// ─── Endpoint diffing ────────────────────────────────────────────

const basePaths = base.paths ?? {};
const nextPaths = next.paths ?? {};

for (const [path, baseMethods] of Object.entries(basePaths)) {
  const nextMethods = nextPaths[path];

  if (!nextMethods) {
    breaking.push(`Endpoint '${path}' was removed`);
    continue;
  }

  for (const method of Object.keys(baseMethods)) {
    if (!(method in nextMethods)) {
      breaking.push(
        `Endpoint '${method.toUpperCase()} ${path}' was removed`
      );
      continue;
    }

    // Parameter change detection
    const baseParams = baseMethods[method].parameters ?? [];
    const nextParams = nextMethods[method].parameters ?? [];

    // Detect removed parameters
    for (const bp of baseParams) {
      if (!nextParams.find((np) => np.name === bp.name && np.in === bp.in)) {
        breaking.push(
          `Endpoint '${method.toUpperCase()} ${path}' removed parameter '${bp.name}' (${bp.in})`
        );
      }
    }

    // Detect new required parameters
    for (const np of nextParams) {
      const existed = baseParams.find(
        (bp) => bp.name === np.name && bp.in === np.in
      );
      if (!existed && np.required) {
        breaking.push(
          `Endpoint '${method.toUpperCase()} ${path}' added required parameter '${np.name}' (${np.in})`
        );
      } else if (!existed && !np.required) {
        safe.push(
          `Endpoint '${method.toUpperCase()} ${path}' added optional parameter '${np.name}' (${np.in})`
        );
      }
    }
  }
}

// New endpoints
for (const [path, nextMethods] of Object.entries(nextPaths)) {
  if (!(path in basePaths)) {
    const methods = Object.keys(nextMethods)
      .map((m) => m.toUpperCase())
      .join(", ");
    safe.push(`New endpoint '${path}' [${methods}]`);
  } else {
    for (const method of Object.keys(nextMethods)) {
      if (!(method in basePaths[path])) {
        safe.push(
          `New method '${method.toUpperCase()} ${path}'`
        );
      }
    }
  }
}

// ─── Output ──────────────────────────────────────────────────────

if (breaking.length > 0) {
  console.log("\n--- Breaking API Changes Detected ---\n");
  for (const msg of breaking) {
    console.log(`  BREAKING: ${msg}`);
  }
}

if (safe.length > 0) {
  console.log("\n--- Safe Changes ---\n");
  for (const msg of safe) {
    console.log(`  OK: ${msg}`);
  }
}

console.log(
  `\nSummary: ${breaking.length} breaking, ${safe.length} safe changes\n`
);

if (breaking.length > 0) {
  console.log(
    "To proceed with breaking changes, add them to an allowlist or\n" +
      "deprecate the old fields first to give clients a migration period.\n"
  );
  process.exit(1);
}

// ─── Helpers ─────────────────────────────────────────────────────

function resolveType(prop) {
  if (!prop) return "unknown";
  if (prop.$ref) return `$ref:${prop.$ref}`;
  if (prop.allOf) return `allOf(${prop.allOf.map(resolveType).join(",")})`;
  if (prop.oneOf) return `oneOf(${prop.oneOf.map(resolveType).join(",")})`;
  if (prop.anyOf) return `anyOf(${prop.anyOf.map(resolveType).join(",")})`;

  // Enum values are part of the type contract
  if (prop.enum) return `enum(${prop.enum.slice().sort().join(",")})`;

  // OpenAPI 3.1 uses type arrays like ["string", "null"] for nullable
  let t = Array.isArray(prop.type)
    ? prop.type.slice().sort().join(",")
    : String(prop.type ?? "any");
  if (prop.format) t += `:${prop.format}`;
  if (t === "array" && prop.items) t += `<${resolveType(prop.items)}>`;
  if (prop.nullable) t += "|null";
  return t;
}
