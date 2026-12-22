import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import {
  checkVersions,
  isValidSemVer,
  readCargoPackageVersion,
  syncVersions,
  updateCargoPackageVersion,
} from "./version-sync.mjs";

function makeFixtureRepo(initialVersion = "0.1.0") {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "ressless-ver-"));
  fs.mkdirSync(path.join(dir, "apps", "desktop", "src-tauri"), {
    recursive: true,
  });
  fs.writeFileSync(path.join(dir, "VERSION"), `${initialVersion}\n`, "utf8");
  fs.writeFileSync(
    path.join(dir, "package.json"),
    JSON.stringify({ name: "root", version: initialVersion }, null, 2) + "\n",
    "utf8",
  );
  fs.writeFileSync(
    path.join(dir, "apps", "desktop", "package.json"),
    JSON.stringify({ name: "desktop", version: initialVersion }, null, 2) + "\n",
    "utf8",
  );
  fs.writeFileSync(
    path.join(dir, "apps", "desktop", "src-tauri", "Cargo.toml"),
    `[package]\nname = "desktop"\nversion = "${initialVersion}"\n\n[dependencies]\nserde = { version = "1", features = ["derive"] }\n`,
    "utf8",
  );
  fs.writeFileSync(
    path.join(dir, "apps", "desktop", "src-tauri", "tauri.conf.json"),
    JSON.stringify({ productName: "Ressless", version: initialVersion }, null, 2) + "\n",
    "utf8",
  );
  return dir;
}

test("isValidSemVer validates SemVer strings", () => {
  assert.equal(isValidSemVer("0.1.0"), true);
  assert.equal(isValidSemVer("0.2.0-rc.1"), true);
  assert.equal(isValidSemVer("v0.1.0"), false);
  assert.equal(isValidSemVer("0.1"), false);
});

test("checkVersions passes when all manifests match VERSION and fails on mismatch", () => {
  const dir = makeFixtureRepo("0.1.0");
  try {
    const okReport = checkVersions(dir);
    assert.equal(okReport.ok, true);
    assert.equal(okReport.canonical, "0.1.0");

    // Introduce mismatch in Cargo.toml
    const cargoPath = path.join(dir, "apps", "desktop", "src-tauri", "Cargo.toml");
    const badCargo = updateCargoPackageVersion(
      fs.readFileSync(cargoPath, "utf8"),
      "0.9.9",
    );
    fs.writeFileSync(cargoPath, badCargo, "utf8");

    const badReport = checkVersions(dir);
    assert.equal(badReport.ok, false);
    const cargoResult = badReport.results.find((r) => r.file.endsWith("Cargo.toml"));
    assert.equal(cargoResult?.matches, false);
    assert.equal(cargoResult?.actual, "0.9.9");
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test("syncVersions updates manifests to VERSION without touching Cargo dependency versions", () => {
  const dir = makeFixtureRepo("0.1.0");
  try {
    fs.writeFileSync(path.join(dir, "VERSION"), "0.2.0\n", "utf8");
    const { updated } = syncVersions(dir);
    assert.equal(updated.length, 4);

    const cargoText = fs.readFileSync(
      path.join(dir, "apps", "desktop", "src-tauri", "Cargo.toml"),
      "utf8",
    );
    assert.equal(readCargoPackageVersion(cargoText), "0.2.0");
    assert.match(cargoText, /serde = \{ version = "1"/);

    assert.equal(checkVersions(dir).ok, true);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
