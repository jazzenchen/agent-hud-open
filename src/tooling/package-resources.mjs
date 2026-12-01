import { spawnSync } from "node:child_process";
import { mkdirSync, copyFileSync, chmodSync, cpSync, rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { join, resolve } from "node:path";
const root = fileURLToPath(new URL("../../", import.meta.url));
const triple = process.env.TAURI_ENV_TARGET_TRIPLE;
const platform = triple?.includes("windows")
  ? "windows"
  : triple?.includes("apple")
    ? "darwin"
    : triple?.includes("linux")
      ? "linux"
      : process.platform === "win32"
        ? "windows"
        : process.platform;
const arch = triple?.startsWith("aarch64")
  ? "arm64"
  : triple?.startsWith("x86_64")
    ? "x64"
    : process.arch;
const extension = platform === "windows" ? ".exe" : "";
// A product built on this repository passes its own folder with --out.
const out = process.argv.indexOf("--out");
const output =
  out > 0 && process.argv[out + 1]
    ? resolve(process.argv[out + 1])
    : join(root, "src/apps/desktop/src-tauri/resources");
mkdirSync(output, { recursive: true });
function run(exe, args) {
  const result = spawnSync(exe, args, { cwd: root, stdio: "inherit" });
  if (result.status !== 0)
    throw Error(`${exe} failed (${result.status}): ${result.error ?? ""}`);
}
const debug = process.env.TAURI_ENV_DEBUG === "true";
const targetDirectory = process.env.CARGO_TARGET_DIR
  ? resolve(root, process.env.CARGO_TARGET_DIR)
  : join(root, "target");
// The ACP helper is a workspace of its own (src/apps/acp/Cargo.toml), built
// into the same target folder.
for (const [name, ...source] of [
  ["agent-hud-engine", "-p", "agent-hud-engine"],
  [
    "agent-hud-acp",
    "--locked",
    "--manifest-path",
    "src/apps/acp/Cargo.toml",
    "--target-dir",
    targetDirectory,
  ],
]) {
  run("cargo", [
    "build",
    ...source,
    ...(debug ? [] : ["--release"]),
    ...(triple ? ["--target", triple] : []),
  ]);
  copyFileSync(
    join(
      targetDirectory,
      ...(triple ? [triple] : []),
      debug ? "debug" : "release",
      `${name}${extension}`,
    ),
    join(output, `${name}${extension}`),
  );
}
run(process.env.BUN_EXECUTABLE ?? "bun", [
  "build",
  "--compile",
  `--target=bun-${platform}-${arch}`,
  "src/apps/mcp/src/index.ts",
  "--outfile",
  join(output, `agent-hud-mcp${extension}`),
]);
if (platform !== "windows") {
  chmodSync(join(output, "agent-hud-engine"), 0o755);
  chmodSync(join(output, "agent-hud-acp"), 0o755);
  chmodSync(join(output, "agent-hud-mcp"), 0o755);
}

// Bundle the Gemini Web Chrome extension, native bridge, and installer so end
// users can set up Gemini Web directly from Settings without cloning the repo.
const geminiWebSource = join(root, "src/apps/gemini-web");
const geminiWebOut = join(output, "gemini-web");
rmSync(geminiWebOut, { recursive: true, force: true });
mkdirSync(geminiWebOut, { recursive: true });
for (const part of ["bridge", "extension"]) {
  cpSync(join(geminiWebSource, part), join(geminiWebOut, part), {
    recursive: true,
  });
}
copyFileSync(
  join(geminiWebSource, "install.mjs"),
  join(geminiWebOut, "install.mjs"),
);
