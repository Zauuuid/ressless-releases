#!/usr/bin/env node
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

const rootDir = path.resolve(import.meta.dirname, "..");
const outDir = process.argv[2]
  ? path.resolve(process.argv[2])
  : path.join(rootDir, ".clean-github-export");

// Only files tracked by git are exported, so local folders (.claude, scratch files) never leak.
const EXCLUDED = [
  ".agents",
  ".github/PULL_REQUEST_TEMPLATE.md",
  ".graphifyignore",
  ".gitignore.template",
  "docs",
  "graphify-out",
  "CHANGELOG.md",
  "HANDOFF.md",
  "AGENTS.md",
  "CLAUDE.md",
];

const isExcluded = (rel) =>
  EXCLUDED.some((e) => rel === e || rel.startsWith(`${e}/`));

// Never delete: an existing folder with content is the caller's to clear.
if (fs.existsSync(outDir) && fs.readdirSync(outDir).length > 0) {
  console.error(`Output folder is not empty: ${outDir}`);
  process.exit(1);
}

const tracked = execFileSync("git", ["ls-files", "-z"], {
  cwd: rootDir,
  encoding: "utf8",
})
  .split("\0")
  .filter((rel) => rel && !isExcluded(rel));

for (const rel of tracked) {
  const dst = path.join(outDir, rel);
  fs.mkdirSync(path.dirname(dst), { recursive: true });
  fs.copyFileSync(path.join(rootDir, rel), dst);
}
console.log(
  `Clean user-facing export written to: ${outDir} (${tracked.length} files)`,
);
