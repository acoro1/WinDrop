import { errorMessage, locale, t as translate, tr, H } from '../shared/i18n';
import './style.css';
import { version as appVersion } from '../package.json';
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { mountLinkTest } from './link-test';
import { mountDirect } from './direct';
import { mountTheme } from '../shared/ui';
import type { Observations, PcapInterface, CaptureReport as PcapCapture } from './protocol-types';
type Adapter = {
    name: string;
    description: string;
    status: string;
    driverVersion: string;
    npcapModes?: string[];
    npcapMonitorAdvertised?: boolean;
    npcapProbeError?: string | null;
};
type NativeInterface = {
    guid: string;
    description: string;
    state: number;
    currentOperationMode: number | null;
    currentChannel: number | null;
    queryErrors: string[];
};
type RadioReport = {
    platform: string;
    adapters: Adapter[];
    npcapInstalled: boolean;
    npcapOptions?: {
        dot11Support: boolean | null;
        adminOnly: boolean | null;
        winPcapCompatible: boolean | null;
    };
    npcapServiceStatus: string;
    netshSucceeded: boolean;
    netshDriversOutput: string;
    wlanInterfacesSucceeded: boolean;
    wlanInterfacesOutput: string;
    awdlTxVerified: boolean;
    awdlRxVerified: boolean;
    findings: string[];
    nativeWlanInterfaces?: NativeInterface[];
    nativeWlanError?: string;
};
type RadioStatus = {
    backend: string;
    ready: boolean;
    explanation: string;
};
type SelectedFile = {
    path: string;
    name: string;
    size: number;
    fileType: string;
};
let paths: string[] = [];
let selectionVersion = 0;
const root = document.querySelector<HTMLDivElement>('#app')!;
root.innerHTML = H(`
 <div class="shell"><aside class="sidebar"><div class="logo"><span class="logo-icon">↗</span><span>WinDrop</span></div>
 <a class="navitem selected" href="#share">◉ &nbsp; Compartir</a><a class="navitem" href="#nearby">◌ &nbsp; Dispositivos cercanos</a><a class="navitem" href="#diagnostics">⚙ &nbsp; Diagnóstico</a>
 <div class="sidebar-foot">WinDrop · ${appVersion}<br/>by <a href="https://github.com/acoro1" target="_blank" rel="noopener noreferrer">acoro1</a></div></aside>
 <main class="content"><header><div><div class="eyebrow">TRANSFERENCIAS INALÁMBRICAS</div><h1>Comparte a tu manera.</h1><p class="sub">Conecta un dispositivo. Envía y recibe archivos originales.</p></div><span id="state" class="state">Comprobando…</span></header>
 <section class="notice" id="notice" role="status">Cargando estado de la radio…</section>
 <div class="layout" id="share"><section class="panel"><div class="panel-heading"><h2>Archivos para enviar</h2><span id="filecount">0 archivos</span></div><button class="droparea" id="choose"><span class="big">⇧</span><strong>Seleccionar o arrastrar archivos</strong><small>Se comprobarán los nombres y tamaños antes del envío</small></button><div id="files" class="files"></div><button class="tiny" id="clearfiles" hidden>Vaciar selección</button></section>
 <section class="panel" id="nearby"><div class="panel-heading"><h2>Peers AWDL observados</h2><button class="tiny" id="refresh">Actualizar</button></div><div id="peers" class="empty"><span class="big">◎</span><strong>Sin observaciones recientes</strong><small>Ejecuta una captura pasiva en una interfaz con enlace 802.11.</small></div><p class="sub">Una observación AWDL no confirma identidad Apple ni un servicio AirDrop disponible.</p><button class="primary" id="send" disabled title="Requiere radio AWDL TX/RX y ruta IPv6 verificadas">Envío pendiente de radio compatible</button></section></div>
 <section class="panel diagnostics" id="diagnostics"><div class="panel-heading"><h2>Diagnóstico de Wi-Fi</h2><button class="tiny" id="scan">Examinar radio</button></div><div id="adapters">Pulsa «Examinar radio» para consultar Npcap, modos Wi-Fi y las interfaces WLAN de Windows.</div><div id="report"></div><div id="capturebox"><h2>Captura pasiva Npcap</h2><p class="sub">Analiza hasta 5 segundos o 10 000 paquetes sin cambiar el modo Wi-Fi. Conserva solo metadatos de peers AWDL en memoria, durante 30 segundos. No habilita AirDrop.</p><div class="capture-row"><select id="captureinterface" aria-label="Interfaz Npcap"><option value="">Consultar interfaces Npcap…</option></select><button class="tiny" id="recheck">Consultar Npcap</button><button class="tiny" id="capture" disabled>Capturar 5 segundos</button><button class="tiny" id="cancelcapture" hidden>Cancelar captura</button></div><div id="captureresult" role="status" aria-live="polite"></div></div></section>
 <section class="panel diagnostics"><h2>Recepción y transferencias</h2><p class="sub">La aplicación todavía no escucha solicitudes AirDrop ni anuncia este equipo. El motor TLS y de archivos necesita un enlace AWDL IPv6 operativo para conectar con dispositivos Apple.</p><div class="empty compact">No hay transferencias realizadas.</div></section>
 <footer><p>WinDrop · ${appVersion}<br>by <a href="https://github.com/acoro1" target="_blank" rel="noopener noreferrer">acoro1</a></p><span>WinDrop es un proyecto independiente y no está afiliado a Apple Inc. AirDrop es una marca de Apple.</span></footer></main></div>`);
const el = (id: string) => document.getElementById(id)!;
const main = document.querySelector('main')!;
const nativeMode = document.createElement('div');
nativeMode.id = 'native-mode';
nativeMode.hidden = true;
for (const child of Array.from(main.children)) {
    if (child.tagName !== 'HEADER' && child.tagName !== 'FOOTER')
        nativeMode.append(child);
}
const directMode = document.createElement('div');
directMode.id = 'direct-mode';
main.querySelector('footer')!.before(directMode, nativeMode);
document.querySelector('header h1')!.textContent = translate('Comparte a tu manera.');
document.querySelector('header .sub')!.textContent = translate('Conecta un dispositivo. Envía y recibe archivos originales.');
const appearance = document.createElement('label');
appearance.className = 'appearance-control';
appearance.innerHTML = H('<span>Apariencia</span>');
const themeSelect = document.createElement('select');
themeSelect.id = 'appearance';
themeSelect.setAttribute('aria-label', translate('Apariencia'));
appearance.append(themeSelect);
document.querySelector('header')!.append(appearance);
mountTheme(themeSelect);
const directNavigation = document.createElement('a');
directNavigation.className = 'navitem selected';
directNavigation.href = '#direct-mode';
directNavigation.dataset.i18n='↗   Compartir';directNavigation.textContent = translate('↗   Compartir');
const nativeNavigation = document.createElement('a');
nativeNavigation.className = 'navitem';
nativeNavigation.href = '#native-mode';
nativeNavigation.dataset.i18n='⌁   Native · experimental';nativeNavigation.textContent = translate('⌁   Native · experimental');
document.querySelector('.sidebar .navitem')!.before(directNavigation, nativeNavigation);
function switchMode(native: boolean) {
    directMode.hidden = native;
    nativeMode.hidden = !native;
    el('state').hidden = !native;
    directNavigation.classList.toggle('selected', !native);
    nativeNavigation.classList.toggle('selected', native);
    document.querySelectorAll<HTMLElement>('.native-navigation').forEach(item => { item.hidden = !native; });
}
directNavigation.onclick = e => { e.preventDefault(); switchMode(false); window.scrollTo(0, 0); };
nativeNavigation.onclick = e => { e.preventDefault(); switchMode(true); window.scrollTo(0, 0); };
for (const item of document.querySelectorAll<HTMLAnchorElement>('.sidebar a.navitem')) {
    if (item !== directNavigation && item !== nativeNavigation) {
        item.classList.remove('selected');
        item.classList.add('native-navigation');
        item.addEventListener('click', () => switchMode(true));
    }
}
switchMode(false);
mountDirect(directMode, () => !directMode.hidden);
const testContainer = document.createElement('section');
testContainer.id = 'link-test';
testContainer.className = 'panel diagnostics';
el('diagnostics').before(testContainer);
const linkTest = mountLinkTest(testContainer, capture => renderPeers(capture));
const testNavigation = document.createElement('a');
testNavigation.className = 'navitem native-navigation';
testNavigation.hidden = nativeMode.hidden;
testNavigation.href = '#link-test';
testNavigation.dataset.i18n='⌁   Prueba con iPhone';testNavigation.textContent = translate('⌁   Prueba con iPhone');
testNavigation.addEventListener('click', () => switchMode(true));
document.querySelector('.sidebar-foot')!.before(testNavigation);
function message(msg: string) { el('notice').textContent = msg; }
async function loadStatus() {
    try {
        const status = await invoke<RadioStatus>('app_status');
        el('state').textContent = status.ready ? translate('Transporte disponible') : translate('Transporte AWDL pendiente');
        el('state').className = 'state ' + (status.ready ? 'ready' : 'notready');
        message(translate(status.explanation));
    }
    catch (e) {
        message(tr `Error al consultar estado: ${errorMessage(e)}`);
    }
}
function bytesLabel(size: number) {
    return new Intl.NumberFormat('es-ES', { maximumFractionDigits: 1 }).format(size / (1024 * 1024)) + ' MiB';
}
async function selectFiles(chosen: string[]) {
    const version = ++selectionVersion;
    try {
        const selected = await invoke<SelectedFile[]>('prepare_files', { paths: chosen });
        if (version !== selectionVersion)
            return;
        paths = selected.map(f => f.path);
        el('filecount').textContent = tr `${paths.length} archivo(s) · ${bytesLabel(selected.reduce((n, f) => n + f.size, 0))}`;
        const list = el('files');
        list.replaceChildren();
        for (const file of selected) {
            const div = document.createElement('div');
            div.className = 'filename';
            div.textContent = `${file.name} · ${bytesLabel(file.size)}`;
            div.title = file.path;
            list.append(div);
        }
        el('clearfiles').hidden = false;
        message(translate('Archivos comprobados. El envío a Apple sigue pendiente de un enlace AWDL compatible.'));
    }
    catch (error) {
        if (version === selectionVersion)
            message(tr `Selección rechazada: ${errorMessage(error)}`);
    }
}
el('clearfiles').addEventListener('click', () => {
    selectionVersion++;
    paths = [];
    el('files').replaceChildren();
    el('filecount').textContent = translate('0 archivos');
    el('clearfiles').hidden = true;
});
el('choose').addEventListener('click', async () => {
    try {
        const chosen = await open({ multiple: true, directory: false, title: translate('Seleccionar archivos para WinDrop') });
        if (!chosen)
            return;
        await selectFiles(Array.isArray(chosen) ? chosen : [chosen]);
    }
    catch (e) {
        message(tr `No se pudieron seleccionar archivos: ${errorMessage(e)}`);
    }
});
getCurrentWebviewWindow().onDragDropEvent(event => {
    if (nativeMode.hidden)
        return;
    el('choose').classList.toggle('dragging', event.payload.type === 'over' || event.payload.type === 'enter');
    if (event.payload.type === 'drop')
        void selectFiles(event.payload.paths);
}).then(unlisten => window.addEventListener('beforeunload', unlisten, { once: true }))
    .catch(error => message(tr `Arrastrar archivos no está disponible: ${errorMessage(error)}`));
el('scan').addEventListener('click', async () => {
    const button = el('scan') as HTMLButtonElement;
    button.disabled = true;
    el('adapters').textContent = translate('Analizando adaptadores, controladores y Npcap…');
    el('report').replaceChildren();
    try {
        const info = await invoke<RadioReport>('radio_diagnostics');
        const target = el('adapters');
        target.replaceChildren();
        if (!info.adapters.length)
            target.textContent = translate('No se encontraron tarjetas Wi-Fi físicas. Esto no demuestra incompatibilidad.');
        for (const item of info.adapters) {
            const line = document.createElement('div');
            line.className = 'adapter';
            const title = document.createElement('strong');
            title.textContent = item.description || item.name;
            const meta = document.createElement('small');
            meta.textContent = `${item.name} · ${item.status} · Controlador: ${item.driverVersion || translate('no informado')}`;
            const modes = document.createElement('small');
            modes.textContent = tr `Modos Npcap: ${item.npcapModes?.length ? item.npcapModes.join(', ') : translate('no determinados')} · Monitor: ${item.npcapMonitorAdvertised ? translate('anunciado') : translate('no anunciado')}`;
            const probe = document.createElement('small');
            probe.textContent = item.npcapProbeError ? `Detalle: ${item.npcapProbeError}` : '';
            line.append(modes, probe);
            line.append(title, meta);
            target.append(line);
        }
        const report = el('report');
        const summary = document.createElement('p');
        summary.className = 'diagnostic-summary';
        summary.textContent = tr `Npcap: ${info.npcapInstalled ? translate('detectado') : translate('no detectado')} · Servicio: ${info.npcapServiceStatus} · Opción raw 802.11 instalada: ${info.npcapOptions?.dot11Support == null ? translate('sin determinar') : info.npcapOptions.dot11Support ? translate('sí (no prueba RX/TX)') : 'no'} · AWDL TX/RX: no verificado`;
        report.append(summary);
        const native = document.createElement('details');
        const nativeHeading = document.createElement('summary');
        nativeHeading.textContent = translate('Native Wi-Fi API: consultas directas');
        const nativePre = document.createElement('pre');
        nativePre.textContent = info.nativeWlanError || JSON.stringify(info.nativeWlanInterfaces ?? [], null, 2);
        native.append(nativeHeading, nativePre);
        report.append(native);
        const winInterfaces = document.createElement('details');
        const intHeading = document.createElement('summary');
        intHeading.textContent = translate('Ver interfaces WLAN de Windows');
        const intPre = document.createElement('pre');
        intPre.textContent = info.wlanInterfacesOutput || translate('Sin información WLAN');
        winInterfaces.append(intHeading, intPre);
        report.append(winInterfaces);
        const warning = document.createElement('p');
        warning.className = 'diagnostic-summary';
        warning.textContent = translate('Esta inspección no modifica el modo de la tarjeta, no captura paquetes y no habilita AWDL.');
        report.append(warning);
        const detail = document.createElement('details');
        const head = document.createElement('summary');
        head.textContent = translate('Ver informe de Windows (netsh wlan show drivers)');
        const pre = document.createElement('pre');
        pre.textContent = info.netshDriversOutput || translate('No se recibió salida de netsh');
        detail.append(head, pre);
        report.append(detail);
        const copy = document.createElement('button');
        copy.className = 'tiny';
        copy.textContent = translate('Copiar informe JSON');
        copy.addEventListener('click', async () => {
            try {
                await navigator.clipboard.writeText(JSON.stringify(info, null, 2));
                message(translate('Informe copiado. Revisa datos identificativos antes de compartirlo.'));
            }
            catch (error) {
                message(tr `No se pudo copiar el informe: ${errorMessage(error)}`);
            }
        });
        report.append(copy);
    }
    catch (e) {
        el('adapters').textContent = tr `Error durante el diagnóstico: ${errorMessage(e)}`;
    }
    finally {
        button.disabled = false;
    }
});
function renderPeers(observations: Observations) {
    const peers = observations.peers;
    const list = el('peers');
    list.replaceChildren();
    list.className = peers.length ? 'peer-list' : 'empty';
    if (!peers.length) {
        list.textContent = translate('Sin peers AWDL observados en esta captura. Esto no demuestra ausencia de dispositivos Apple ni incompatibilidad.');
    }
    for (const peer of peers) {
        const row = document.createElement('div');
        row.className = 'adapter';
        const name = document.createElement('strong');
        name.textContent = peer.name || translate('Peer sin nombre anunciado');
        const metadata = document.createElement('small');
        metadata.textContent = tr `${peer.mac} · ${peer.rssi === null ? translate('señal no informada') : peer.rssi + ' dBm'} · ${peer.actionFrames} tramas de acción`;
        const channel = document.createElement('small');
        channel.textContent = tr `Canales anunciados: ${peer.channels?.join(', ') || translate('no informados')}`;
        const warning = document.createElement('small');
        warning.textContent = translate('Identidad y servicio AirDrop sin verificar');
        const sync = document.createElement('small');
        sync.textContent = peer.syncMaster ? tr `Master anunciado: ${peer.syncMaster} · AW ${peer.awCounter ?? '?'} · no implica sincronización local` : translate('Sin parámetros de sincronización anunciados');
        row.append(name, metadata, channel, sync, warning);
        list.append(row);
    }
    for (const service of observations.services) {
        const row = document.createElement('div');
        row.className = 'adapter';
        const name = document.createElement('strong');
        name.textContent = tr `Servicio anunciado: ${service.instance}`;
        const metadata = document.createElement('small');
        metadata.textContent = tr `${service.host} · [${service.address}]:${service.port} · Identidad y conexión sin verificar`;
        row.append(name, metadata);
        list.append(row);
    }
}
async function loadPeers() {
    if (linkTest.hasSession()) {
        await linkTest.refresh();
        return;
    }
    try {
        renderPeers(await invoke<Observations>('discover_peers'));
    }
    catch (error) {
        message(tr `No se pudieron consultar observaciones: ${errorMessage(error)}`);
    }
}
async function loadPcap() {
    const select = el('captureinterface') as HTMLSelectElement;
    select.replaceChildren();
    (el('capture') as HTMLButtonElement).disabled = true;
    el('captureresult').textContent = translate('Consultando interfaces Npcap…');
    try {
        const interfaces = await invoke<PcapInterface[]>('npcap_interfaces');
        linkTest.setInterfaces(interfaces);
        for (const item of interfaces) {
            const option = document.createElement('option');
            option.value = item.name;
            option.textContent = `${item.description || item.name} · monitor: ${item.rfmonCapability}`;
            select.append(option);
        }
        const preferred = interfaces.find(item => /wireless|wi-fi|802\.11/i.test(item.description) && !/virtual/i.test(item.description));
        if (preferred)
            select.value = preferred.name;
        (el('capture') as HTMLButtonElement).disabled = interfaces.length === 0;
        el('captureresult').textContent = interfaces.length ? tr `${interfaces.length} interfaz(es) enumeradas. La captura no implica capacidad AWDL.` : translate('Npcap no devolvió interfaces.');
    }
    catch (e) {
        linkTest.setInterfaces([]);
        el('captureresult').textContent = tr `Error de Npcap: ${errorMessage(e)}`;
    }
}
el('recheck').addEventListener('click', loadPcap);
el('capture').addEventListener('click', async () => {
    const select = el('captureinterface') as HTMLSelectElement;
    const button = el('capture') as HTMLButtonElement;
    if (!select.value)
        return;
    button.disabled = true;
    select.disabled = true;
    (el('recheck') as HTMLButtonElement).disabled = true;
    el('cancelcapture').hidden = false;
    el('captureresult').textContent = translate('Capturando de forma pasiva durante 5 segundos…');
    try {
        const capture = await invoke<PcapCapture>('npcap_capture', { interface: select.value });
        el('captureresult').textContent = tr `${capture.cancelled ? translate('Captura cancelada') : translate('Captura finalizada')} en ${capture.elapsedMs} ms: ${capture.packets} paquetes, ${capture.bytes} bytes · ${capture.linkDescription}. AWDL: ${capture.awdlActionFrames} tramas de acción y ${capture.awdlIpv6Packets} paquetes IPv6; ${capture.malformedFrames} tramas malformadas. Transmisión y AirDrop sin verificar.`;
        renderPeers(capture);
    }
    catch (e) {
        el('captureresult').textContent = tr `Error de captura: ${errorMessage(e)}`;
    }
    finally {
        button.disabled = false;
        select.disabled = false;
        (el('recheck') as HTMLButtonElement).disabled = false;
        el('cancelcapture').hidden = true;
    }
});
el('cancelcapture').addEventListener('click', async () => {
    try {
        await invoke('cancel_capture');
    }
    catch (error) {
        message(tr `No se pudo cancelar la captura: ${errorMessage(error)}`);
    }
});
loadPcap();
el('refresh').addEventListener('click', loadPeers);
setInterval(() => {
    if (!document.hidden && !linkTest.hasSession())
        void loadPeers();
}, 5000);
loadStatus();
document.documentElement.lang = locale();
