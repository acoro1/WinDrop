import './style.css';
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';

type Adapter = { name: string; description: string; status: string; driverVersion: string; npcapModes?: string[]; npcapMonitorAdvertised?: boolean; npcapProbeError?: string | null };
type RadioReport = { platform: string; adapters: Adapter[]; npcapInstalled: boolean; npcapServiceStatus: string; netshSucceeded: boolean; netshDriversOutput: string; wlanInterfacesSucceeded: boolean; wlanInterfacesOutput: string; awdlTxVerified: boolean; awdlRxVerified: boolean; findings: string[] };
type RadioStatus = { backend: string; ready: boolean; explanation: string };
let paths: string[] = [];
let status: RadioStatus | null = null;
const root = document.querySelector<HTMLDivElement>('#app')!;
root.innerHTML = `
 <div class="shell"><aside class="sidebar"><div class="logo"><span class="logo-icon">↗</span><span>WinDrop</span></div>
 <div class="navitem selected">◉ &nbsp; Compartir</div><div class="navitem">◌ &nbsp; Dispositivos cercanos</div><div class="navitem">⚙ &nbsp; Diagnóstico</div>
 <div class="sidebar-foot">Open source · Windows 10 / 11<br/>Versión 0.4.0</div></aside>
 <main class="content"><header><div><div class="eyebrow">TRANSFERENCIAS INALÁMBRICAS</div><h1>Comparte sin cables.</h1><p class="sub">Diseñado para transferir archivos con dispositivos Apple mediante AirDrop.</p></div><span id="state" class="state">Comprobando…</span></header>
 <section class="notice" id="notice" role="status">Cargando estado de la radio…</section>
 <div class="layout"><section class="panel"><div class="panel-heading"><h2>Archivos para enviar</h2><span id="filecount">0 archivos</span></div><button class="droparea" id="choose"><span class="big">⇧</span><strong>Seleccionar archivos</strong><small>Elige uno o varios archivos desde tu ordenador</small></button><div id="files" class="files"></div></section>
 <section class="panel"><div class="panel-heading"><h2>Dispositivos cercanos</h2><button class="tiny" id="refresh">Actualizar</button></div><div class="empty"><span class="big">◎</span><strong>Sin dispositivos detectados</strong><small id="peerhelp">Primero es necesario activar una conexión AWDL compatible.</small></div><button class="primary" id="send" disabled>Enviar archivos</button></section></div>
 <section class="panel diagnostics"><div class="panel-heading"><h2>Diagnóstico de Wi-Fi</h2><button class="tiny" id="scan">Examinar radio</button></div><div id="adapters">Pulsa «Examinar radio» para consultar Npcap, modos Wi-Fi y las interfaces WLAN de Windows.</div><div id="report"></div><div id="capturebox"><h2>Captura pasiva Npcap</h2><p class="sub">Inspección de 5 segundos, sin cambiar el modo Wi-Fi ni almacenar paquetes. No habilita AirDrop.</p><div class="capture-row"><select id="captureinterface" aria-label="Interfaz Npcap"><option value="">Consultar interfaces Npcap…</option></select><button class="tiny" id="recheck">Consultar Npcap</button><button class="tiny" id="capture" disabled>Capturar 5 segundos</button></div><div id="captureresult" role="status"></div></div></section>
 <footer>WinDrop es un proyecto independiente y no está afiliado a Apple Inc. AirDrop es una marca de Apple.</footer></main></div>`;
const el = (id: string) => document.getElementById(id)!;
function message(msg: string) { el('notice').textContent = msg; }
async function loadStatus() {
  try { status = await invoke<RadioStatus>('app_status');
    el('state').textContent = status.ready ? 'Radio disponible' : 'AWDL no disponible';
    el('state').className = 'state ' + (status.ready ? 'ready' : 'notready');
    message(status.explanation);
  } catch (e) { message(`Error al consultar estado: ${String(e)}`); }
}
el('choose').addEventListener('click', async () => {
  try {
    const chosen = await open({ multiple: true, directory: false, title: 'Seleccionar archivos para WinDrop' });
    if (!chosen) return;
    paths = Array.isArray(chosen) ? chosen : [chosen];
    el('filecount').textContent = `${paths.length} archivo(s)`;
    const list = el('files'); list.replaceChildren();
    for (const path of paths) { const div = document.createElement('div'); div.className = 'filename'; div.textContent = '📄 ' + (path.split(/[\\/]/).pop() || path); list.append(div); }
  } catch (e) { message(`No se pudieron seleccionar archivos: ${String(e)}`); }
});
el('scan').addEventListener('click', async () => {
  el('adapters').textContent = 'Analizando adaptadores, controladores y Npcap…';
  el('report').replaceChildren();
  try {
    const info = await invoke<RadioReport>('radio_diagnostics');
    const target = el('adapters'); target.replaceChildren();
    if (!info.adapters.length) target.textContent = 'No se encontraron tarjetas Wi-Fi físicas. Esto no demuestra incompatibilidad.';
    for (const item of info.adapters) {
      const line = document.createElement('div'); line.className = 'adapter';
      const title = document.createElement('strong'); title.textContent = item.description || item.name;
      const meta = document.createElement('small'); meta.textContent = `${item.name} · ${item.status} · Controlador: ${item.driverVersion || 'no informado'}`;
      const modes = document.createElement('small');
      modes.textContent = `Modos Npcap: ${item.npcapModes?.length ? item.npcapModes.join(', ') : 'no determinados'} · Monitor: ${item.npcapMonitorAdvertised ? 'anunciado' : 'no anunciado'}`;
      const probe = document.createElement('small'); probe.textContent = item.npcapProbeError ? `Detalle: ${item.npcapProbeError}` : '';
      line.append(modes, probe);
      line.append(title, meta); target.append(line);
    }
    const report = el('report');
    const summary = document.createElement('p'); summary.className = 'diagnostic-summary';
    summary.textContent = `Npcap: ${info.npcapInstalled ? 'detectado' : 'no detectado'} · Servicio: ${info.npcapServiceStatus} · AWDL TX/RX: no verificado`;
    report.append(summary);
    const winInterfaces = document.createElement('details');
    const intHeading = document.createElement('summary'); intHeading.textContent = 'Ver interfaces WLAN de Windows';
    const intPre = document.createElement('pre'); intPre.textContent = info.wlanInterfacesOutput || 'Sin información WLAN';
    winInterfaces.append(intHeading, intPre); report.append(winInterfaces);
    const warning = document.createElement('p'); warning.className = 'diagnostic-summary';
    warning.textContent = 'Esta inspección no modifica el modo de la tarjeta, no captura paquetes y no habilita AWDL.';
    report.append(warning);
    const detail = document.createElement('details');
    const head = document.createElement('summary'); head.textContent = 'Ver informe de Windows (netsh wlan show drivers)';
    const pre = document.createElement('pre'); pre.textContent = info.netshDriversOutput || 'No se recibió salida de netsh';
    detail.append(head, pre); report.append(detail);
    const copy = document.createElement('button'); copy.className = 'tiny'; copy.textContent = 'Copiar informe JSON';
    copy.addEventListener('click', async () => {
      try { await navigator.clipboard.writeText(JSON.stringify(info, null, 2)); message('Informe copiado. Revisa datos identificativos antes de compartirlo.'); }
      catch (error) { message(`No se pudo copiar el informe: ${String(error)}`); }
    });
    report.append(copy);
  } catch (e) { el('adapters').textContent = `Error durante el diagnóstico: ${String(e)}`; }
});
type PcapInterface = { name: string; description: string; rfmonCapability: string };
type PcapCapture = { interface: string; linkType: number; linkDescription: string; packets: number; bytes: number; awdlVerified: boolean; observations: string[] };
async function loadPcap() {
  const select = el('captureinterface') as HTMLSelectElement;
  select.replaceChildren(); (el('capture') as HTMLButtonElement).disabled = true;
  el('captureresult').textContent = 'Consultando interfaces Npcap…';
  try {
    const interfaces = await invoke<PcapInterface[]>('npcap_interfaces');
    for (const item of interfaces) {
      const option = document.createElement('option'); option.value = item.name;
      option.textContent = `${item.description || item.name} · monitor: ${item.rfmonCapability}`;
      select.append(option);
    }
    (el('capture') as HTMLButtonElement).disabled = interfaces.length === 0;
    el('captureresult').textContent = interfaces.length ? `${interfaces.length} interfaz(es) enumeradas. La captura no implica capacidad AWDL.` : 'Npcap no devolvió interfaces.';
  } catch (e) { el('captureresult').textContent = `Error de Npcap: ${String(e)}`; }
}
el('recheck').addEventListener('click', loadPcap);
el('capture').addEventListener('click', async () => {
  const select = el('captureinterface') as HTMLSelectElement;
  const button = el('capture') as HTMLButtonElement;
  if (!select.value) return;
  button.disabled = true; el('captureresult').textContent = 'Capturando de forma pasiva durante 5 segundos…';
  try {
    const capture = await invoke<PcapCapture>('npcap_capture', { interface: select.value });
    el('captureresult').textContent = `Captura finalizada: ${capture.packets} paquetes, ${capture.bytes} bytes · enlace ${capture.linkType}: ${capture.linkDescription}. AWDL: NO verificado. No se han guardado contenidos.`;
  } catch (e) { el('captureresult').textContent = `Error de captura: ${String(e)}`; }
  finally { button.disabled = false; }
});
loadPcap();
el('refresh').addEventListener('click', async () => {
  if (!status?.ready) { message('No se pueden buscar dispositivos: falta el backend AWDL nativo.'); return; }
  try { await invoke('discover_peers'); } catch (e) { message(String(e)); }
});
loadStatus();
