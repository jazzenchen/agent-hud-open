// What archiving a session does, by the way its client is asked or why it is
// not: every code has a line, one nobody here knows too.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import type { ArchiveWays } from "@agent-hud/protocol";
import { addCatalog, translator } from "@agent-hud/ui/format";
import { waits } from "../src/archive-along.ts";
import { archiveWays } from "../src/archive-ways.ts";

const locales = join(import.meta.dirname, "../../protocol/locales");
addCatalog(
  "zh-Hans",
  JSON.parse(readFileSync(join(locales, "zh-Hans.json"), "utf8")),
);
const session = (more: Partial<ArchiveWays>): ArchiveWays => ({
  along: "yes",
  archiver: "Claude Desktop",
  clientName: "Claude Code",
  ...more,
});

test("every way in and every reason has a line of its own", () => {
  for (const language of ["en", "zh-Hans"] as const) {
    const { lines } = archiveWays(translator(language));
    const one = (all: string[]) => {
      assert.ok(all.length > 0, language);
      for (const line of all) assert.ok(line && !line.includes("{{"), line);
      return all.join(" ");
    };
    const does = [
      { wayIn: "claudeSession" },
      { wayIn: "codexServer" },
      { wayIn: "languageServer" },
      { wayIn: "qwenServer" },
      { wayIn: "one from later" },
      { along: "whenRunning" as const, wayIn: "kimiServer" },
      { along: "whenRunning" as const, waitsFor: "session" as const },
      { along: "whenFree" as const, waitsFor: "codexApp" as const },
      { along: "whenFree" as const, waitsFor: "codexCli" as const },
      { along: "whenFree" as const },
    ].map((more) => one(lines(session(more))));
    assert.equal(new Set(does).size, does.length, language);
    const whys = [
      "noArchive",
      "appOnly",
      "needsKey",
      "notYet",
      "needsUpdate",
      "notInstalled",
      "folderGone",
      "turnedOff",
      "one from later",
    ].map((cannot) => one(lines(session({ along: "no", cannot }))));
    whys.push(one(lines(session({ along: "needsPlugin" }))));
    assert.equal(new Set(whys).size, whys.length, language);
  }
});

test("a code is told from an agent's own words", () => {
  const { cannot } = archiveWays(translator("en"));
  assert.equal(
    cannot("needsUpdate", "Qwen Code"),
    "Update Qwen Code first, this version can't",
  );
  assert.equal(cannot("Session x not found.", "Codex"), null);
});

test("what it waits for comes before what its client then does", () => {
  const { lines } = archiveWays(translator("zh-Hans"));
  assert.deepEqual(
    lines(
      session({
        along: "whenFree",
        waitsFor: "codexApp",
        wayIn: "codexServer",
        archiver: "Codex",
      }),
    ),
    ["Codex 应用正开着它，放开后归档", "Codex 应用和命令行里都不再列出"],
  );
});

test("Antigravity says only what happens while it runs, and first what it waits for while it does not", () => {
  const { lines } = archiveWays(translator("zh-Hans"));
  const at = (along: "yes" | "whenRunning") =>
    lines(session({ along, wayIn: "languageServer", archiver: "Antigravity" }));
  const by =
    "通过 Antigravity 的本机服务归档。Google 不支持第三方应用调用这个服务";
  assert.deepEqual(at("yes"), [by]);
  assert.deepEqual(at("whenRunning"), ["Antigravity 没有打开，打开后归档", by]);
  assert.deepEqual([waits("yes"), waits("whenRunning")], [false, true]);
});

test("a card says it of each client once, and what stays", () => {
  const { lines, stayEach, ofEach } = archiveWays(translator("en"));
  const codex = session({
    wayIn: "codexServer",
    archiver: "Codex",
    clientName: "Codex",
  });
  const cursor = session({
    along: "no",
    cannot: "appOnly",
    archiver: "Cursor",
    clientName: "Cursor",
  });
  const claude = session({
    along: "no",
    cannot: "noArchive",
    reopens: "claude --resume",
  });
  assert.deepEqual(ofEach([codex, codex], lines), [
    "No longer listed in the Codex app or command line",
  ]);
  assert.deepEqual(ofEach([cursor, claude, cursor], lines), [
    "Cursor: Only its own app can archive it",
    "Claude Code: This command line has no archive",
  ]);
  assert.deepEqual(stayEach([codex, codex]), [
    "Codex's own list stays as it is",
  ]);
  assert.deepEqual(stayEach([claude]), ["Still opens with claude --resume"]);
  assert.deepEqual(stayEach([codex, claude, cursor]), [
    "Their own lists stay as they are",
    "Claude Code: Still opens with claude --resume",
  ]);
});
