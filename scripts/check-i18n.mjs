import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = fileURLToPath(new URL("../crates/monocode-gpui/", import.meta.url));
const read = path => readFileSync(join(root, path), "utf8");
const han = /\p{Script=Han}/u;
const identifiers = new Set([
  "accounts.usage", "conversation.older", "conversation.read", "conversation.send",
  "input.wav", "notes.list", "notes.md", "notes.read", "notes.txt", "notes.write",
  "project.changes", "project.file", "project.files", "project.git", "project.search", "project.worktrees",
  "session.archive", "session.cancel", "session.configure", "session.delete", "session.rename", "session.start",
  "usage.md", "project.fileHighlight", "project.gitAction", "session.answerQuestion",
  "session.keepQuestionOpen", "session.resumeUsage", "session.resumeUsageAtReset",
]);
const names = new Set(["Mono", "MCP", "ASCII", "SSH", "CLI", "Monocode Native", "GitHub", "GitLab", "Codex", "Claude Code", "OpenCode", "Jira", "Linear", "ADO"]);
const placeholders = text => [...text.matchAll(/\{(\w+)\}/g)].map(m => m[1]).sort().join(" ");

// The contract has no display strings. It catches lost keys and parameters even
// when the caller chooses a key through a table or a match expression.
export function checkCatalog(raw, contract) {
  const catalog = JSON.parse(raw);
  if (!catalog || Array.isArray(catalog) || typeof catalog !== "object") throw Error("词典必须是对象");
  const keys = Object.keys(catalog);
  if (keys.length !== [...raw.matchAll(/"(?:[^"\\]|\\.)*"\s*:/g)].length) throw Error("词典有重复键或嵌套对象");
  for (const [key, value] of Object.entries(catalog)) {
    if (!/^[\w.-]+$/.test(key) || typeof value !== "string" || !value.trim()) throw Error("无效词条 " + key);
    const plain = value.replace(/\{\w+\}/g, "");
    if (/[{}]/.test(plain) || placeholders(value) !== (contract[key] ?? "")) throw Error("占位符不符 " + key);
    if (!han.test(plain) && !names.has(value)) throw Error("词条缺少中文 " + key);
    if (/\b(?:click|choose|cancel|save|delete|remove|please|failed|error|update|retry|loading|settings|english|open|close|search|new|unknown|unavailable|token|harness|bug)\b/i.test(plain.replace("Delete", "")))
      throw Error("词条夹杂英文 " + key);
    if (key.startsWith("settings.general.language")) throw Error("不得恢复语言选项");
  }
  for (const key of Object.keys(contract)) if (!Object.hasOwn(catalog, key)) throw Error("缺少模板 " + key);
  return catalog;
}

export function checkSource(path, source, catalog, namespaces) {
  const code = source.replace(/^\s*\/\/.*$/gm, "");
  if (/\b(?:LocaleGuard|EN_JSON|CURRENT_LOCALE|detect_system_locale|resolve_preference)\b|i18n::english\(|i18n\/en\.json|settings\.general\.language\.|"English"/.test(code))
    throw Error(path + " 含语言切换或英文资源");
  for (const [, key] of code.matchAll(/\b(?:t|tf)\(\s*"([^"]+)"/g)) {
    if (key && !Object.hasOwn(catalog, key)) throw Error(path + " 缺少词条 " + key);
  }
  for (const [, key] of code.matchAll(/"([a-z_][\w]*\.[\w.]+)"/g)) {
    if (namespaces.has(key.split(".")[0]) && !identifiers.has(key) && !Object.hasOwn(catalog, key))
      throw Error(path + " 缺少间接引用词条 " + key);
  }
  for (const [, key, args] of code.matchAll(/\btf\(\s*"([\w.]+)"\s*,\s*&\[([\s\S]*?)\]\s*,?\s*\)/g)) {
    const provided = new Set([...args.matchAll(/\(\s*"(\w+)"\s*,/g)].map(m => m[1]));
    for (const variable of placeholders(catalog[key]).split(" ").filter(Boolean)) {
      if (!provided.has(variable)) throw Error(path + " 未传入 " + key + " 的 " + variable);
    }
  }
  if (/tests?\.rs$|\/tests?\//.test(path)) return;
  const ui = code.replace(".invisible().child(\"main\")", "").replace(/^#\[cfg\(test\)\]\s*mod \w+\s*\{[\s\S]*?^\}/gm, "");
  const sink = /(?:\.(?:child|aria_label|aria_description|tooltip|set_placeholder|set_label|title|description|prompt)|Menu::new|MenuItem::action|Input::field|section_label|(?:icon_button|primary_button|secondary_button|MenuAction::new)\(\s*"[^"]+"\s*,)\s*\(?\s*(?:format!\(\s*)?"([^"\n]+)"/g;
  for (const [, text] of ui.matchAll(sink)) {
    const plain = text.replace(/\{[^}]*\}/g, "").trim();
    if (!han.test(plain) && /[a-zA-Z]{2}/.test(plain) && !names.has(plain))
      throw Error(path + " 含硬编码英文界面文字 " + text);
  }
}

// English sentences built as errors in the UI crate usually end up in a banner
// or dialog. A string is fine when some translation table already maps it: a
// match arm, a prefix/suffix strip or a ("English", "key") row.
const errorSink = /(?:\bErr\(|\.ok_or\(|ok_or_else\(\|\|\s*|map_err\(\|[^|]*\|\s*|\b(?:bail|anyhow)!\()\s*(?:format!\(\s*)?"((?:[^"\\\n]|\\.)*)"/g;
export function translatedLiterals(sources) {
  const mapped = new Set();
  for (const code of sources) {
    for (const [, text] of code.matchAll(/"((?:[^"\\]|\\.)*)"\s*(?:\|[^=\n]*)?=>/g)) mapped.add(text);
    for (const [, text] of code.matchAll(/\|\s*"((?:[^"\\]|\\.)*)"/g)) mapped.add(text);
    for (const [, text] of code.matchAll(/(?:strip_prefix|strip_suffix|starts_with|ends_with|contains|split_once)\(\s*"((?:[^"\\]|\\.)*)"/g)) mapped.add(text);
    for (const [, text] of code.matchAll(/\(\s*"((?:[^"\\]|\\.)*)"\s*,\s*"[a-z_]+\.[\w.]+"\s*\)/g)) mapped.add(text);
  }
  return mapped;
}
export function englishErrors(path, source, mapped) {
  if (/tests?\.rs$|\/tests?\//.test(path)) return [];
  const code = source.replace(/^\s*\/\/.*$/gm, "").replace(/^#\[cfg\(test\)\]\s*mod \w+\s*\{[\s\S]*?^\}/gm, "");
  const prefixes = [...mapped].map(text => text.trim()).filter(text => text.length > 8);
  const hits = [];
  for (const [, text] of code.matchAll(errorSink)) {
    const plain = text.replace(/\{[^}]*\}/g, "").trim();
    if (han.test(plain) || mapped.has(text) || !/^[A-Z][a-z’']*\s+[A-Za-z]/.test(plain)) continue;
    if (!prefixes.some(prefix => plain.startsWith(prefix))) hits.push(path + " " + text);
  }
  return hits;
}

export function checkNative() {
  const dir = "assets/i18n";
  if (readdirSync(join(root, dir)).join() !== "zh-CN.json") throw Error("只允许简体中文词典");
  const contract = JSON.parse(read("../../scripts/i18n-placeholders.json"));
  const catalog = checkCatalog(read(dir + "/zh-CN.json"), contract);
  const namespaces = new Set(Object.keys(catalog).map(key => key.split(".")[0]));
  const files = readdirSync(join(root, "src"), { recursive: true }).filter(name => name.endsWith(".rs"));
  const sources = new Map(files.map(path => [path, read(join("src", path))]));
  for (const [path, source] of sources) checkSource(path, source, catalog, namespaces);
  // Not enforced yet: existing hits live in files other changes still own.
  // `node scripts/check-i18n.mjs --english-errors` lists them.
  if (process.argv.includes("--english-errors")) {
    const mapped = translatedLiterals(sources.values());
    for (const [path, source] of sources) for (const hit of englishErrors(path, source, mapped)) console.log("英文错误文案 " + hit);
  }
  const bindings = read("src/settings/pages/keybindings.rs");
  for (const [, name] of bindings.matchAll(/\b(?:command|when): "([^"]+)"/g))
    if (!bindings.includes('"' + name + '" =>')) throw Error("快捷键缺少说明 " + name);
  const bundle = read("../../scripts/bundle-native-macos.sh");
  if (!bundle.includes("<key>CFBundleLocalizations</key><array><string>zh-Hans</string></array>") ||
      !bundle.includes("<key>CFBundleDevelopmentRegion</key><string>zh-Hans</string>") ||
      /i18n\/en\.json/.test(bundle)) throw Error("应用包语言配置有误");
  for (const key of ["NSAppleEvents", "NSMicrophone", "NSCamera"]) {
    const prompt = bundle.match(new RegExp(key + "UsageDescription</key><string>([^<]+)"))?.[1];
    if (!prompt || !han.test(prompt)) throw Error("权限提示缺少中文 " + key);
  }
  console.log("简体中文检查通过，" + Object.keys(catalog).length + " 个词条，" + Object.keys(contract).length + " 个模板，" + files.length + " 个 Rust 文件");
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) checkNative();
