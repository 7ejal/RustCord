const {execFileSync} = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const dir=fs.mkdtempSync(path.join(os.tmpdir(),'rc-ts-test-'));
try {
  const p=path.join(dir,'example.ts');
  fs.writeFileSync(p,"import definePlugin from '@utils/types';\nexport default definePlugin({name:'Example',onBeforeMessageSend(_id:string,m:{content:string}){m.content=m.content.toUpperCase()}});");
  const output=execFileSync(process.execPath,[path.join(__dirname,'strip-vencord-types.cjs'),p],{encoding:'utf8'});
  if (!output.includes('export default definePlugin') || output.includes('_id:string') || output.includes('content:string')) throw Error('Type stripping failed');
  fs.writeFileSync(p,'throw new Error("must not execute");');
  if (!execFileSync(process.execPath,[path.join(__dirname,'strip-vencord-types.cjs'),p],{encoding:'utf8'}).includes('must not execute')) throw Error('Source not preserved');
  console.log('2 offline TypeScript erasure checks passed');
} finally {fs.rmSync(dir,{recursive:true,force:true});}
