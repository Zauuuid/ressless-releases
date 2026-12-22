import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

const SEMVER_RE =
  /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$/;

const TARGET_FILES = [
  "package.json",
  "apps/desktop/package.json",
  "apps/desktop/src-tauri/Cargo.toml",
  "apps/desktop/src-tauri/tauri.conf.json",
];

export function isValidSemVer(version) {
  return typeof version === "string" && SEMVER_RE.test(version.trim());
}

export function readCanonicalVersion(rootDir) {
  const versionPath = path.join(rootDir, "VERSION");
  const raw = fs.readFileSync(versionPath, "utf8").trim();
  if (!isValidSemVer(raw)) {
    throw new Error(`Invalid SemVer in VERSION: "${raw}"`);
  }
  return raw;
}

export function readCargoPackageVersion(tomlText) {
  const lines = tomlText.split(/\r?\n/);
  let inPackage = false;
  for (const line of lines) {
    const trimmed = line.trim();
    if (trimmed.startsWith("[")) {
      inPackage = trimmed === "[package]";
      continue;
    }
    if (inPackage) {
      const m = /^version\s*=\s*"([^"]+)"/.exec(trimmed);
      if (m) return m[1];
    }
  }
  throw new Error("Could not find version in [package] section of Cargo.toml");
}

export function updateCargoPackageVersion(tomlText, nextVersion) {
  const eol = tomlText.includes("\r\n") ? "\r\n" : "\n";
  const lines = tomlText.split(/\r?\n/);
  let inPackage = false;
  let updated = false;

  const out = lines.map((line) => {
    const trimmed = line.trim();
    if (trimmed.startsWith("[")) {
      inPackage = trimmed === "[package]";
      return line;
    }
    if (inPackage && !updated && /^version\s*=\s*"[^"]+"/.test(trimmed)) {
      updated = true;
      return line.replace(/version\s*=\s*"[^"]+"/, `version = "${nextVersion}"`);
    }
    return line;
  });

  if (!updated) {
    throw new Error("Failed to update [package] version in Cargo.toml");
  }
  return out.join(eol);
}

function readManifestVersion(absPath, relPath) {
  const raw = fs.readFileSync(absPath, "utf8");
  if (relPath.endsWith(".toml")) {
    return readCargoPackageVersion(raw);
  }
  const parsed = JSON.parse(raw);
  if (typeof parsed.version !== "string") {
    throw new Error(`Missing string "version" in ${relPath}`);
  }
  return parsed.version;
}

export function checkVersions(rootDir) {
  const canonical = readCanonicalVersion(rootDir);
  const results = TARGET_FILES.map((relPath) => {
    const absPath = path.join(rootDir, relPath);
    const actual = readManifestVersion(absPath, relPath);
    return {
      file: relPath,
      expected: canonical,
      actual,
      matches: actual === canonical,
    };
  });
  return {
    canonical,
    ok: results.every((r) => r.matches),
    results,
  };
}

export function syncVersions(rootDir) {
  const canonical = readCanonicalVersion(rootDir);
  const updated = [];

  for (const relPath of TARGET_FILES) {
    const absPath = path.join(rootDir, relPath);
    const raw = fs.readFileSync(absPath, "utf8");
    const eol = raw.includes("\r\n") ? "\r\n" : "\n";

    if (relPath.endsWith(".toml")) {
      const current = readCargoPackageVersion(raw);
      if (current !== canonical) {
        fs.writeFileSync(absPath, updateCargoPackageVersion(raw, canonical), "utf8");
        updated.push(relPath);
      }
    } else {
      const parsed = JSON.parse(raw);
      if (parsed.version !== canonical) {
        parsed.version = canonical;
        const formatted = JSON.stringify(parsed, null, 2).replace(/\n/g, eol) + eol;
        fs.writeFileSync(absPath, formatted, "utf8");
        updated.push(relPath);
      }
    }
  }

  return { canonical, updated };
}

function runCli() {
  const args = process.argv.slice(2);
  const mode = args.includes("--sync") ? "sync" : "check";
  const rootDir = process.cwd();

  if (mode === "sync") {
    const { canonical, updated } = syncVersions(rootDir);
    if (updated.length === 0) {
      console.log(`All manifests already match VERSION (${canonical}).`);
    } else {
      console.log(`Synchronized ${updated.length} manifest(s) to VERSION ${canonical}: ${updated.join(", ")}`);
    }
    return;
  }

  const report = checkVersions(rootDir);
  for (const r of report.results) {
    const tag = r.matches ? "OK" : "MISMATCH";
    console.log(`[${tag}] ${r.file}: ${r.actual} (expected ${r.expected})`);
  }
  if (!report.ok) {
    console.error("Version check failed. Run `pnpm version:sync` after an approved version change.");
    process.exitCode = 1;
  }
}

const isDirectRun =
  process.argv[1] &&
  import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href;

if (isDirectRun) {
  runCli();
}
