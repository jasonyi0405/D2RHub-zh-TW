// AST-based adapter for upstream bilingual UI entry points. Source literals stay intact.
import fs from 'node:fs';
import path from 'node:path';
import ts from 'typescript';
const root = path.resolve(import.meta.dirname, '../..');
const han = /[\u3400-\u9fff]/;
const read = file => fs.readFileSync(path.join(root, file), 'utf8').replace(/\r\n/g, '\n');
function save(file, source) {
  const target = path.join(root, file);
  const old = fs.readFileSync(target, 'utf8');
  fs.writeFileSync(target, old.includes('\r\n') ? source.replace(/\n/g, '\r\n') : source);
}
function template(node, source) {
  if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) return { text: node.text, values: [] };
  if (!ts.isTemplateExpression(node)) return null;
  let text = node.head.text;
  const values = node.templateSpans.map((span, index) => {
    text += `{${index}}${span.literal.text}`;
    return span.expression.getText(source);
  });
  return { text, values };
}
function call(name, value) {
  return `${name}(${JSON.stringify(value.text)}${value.values.length ? ', { ' + value.values.map((v,i) => `${JSON.stringify(String(i))}: ${v}`).join(', ') + ' }' : ''})`;
}
const modules = [
  ['src/components/accounts/SteamAccountDialog.tsx', 'SteamAccountDialog'],
  ['src/components/accounts/SteamPathField.tsx', 'SteamPathField', 'language'],
  ['src/components/config/BrowserPathField.tsx', 'BrowserPathField', 'language'],
  ['src/components/config/DetectedPathButton.tsx', 'DetectedPathButton', 'language'],
  ['src/pages/SetupWizard.tsx', 'SetupWizard'],
  ['src/features/settings/panels/HubModSettings.tsx', 'HubModSettings'],
  ['src/features/windowLayouts/WindowLayoutPanel.tsx', 'WindowLayoutPanel'],
  ['src/features/windowLayouts/WindowLayoutQuickControls.tsx', 'WindowLayoutQuickControls'],
  ['src/features/windowLayouts/LayoutCanvas.tsx', 'LayoutCanvas'],
  ['src/features/windowLayouts/CaptureWindowPositionButton.tsx', 'CaptureWindowPositionButton'],
  ['src/components/dashboard/MiniDashboard.tsx', 'MiniDashboard'],
  ['src/components/dashboard/AccountGrid.tsx', 'AccountGrid'],
  ['src/components/dashboard/AccountGrid.tsx', 'AccountGridLoading'],
  ['src/components/dashboard/AccountGrid.tsx', 'AccountReadNotice'],
  ['src/components/dashboard/LaunchButton.tsx', 'LaunchButton'],
  ['src/components/dashboard/MainActionBar.tsx', 'HiddenTargets'],
  ['src/components/dashboard/MainActionBar.tsx', 'MainActionBar'],
  ['src/components/Launch/LaunchProgress.tsx', 'LaunchActivity', 'props.language'],
  ['src/components/Launch/LaunchProgress.tsx', 'LaunchProgressView', 'language'],
  ['src/pages/Overlay.tsx', 'Overlay'],
  ['src/components/dashboard/LaunchGroupEditor.tsx', 'LaunchGroupEditor'],
  ['src/features/settings/panels/ModBatchPanel.tsx', 'ModBatchPanel', 'workflow.language'],
  ['src/pages/AboutModal.tsx', 'AboutModal', 'language'],
  ['src/components/dashboard/RoomAutomationQuickEdit.tsx', 'RoomAutomationQuickEdit'],
  ['src/features/settings/panels/MaintenancePanel.tsx', 'MaintenancePanel'],
  ['src/components/dashboard/LaunchGroupPanel.tsx', 'LaunchGroupPanel', 'config?.app_language'],
  ['src/features/pet/PetWardrobePanel.tsx', 'PetWardrobePanel'],
  ['src/features/settings/panels/ModCatalogEntry.tsx', 'ModCatalogEntry'],
  ['src/features/settings/panels/AppearancePanel.tsx', 'AppearancePanel', 'draft.app_language'],
  ['src/features/settings/panels/AccountsPanel.tsx', 'AccountsPanel'],
  ['src/features/settings/panels/ShortcutsPanel.tsx', 'ShortcutsPanel', 'config.app_language'],
  ['src/features/settings/panels/PathsPanel.tsx', 'InstallationProfileFields', 'config.app_language'],
  ['src/features/settings/panels/PathsPanel.tsx', 'PathsPanel', 'config.app_language'],
  ['src/features/settings/panels/OverlayPanel.tsx', 'OverlayPanel', 'config.app_language'],
  ['src/features/settings/panels/AutomationPanel.tsx', 'AutomationPanel', 'config.app_language'],
  ['src/features/settings/panels/ExternalRecognitionTarget.tsx', 'ExternalRecognitionTarget', 'config.app_language'],
  ['src/features/settings/panels/LaunchStrategyPanel.tsx', 'LaunchStrategyPanel', 'config.app_language'],
  ['src/features/settings/panels/PetPanel.tsx', 'PetPanel', 'config.app_language'],
  ['src/features/settings/panels/HostileRestartSettings.tsx', 'HostileRestartSettings', 'config.app_language'],
  ['src/features/settings/panels/VisualRecognitionSettings.tsx', 'VisualRecognitionSettings', 'language'],
  ['src/features/settings/panels/ModCatalogManager.tsx', 'ModCatalogManager', 'language'],
  ['src/features/settings/panels/ModResourceLibrary.tsx', 'ModResourceLibrary'],
  ['src/features/modResources/ModResourceCard.tsx', 'ModResourceCard'],
  ['src/features/modResources/VisionResourceCard.tsx', 'VisionResourceCard'],
  ['src/features/mods/workflow/ModWorkspace.tsx', 'ModWorkspace', 'workflow.language'],
  ['src/features/settings/panels/ModProcessingPanel.tsx', 'ModProcessingPanel', 'workflow.language'],
  ['src/features/settings/panels/ModProcessorStatus.tsx', 'ModProcessorStatus'],
  ['src/features/settings/panels/NavigationChoice.tsx', 'NavigationChoice', 'language'],
  ['src/features/settings/panels/RoomToolProcessingOptions.tsx', 'RoomToolProcessingOptions'],
  ['src/features/settings/panels/ModFeatureChoice.tsx', 'ModFeatureChoice'],
  ['src/features/settings/useShortcutBindingController.ts', 'useShortcutBindingController', 'config?.app_language'],
];
for (const [file, component, language] of modules) {
  let source = read(file);
  const tree = ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true);
  const entry = tree.statements.find(node => ts.isFunctionDeclaration(node) && node.name?.text === component);
  if (!entry?.body) throw new Error(`Module structure changed: ${file} / ${component}`);
  const hasHook = /const tw = useChineseUiCopy\(/.test(entry.body.getText(tree));
  const edits = [];
  function visit(node) {
    if (ts.isConditionalExpression(node) && /^(english|isEnglish|useEnglish|en)$/.test(node.condition.getText(tree))) {
      const value = template(node.whenFalse, tree);
      if (value && han.test(value.text)) {
        edits.push([node.whenFalse.getStart(tree), node.whenFalse.end, call('tw', value)]);
        ts.forEachChild(node.whenTrue, visit);
        return;
      }
    }
    ts.forEachChild(node, visit);
  }
  visit(entry.body);
  if (!edits.length) continue;
  if (!hasHook) edits.push([entry.body.getStart(tree) + 1, entry.body.getStart(tree) + 1, `\n  const tw = useChineseUiCopy(${language ?? ''});`]);
  for (const [start,end,text] of edits.sort((a,b) => b[0]-a[0])) source = source.slice(0,start)+text+source.slice(end);
  if (!source.includes('import { useChineseUiCopy }')) {
    const relative = path.relative(path.dirname(file), 'src/localization/useUiCopy').replaceAll('\\', '/');
    source = `import { useChineseUiCopy } from "${relative}";\n` + source;
  }
  save(file,source);
  console.log(`${component}: ${edits.length - (hasHook ? 0 : 1)} explicit copy branches`);
}
// Module-owned formatter functions: translate their template before inserting data.
for (const file of ['src/features/roomAutomation/copy.ts','src/features/settings/panels/ModCatalogManager.tsx']) {
  let source = read(file);
  if (source.includes('/* zh-TW formatters */')) continue;
  const tree = ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true);
  const variable = file.endsWith('/copy.ts') ? 'ROOM_AUTOMATION_COPY' : 'COPY';
  let initializer;
  function find(node) {
    if (ts.isVariableDeclaration(node) && node.name.getText(tree) === variable) initializer=node.initializer;
    ts.forEachChild(node, find);
  }
  find(tree);
  if (!initializer || !ts.isCallExpression(initializer) || initializer.expression.getText(tree) !== 'withTaiwanLocale') throw new Error(`Copy structure changed: ${file}`);
  const chinese=initializer.arguments[0].properties.find(p => p.name?.text === 'zh-CN')?.initializer;
  if (!chinese || !ts.isObjectLiteralExpression(chinese)) throw new Error(`Missing Chinese copy: ${file}`);
  const overrides=[];
  for (const property of chinese.properties) {
    if (!ts.isPropertyAssignment(property) || !ts.isArrowFunction(property.initializer)) continue;
    const fn=property.initializer;
    const value=template(fn.body,tree);
    if (!value) throw new Error(`Formatter needs manual review: ${file}/${property.name.getText(tree)}`);
    const values=value.values.map((v,i) => `${JSON.stringify(String(i))}: ${han.test(v) ? `toTaiwan(${v})` : v}`);
    overrides.push(`  ${property.name.getText(tree)}: (${fn.parameters.map(p=>p.getText(tree)).join(', ')}) => uiCopy(${JSON.stringify(value.text)}, "", "zh-TW", { ${values.join(', ')} })`);
  }
  if (!overrides.length) throw new Error(`Expected formatters missing: ${file}`);
  const position=initializer.arguments.end;
  source=source.slice(0,position)+', /* zh-TW formatters */ {\n'+overrides.join(',\n')+'\n}'+source.slice(position);
  const rel=file.includes('/panels/') ? '../../../' : '../../';
  source=`import { uiCopy${overrides.some(v=>v.includes('toTaiwan(')) ? ', toTaiwan' : ''} } from "${rel}localization/locale";\n`+source;
  save(file,source);
}
