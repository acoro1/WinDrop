import {invoke} from '@tauri-apps/api/core';
import {listen} from '@tauri-apps/api/event';
import {toast,formatBytes} from '../shared/ui';
type Status={installed:string;configured:boolean;version:string|null;notes:string|null};
export function mountUpdates(container:HTMLElement){
  container.innerHTML='<h3>Acerca de y actualizaciones</h3><p id="update-status" role="status"></p><button id="update-check">Buscar actualizaciones</button><dialog id="update-dialog"><h2>Actualización disponible</h2><p id="update-version"></p><pre id="update-notes"></pre><p id="update-progress" role="status"></p><button id="update-now">Actualizar ahora</button><button id="update-later">Más tarde</button></dialog>';
  const el=(id:string)=>container.querySelector<HTMLElement>('#'+id)!;
  const dialog=el('update-dialog') as HTMLDialogElement;
  let busy=false,available:Status|undefined,announced='';
  async function check(manual=false){
    if(busy)return;busy=true;
    try{
      const s=await invoke<Status>('updates_check');available=s;
      el('update-status').textContent='WinDrop '+s.installed+' · '+(!s.configured?'Actualizaciones pendientes de configurar por el distribuidor.':s.version?'Disponible: '+s.version:'Sin versiones nuevas.');
      if(s.version){el('update-version').textContent=s.installed+' → '+s.version;el('update-notes').textContent=s.notes||'Sin notas de publicación.';
        if(manual)dialog.showModal();else if(announced!==s.version){announced=s.version;toast('WinDrop '+s.version+' disponible','Consulta las notas y decide cuándo instalar.',{label:'Ver actualización',run:()=>dialog.showModal()});}}
    }catch(e){el('update-status').textContent='No se pudo buscar la actualización. WinDrop puede seguir funcionando. '+String(e);}
    finally{busy=false;}
  }
  el('update-check').onclick=()=>void check(true);
  el('update-later').onclick=()=>dialog.close();
  el('update-now').onclick=async()=>{
    if(busy||!available?.version)return;
    if(!window.confirm('¿Descargar, verificar e instalar WinDrop '+available.version+'? La aplicación se cerrará y volverá a abrirse. Las transferencias deben haber terminado.'))return;
    busy=true;(el('update-now') as HTMLButtonElement).disabled=true;
    try{await invoke('updates_install',{consent:true});}catch(e){el('update-progress').textContent=String(e);}finally{busy=false;(el('update-now') as HTMLButtonElement).disabled=false;}
  };
  void listen<{phase:string;done?:number;total?:number}>('update-progress',({payload:p})=>{el('update-progress').textContent=p.phase==='downloading'?'Descargando '+formatBytes(p.done||0)+(p.total?' / '+formatBytes(p.total):''):p.phase==='verifying'?'Verificando firma criptográfica…':'Firma válida. Iniciando instalación…';}).then(unlisten=>window.addEventListener('beforeunload',unlisten,{once:true}));
  setTimeout(()=>void check(),3000);setInterval(()=>void check(),6*60*60*1000);
}
