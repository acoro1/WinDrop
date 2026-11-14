import { sha256 } from '@noble/hashes/sha2.js';

type Transfer = { id:string; name:string; size:number; done:number; phase:string; direction:string; sha256:string|null; bytesPerSecond:number; etaSeconds:number|null };
type Shared = { id:string; name:string; size:number; sha256:string; mediaType:string };
type RemoteState = { device:{ id:string; name:string; code:string; phase:string }; secure:boolean; blockSize:number; files:Shared[]; transfers:Transfer[] };
const el = (id:string) => document.getElementById(id)!;
const hex = (bytes:Uint8Array) => Array.from(bytes,b=>b.toString(16).padStart(2,'0')).join('');
const size = (n:number) => `${(n/1048576).toFixed(2)} MiB`;
const label:Record<string,string> = {verifying:'Verificando archivo en disco',pending:'Esperando aceptación',ready:'Aceptada',receiving:'Recibiendo',sending:'Enviando',completed:'SHA-256 verificado',rejected:'Rechazada',cancelled:'Cancelada',expired:'Caducada',failed:'Fallida',interrupted:'Interrumpida; puedes reanudar',accepted:'Recepción aceptada',awaiting_verification:'Bytes enviados; verifica el archivo guardado',partial:'Descarga parcial'};
const message = (text:string) => { el('status').textContent=text; };
let invitation=location.hash.slice(1);
history.replaceState(null,'',location.pathname);
let remote:RemoteState|undefined;
let lastFiles='';
const prepared = new Map<string,string>();
const verifying = new Set<string>();
const jobs = new Map<string,{file:File; controller:AbortController; stopped:boolean; running:boolean; row:HTMLElement; text:HTMLElement; progress:HTMLProgressElement}>();

// A dropped Wi-Fi connection must not leave Safari waiting without an end.
async function request<T>(path:string, options:RequestInit={}):Promise<T>{
  const controller=new AbortController();
  const abort=()=>controller.abort();
  if(options.signal?.aborted)abort();
  options.signal?.addEventListener('abort',abort,{once:true});
  const timer=setTimeout(abort,path.endsWith('/complete')?615000:95000);
  try{
    const response=await fetch(path,{...options,signal:controller.signal});
    if(!response.ok)throw new Error(await response.text());
    return response.status===204?undefined as T:await response.json() as T;
  }
  catch(e){if(controller.signal.aborted&&!options.signal?.aborted)throw new Error('Tiempo de conexión agotado. Comprueba la Wi-Fi, la dirección y que Direct siga activo en Windows.');throw e;}
  finally{clearTimeout(timer);options.signal?.removeEventListener('abort',abort);}
}
async function api<T>(path:string,method='GET',body?:unknown,signal?:AbortSignal):Promise<T>{
  return request<T>(path,{method,credentials:'same-origin',headers:{'X-WinDrop':'1',...(body===undefined?{}:{'Content-Type':'application/json'})},body:body===undefined?undefined:JSON.stringify(body),signal});
}
function button(text:string,action:()=>void|Promise<void>){const b=document.createElement('button');b.textContent=text;b.type='button';b.onclick=()=>void Promise.resolve(action()).catch(e=>message(String(e)));return b;}
function detail(text:string){const p=document.createElement('small');p.textContent=text;return p;}
function showFiles(files:Shared[]){
  const key=JSON.stringify(files);if(key===lastFiles)return;lastFiles=key;el('files').replaceChildren();
  if(!files.length)el('files').textContent='El PC todavía no ha compartido archivos.';
  for(const file of files){
    const row=document.createElement('article');const name=document.createElement('strong');name.textContent=file.name;
    row.append(name,detail(`${size(file.size)} · Original sin modificar`),detail(`SHA-256: ${file.sha256}`));
    row.append(button('Preparar descarga',async()=>{
      const t=await api<Transfer>('/api/downloads','POST',{fileId:file.id});prepared.set(file.id,t.id);
      const link=document.createElement('a');link.className='download';link.textContent='Descargar original';link.href=`/download/${t.id}`;link.download=file.name;
      row.querySelectorAll('.download,audio').forEach(x=>x.remove());row.append(link);
      if(file.mediaType.startsWith('audio/'))row.append(button('Escuchar vista previa',()=>{
        const audio=document.createElement('audio');audio.controls=true;audio.preload='none';audio.src=`/download/${t.id}?preview=true`;
        audio.onerror=()=>message('Este navegador no reproduce el formato. Descarga el original; no se convierte.');row.append(audio);
      }));
      message('Recepción aceptada. Pulsa Descargar original; Safari gestiona la ubicación de guardado.');
    }));el('files').append(row);
  }
}
function showTransfers(transfers:Transfer[]){
  // Keep active file selectors intact while the person is choosing a saved file.
  for(const t of transfers){
    let row=document.getElementById(`transfer-${t.id}`);
    if(!row){row=document.createElement('article');row.id=`transfer-${t.id}`;const title=document.createElement('strong');title.textContent=t.name;const info=detail('');info.className='info';const progress=document.createElement('progress');progress.max=1;progress.value=0;
      row.append(title,info,progress,button('Cancelar',async()=>{await api(`/api/${t.direction==='incoming'?'uploads':'downloads'}/${t.id}`,'DELETE');}));
      if(t.direction==='outgoing'){
        const input=document.createElement('input');input.type='file';input.setAttribute('aria-label',`Verificar archivo guardado ${t.name}`);
        input.onchange=async()=>{const file=input.files?.[0];if(!file)return;verifying.add(t.id);try{
          if(file.size!==t.size)throw new Error('El tamaño del archivo guardado no coincide');
          const h=sha256.create();for(let offset=0;offset<file.size;offset+=4*1024*1024){h.update(new Uint8Array(await file.slice(offset,offset+4*1024*1024).arrayBuffer()));message(`Verificando ${file.name}: ${size(offset)} / ${size(file.size)}`);}
          const digest=hex(h.digest());if(digest!==t.sha256)throw new Error('SHA-256 distinto: el archivo no es idéntico');
          await api(`/api/downloads/${t.id}/verify`,'POST',{sha256:digest});message(`${file.name}: identidad binaria SHA-256 confirmada`);
        }catch(e){message(String(e));}finally{verifying.delete(t.id);}};
        const l=document.createElement('label');l.textContent='Verificar archivo descargado ';l.append(input);row.append(l);
      }el('transfers').prepend(row);
    }
    row.querySelector('.info')!.textContent=`${label[t.phase]||t.phase} · ${size(t.done)} / ${size(t.size)} · ${size(t.bytesPerSecond)}/s${t.etaSeconds===null?'':` · ~${t.etaSeconds}s`}`;
    row.querySelector('progress')!.value=t.size?t.done/t.size:0;
    for(const b of row.querySelectorAll('button'))b.disabled=['completed','cancelled','failed','expired','rejected'].includes(t.phase);
  }
}
let refreshing=false;
async function refresh(){
  if(refreshing)return;refreshing=true;
  try{const first=!remote;remote=await api<RemoteState>('/api/state');el('code').textContent=remote.device.code;
    const approved=remote.device.phase==='approved';el('pair').hidden=approved;el('connected').hidden=!approved;
    if(!approved)message('Solicitud enviada. Confirma el código en la ventana de Windows.');
    else {if(first)message('Conectado al PC. Los archivos se transfieren sin conversión.');showFiles(remote.files);showTransfers(remote.transfers);}
  }catch(e){message(`Conexión no disponible: ${String(e)}. Escanea un QR nuevo si la sesión ha caducado.`);}
  finally{refreshing=false;}
}
el('security').textContent=location.protocol==='https:'?'HTTPS: conexión cifrada. Comprueba el nombre del PC y el código de emparejamiento.':'HTTP local sin cifrado: archivos y sesión pueden ser observados o alterados por alguien en la red. Úsalo solo en una red privada de confianza. Para datos sensibles, configura HTTPS en Windows.';
el('connect').onclick=async()=>{
  const connect=el('connect') as HTMLButtonElement;connect.disabled=true;
  try{if(!invitation)throw new Error('Escanea un QR nuevo en Windows');
    const d=await api<RemoteState['device']>('/api/pair','POST',{token:invitation,name:(el('device-name') as HTMLInputElement).value});
    invitation='';el('code').textContent=d.code;(el('connect') as HTMLButtonElement).disabled=true;await refresh();
  }catch(e){message(String(e));connect.disabled=false;}
};
async function runUpload(id:string){
  const job=jobs.get(id)!;if(job.running)return;job.running=true;job.stopped=false;job.controller=new AbortController();
  const signal=job.controller.signal;
  try{
    let status=await api<{transfer:Transfer;prefixSha256:string|null}>(`/api/uploads/${id}`);
    while(['pending','verifying'].includes(status.transfer.phase)){
      if(job.stopped)return;job.text.textContent=status.transfer.phase==='verifying'?'Windows está verificando el archivo en disco...':'Esperando aceptación en Windows…';await new Promise(r=>setTimeout(r,1000));status=await api(`/api/uploads/${id}`);
    }
    if(['rejected','cancelled','expired','failed'].includes(status.transfer.phase))throw new Error(label[status.transfer.phase]);
    if(status.transfer.phase==='completed'){job.text.textContent='Ya completada y verificada';return;}
    let offset=status.transfer.done;const h=sha256.create();
    for(let pos=0;pos<offset;pos+=4*1024*1024){if(job.stopped)return;h.update(new Uint8Array(await job.file.slice(pos,Math.min(pos+4*1024*1024,offset)).arrayBuffer()));job.text.textContent=`Verificando prefijo para reanudar: ${size(pos)}`;}
    if(offset>0&&hex(h.clone().digest())!==status.prefixSha256)throw new Error('Prefijo distinto: selecciona el archivo original; no se reanuda');
    const start=performance.now(),base=offset;
    while(offset<job.file.size){
      if(job.stopped)return;
      const chunk=new Uint8Array(await job.file.slice(offset,offset+4*1024*1024).arrayBuffer());
      const result=await request<{offset:number;prefixSha256:string}>(`/api/uploads/${id}/block?offset=${offset}`,{method:'PUT',credentials:'same-origin',headers:{'X-WinDrop':'1','X-Block-Sha256':hex(sha256(chunk)),'Content-Type':'application/octet-stream'},body:chunk,signal});
      h.update(chunk);offset+=chunk.length;
      if(result.offset!==offset||result.prefixSha256!==hex(h.clone().digest()))throw new Error('El receptor no confirmó el bloque esperado');
      const rate=(offset-base)/Math.max((performance.now()-start)/1000,.001);
      job.progress.value=job.file.size?offset/job.file.size:1;job.text.textContent=`${size(offset)} / ${size(job.file.size)} · ${size(rate)}/s · ~${Math.ceil((job.file.size-offset)/rate)}s`;
    }
    job.text.textContent='Todos los bloques recibidos. Windows está verificando SHA-256 del archivo en disco...';
    const done=await api<Transfer>(`/api/uploads/${id}/complete`,'POST',{sha256:hex(h.digest())},signal);
    job.text.textContent=`Guardado en Windows · SHA-256 ${done.sha256}`;job.progress.value=1;
  }catch(e){job.text.textContent=job.stopped?'Pausada. Puedes reanudar verificando el prefijo.':`Interrumpida: ${String(e)}. Reanuda para verificar el prefijo.`;}
  finally{job.running=false;await refresh();}
}
el('send').onclick=async()=>{
  const files=(el('uploads') as HTMLInputElement).files;if(!files?.length)return;const selected=Array.from(files);
  const b=el('send') as HTMLButtonElement;b.disabled=true;
  try{for(const file of selected){
    const t=await api<Transfer>('/api/uploads','POST',{name:file.name,size:file.size});
    const row=document.createElement('article');const title=document.createElement('strong');title.textContent=file.name;const text=detail('Solicitud enviada');const progress=document.createElement('progress');progress.max=1;progress.value=0;
    const job={file,controller:new AbortController(),stopped:false,running:false,row,text,progress};jobs.set(t.id,job);
    row.append(title,text,progress,button('Pausar',()=>{job.stopped=true;job.controller.abort();}),button('Reanudar',()=>runUpload(t.id)),button('Cancelar y borrar temporal',async()=>{job.stopped=true;job.controller.abort();await api(`/api/uploads/${t.id}`,'DELETE');text.textContent='Cancelada';}));
    el('jobs').append(row);void runUpload(t.id);
  }}catch(e){message(String(e));}finally{b.disabled=false;}
};
// After a reload, reselecting the same file resumes only after a prefix hash check.
el('uploads').addEventListener('change',()=>{
  if(!remote)return;
  for(const file of Array.from((el('uploads') as HTMLInputElement).files||[])){
    const t=remote.transfers.find(t=>t.direction==='incoming'&&t.name===file.name&&t.size===file.size&&['ready','receiving','interrupted'].includes(t.phase));
    if(t&&!jobs.has(t.id)){
      const row=document.createElement('article'),text=detail(`Reanudar ${file.name}`),progress=document.createElement('progress');progress.max=1;
      const job={file,controller:new AbortController(),stopped:false,running:false,row,text,progress};jobs.set(t.id,job);
      row.append(text,progress,button('Reanudar archivo verificado',()=>runUpload(t.id)),button('Pausar',()=>{job.stopped=true;job.controller.abort();}));el('jobs').append(row);
    }
  }
});
window.addEventListener('beforeunload',e=>{if(Array.from(jobs.values()).some(j=>j.running)||verifying.size){e.preventDefault();e.returnValue='';}});
if(invitation)message('Introduce el nombre de este dispositivo y solicita conexión.');else void refresh();
setInterval(()=>{if(!invitation)void refresh();},1000);

document.addEventListener('visibilitychange',()=>{if(!document.hidden&&!invitation)void refresh();});
window.addEventListener('error',()=>message('Error del cliente web. Recarga Safari y comprueba que /client.js se sirve desde Windows.'));
