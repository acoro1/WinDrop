// Capture only owned validation targets. Hide the local path in the DOM for privacy.
import {mkdir,writeFile} from 'node:fs/promises';
async function connect(port,origin){
  const pages=await(await fetch(`http://127.0.0.1:${port}/json/list`)).json();
  const page=pages.find(p=>p.type==='page'&&(!origin||p.url.startsWith(origin)));
  if(!page)throw Error('Owned validation target missing');
  const ws=new WebSocket(page.webSocketDebuggerUrl);await new Promise((resolve,reject)=>{ws.onopen=resolve;ws.onerror=reject;});
  let next=0;const waiting=new Map();
  ws.onmessage=e=>{const m=JSON.parse(e.data);if(m.id){const p=waiting.get(m.id);waiting.delete(m.id);m.error?p.reject(Error(m.error.message)):p.resolve(m.result);}};
  return {close:()=>ws.close(),call:(method,params={})=>new Promise((resolve,reject)=>{const id=++next;waiting.set(id,{resolve,reject});ws.send(JSON.stringify({id,method,params}));})};
}
await mkdir('docs/images',{recursive:true});
const desktop=await connect(Number(process.env.WINDROP_CDP_PORT||9225),'http://tauri.localhost/');
try{
  await desktop.call('Runtime.evaluate',{expression:"document.getElementById('direct-folder-path').style.visibility='hidden'"});
  const shot=await desktop.call('Page.captureScreenshot',{format:'png'});
  await writeFile('docs/images/windows-direct.png',Buffer.from(shot.data,'base64'));
}finally{
  await desktop.call('Runtime.evaluate',{expression:"document.getElementById('direct-folder-path').style.visibility=''"});desktop.close();
}
const mobile=await connect(9224);
try{const shot=await mobile.call('Page.captureScreenshot',{format:'png'});await writeFile('docs/images/browser-client.png',Buffer.from(shot.data,'base64'));}finally{mobile.close();}
console.log('Captured actual WebView2/Edge test UI; desktop receive path hidden for privacy. This is not physical Safari.');
