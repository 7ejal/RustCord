// Offline source-only TypeScript erasure, never imports/evaluates the plugin.
// Node 22.13+ required. JSX, enums requiring transformation, and unsupported
// imports are intentionally not repaired.
const fs = require('node:fs');
const {stripTypeScriptTypes} = require('node:module');
if (process.argv.length !== 3 || !process.argv[2].endsWith('.ts')) {
  console.error('Usage: node strip-vencord-types.cjs local-plugin.ts > local-plugin.mjs');
  process.exit(1);
}
const file = process.argv[2];
if (fs.statSync(file).size > 65536) throw Error('Plugin source exceeds 64 KiB');
process.stdout.write(stripTypeScriptTypes(fs.readFileSync(file,'utf8'),{mode:'strip'}));
