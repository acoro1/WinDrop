import { errorMessage, t as translate, tr, H } from '../shared/i18n';
import { invoke } from '@tauri-apps/api/core';
import type { CaptureReport, DiscoverySnapshot, PcapInterface } from './protocol-types';
/** Displays only native session evidence. Fixtures are confined to Rust tests. */
export function mountLinkTest(container: HTMLElement, onCapture: (capture: CaptureReport) => void) {
    container.innerHTML = H(`
    <div class="panel-heading"><h2>Comprobación de enlace AWDL con iPhone</h2><span id="testphase" class="state">Sin iniciar</span></div>
    <p class="sub">Descubrimiento pasivo, sin cambiar modo ni canal Wi-Fi. La ausencia de actividad no declara incompatible la tarjeta.</p>
    <details class="test-instructions"><summary>Preparar una prueba real con iPhone</summary>
      <ol><li>Acerca el iPhone, desbloquéalo y activa Wi-Fi y Bluetooth.</li>
      <li>En AirDrop selecciona «Todos durante 10 minutos». Abre Compartir → AirDrop sobre una foto para provocar actividad.</li>
      <li>Selecciona la interfaz Wi-Fi física y 60 segundos. Marca la casilla solo si has preparado el iPhone.</li>
      <li>Inicia la sesión y consulta RX, TX, sincronización y enlace por separado. Puedes detenerla antes del plazo.</li>
      <li>Exporta el JSON. Si solo se captura Ethernet, no se puede observar AWDL aunque haya un iPhone cerca.</li></ol>
      <p>WinDrop todavía no se anuncia como receptor: el PC puede no aparecer en AirDrop. No habrá transferencia mientras falte TX AWDL y un enlace IPv6 operativo. Esta prueba no consulta ni activa Bluetooth.</p>
    </details>
    <div class="capture-row"><select id="testinterface" aria-label="Interfaz para comprobar AWDL"><option value="">Consultando Npcap…</option></select>
      <label>Duración <select id="testseconds" aria-label="Duración del descubrimiento"><option value="15">15 s</option><option value="30">30 s</option><option value="60" selected>60 s</option><option value="120">120 s</option></select></label></div>
    <label class="test-confirm"><input id="appleprepared" type="checkbox"> He preparado un iPhone cercano con Wi-Fi, Bluetooth y AirDrop activados</label>
    <div class="capture-row"><button class="tiny" id="startdiscovery" disabled>Iniciar descubrimiento</button><button class="tiny" id="stopdiscovery" disabled>Detener descubrimiento</button><button class="tiny" id="exportdiscovery" disabled>Exportar registro JSON</button><a class="tiny" href="#diagnostics">Estado de adaptadores</a></div>
    <div id="testresult" class="test-result" role="status">Pendiente de captura. No se ha probado el enlace.</div>
    <progress id="testprogress" value="0" max="60" aria-label="Tiempo de captura"></progress>
    <div class="test-grid"><div><strong>Captura RX</strong><span id="testrx">Sin comprobar</span></div><div><strong>Transmisión AWDL</strong><span>No implementada en Npcap; emisión sin verificar</span></div><div><strong>Sincronización</strong><span id="testsync">Sin parámetros observados</span></div><div><strong>Enlace IPv6 AWDL</strong><span>No establecido · falta puerto IPv6 AWDL y radio TX</span></div><div><strong>Transferencia</strong><span>No iniciada · transporte no operativo</span></div></div>
    <p id="testcounts" class="diagnostic-summary">0 paquetes · 0 tramas AWDL</p><p id="testerror" role="alert"></p>
    <details><summary>Registro técnico en vivo</summary><pre id="testlog" class="technical-log">Sin sesión.</pre></details>
    <details><summary>Evidencias y parámetros anunciados</summary><pre id="testevidence" class="technical-log">Sin evidencia de radio.</pre></details>
    <p class="sub">El JSON incluye identificadores de adaptadores, nombres y direcciones observados. No guarda paquetes completos ni contenidos de archivos. Revisa los identificadores antes de compartirlo.</p>`);
    const el = (id: string) => container.querySelector<HTMLElement>(`#${id}`)!;
    const button = (id: string) => el(id) as HTMLButtonElement;
    const select = el('testinterface') as HTMLSelectElement;
    let current: DiscoverySnapshot | null = null;
    let busy = false;
    let refreshing = false;
    let generation = 0;
    let evidenceKey = '';
    let localMessage = '';
    let exporting = false;
    const active = () => current !== null && ['starting', 'running', 'stopping'].includes(current.phase);
    const phases: Record<DiscoverySnapshot['phase'], string> = { idle: translate('Sin iniciar'), starting: 'Abriendo captura', running: 'Descubriendo', stopping: 'Deteniendo', completed: translate('Sesión finalizada'), stopped: translate('Sesión detenida'), failed: translate('Error de comunicación') };
    const states: Record<DiscoverySnapshot['linkState'], string> = {
        not_tested: translate('Pendiente de captura. No se ha probado el enlace.'),
        capture_unavailable: translate('Esta captura no expone tramas 802.11. No permite comprobar actividad AWDL ni concluir si hay dispositivos Apple.'),
        no_devices_observed: translate('No se han observado dispositivos AWDL en esta sesión. Esto no prueba incompatibilidad ni ausencia de Apple.'),
        awdl_activity_no_link: translate('Se detecta actividad AWDL real, pero no hay enlace operativo. Identidad de los peers sin autenticar.'),
    };
    function render(snapshot: DiscoverySnapshot) {
        current = snapshot;
        const running = active();
        button('startdiscovery').disabled = busy || running || !select.value;
        button('stopdiscovery').disabled = busy || !running || snapshot.phase === 'stopping';
        button('exportdiscovery').disabled = busy || exporting || snapshot.sessionId === null;
        select.disabled = running || busy;
        (el('testseconds') as HTMLSelectElement).disabled = running || busy;
        (el('appleprepared') as HTMLInputElement).disabled = running || busy;
        el('testphase').textContent = phases[snapshot.phase];
        el('testresult').textContent = states[snapshot.linkState];
        el('testresult').dataset.evidence = snapshot.linkState;
        el('testresult').classList.toggle('test-failed', snapshot.phase === 'failed');
        el('testerror').textContent = snapshot.lastError || localMessage;
        el('testsync').textContent = snapshot.syncState === 'not_observed' ? translate('Sin parámetros observados') : translate('Parámetros anunciados observados; nodo local sin sincronizar');
        const capture = snapshot.capture;
        const progress = el('testprogress') as HTMLProgressElement;
        progress.max = snapshot.requestedSeconds || 60;
        progress.value = Math.min((capture?.elapsedMs || 0) / 1000, progress.max);
        if (capture) {
            el('testrx').textContent = `DLT ${capture.linkType}: ${capture.linkDescription}`;
            el('testcounts').textContent = tr `${capture.elapsedMs} ms · ${capture.packets} paquetes · ${capture.bytes} bytes · AWDL: ${capture.awdlActionFrames} tramas de acción / ${capture.awdlIpv6Packets} paquetes IPv6 · ${capture.peers.length} peers · ${capture.services.length} anuncios AirDrop · ${capture.malformedFrames} errores de análisis`;
            const key = `${snapshot.sessionId}/${capture.elapsedMs}/${capture.packets}`;
            if (key !== evidenceKey) {
                evidenceKey = key;
                onCapture(capture);
            }
        }
        else {
            el('testrx').textContent = translate('Sin comprobar');
            el('testcounts').textContent = translate('Todavía no hay contadores de captura.');
        }
        el('testlog').textContent = snapshot.logs.slice(-80).map(entry => `${entry.sequence} · +${entry.elapsedMs} ms · ${entry.level} · ${entry.kind}: ${entry.message}`).join('\n') || translate('Sin sesión.');
        el('testevidence').textContent = JSON.stringify({ sessionId: snapshot.sessionId, interface: snapshot.interface, applePreparedByUser: snapshot.applePreparedByUser, backendTx: snapshot.txImplementation, txVerified: snapshot.txVerified, ipLinkImplemented: snapshot.ipLinkImplemented, transportReady: snapshot.transportReady, peers: capture?.peers, services: capture?.services, parseErrors: capture?.parseErrors, stopReason: capture?.stopReason, droppedLogs: snapshot.droppedLogs, preflight: snapshot.preflight }, null, 2);
    }
    async function refresh() {
        if (refreshing || busy)
            return;
        refreshing = true;
        const ticket = generation;
        try {
            const snapshot = await invoke<DiscoverySnapshot>('discovery_status');
            if (ticket === generation && !busy)
                render(snapshot);
        }
        catch (error) {
            if (ticket === generation)
                el('testerror').textContent = tr `No se pudo leer la sesión: ${errorMessage(error)}`;
        }
        finally {
            refreshing = false;
        }
    }
    async function command(name: string, args?: Record<string, unknown>) {
        if (busy)
            return;
        generation++;
        busy = true;
        localMessage = '';
        button('startdiscovery').disabled = true;
        button('stopdiscovery').disabled = true;
        try {
            current = await invoke<DiscoverySnapshot>(name, args);
        }
        catch (error) {
            localMessage = errorMessage(error);
            el('testerror').textContent = localMessage;
        }
        finally {
            busy = false;
            if (current)
                render(current);
        }
    }
    button('startdiscovery').addEventListener('click', () => {
        if (!select.value)
            return;
        void command('start_discovery', { interface: select.value, seconds: Number((el('testseconds') as HTMLSelectElement).value), applePrepared: (el('appleprepared') as HTMLInputElement).checked });
    });
    button('stopdiscovery').addEventListener('click', () => { void command('stop_discovery'); });
    button('exportdiscovery').addEventListener('click', async () => {
        if (exporting)
            return;
        exporting = true;
        button('exportdiscovery').disabled = true;
        try {
            const path = await invoke<string | null>('export_discovery_log');
            if (path)
                localMessage = tr `Registro guardado: ${path}`;
        }
        catch (error) {
            localMessage = tr `No se pudo exportar: ${errorMessage(error)}`;
        }
        finally {
            exporting = false;
            el('testerror').textContent = localMessage;
            button('exportdiscovery').disabled = current?.sessionId == null;
        }
    });
    select.addEventListener('change', () => {
        if (current)
            render(current);
    });
    const timer = setInterval(() => {
        if (!document.hidden)
            void refresh();
    }, 1000);
    window.addEventListener('beforeunload', () => clearInterval(timer), { once: true });
    void refresh();
    return {
        refresh, active, hasSession: () => current?.sessionId != null,
        setInterfaces(interfaces: PcapInterface[]) {
            if (active())
                return;
            const previous = select.value;
            select.replaceChildren();
            for (const item of interfaces) {
                const option = document.createElement('option');
                option.value = item.name;
                option.textContent = tr `${item.description || item.name} · monitor ${item.rfmonCapability} · API PCAP envío: ${item.packetInjectionApiPresent ? translate('presente (no prueba AWDL)') : translate('ausente')}`;
                select.append(option);
            }
            const preferred = interfaces.find(item => item.name === previous) || interfaces.find(item => /wireless|wi-fi|802\.11/i.test(item.description) && !/virtual/i.test(item.description));
            if (preferred)
                select.value = preferred.name;
            if (current)
                render(current);
        },
    };
}
