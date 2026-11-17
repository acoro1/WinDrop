// Local server/policy state is not a claim of external reachability.
export function connectionLabel(running:boolean,starting:boolean,permission:string|undefined,approvedDevices:number){
  if(starting)return 'Preparando conexión';
  if(!running)return '○ Conexión desactivada';
  if(approvedDevices)return 'Dispositivo conectado';
  if(['blocked','policyBlocked','public'].includes(permission||''))return 'No se puede conectar';
  if(permission==='permissionRequired')return 'Se necesita permiso de red';
  if(permission==='allowed')return 'Esperando dispositivo';
  return 'Comprobando permiso de red…';
}
