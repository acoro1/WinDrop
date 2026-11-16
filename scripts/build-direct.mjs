import { build } from 'esbuild';
import { readFile, writeFile } from 'node:fs/promises';
const result=await build({entryPoints:['web-direct/client.ts'],outfile:'src-tauri/web/client.js',bundle:true,minify:true,target:['safari15','chrome100','firefox100'],format:'iife',legalComments:'eof',write:false});
const generated=result.outputFiles[0].text;
const previous=await readFile('src-tauri/web/client.js','utf8').then(s=>s.replaceAll('\r\n','\n')).catch(()=>null);
if(previous!==generated){
  if(process.argv.includes('--check'))throw new Error('Regenerate the Direct browser client with node scripts/build-direct.mjs');
  await writeFile('src-tauri/web/client.js',generated);
}
const template=(await readFile('web-direct/index.html','utf8')).replaceAll('\r\n','\n');
const css=(await readFile('shared/theme.css','utf8')).replaceAll('\r\n','\n');
const html=template.replace('/* THEME_CSS */',css);
const previousHtml=await readFile('src-tauri/web/index.html','utf8').then(s=>s.replaceAll('\r\n','\n')).catch(()=>null);
if(previousHtml!==html){
  if(process.argv.includes('--check'))throw new Error('Regenerate the Direct HTML with node scripts/build-direct.mjs');
  await writeFile('src-tauri/web/index.html',html);
}
