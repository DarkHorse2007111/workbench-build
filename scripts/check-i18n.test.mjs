import test from "node:test";
import assert from "node:assert/strict";
import { checkCatalog, checkNative, checkSource, englishErrors, translatedLiterals } from "./check-i18n.mjs";

const catalog = { "ui.save": "保存", "ui.count": "{count} 个文件" };
const check = code => checkSource("example.rs", code, catalog, new Set(["ui"]));

test("Native 的简体中文词典、引用、快捷键和应用包保持一致", checkNative);

test("拒绝漏译、空值、重复键和损坏的模板", () => {
  for (const value of ["", "   ", "Save", "点击 Save", "保存 {other}", "{count", 5]) {
    assert.throws(() => checkCatalog(JSON.stringify({ "ui.save": value }), {}));
  }
  assert.throws(() => checkCatalog('{"a":"甲","a":"乙"}', {}), /重复/);
  assert.throws(() => checkCatalog('{"ui.count":"文件"}', { "ui.count": "count" }), /占位符/);
  assert.throws(() => checkCatalog("{}", { "ui.count": "count" }), /缺少模板/);
  assert.deepEqual(checkCatalog(JSON.stringify(catalog), { "ui.count": "count" }), catalog);
});

test("直接取词、分支取词、菜单表和模板实参都参与检查", () => {
  for (const code of [
    't("other.missing")', 'tf("ui.missing", &[])',
    't(if open { "ui.save" } else { "ui.close" })',
    'const ROW: (&str, &str) = ("action", "ui.missing");',
    'tf("ui.count", &[("total", "2")])',
  ]) assert.throws(() => check(code));
  check('tf("ui.count", &[("count", "2")])');
});

test("拦截英文回退、语言开关、硬编码菜单、工具提示和无障碍标签", () => {
  for (const code of [
    'include_str!("../assets/i18n/en.json")', 'detect_system_locale()',
    '("en", "English")', 'Menu::new("Window")', 'MenuItem::action("Undo", Undo)',
    '.aria_label("Dismiss")', '.child("Retry")', '.tooltip("Close")',
    'icon_button("save", "Save", "file")', '.child(format!("Open {path}"))',
  ]) assert.throws(() => check(code), code);
  check('Menu::new("Monocode Native").child("SSH").child(t("ui.save")).child(user_text)');
  check('if status == "Ready" { run("git status"); }');
});

test("列出界面代码里未经翻译表的英文错误句子", () => {
  const table = 'match error { "Session not found" => t("ui.save"), other => other }\n' +
    'if let Some(rest) = error.strip_prefix("Could not install update: ") {}';
  const mapped = translatedLiterals([table]);
  const hits = code => englishErrors("example.rs", code, mapped);
  for (const code of [
    'return Err("Too many attachments".into());', '.ok_or("Folder not found")?',
    '.ok_or_else(|| format!("Cannot read {path}"))', '.map_err(|e| format!("Invalid input: {e}"))',
  ]) assert.equal(hits(code).length, 1, code);
  for (const code of [
    'Err("Session not found".into())', 'Err(format!("Could not install update: {e}"))',
    'Err("无法读取文件".into())', 'Err(t("ui.save").into())', 'Err("eof".into())',
    '#[cfg(test)]\nmod tests {\n    fn f() { Err("Some test text") }\n}',
  ]) assert.deepEqual(hits(code), [], code);
  assert.deepEqual(englishErrors("example/tests.rs", 'Err("Too many attachments")', mapped), []);
});
