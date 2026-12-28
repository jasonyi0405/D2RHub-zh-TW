import { build } from 'esbuild';
import path from 'node:path';
const root = path.resolve(import.meta.dirname, '../..');
await build({
  entryPoints: [path.join(root, 'src/localization/offline.ts')],
  bundle: true, minify: true, format: 'iife', platform: 'browser', target: 'es2021',
  outfile: path.join(root, 'docs/zh-tw-offline.js'),
  legalComments: 'eof', supported: { 'inline-script': false },
});
