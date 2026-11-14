import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';

type Settings={destination:string;quotaBytes:number;tlsCert:string|null;tlsKey:string|null;hostname:string};
type Device={id:string;name:string;code:string;phase:string;expiresAt:number};
type Transfer={id:string;peerId:string;name:string;direction:string;size:number;done:number;phase:string;sha256:string|null;bytesPerSecond:number;etaSeconds:number|null;error:string|null};
type Shared={id:string;name:string;size:number;sha256:string};
type State={running:boolean;starting:boolean;origin:string|null;listenAddress:string|null;requestsReceived:number;remoteRequestsReceived:number;lastRemoteAddress:string|null;url:string|null;qrSvg:string|null;pairingExpiresAt:number;secure:boolean;settings:Settings;devices:Device[];files:Shared[];transfers:Transfer[];history:Transfer[];logs:{at:number;event:string;detail:string}[]};
const phase:Record<string,string>={verifying:'Verificando archivo en disco',pending:'Pendiente de aceptación',approved:'Conectado',ready:'Aceptada; esperando bloques',receiving:'Recibiendo',sending:'Enviando',accepted:'Aceptada por el navegador',completed:'Completada · SHA-256 verificado',cancelled:'Cancelada',rejected:'Rechazada',expired:'Caducada',failed:'Fallida',interrupted:'Interrumpida; permite reanudar',awaiting_verification:'Enviada; pendiente de verificar archivo guardado',partial:'Descarga parcial'};
const size=(n:number)=>`${(n/1048576).toLocaleString('es-ES',{maximumFractionDigits:2})} MiB`;

export function mountDirect(container:HTMLElement,isActive:()=>boolean){
  container.innerHTML=`<section class="panel"><div class="panel-heading"><h2>WinDrop Direct</h2><span id="direct-state" class="state">Detenido</span></div><p>Comparte archivos originales con Safari, Chrome o Firefox en la misma red. No requiere AWDL ni una aplicación en el móvil.</p>
  <div class="capture-row"><label>Interfaz local <select id="direct-interface" aria-label="Interfaz LAN"></select></label><label>Puerto <input id="direct-port" type="number" min="0" max="65535" value="29876"></label><button id="direct-start" class="primary">Iniciar Direct</button><button id="direct-stop" class="tiny" disabled>Detener y revocar</button></div>
  <p id="direct-network" role="status"></p><button id="direct-probe" class="tiny" disabled>Comprobar desde Windows</button><p id="direct-probe-result" role="status"></p><button id="direct-copy" class="tiny" disabled>Copiar dirección para Safari</button><p class="security-note">HTTP local no cifra archivos ni sesiones. Úsalo solo en una red privada de confianza. HTTPS requiere un certificado que Safari ya confíe. Para conectar sin instalar certificados, usa HTTP con consentimiento en una red de confianza. WinDrop no evita las comprobaciones del navegador.</p>
  <label class="check-line"><input id="direct-plaintext" type="checkbox"> Permitir HTTP sin cifrado en esta red de confianza</label><p id="direct-message" role="status" aria-live="polite"></p>
  <div class="direct-connect"><div id="direct-qr"></div><div><h3>Conectar un dispositivo</h3><p id="direct-url" class="direct-url">Inicia el servidor y escanea el QR con la cámara del móvil.</p><small id="direct-expiry"></small><button id="direct-rotate" class="tiny" disabled>Nuevo QR temporal</button><p>La invitación dura dos minutos y se consume una vez. Comprueba el código en ambas pantallas antes de aprobar.</p></div></div></section>
  <div class="layout"><section class="panel"><h2>Dispositivos</h2><div id="direct-devices" aria-live="polite"></div></section><section class="panel"><h2>Archivos compartidos</h2><button id="direct-choose" class="droparea"><span class="big">⇧</span><strong>Seleccionar o arrastrar archivos</strong><small>Audio, proyectos y cualquier binario. Sin conversiones.</small></button><button id="direct-clear" class="tiny">Retirar selección</button><div id="direct-files"></div></section></div>
  <section class="panel"><h2>Transferencias</h2><p>Las recepciones requieren aceptación. Las descargas usan el gestor del navegador: solo se muestran verificadas cuando el destinatario comprueba el archivo guardado.</p><div id="direct-transfers" aria-live="polite"></div></section>
  <section class="panel"><h2>Historial local</h2><div id="direct-history"></div></section>
  <section class="panel"><h2>Configuración</h2><p>Detén Direct para cambiar la carpeta, cuota o HTTPS.</p><label>Carpeta de recepción <input id="direct-destination" readonly></label><button id="direct-folder" class="tiny">Elegir carpeta</button><label>Cuota simultánea de recepción (GiB; 0 = espacio libre disponible) <input id="direct-quota" type="number" min="0" value="0"></label><details><summary>HTTPS con certificado de confianza</summary><p>Selecciona una cadena de certificados PEM y su clave privada PEM. El nombre o IP del QR debe figurar en el certificado. Si usas CA propia, tendrás que instalarla y habilitar su confianza en iOS manualmente. No se instala ninguna CA automáticamente.</p><label>Nombre DNS local del certificado (vacío = IP seleccionada) <input id="direct-hostname" placeholder="pc.ejemplo.local"></label><button id="direct-cert" class="tiny">Certificado PEM</button><button id="direct-key" class="tiny">Clave PEM</button><button id="direct-http" class="tiny">Usar HTTP explícito</button><small id="direct-tls-files"></small></details><button id="direct-save" class="primary">Guardar configuración</button><details><summary>Registro técnico local</summary><pre id="direct-logs"></pre></details></section>`;
  const el=(id:string)=>container.querySelector<HTMLElement>(`#${id}`)!;
  let state:State|undefined,settings:Settings|undefined,lastQr='',busy=false,lastView='',probeBusy=false;
  const announced=new Set<string>();
  const msg=(text:string)=>{el('direct-message').textContent=text;};
  function action(text:string,fn:()=>Promise<unknown>){const b=document.createElement('button');b.className='tiny';b.textContent=text;b.onclick=()=>void fn().then(()=>refresh()).catch(e=>msg(String(e)));return b;}
  function line(text:string){const div=document.createElement('div');div.className='adapter';div.textContent=text;return div;}
  async function refresh(){
    try{state=await invoke<State>('direct_status');
      if(!settings){settings={...state.settings};(el('direct-destination') as HTMLInputElement).value=settings.destination;(el('direct-quota') as HTMLInputElement).value=String(settings.quotaBytes/1073741824);(el('direct-hostname') as HTMLInputElement).value=settings.hostname;showTls();}
      el('direct-state').textContent=state.starting?'Preparando servidor...':state.running?(state.secure?'HTTPS activo':'HTTP local activo'):'Detenido';
      (el('direct-stop') as HTMLButtonElement).disabled=!(state.running||state.starting);
      (el('direct-rotate') as HTMLButtonElement).disabled=!state.running;
      (el('direct-probe') as HTMLButtonElement).disabled=!state.running||probeBusy;
      if(!state.running)el('direct-probe-result').textContent='';
      if(state.running&&state.listenAddress){const [address,port]=state.listenAddress.split(':');(el('direct-interface') as HTMLSelectElement).value=address;(el('direct-port') as HTMLInputElement).value=port;}
      for(const id of ['direct-start','direct-interface','direct-port','direct-folder','direct-save','direct-cert','direct-key','direct-http','direct-hostname','direct-quota'])(el(id) as HTMLInputElement).disabled=state.running||state.starting;
      if(lastQr!==(state.qrSvg||'')){lastQr=state.qrSvg||'';el('direct-qr').replaceChildren();if(lastQr){const img=document.createElement('img');img.alt='QR temporal de emparejamiento WinDrop';img.width=224;img.height=224;img.src=`data:image/svg+xml;charset=utf-8,${encodeURIComponent(lastQr)}`;el('direct-qr').append(img);}}
      el('direct-url').textContent=state.url|| (state.running?'Invitación utilizada o caducada. Genera un QR nuevo.':'Servidor cerrado.');
      el('direct-expiry').textContent=state.url?`Caduca en ${Math.max(0,state.pairingExpiresAt-Math.floor(Date.now()/1000))} s`:'';
      for(const request of [...state.devices,...state.transfers].filter(r=>r.phase==='pending')){
        if(!announced.has(request.id)){announced.add(request.id);msg(`Nueva solicitud: ${request.name}. Revisa el código o archivo y acepta o rechaza en Windows.`);}
      }
      el('direct-network').textContent=state.running?`Escucha: ${state.listenAddress} · ${state.secure?'HTTPS':'HTTP sin cifrado'} · Origen: ${state.origin}. Solicitudes HTTP: ${state.requestsReceived}; de otras IP: ${state.remoteRequestsReceived}${state.lastRemoteAddress?` (última: ${state.lastRemoteAddress})`:''}. ${state.remoteRequestsReceived?'Se han recibido peticiones de otra IP; comprueba que sean del iPhone.':'Conectividad desde otro dispositivo pendiente; responder desde Windows no verifica Safari.'}`:state.starting?'Preparando listener y TLS...':'Sin listener activo.';
      (el('direct-copy') as HTMLButtonElement).disabled=!state.url;
      el('direct-logs').textContent=state.logs.map(l=>`${new Date(l.at*1000).toLocaleTimeString()} ${l.event}: ${l.detail}`).join('\n');
      const key=JSON.stringify([state.devices,state.files,state.transfers,state.history]);if(key===lastView)return;lastView=key;
      el('direct-devices').replaceChildren();if(!state.devices.length)el('direct-devices').textContent='Ningún dispositivo autorizado.';
      for(const d of state.devices){const row=line(`${d.name} · ${phase[d.phase]||d.phase} · Código ${d.code}`);
        if(d.phase==='pending')row.append(action('Aprobar código coincidente',()=>invoke('direct_decide_pair',{peer:d.id,accept:true})),action('Rechazar',()=>invoke('direct_decide_pair',{peer:d.id,accept:false})));
        else row.append(action('Revocar dispositivo',()=>invoke('direct_revoke',{peer:d.id})));el('direct-devices').append(row);}
      el('direct-files').replaceChildren();for(const f of state.files){const row=line(`${f.name} · ${size(f.size)}`);const hash=document.createElement('small');hash.textContent=`SHA-256 ${f.sha256}`;row.append(hash);el('direct-files').append(row);}
      const active=state.transfers.filter(t=>!['completed','cancelled','failed','expired','rejected'].includes(t.phase));
      el('direct-transfers').replaceChildren();if(!active.length)el('direct-transfers').textContent='Sin transferencias activas.';
      for(const t of active.slice().reverse()){
        const row=line(`${t.direction==='incoming'?'↓':'↑'} ${t.name} · ${phase[t.phase]||t.phase}`);
        const p=document.createElement('progress');p.max=t.size||1;p.value=t.done;const meta=document.createElement('small');meta.textContent=`${size(t.done)} / ${size(t.size)} · ${size(t.bytesPerSecond)}/s${t.etaSeconds===null?'':` · ~${t.etaSeconds}s`}`;row.append(p,meta);
        if(t.phase==='pending'&&t.direction==='incoming')row.append(action('Aceptar archivo',()=>invoke('direct_receive',{id:t.id,accept:true})),action('Rechazar',()=>invoke('direct_receive',{id:t.id,accept:false})));
        else if(!['completed','cancelled','failed','expired','rejected'].includes(t.phase))row.append(action('Cancelar',()=>invoke('direct_cancel',{id:t.id})));
        if(t.error)row.append(line(t.error));el('direct-transfers').append(row);
      }
      el('direct-history').replaceChildren();if(!state.history.length)el('direct-history').textContent='Todavía no hay resultados.';
      for(const t of state.history.slice().reverse()){const row=line(`${t.name} · ${phase[t.phase]||t.phase}`);if(t.sha256){const h=document.createElement('small');h.textContent=`SHA-256 ${t.sha256}`;row.append(h);}el('direct-history').append(row);}

    }catch(e){msg(`Direct: ${String(e)}`);}
  }
  function showTls(){el('direct-tls-files').textContent=settings?.tlsCert?`Certificado: ${settings.tlsCert} · Clave: ${settings.tlsKey?'seleccionada':'pendiente'}`:'Sin HTTPS configurado';}
  async function select(paths:string[]){if(busy)return;busy=true;(el('direct-choose') as HTMLButtonElement).disabled=true;msg('Leyendo archivos por bloques y calculando SHA-256…');try{await invoke('direct_share',{paths});msg('Selección disponible para dispositivos aprobados. Los originales permanecen abiertos para impedir cambios durante el envío.');await refresh();}catch(e){msg(String(e));}finally{busy=false;(el('direct-choose') as HTMLButtonElement).disabled=false;}}
  el('direct-start').onclick=()=>{const address=(el('direct-interface') as HTMLSelectElement).value;const port=Number((el('direct-port') as HTMLInputElement).value);if(!address){msg('Selecciona la IP de la Wi-Fi física; no uses VirtualBox, VPN ni 127.0.0.1 para el iPhone.');return;}if(!Number.isInteger(port)||port<0||port>65535){msg('El puerto debe ser un entero entre 0 y 65535.');return;}void invoke('direct_start',{address:(el('direct-interface') as HTMLSelectElement).value,port:Number((el('direct-port') as HTMLInputElement).value),allowPlaintext:(el('direct-plaintext') as HTMLInputElement).checked}).then(()=>{msg('Servidor iniciado. Si Windows bloquea la conexión, revisa el firewall; WinDrop no cambia sus reglas.');return refresh();}).catch(e=>msg(String(e)));};
  el('direct-probe').onclick=async()=>{const b=el('direct-probe') as HTMLButtonElement;probeBusy=true;b.disabled=true;el('direct-probe-result').textContent='Comprobando HTML, JavaScript y TLS desde Windows...';try{el('direct-probe-result').textContent=await invoke<string>('direct_probe');}catch(e){el('direct-probe-result').textContent=String(e);}finally{probeBusy=false;b.disabled=!state?.running;}};
  el('direct-copy').onclick=async()=>{try{if(state?.url){await navigator.clipboard.writeText(state.url);msg('Invitación copiada. Caduca en dos minutos; abre la dirección completa en Safari.');}}catch(e){msg(`No se pudo copiar: ${String(e)}. Selecciona la dirección mostrada.`);}};
  el('direct-stop').onclick=()=>void invoke('direct_stop').then(()=>refresh()).catch(e=>msg(String(e)));
  el('direct-rotate').onclick=()=>void invoke('direct_rotate').then(()=>refresh()).catch(e=>msg(String(e)));
  el('direct-choose').onclick=async()=>{const p=await open({multiple:true,directory:false,title:'Compartir archivos originales con WinDrop Direct'});if(p)await select(Array.isArray(p)?p:[p]);};
  el('direct-clear').onclick=()=>void select([]);
  el('direct-folder').onclick=async()=>{try{const path=await open({directory:true,multiple:false});if(typeof path==='string'&&settings){settings.destination=path;(el('direct-destination') as HTMLInputElement).value=path;}}catch(e){msg(String(e));}};
  for(const [id,key] of [['direct-cert','tlsCert'],['direct-key','tlsKey']] as const)el(id).onclick=async()=>{const path=await open({multiple:false,directory:false,filters:[{name:'PEM',extensions:['pem','crt','key']}]});if(typeof path==='string'&&settings){settings[key]=path;showTls();}};
  el('direct-http').onclick=()=>{if(settings){settings.tlsCert=null;settings.tlsKey=null;settings.hostname='';(el('direct-hostname') as HTMLInputElement).value='';showTls();}};
  el('direct-save').onclick=async()=>{try{if(!settings)return;const q=Number((el('direct-quota') as HTMLInputElement).value);if(!Number.isFinite(q)||q<0||!Number.isSafeInteger(Math.round(q*1073741824)))throw new Error('Cuota no válida');settings.quotaBytes=Math.round(q*1073741824);settings.hostname=(el('direct-hostname') as HTMLInputElement).value.trim();await invoke('direct_configure',{settings});msg('Configuración guardada.');await refresh();}catch(e){msg(String(e));}};
  getCurrentWebviewWindow().onDragDropEvent(e=>{if(isActive()){el('direct-choose').classList.toggle('dragging',e.payload.type==='enter'||e.payload.type==='over');if(e.payload.type==='drop')void select(e.payload.paths);}}).catch(e=>msg(String(e)));
  void invoke<{address:string;name:string}[]>('direct_interfaces').then(interfaces=>{const select=el('direct-interface') as HTMLSelectElement;if(interfaces.length>1){const placeholder=document.createElement('option');placeholder.value='';placeholder.textContent='Selecciona la Wi-Fi o Ethernet física del iPhone';placeholder.disabled=true;placeholder.selected=true;select.append(placeholder);}for(const i of interfaces){const o=document.createElement('option');o.value=i.address;o.textContent=`${i.address} · ${i.name}`;select.append(o);}select.value=interfaces.length===1?interfaces[0].address:'';}).catch(e=>msg(String(e)));
  void refresh();setInterval(()=>{if(!document.hidden)void refresh();},1000);
}
