// Collect constant UI copy and template fragments; never convert runtime data.
import fs from 'node:fs';
import path from 'node:path';
import ts from 'typescript';
import { JSDOM } from 'jsdom';

const root = path.resolve(import.meta.dirname, '../..');
const strings = new Set();
const templates = new Map();
const han = /[\u3400-\u9fff]/;
function add(value) {
  if (han.test(value)) strings.add(value.trim());
}
function parse(source, file) {
  const tree = ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true);
  function visit(node) {
    if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) add(node.text);
    if (ts.isJsxText(node)) add(node.text.replace(/\s+/g, ' '));
    if (ts.isTemplateExpression(node)) {
      const parts = [node.head.text, ...node.templateSpans.map(span => span.literal.text)];
      if (han.test(parts.join(''))) templates.set(JSON.stringify(parts), parts);
    }
    // Explicit copy calls still define templates for legacy/native consumers.
    // Register fragments, never the interpolated private value or arbitrary data strings.
    if (ts.isCallExpression(node) && /^(uiCopy|tw|text|t)$/.test(node.expression.getText(tree))) {
      const source = node.arguments[0];
      if (source && ts.isStringLiteral(source)) {
        const parts = source.text.split(/\{[\w.-]+\}/);
        if (parts.length > 1 && han.test(parts.join(''))) templates.set(JSON.stringify(parts), parts);
      }
    }
    ts.forEachChild(node, visit);
  }
  visit(tree);
}
function walk(directory) {
  for (const entry of fs.readdirSync(directory, { withFileTypes: true })) {
    const file = path.join(directory, entry.name);
    if (entry.isDirectory() && entry.name !== 'localization') walk(file);
    else if (/\.(ts|tsx)$/.test(file) && !/\.test\.|visual-audit/.test(file)) parse(fs.readFileSync(file, 'utf8'), file);
  }
}
walk(path.join(root, 'src'));
function rust(directory) {
  for (const entry of fs.readdirSync(directory, { withFileTypes: true })) {
    const file = path.join(directory, entry.name);
    if (entry.isDirectory()) { rust(file); continue; }
    if (!file.endsWith('.rs') || /(?:^|[_-])tests?\.rs$/i.test(entry.name)) continue;
    const source = fs.readFileSync(file, 'utf8').split(/\n#\[cfg\(test\)\]\s*\nmod tests\b/)[0];
    // Consume char literals first: an unmatched '"' would shift every later string.
    const tokens = /'(?:\\[^']+|\\'|[^\\'])'|r(#{0,8})"([\s\S]*?)"\1|"(?:\\[\s\S]|[^"\\])*"/g;
    for (const token of source.matchAll(tokens)) {
      if (token[0][0] === "'") continue;
      let value;
      try { value = token[2] ?? JSON.parse(token[0].replace(/\\u\{([\da-f]+)\}/gi, (_, code) => String.fromCodePoint(parseInt(code, 16)))); }
      catch { continue; }
      add(value);
      // Rust format! arguments are data. Only convert their constant fragments.
      const parts = value.split(/(?<!\{)\{[^{}]*\}(?!\})/);
      if (parts.length > 1 && han.test(parts.join(''))) templates.set(JSON.stringify(parts), parts);
    }
  }
}
rust(path.join(root, 'src-tauri/src'));
function addDocument(document) {
  add(document.title);
  const walker = document.createTreeWalker(document.body, 4);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (!node.parentElement?.closest('script,style,code,pre')) add(node.textContent);
  }
  for (const element of document.querySelectorAll('[title],[placeholder],[aria-label],[alt]')) {
    for (const attr of ['title','placeholder','aria-label','alt']) add(element.getAttribute(attr) ?? '');
  }
}
for (const name of ['stats.html', 'user-guide.html']) {
  const document = new JSDOM(fs.readFileSync(path.join(root, 'docs', name), 'utf8')).window.document;
  addDocument(document);
  for (const script of document.querySelectorAll('script:not([src])')) parse(script.textContent, `${name}.js`);
}
// The figures are mounted by an offline script after the guide step is selected.
// Collect their rendered text and SVG attributes, which are absent from the HTML.
const guideFigures = new JSDOM('', { runScripts: 'outside-only' });
const guideSource = fs.readFileSync(path.join(root, 'docs/guide-images/guide-figures.js'), 'utf8');
guideFigures.window.document.body.innerHTML = guideFigures.window.eval(guideSource
  + '\nObject.keys(GUIDE_FIGURES).map(key => guideFigureMarkup(key)).join("");');
addDocument(guideFigures.window.document);
guideFigures.window.close();
const data = JSON.stringify({ strings: [...strings].sort(), templates: [...templates.values()].sort((a,b) => JSON.stringify(a).localeCompare(JSON.stringify(b), 'en')) }, null, 2) + '\n';
const target = path.join(root, 'src/localization/legacyCatalog.json');
if (process.argv.includes('--check')) {
  if (fs.readFileSync(target, 'utf8').replace(/\r\n/g, '\n') !== data) throw new Error('UI source changed: run npm run sync:zh-tw and review the catalog diff.');
} else fs.writeFileSync(target, data);
console.log(`zh-TW catalog: ${strings.size} constants, ${templates.size} templates`);
