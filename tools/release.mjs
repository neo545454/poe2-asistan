// Programı derler, imzalar ve GitHub Releases'a yükler. Kullanım: node tools/release.mjs ["sürüm notu"]
import { execFileSync, execSync } from "node:child_process";
import { copyFileSync, existsSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

const REPO = "neo545454/poe2-asistan";
const { version } = JSON.parse(readFileSync("package.json", "utf8"));
const notes = process.argv[2] ?? `Sürüm ${version}`;
const key = join(homedir(), ".tauri", "poe2-asistan.key");
if (!existsSync(key)) throw new Error(`İmza anahtarı yok: ${key}`);
if (execSync("git status --porcelain").toString().trim()) throw new Error("Önce değişiklikleri commit'le.");

// Program dosyasına bu bilgisayarın kullanıcı klasörü yazılmasın.
const env = {
  ...process.env,
  // Bu değişken açıkken LuaJIT derlenemez.
  NoDefaultCurrentDirectoryInExePath: undefined,
  TAURI_SIGNING_PRIVATE_KEY: readFileSync(key, "utf8"), TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "",
  RUSTFLAGS: `--remap-path-prefix=${homedir()}=~`, CARGO_TARGET_DIR: join(process.cwd(), "src-tauri", "target", "yayin"),
};
execSync("npx tauri build", { stdio: "inherit", env });

const dir = join(env.CARGO_TARGET_DIR, "release", "bundle", "nsis");
const built = join(dir, `PoE2 Asistan_${version}_x64-setup.exe`);
const name = `PoE2-Asistan_${version}_x64-setup.exe`;
copyFileSync(built, join(dir, name));
writeFileSync(join(dir, "latest.json"), JSON.stringify({
  version, notes, pub_date: new Date().toISOString(),
  platforms: { "windows-x86_64": { signature: readFileSync(`${built}.sig`, "utf8"), url: `https://github.com/${REPO}/releases/download/v${version}/${name}` } },
}, null, 2));
if (process.env.DRY_RUN) process.exit();
execSync("git push", { stdio: "inherit" });
execFileSync("gh", ["release", "create", `v${version}`, join(dir, name), join(dir, "latest.json"), "--repo", REPO, "--title", `PoE2 Asistan ${version}`, "--notes", notes], { stdio: "inherit" });
