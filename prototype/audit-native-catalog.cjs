// Factual AST inventory, not code translation or behavioral proof.
// Usage: node audit-native-catalog.cjs TYPESCRIPT_JS UPSTREAM_ROOT METADATA_JSON NATIVE_JSON OUTPUT_JSON
// No upstream module is evaluated or bundled. Relative imports within each
// plugin directory are scanned, along with settings/patch declarations.
const fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto');
const [compiler,upstream,metadata,native,out]=process.argv.slice(2);
if(!out)throw Error('Expected compiler, upstream tree, metadata, registry JSON, output');
const ts=require(path.resolve(compiler));
const sha=s=>crypto.createHash('sha256').update(s).digest('hex');
const raw=fs.readFileSync(metadata);
const expected='aa0990a35ba4d443451c50c5fb00b1351e981ddd2e8a2a9f9e18f4372b439318';
if(sha(raw)!==expected)throw Error('Unexpected catalog asset');
const catalog=JSON.parse(raw);
const registry=JSON.parse(fs.readFileSync(native,'utf8'));
const root=path.join(path.resolve(upstream),'src/plugins');
function resolve(base){return [base,base+'.ts',base+'.tsx',path.join(base,'index.ts'),path.join(base,'index.tsx')].find(f=>fs.existsSync(f)&&fs.statSync(f).isFile());}
function name(n){return n && (ts.isIdentifier(n)||ts.isStringLiteral(n)||ts.isNumericLiteral(n))?n.text:null;}
function prop(o,k){return o.properties?.find(p=>name(p.name)===k);}
function scalar(n){if(!n)return null;if(ts.isStringLiteral(n)||ts.isNumericLiteral(n))return ts.isNumericLiteral(n)?Number(n.text):n.text;if(n.kind===ts.SyntaxKind.TrueKeyword)return true;if(n.kind===ts.SyntaxKind.FalseKeyword)return false;return null;}
function literal(n){if(!n)return null;if(ts.isArrayLiteralExpression(n))return n.elements.map(scalar);return scalar(n);}
const previous=fs.existsSync(out)?JSON.parse(fs.readFileSync(out,'utf8')):null;
const rows=[];
for(const record of catalog){
 const entry=resolve(path.join(root,record.filePath));
 if(!entry)throw Error('Unresolved plugin '+record.name);
 const directory=path.join(root,record.filePath);
 const boundary=fs.existsSync(directory)&&fs.statSync(directory).isDirectory()?directory:null;
 const imports=new Map(), settings=new Map(), props=new Set(), flux=new Set(), contextMenus=new Set(), files=new Map(), risks=new Set(), dependencies=new Set(record.dependencies??[]);
 let patchCount=0, commandCount=0, declarations=0, parseErrors=0, jsx=false;
 function scan(file){
   if(files.has(file))return;
   const bytes=fs.readFileSync(file);files.set(file,sha(bytes));
   if(!/\.tsx?$/.test(file))return;
   const ast=ts.createSourceFile(file,bytes.toString('utf8'),ts.ScriptTarget.Latest,true,file.endsWith('.tsx')?ts.ScriptKind.TSX:ts.ScriptKind.TS);
   parseErrors+=ast.parseDiagnostics.length;
   function visit(n){
     if(ts.isImportDeclaration(n)&&ts.isStringLiteral(n.moduleSpecifier)){
       const spec=n.moduleSpecifier.text;
       const clause=n.importClause;
       if(!clause?.isTypeOnly){
         const symbols=imports.get(spec)??new Set();
         if(clause?.name)symbols.add('default');
         if(clause?.namedBindings){
           if(ts.isNamedImports(clause.namedBindings)){for(const x of clause.namedBindings.elements)if(!x.isTypeOnly)symbols.add(x.propertyName?.text??x.name.text);}
           else symbols.add('*');
         }
         if(symbols.size||!clause)imports.set(spec,symbols);
       }
       if(boundary&&spec.startsWith('.')){
         const candidate=resolve(path.resolve(path.dirname(file),spec));
         if(candidate&&candidate.startsWith(boundary+path.sep))scan(candidate);
       }
     }
     if(ts.isJsxElement(n)||ts.isJsxSelfClosingElement(n)||ts.isJsxFragment(n))jsx=true;
     if(ts.isCallExpression(n)&&ts.isIdentifier(n.expression)&&n.arguments.length){
       const id=n.expression.text, arg=n.arguments[0];
       if(id==='definePlugin'&&ts.isObjectLiteralExpression(arg)){
         declarations++;
         for(const p of arg.properties){const key=name(p.name);if(key)props.add(key);}
         for(const [key,set] of [['flux',flux],['contextMenus',contextMenus]]){
           const p=prop(arg,key);
           if(p?.initializer&&ts.isObjectLiteralExpression(p.initializer))for(const x of p.initializer.properties){const k=name(x.name);if(k)set.add(k);}
         }
         const patches=prop(arg,'patches')?.initializer;
         if(patches&&ts.isArrayLiteralExpression(patches))patchCount+=patches.elements.length;
         const commands=prop(arg,'commands')?.initializer;
         if(commands&&ts.isArrayLiteralExpression(commands))commandCount+=commands.elements.length;
         const deps=prop(arg,'dependencies')?.initializer;
         if(deps&&ts.isArrayLiteralExpression(deps))for(const d of deps.elements){const v=scalar(d);if(typeof v==='string')dependencies.add(v);}
       }
       if(id==='definePluginSettings'&&ts.isObjectLiteralExpression(arg)){
         for(const p of arg.properties){
           const k=name(p.name),v=p.initializer;if(!k||!v||!ts.isObjectLiteralExpression(v))continue;
           const typ=prop(v,'type')?.initializer;
           const d=prop(v,'default')?.initializer;
           const opts=prop(v,'options')?.initializer;
           const def={key:k,type:typ&&ts.isPropertyAccessExpression(typ)?typ.name.text:scalar(typ),default:literal(d),default_dynamic:!!d&&literal(d)===null&&d.kind!==ts.SyntaxKind.NullKeyword,flags:v.properties.map(p=>name(p.name)).filter(Boolean).sort()};
           if(opts&&ts.isArrayLiteralExpression(opts))def.options=opts.elements.filter(ts.isObjectLiteralExpression).map(o=>scalar(prop(o,'value')?.initializer));
           settings.set(k,def);
         }
       }
     }
     if(ts.isIdentifier(n)&&['fetch','XMLHttpRequest','WebSocket','setTimeout','setInterval','VencordNative','document','window','localStorage','indexedDB','navigator'].includes(n.text))risks.add(n.text);
     ts.forEachChild(n,visit);
   }
   visit(ast);
 }
 scan(entry);
 // Include plugin-local source files not reached by static relative imports
 // (e.g. separate native.ts and dynamically imported UI modules).
 if(boundary){
   const walk=d=>{for(const e of fs.readdirSync(d,{withFileTypes:true})){const p=path.join(d,e.name);if(e.isDirectory())walk(p);else if(/\.tsx?$/.test(e.name)&&!e.name.endsWith('.d.ts'))scan(p);}};
   walk(boundary);
 }
 if(!declarations)throw Error('Plugin declaration not found: '+record.name);
 const impl=registry.find(p=>p.vencord===record.name);
 const upstreamSettings=[...settings.values()].sort((a,b)=>a.key.localeCompare(b.key));
 const nativeKeys=new Set(impl?.settings.map(x=>x.key)??[]);
 const missingSettings=upstreamSettings.filter(x=>!nativeKeys.has(x.key)).map(x=>x.key);
 rows.push({name:record.name,target:record.target??'any',required:!!record.required,tags:record.tags??[],source:path.relative(root,entry),source_files:[...files].map(([file,sha256])=>({path:path.relative(root,file),sha256})).sort((a,b)=>a.path.localeCompare(b.path)),
   upstream:{properties:[...props].sort(),imports:[...imports].map(([module,symbols])=>({module,symbols:[...symbols].sort()})).sort((a,b)=>a.module.localeCompare(b.module)),settings:upstreamSettings,dependencies:[...dependencies].sort(),flux:[...flux].sort(),context_menus:[...contextMenus].sort(),patches_declared:patchCount,commands_declared:commandCount,has_patches:!!record.hasPatches,has_commands:!!record.hasCommands,jsx,host_api_indicators:[...risks].sort(),parse_errors:parseErrors},
   native:impl??null,missing_same_name_settings:missingSettings,status:impl?'partial_unverified':'unsupported',parity_evidence:[],live_evidence:[]});
}
for(const row of rows){
 const old=previous?.plugins?.find(p=>p.name===row.name);
 if(old&&JSON.stringify(old.source_files)===JSON.stringify(row.source_files)&&JSON.stringify(old.native)===JSON.stringify(row.native)){
   row.parity_evidence=old.parity_evidence??[];
   row.live_evidence=old.live_evidence??[];
   row.status=old.status==='complete'&&row.parity_evidence.length&&row.live_evidence.length?'complete':row.status;
 }
}
rows.sort((a,b)=>a.name.localeCompare(b.name,'en'));
if(rows.length!==174||new Set(rows.map(x=>x.name)).size!==174)throw Error('Catalog count mismatch');
fs.writeFileSync(out,JSON.stringify({schema:1,source_commit:'cc016948815d3eec824860949d1a53d7d428a807',source_provenance:'Last main commit preceding asset upload; all catalog paths resolve; exact build provenance not independently established.',metadata_sha256:expected,typescript_version:ts.version,method:'Static AST inventory. Dynamic settings and dependencies require manual review. No plugin is certified by static analysis.',plugins:rows},null,2)+'\n');
console.log(JSON.stringify({entries:rows.length,source_files:rows.reduce((a,x)=>a+x.source_files.length,0),native:rows.filter(x=>x.native).length,complete:0,parse_errors:rows.reduce((a,x)=>a+x.upstream.parse_errors,0),jsx:rows.filter(x=>x.upstream.jsx).length,patches:rows.filter(x=>x.upstream.has_patches).length,settings:rows.reduce((a,x)=>a+x.upstream.settings.length,0)},null,2));
