import { test } from "node:test";
import assert from "node:assert/strict";
import {
  addCatalog,
  hasCatalog,
  isChinese,
  isLanguage,
  languageOfTag,
  languages,
  listSeparator,
  locale,
  resolveLanguage,
  snapshotLanguage,
  translate,
  translator,
  unspaced,
} from "../src/format.ts";

test("isLanguage accepts supported codes and rejects tags or non-strings", () => {
  for (const [code] of languages) assert.equal(isLanguage(code), true, code);
  for (const invalid of ["zh", "pt", "en-US", "", null, undefined, 42]) {
    assert.equal(isLanguage(invalid), false, String(invalid));
  }
});

test("languageOfTag normalizes BCP 47 and POSIX tags", () => {
  const cases: [string, string | null][] = [
    ["en", "en"],
    ["  EN_GB  ", "en"],
    ["zh", "zh-Hans"],
    ["zh-CN", "zh-Hans"],
    ["zh_SG", "zh-Hans"],
    ["zh-Hans-TW", "zh-Hans"],
    ["zh-TW", "zh-Hant"],
    ["zh_HK", "zh-Hant"],
    ["zh-MO", "zh-Hant"],
    ["zh-Hant", "zh-Hant"],
    ["pt", "pt-BR"],
    ["pt-PT", "pt-BR"],
    ["pt_BR", "pt-BR"],
    ["ja-JP.UTF-8", "ja"],
    ["fr@euro", "fr"],
    ["ko-KR", "ko"],
    ["de-DE", "de"],
    ["es-419", "es"],
    ["tr-TR", "tr"],
    ["ru-RU", "ru"],
    ["ru_RU.UTF-8", "ru"],
    ["it-IT", null],
    ["", null],
  ];
  for (const [tag, expected] of cases) {
    assert.equal(languageOfTag(tag), expected, tag);
  }
});

test("resolveLanguage prioritizes explicit settings and falls back through system tags", () => {
  assert.equal(resolveLanguage("ja-JP", ["zh-CN"]), "ja");
  assert.equal(resolveLanguage("ru-RU", ["fr-FR"]), "ru");
  assert.equal(resolveLanguage("it-IT", ["fr-FR"]), "en");
  assert.equal(resolveLanguage("system", ["it-IT", "zh-TW", "en"]), "zh-Hant");
  assert.equal(resolveLanguage("system", ["ru-RU", "en-US"]), "ru");
  assert.equal(resolveLanguage("", ["es-MX", "en-US"]), "es");
  assert.equal(resolveLanguage(undefined, "de-AT"), "de");
  assert.equal(resolveLanguage(null, ["it-IT"]), "en");
});

test("snapshotLanguage preserves snapshot language, maps legacy zh, and falls back to settings", () => {
  assert.equal(
    snapshotLanguage({ language: "ko", settings: { language: "en" } }),
    "ko",
  );
  assert.equal(
    snapshotLanguage({ language: "zh", settings: { language: "en" } }),
    "zh-Hans",
  );
  assert.equal(snapshotLanguage({ settings: { language: "fr-CA" } }), "fr");
  assert.equal(
    snapshotLanguage({ language: "xx", settings: { language: "zh-Hant" } }),
    "zh-Hant",
  );
  assert.equal(isLanguage(snapshotLanguage(null)), true);
  assert.equal(isLanguage(snapshotLanguage(undefined)), true);
});

test("locale and spacing helpers match each language script", () => {
  assert.equal(locale("zh-Hans"), "zh-CN");
  assert.equal(locale("zh-Hant"), "zh-TW");
  assert.equal(locale("en"), "en-US");
  assert.equal(locale("pt-BR"), "pt-BR");
  assert.equal(locale("ru"), "ru");
  assert.equal(locale("ja"), "ja");

  assert.equal(isChinese("zh-Hans"), true);
  assert.equal(isChinese("zh-Hant"), true);
  assert.equal(isChinese("ja"), false);

  assert.equal(unspaced("zh-Hans"), true);
  assert.equal(unspaced("zh-Hant"), true);
  assert.equal(unspaced("ja"), true);
  assert.equal(unspaced("ko"), false);
  assert.equal(unspaced("en"), false);

  assert.equal(listSeparator("zh-Hans"), "、");
  assert.equal(listSeparator("ja"), "、");
  assert.equal(listSeparator("ko"), ", ");
  assert.equal(listSeparator("en"), ", ");
});

test("translate and translator interpolate catalog entries and fall back to English keys", () => {
  addCatalog("fr", { "__lang_test_greeting {{name}}": "Bonjour {{name}}" });
  assert.equal(hasCatalog("fr"), true);
  assert.equal(
    translate("fr", "__lang_test_greeting {{name}}", { name: "Ada" }),
    "Bonjour Ada",
  );
  assert.equal(
    translator("fr")("__lang_test_greeting {{name}}", { name: "Ada" }),
    "Bonjour Ada",
  );
  assert.equal(
    translate("de", "__lang_test_missing {{n}}", { n: 3 }),
    "__lang_test_missing 3",
  );
});
