import { errorMessage, messageKey, mountLanguage, t as translate, tr, H } from '../shared/i18n';
import { version as appVersion } from '../package.json';
import { networkChange } from '../shared/network';
import { connectionLabel } from '../shared/connection';
import { mountUpdates } from './updates';
import { batchProgress } from '../shared/batch';
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { mountTheme, toast, TransferTracker, presentation, phaseLabel, invitationState, formatBytes } from '../shared/ui';
type NetworkInterface = {
    address: string;
    name: string;
    description: string;
    kind: string;
    private: boolean;
    physical: boolean;
    recommended: boolean;
    networkId: string;
};
type Firewall={scope:{executable:string;address:string;port:number;interfaceAlias:string;profile:string;subnet:string;edgeTraversal:string};status:string;ownedRules:{name:string;program:string;ports:string[];local:string[];remote:string[]}[];allowRules:string[];blockingRules:string[];otherExecutablePaths:string[];planId:string};
type Settings = {
    destination: string;
    quotaBytes: number;
    tlsCert: string | null;
    tlsKey: string | null;
    hostname: string;
    concurrency: number;
};
type Device = {
    id: string;
    name: string;
    code: string;
    phase: string;
    expiresAt: number;
};
type Transfer = {
    id: string;
    peerId: string;
    name: string;
    direction: string;
    size: number;
    done: number;
    phase: string;
    sha256: string | null;
    bytesPerSecond: number;
    etaSeconds: number | null;
    error: string | null;
    startedAt: number;
    updatedAt: number;
};
type Receipt = {
    peerName: string;
    directory: string | null;
};
type State = {
    running: boolean;
    starting: boolean;
    origin: string | null;
    listenAddress: string | null;
    requestsReceived: number;
    remoteRequestsReceived: number;
    lastRemoteAddress: string | null;
    url: string | null;
    qrSvg: string | null;
    pairingExpiresAt: number;
    secure: boolean;
    managedTls?: boolean;
    settings: Settings;
    devices: Device[];
    files: {
        id: string;
        name: string;
        size: number;
        sha256: string;
    }[];
    transfers: Transfer[];
    history: Transfer[];
    receipts: Record<string, Receipt>;
    logs: {
        at: number;
        event: string;
        detail: string;
    }[];
};
const size = formatBytes;
const securityText = ('HTTP no cifra archivos ni sesiones. Cualquier persona con acceso al tráfico de esta red puede observar o alterar los datos y robar una sesión. Úsalo solo en una red privada de confianza. SHA-256 detecta corrupción, pero no autentica un canal HTTP. Para datos sensibles, configura HTTPS con un certificado que Safari ya confíe.');
export function mountDirect(container: HTMLElement, isActive: () => boolean) {
    container.innerHTML = H(`
  <div class="direct-topbar"><div class="toolbar"><span id="direct-state" class="badge">Detenido</span><button id="direct-security" class="security-indicator" aria-haspopup="dialog">◇ Seguridad</button></div><div class="toolbar"><button id="direct-history-open">Historial</button><button id="direct-settings-open">Ajustes</button></div></div>
  <button id="direct-permission-open" hidden>Permitir conexiones en esta red</button><button id="direct-help-open" class="text-button">Solucionar conexión</button><p id="direct-message" class="status-message" role="status" aria-live="polite"></p>
  <div class="direct-grid">
    <section class="panel connect-card"><div class="eyebrow">01 / Conectar</div><h2>Un dispositivo, a un escaneo.</h2><p class="card-description">Escanea con la cámara del móvil.</p>
      <div id="direct-qr" class="qr-box"><span class="qr-placeholder" aria-hidden="true">▦</span><small>Tu QR aparecerá aquí</small></div>
      <p id="direct-expiry" class="invitation-state" aria-live="off"></p><button id="direct-start" class="primary wide">Activar conexión</button>
      <div class="toolbar qr-actions"><button id="direct-rotate" disabled>Renovar QR</button><button id="direct-copy" disabled>Copiar dirección</button></div>
      <details class="address-details"><summary>Dirección manual</summary><p id="direct-url" class="direct-url">Activa la conexión para obtener una invitación.</p></details>
      <div class="devices-heading"><h3>Dispositivos</h3><span id="direct-device-count" class="muted"></span></div><div id="direct-devices" aria-live="polite"></div>
    </section>
    <div class="file-cards">
      <section class="panel"><div class="step-icon" aria-hidden="true">↗</div><div class="eyebrow">02 / Enviar</div><h2>Comparte el original.</h2><p class="card-description">Audio, proyectos y cualquier archivo. Sin conversiones.</p><button id="direct-choose" class="droparea"><strong>Seleccionar archivos</strong><small>o arrástralos hasta aquí</small></button><div id="direct-files" class="selected-files"></div><button id="direct-clear" class="text-button" hidden>Retirar selección</button></section>
      <section class="panel receive-card"><div class="step-icon" aria-hidden="true">↙</div><div class="eyebrow">03 / Recibir</div><h2>Todo en su sitio.</h2><p class="card-description">Cada archivo necesita tu aprobación.</p><p id="direct-folder-path" class="path"></p><div class="toolbar"><button id="direct-folder">Cambiar carpeta</button><button id="direct-open-folder">Abrir carpeta</button></div><small id="direct-receive-state"></small></section>
    </div>
  </div>
  <section id="direct-active-section" class="panel section-gap" hidden><div class="panel-heading"><h2>En movimiento</h2><span id="direct-transfer-count" class="muted"></span></div><p id="direct-batch-status"></p><progress id="direct-batch-progress" max="100" value="0" aria-label="Progreso global"></progress><div class="toolbar"><button id="direct-accept-all">Aceptar pendientes</button><button id="direct-cancel-all">Cancelar pendientes</button></div><div id="direct-transfers"></div></section>
  <section id="direct-updates" class="panel" hidden></section>
  <dialog id="direct-help-dialog"><div class="dialog-heading"><h2>Solucionar conexión</h2><button data-close aria-label="Cerrar">×</button></div><ol><li>Conecta el PC y el móvil a la misma red. El PC puede usar Ethernet.</li><li>Evita redes de invitados y comprueba si tu VPN impide conexiones locales.</li><li>Activa la conexión y escanea un QR nuevo con la cámara del móvil.</li><li>Si Windows pide permiso de red, permite únicamente tu red privada de confianza.</li></ol><p>Una comprobación desde este PC no confirma que Safari pueda conectarse.</p><button id="direct-help-probe">Comprobar conexión</button><p id="direct-help-result" role="status"></p><details><summary>Permiso de red de Windows</summary><p>Permite este ejecutable y puerto solo en la interfaz y subred privada actuales. Windows pedirá autorización de administrador. No modifica reglas existentes ni permite acceso desde Internet.</p><button id="direct-firewall-inspect">Revisar permiso actual</button><pre id="direct-firewall-scope"></pre><p id="direct-firewall-status" role="status"></p><pre id="direct-firewall-result"></pre><label class="check-line"><input type="checkbox" id="direct-firewall-consent">Autorizo modificar únicamente los permisos de WinDrop mostrados.</label><button id="direct-firewall-apply">Permitir conexiones en esta red</button><button id="direct-firewall-remove" hidden>Eliminar permiso de WinDrop</button></details></dialog>
  <dialog id="direct-history-dialog" aria-labelledby="history-title"><div class="dialog-heading"><h2 id="history-title">Historial</h2><button class="icon-button" data-close aria-label="Cerrar historial">×</button></div><p>Las últimas transferencias y su resultado real.</p><div id="direct-history"></div></dialog>
  <dialog id="direct-settings-dialog" aria-labelledby="settings-title"><div class="dialog-heading"><h2 id="settings-title">Ajustes</h2><button class="icon-button" data-close aria-label="Cerrar ajustes">×</button></div>
    <h3>Ajustes generales</h3><label>Idioma<select id="direct-language"></select></label><label>Apariencia<select id="direct-theme" aria-label="Tema de la aplicación"></select></label><label class="check-line"><input type="checkbox" id="direct-auto">Conectar automáticamente en redes autorizadas</label><label class="check-line"><input type="checkbox" id="direct-notifications">Mostrar notificaciones</label><h3 class="section-gap">Recepción</h3><label>Carpeta actual<input id="direct-destination" readonly></label><p class="technical">Cámbiala desde Recibir. Los archivos ya aceptados conservan su carpeta original.</p>
    <details><summary>Ajustes avanzados</summary><p class="technical">Detén Direct para cambiar la conexión cuando terminen las transferencias. Se revocarán los dispositivos emparejados.</p><div class="form-grid"><label>Red local<small>Automático elige una red física privada. Ethernet también permite conectar un móvil por Wi-Fi.</small><select id="direct-interface" aria-label="Interfaz LAN"></select></label><label>Puerto<small>Canal de conexión local. Normalmente no necesitas cambiarlo.</small><input id="direct-port" type="number" min="0" max="65535" value="29876"></label></div><label>Transferencias concurrentes (1–4)<small>Número máximo de archivos que WinDrop transfiere al mismo tiempo.</small><input id="direct-concurrency" type="number" min="1" max="4" value="2"></label><label>Cuota de recepción (GiB; 0 = espacio disponible)<small>Espacio máximo que WinDrop puede utilizar para recibir archivos al mismo tiempo.</small><input id="direct-quota" type="number" min="0" value="0"></label>
    <details><summary>HTTPS con certificado de confianza</summary><p class="technical">El certificado debe ser válido para el nombre o IP y de confianza en Safari. No se evitan advertencias ni se instalan certificados.</p><label>Nombre DNS del certificado (opcional)<input id="direct-hostname" placeholder="Vacío: IP elegida"></label><div class="toolbar"><button id="direct-cert">Certificado PEM</button><button id="direct-key">Clave PEM</button><button id="direct-http">Usar HTTP</button></div><small id="direct-tls-files"></small></details>
    <button id="direct-save" class="primary section-gap">Guardar conexión</button><button id="direct-stop" class="danger section-gap" disabled>Detener y revocar</button><details class="section-gap"><summary>Diagnóstico y registro técnico</summary><p id="direct-network"></p><button id="direct-probe" disabled>Comprobar desde Windows</button><p id="direct-probe-result" role="status"></p><pre id="direct-logs"></pre></details></details>
    <p class="technical section-gap">WinDrop · ${appVersion}<br>Autor: Álvaro C. Gualda · GitHub: <a href="https://github.com/acoro1" target="_blank" rel="noopener noreferrer">acoro1</a></p>
  </dialog>
  <dialog id="direct-security-dialog" aria-labelledby="security-title"><div class="dialog-heading"><h2 id="security-title">Seguridad de la conexión</h2><button class="icon-button" data-close aria-label="Cerrar seguridad">×</button></div><p class="security-explanation">${securityText}</p><p>El QR es temporal y de un solo uso. Compara el código en ambas pantallas antes de aprobar. Detener Direct revoca las sesiones.</p></dialog>
  <dialog id="direct-consent-dialog" aria-labelledby="consent-title"><div class="dialog-heading"><h2 id="consent-title">Antes de conectar por HTTP</h2><button class="icon-button" data-close aria-label="Cancelar conexión">×</button></div><p class="security-explanation">${securityText}</p><p>La conexión automática recordará esta autorización solo para la red privada actual. Puedes desactivarla en Ajustes.</p><label class="check-line"><input id="direct-plaintext" type="checkbox"> Entiendo el riesgo y permito HTTP sin cifrado en esta red de confianza.</label><button id="direct-confirm-start" class="primary">Activar HTTP local</button></dialog>`);
    const el = (id: string) => container.querySelector<HTMLElement>(`#${id}`)!;
    const dialog = (id: string) => el(id) as HTMLDialogElement;
    mountUpdates(el('direct-updates'));
    mountLanguage(el('direct-language') as HTMLSelectElement);
    const preference = (key: string, fallback: boolean) => {
        try {
            return localStorage.getItem(key) === null ? fallback : localStorage.getItem(key) === 'true';
        }
        catch {
            return fallback;
        }
    };
    for (const [id, key] of [['direct-auto', 'windrop.autoConnect'], ['direct-notifications', 'windrop.notifications']]) {
        const input = el(id) as HTMLInputElement;
        input.checked = preference(key, true);
        input.onchange = () => {
            try {
                localStorage.setItem(key, String(input.checked));
            }
            catch { }
        };
    }
    const side = document.querySelector('.sidebar-foot')!;
    let directView = 'share';
    const openView = (view: string) => {
        document.querySelector('a[href="#direct-mode"]')?.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }));
        directView = view;
        for(const link of document.querySelectorAll<HTMLAnchorElement>('.sidebar .navitem'))link.classList.toggle('selected',link.getAttribute('href')===(view==='share'?'#direct-mode':'#'+view));
        for (const child of Array.from(container.children) as HTMLElement[])
            if (child.tagName !== 'DIALOG')
                child.hidden = view !== 'share';
        el('direct-updates').hidden = view !== 'updates';
        if (view === 'settings')
            dialog('direct-settings-dialog').showModal();
        if (view === 'history')
            dialog('direct-history-dialog').showModal();
    };
    for (const [key, label] of [['history', 'Historial'], ['updates', 'Actualizaciones'], ['settings', 'Ajustes']]) {
        const a = document.createElement('a');
        a.className = 'navitem';
        a.href = '#' + key;
        a.textContent = translate(label);
        a.dataset.i18n = label;
        a.onclick = e => { e.preventDefault(); openView(key); };
        side.before(a);
    }
    document.querySelector('a[href="#direct-mode"]')?.addEventListener('click', () => {
        if (directView !== 'share') {
            directView = 'share';
            for (const child of Array.from(container.children) as HTMLElement[])
                if (child.tagName !== 'DIALOG')
                    child.hidden = false;
            el('direct-updates').hidden = true;
        }
    });
    el('direct-help-open').onclick = () => dialog('direct-help-dialog').showModal();
    el('direct-help-probe').onclick = async () => {
        try {
            await invoke<string>('direct_probe');el('direct-help-result').textContent=translate('Windows recibe la página del móvil. Falta comprobar la conexión desde Safari.');
        }
        catch {
            el('direct-help-result').textContent = translate('Activa la conexión y comprueba que ambos dispositivos estén en la misma red.');
        }
    };
    let firewall:Firewall|undefined,firewallBusy=false,firewallAt=0,firewallBound='';
    const permissionMessage=()=>translate(!state?.running?'Activa la conexión para revisar su permiso de red.':!firewall?'Comprobando permiso de red…':firewall.status==='permissionRequired'?'Se necesita permiso de red':firewall.status==='public'?'La red es pública. WinDrop no cambiará su perfil.':firewall.status==='blocked'||firewall.status==='policyBlocked'?'Una regla de bloqueo o política de Windows impide la conexión.':firewall.status==='allowed'?'Permiso configurado. La accesibilidad desde otro dispositivo sigue pendiente.':firewall.status==='firewallOff'?'El firewall está desactivado. WinDrop no modificará la seguridad de Windows.':'No se pudo confirmar el permiso de red.');
    async function inspectFirewall(force=false){
        if(firewallBusy||(!force&&Date.now()-firewallAt<15000))return;
        firewallBusy=true;
        try{
            firewall=await invoke<Firewall>('direct_firewall_status');firewallAt=Date.now();firewallBound=state?.listenAddress||'';
            const p=firewall.scope;
            el('direct-firewall-scope').textContent=[translate('Aplicación')+': '+p.executable,translate('Interfaz')+': '+p.interfaceAlias,translate('Perfil')+': '+p.profile,translate('Dirección local')+': '+p.address,translate('Puerto')+': TCP '+p.port,translate('Dispositivos permitidos')+': '+p.subnet,translate('Acceso desde Internet')+': '+translate('No permitido')].join('\n');
            el('direct-firewall-status').textContent=permissionMessage();
            (el('direct-firewall-apply') as HTMLButtonElement).disabled=!state?.running||!['permissionRequired','allowed','unknown'].includes(firewall.status)||p.profile!=='Private';
            el('direct-firewall-remove').hidden=!firewall.ownedRules.length;
            el('direct-firewall-result').textContent=firewall.ownedRules.length?translate('Permisos propios revisados')+':\n'+firewall.ownedRules.map(r=>r.name+' · '+r.program+' · TCP '+r.ports.join(',')+' · '+r.remote.join(',')).join('\n'):'';
        }catch{firewall=undefined;el('direct-firewall-status').textContent=translate('No se pudo confirmar el permiso de red.');}
        finally{firewallBusy=false;}
    }
    const openPermission=async()=>{dialog('direct-help-dialog').showModal();const details=el('direct-firewall-apply').closest('details');if(details)details.open=true;await inspectFirewall(true);};
    el('direct-permission-open').onclick=()=>void openPermission();
    el('direct-firewall-inspect').onclick=()=>void inspectFirewall(true);
    async function changePermission(remove=false){
        if(!(el('direct-firewall-consent') as HTMLInputElement).checked){el('direct-firewall-result').textContent=translate('Marca la casilla para autorizar el permiso de red.');return;}
        if(!firewall){await inspectFirewall(true);return;}
        if(remove&&!window.confirm(translate('¿Eliminar los permisos propios mostrados? Windows solicitará autorización.'))){return;}
        const planId=firewall.planId;
        (el('direct-firewall-apply') as HTMLButtonElement).disabled=true;(el('direct-firewall-remove') as HTMLButtonElement).disabled=true;
        try{await invoke('direct_network_permission',{consent:true,planId,remove});await inspectFirewall(true);el('direct-firewall-result').textContent=translate(remove?'Permiso eliminado y verificado.':'Permiso verificado. Vuelve a escanear el QR desde tu móvil.');}
        catch{await inspectFirewall(true);el('direct-firewall-result').textContent=translate('Windows no pudo verificar la operación. Revisa el permiso antes de reintentar.');}
        finally{(el('direct-firewall-consent') as HTMLInputElement).checked=false;(el('direct-firewall-remove') as HTMLButtonElement).disabled=false;}
    }
    el('direct-firewall-apply').onclick=()=>void changePermission();el('direct-firewall-remove').onclick=()=>void changePermission(true);
    el('direct-cancel-all').onclick = async () => {
        for (const t of state?.transfers || [])
            if (!presentation(t).terminal) {
                try {
                    await invoke('direct_cancel', { id: t.id });
                }
                catch (e) {
                    fail(e);
                }
            }
        await refresh();
    };
    el('direct-accept-all').onclick = async () => {
        for (const t of state?.transfers || [])
            if (t.direction === 'incoming' && t.phase === 'pending') {
                try {
                    await invoke('direct_receive', { id: t.id, accept: true });
                }
                catch (e) {
                    fail(e);
                }
            }
        await refresh();
    };
    let state: State | undefined, settings: Settings | undefined, lastQr = undefined as string | undefined, lastQrRunning = undefined as boolean | undefined, lastView = '', lastTransferStructure = '', busy = false, refreshing = false, probeBusy = false, lastFailure = '';
    let consentNotice: HTMLElement | undefined;
    const tracker = new TransferTracker(), announced = new Set<string>(), pendingNotices = new Map<string, HTMLElement>(), dismissTimes = new Map<string, number>(), dismissed = new Set<string>();
    const msg = (text: string) => { el('direct-message').textContent = text; };
    const fail = (e: unknown) => {
        msg(translate('No se pudo completar la acción.'));
        const text = errorMessage(e);
        if (text !== lastFailure)
            toast(translate('Revisa la operación'), text);
        lastFailure = text;
    };
    const openFolder = (id?: string) => invoke('direct_open_folder', { transferId: id ?? null });
    const button = (text: string, fn: () => Promise<unknown> | void) => {
        const b = document.createElement('button');
        b.textContent = text;
        const key=messageKey(text);if(key)b.dataset.i18n=key;
        b.onclick = () => {
            try {
                void Promise.resolve(fn()).then(() => refresh()).catch(fail);
            }
            catch (e) {
                fail(e);
            }
        };
        return b;
    };
    const line = (text: string) => { const div = document.createElement('div'); div.className = 'adapter'; div.textContent = text; return div; };
    for (const d of container.querySelectorAll<HTMLDialogElement>('dialog')) {
        d.addEventListener('keydown', e => {
            if (e.key === 'Escape') {
                e.preventDefault();
                d.close();
            }
        });
        d.querySelector('[data-close]')?.addEventListener('click', () => d.close());
        d.addEventListener('click', e => {
            if (e.target === d) {
                const r = d.getBoundingClientRect();
                if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom)
                    d.close();
            }
        });
    }
    el('direct-settings-open').onclick = () => { (el('direct-concurrency') as HTMLInputElement).value = String(state?.settings.concurrency || 2); dialog('direct-settings-dialog').showModal(); };
    el('direct-history-open').onclick = () => dialog('direct-history-dialog').showModal();
    el('direct-security').onclick = () => dialog('direct-security-dialog').showModal();
    mountTheme(el('direct-theme') as HTMLSelectElement);
    function showTls() { el('direct-tls-files').textContent = settings?.tlsCert ? tr `Certificado: ${settings.tlsCert} · Clave ${settings.tlsKey ? translate('seleccionada') : translate('pendiente')}` : translate('HTTP local · sin certificado configurado'); }
    function renderTransfers() {
        if (!state)
            return;
        const peers = new Set(state.devices.map(device => device.id));
        const session = new Map(state.transfers.filter(t => peers.has(t.peerId)).map(t => [t.id, t]));
        for (const t of state.history)
            if (peers.has(t.peerId) && !session.has(t.id))
                session.set(t.id, t);
        const files = [...session.values()], b = batchProgress(files);
        el('direct-batch-status').textContent = files.length + translate(' archivos de la sesión · ') + b.completed + translate(' completados · ') + b.pending + translate(' pendientes · ') + b.failed + translate(' fallidos/cancelados');
        (el('direct-batch-progress') as HTMLProgressElement).value = b.percent;
        const all = files.filter(t => !dismissed.has(t.id) && (!presentation(t).terminal || Date.now() - (dismissTimes.get(t.id) ?? 0) < 6500));
        el('direct-active-section').hidden = !all.length;
        el('direct-transfer-count').textContent = String(all.length);
        const structure = JSON.stringify(all.map(t => [t.id, t.phase, t.error]));
        if (structure === lastTransferStructure) {
            for (const t of all) {
                const row = document.getElementById(`direct-transfer-${t.id}`);
                if (row) {
                    row.querySelector('progress')!.value = presentation(t).percent;
                    row.querySelector('.transfer-meta')!.textContent = `${size(t.done)} / ${size(t.size)}${presentation(t).busy && t.phase !== 'verifying' ? ` · ${size(t.bytesPerSecond)}/s` : ''}`;
                }
            }
            return;
        }
        lastTransferStructure = structure;
        el('direct-transfers').replaceChildren();
        for (const t of all.slice().reverse()) {
            const view = presentation(t), row = document.createElement('article');
            row.className = `transfer ${view.terminal ? 'final' : ''}`;
            row.dataset.phase = t.phase;
            row.id = `direct-transfer-${t.id}`;
            const head = document.createElement('div');
            head.className = 'transfer-head';
            const name = document.createElement('strong');
            name.textContent = `${t.direction === 'incoming' ? '↙' : '↗'} ${t.name}`;
            const label = document.createElement('span');
            label.className = 'badge';
            label.textContent = view.label;
            head.append(name, label);
            const p = document.createElement('progress');
            p.max = 100;
            p.value = view.percent;
            p.setAttribute('aria-label', tr `Progreso de ${t.name}`);
            const meta = document.createElement('p');
            meta.className = 'transfer-meta';
            meta.textContent = `${size(t.done)} / ${size(t.size)}${view.busy && t.phase !== 'verifying' ? ` · ${size(t.bytesPerSecond)}/s` : ''}`;
            row.append(head, p, meta);
            const actions = document.createElement('div');
            actions.className = 'toolbar';
            if (t.phase === 'pending' && t.direction === 'incoming')
                actions.append(button(translate('Aceptar archivo'), () => invoke('direct_receive', { id: t.id, accept: true })), button(translate('Rechazar'), () => invoke('direct_receive', { id: t.id, accept: false })));
            else if (view.terminal)
                actions.append(button(translate('Cerrar'), () => { dismissed.add(t.id); renderTransfers(); }));
            else
                actions.append(button(translate('Cancelar'), () => invoke('direct_cancel', { id: t.id })));
            if (t.phase === 'awaiting_verification')
                row.append(line(translate('El navegador debe seleccionar el archivo guardado para confirmar SHA-256. Esta verificación sigue pendiente.')));
            if (t.error) {
                const details = document.createElement('details'), summary = document.createElement('summary');
                summary.textContent = translate('Información del error');
                details.append(summary, line(translate(t.error)));
                row.append(details);
            }
            row.append(actions);
            el('direct-transfers').append(row);
        }
    }
    async function refresh() {
        if (refreshing)
            return;
        refreshing = true;
        try {
            state = await invoke<State>('direct_status');
            lastFailure = '';
            if (!settings) {
                settings = { ...state.settings };
                (el('direct-quota') as HTMLInputElement).value = String(settings.quotaBytes / 1073741824);
                (el('direct-hostname') as HTMLInputElement).value = settings.hostname;
                showTls();
            }
            settings.destination = state.settings.destination;
            (el('direct-destination') as HTMLInputElement).value = state.settings.destination;
            el('direct-folder-path').textContent = state.settings.destination.replace(/^\\\\\?\\/, '');
            const occupied = state.running || state.starting;
            el('direct-state').textContent = translate(connectionLabel(state.running,state.starting,firewall?.status,state.devices.filter(d=>d.phase==='approved').length));
            el('direct-state').classList.toggle('ok', state.running);
            el('direct-start').hidden = state.running;
            (el('direct-start') as HTMLButtonElement).disabled = state.starting || networkBusy || (!manualAddress&&!networks.some(n=>n.recommended));
            el('direct-security').textContent = state.running ? (state.secure ? translate('◇ HTTPS · cifrado') : translate('◇ HTTP · sin cifrado')) : translate('◇ Seguridad');
            for (const id of ['direct-interface', 'direct-port', 'direct-quota', 'direct-hostname', 'direct-cert', 'direct-key', 'direct-http', 'direct-save'])
                (el(id) as HTMLInputElement).disabled = occupied;
            (el('direct-stop') as HTMLButtonElement).disabled = !occupied;
            for (const id of ['direct-rotate', 'direct-copy'])
                (el(id) as HTMLButtonElement).disabled = networkMissing || (id === 'direct-copy' ? !state.url : !state.running);
            (el('direct-probe') as HTMLButtonElement).disabled = !state.running || probeBusy;
            el('direct-permission-open').hidden=!state.running||firewall?.status==='allowed';
            if(firewallBound!==(state.listenAddress||'')){firewall=undefined;firewallAt=0;}void inspectFirewall();
            if (state.running && state.listenAddress) {
                (el('direct-port') as HTMLInputElement).value = state.listenAddress.split(':')[1];
                if (!networkMissing)
                    msg(firewall?.status==='allowed'?translate('Servidor iniciado. Escanea el QR; falta confirmar el acceso desde tu móvil.'):permissionMessage());
            }
            if (networkMissing) {
                el('direct-qr').replaceChildren();
            }
            else if (lastQr !== (state.qrSvg || '') || lastQrRunning !== state.running) {
                lastQrRunning = state.running;
                lastQr = state.qrSvg || '';
                el('direct-qr').replaceChildren();
                if (lastQr) {
                    const img = document.createElement('img');
                    img.alt = translate('QR temporal para conectar con WinDrop');
                    img.width = 208;
                    img.height = 208;
                    img.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(lastQr)}`;
                    el('direct-qr').append(img);
                }
                else {
                    const icon = document.createElement('span');
                    icon.className = 'qr-placeholder';
                    icon.textContent = '▦';
                    icon.setAttribute('aria-hidden', 'true');
                    const text = document.createElement('small');
                    text.textContent = state.running ? translate('Renueva la invitación para conectar') : translate('Activa la conexión para crear tu QR');
                    el('direct-qr').append(icon, text);
                }
            }
            el('direct-url').textContent = state.url || state.origin || translate('La dirección estará disponible al activar la conexión.');
            el('direct-expiry').textContent = invitationState(state.running, state.url, state.pairingExpiresAt).label;
            el('direct-device-count').textContent = tr `${state.devices.filter(d => d.phase === 'approved').length} conectados`;
            el('direct-receive-state').textContent = state.running ? translate('Disponible para dispositivos aprobados.') : translate('Activa la conexión para recibir archivos.');
            el('direct-network').textContent = tr `Escucha: ${state.listenAddress ?? translate('ninguna')} · ${state.origin ?? translate('detenido')}\nPeticiones: ${state.requestsReceived}; otras IP: ${state.remoteRequestsReceived}. ${state.remoteRequestsReceived ? translate('Tráfico remoto observado; confirma el dispositivo.') : translate('Sin conexión remota observada en esta sesión.')}`;
            el('direct-logs').textContent = state.logs.map(l => `${new Date(l.at * 1000).toLocaleTimeString()} ${l.event}: ${l.detail}`).join('\n');
            for (const t of tracker.update([...state.history, ...state.transfers])) {
                dismissTimes.set(t.id, Date.now());
                const title = t.phase === 'completed' ? (t.direction === 'incoming' ? translate('Archivo recibido') : translate('Archivo enviado')) : translate(phaseLabel[t.phase] || 'Transferencia finalizada');
                toast(title, `${t.name} · ${t.phase === 'failed' ? translate('No se pudo completar. Revisa la carpeta, el espacio libre y la conexión.') : presentation(t).label}`, t.phase === 'completed' && t.direction === 'incoming' ? { label: translate('Abrir carpeta'), run: () => openFolder(t.id).then(() => { }) } : undefined);
            }
            const pendingRequests = [...state.devices, ...state.transfers].filter(t => t.phase === 'pending');
            for (const [id, notice] of pendingNotices)
                if (!pendingRequests.some(t => t.id === id)) {
                    notice.remove();
                    pendingNotices.delete(id);
                }
            for (const request of pendingRequests)
                if (!announced.has(request.id)) {
                    announced.add(request.id);
                    pendingNotices.set(request.id, toast(translate('Solicitud pendiente'), tr `${request.name} · Revisa el código o archivo antes de aceptar.`));
                }
            const key = JSON.stringify([state.devices, state.files, state.history, state.receipts]);
            if (key !== lastView) {
                lastView = key;
                el('direct-devices').replaceChildren();
                if (!state.devices.length)
                    el('direct-devices').append(line(translate('Sin dispositivos todavía.')));
                for (const d of state.devices) {
                    const row = line(`${d.name} · ${d.phase === 'pending' ? tr `Comprueba el código ${d.code}` : translate('Conectado')}`), actions = document.createElement('div');
                    actions.className = 'toolbar';
                    if (d.phase === 'pending')
                        actions.append(button(translate('Aprobar código'), () => invoke('direct_decide_pair', { peer: d.id, accept: true })), button(translate('Rechazar'), () => invoke('direct_decide_pair', { peer: d.id, accept: false })));
                    else
                        actions.append(button(translate('Revocar'), () => invoke('direct_revoke', { peer: d.id })));
                    row.append(actions);
                    el('direct-devices').append(row);
                }
                el('direct-files').replaceChildren();
                for (const f of state.files) {
                    const row = line(`${f.name} · ${size(f.size)}`), info = document.createElement('details'), summary = document.createElement('summary');
                    summary.textContent = translate('Integridad SHA-256');
                    info.append(summary, line(f.sha256));
                    row.append(info);
                    el('direct-files').append(row);
                }
                el('direct-clear').hidden = !state.files.length;
                el('direct-history').replaceChildren();
                if (!state.history.length)
                    el('direct-history').append(line(translate('Tu historial aparecerá aquí.')));
                for (const t of state.history.slice().reverse()) {
                    const receipt = state.receipts?.[t.id], row = line(t.name), text = document.createElement('small');
                    text.textContent = `${receipt?.peerName || translate('Dispositivo anterior')} · ${t.direction === 'incoming' ? translate('Recepción') : translate('Envío')} · ${size(t.size)} · ${new Date(t.updatedAt * 1000).toLocaleString(undefined)} · ${presentation(t).label}`;
                    row.append(text);
                    if (t.direction === 'incoming' && t.phase === 'completed' && receipt?.directory)
                        row.append(button(translate('Abrir carpeta'), () => openFolder(t.id)));
                    if (t.sha256) {
                        const details = document.createElement('details'), summary = document.createElement('summary');
                        summary.textContent = 'SHA-256';
                        details.append(summary, line(t.sha256));
                        row.append(details);
                    }
                    el('direct-history').append(row);
                }
            }
            renderTransfers();
            if (directView !== 'share')
                el('direct-active-section').hidden = true;
            if (state.running && !state.url && !networkMissing && !state.devices.some(d => d.phase === 'pending'))
                void invoke('direct_rotate').catch(fail);
        }
        catch (e) {
            fail(e);
        }
        finally {
            refreshing = false;
        }
    }
    for(const id of ['direct-history-dialog','direct-settings-dialog'])dialog(id).addEventListener('close',()=>{if(directView!=='share')openView('share');});
    let networks: NetworkInterface[] = [], networkBusy = false, networkMissing = false, manualAddress = '', autoPaused=false, boundNetwork='', managedAddress='';
    try { manualAddress=localStorage.getItem('windrop.manualInterface')||'';const savedPort=Number(localStorage.getItem('windrop.port'));if(Number.isInteger(savedPort)&&savedPort>0&&savedPort<=65535)(el('direct-port') as HTMLInputElement).value=String(savedPort); } catch {}
    const trustKey = (n: NetworkInterface) => 'windrop.trustedHttp.' + JSON.stringify([n.networkId, n.address, n.description]);
    const trusted = (n: NetworkInterface) => preference(trustKey(n), false);
    let managedRetryAt = 0;
    async function scanNetwork(initial = false) {
        if (networkBusy)
            return;
        networkBusy = true;
        try {
            const next = await invoke<NetworkInterface[]>('direct_interfaces');
            networks = next;
            if(manualAddress&&!next.some(n=>n.address===manualAddress))manualAddress='';
            const select = el('direct-interface') as HTMLSelectElement;
            const chosen = next.find(n => n.address === manualAddress) || next.find(n => n.recommended);
            select.replaceChildren(new Option(translate('Automático'), ''));
            for (const n of next)
                select.append(new Option(n.name + ' · ' + n.address + (n.recommended ? ' ✓' : ''), n.address));
            const bound = state?.listenAddress?.split(':')[0];
            const transition=networkChange(!!state?.running,managedAddress&&boundNetwork?{address:managedAddress,networkId:boundNetwork}:undefined,next,!!state?.transfers.some(t=>!presentation(t).terminal),bound);
            networkMissing = transition!=='keep';
            select.value = manualAddress;
            if (networkMissing) {
                msg(translate('La red ha cambiado. Espera a que terminen las transferencias para volver a conectar.'));
                el('direct-qr').replaceChildren();
                lastQr = undefined;
                (el('direct-copy') as HTMLButtonElement).disabled = true;
                if (transition==='stop') {
                    await invoke('direct_stop');
                    await refresh();
                }
            }
            const tls = state?.managedTls || state?.settings.tlsCert;
            if (!autoPaused && !state?.running && !state?.starting && chosen?.private && preference('windrop.autoConnect', true) && (tls || trusted(chosen))
                && (!state?.managedTls || Date.now() >= managedRetryAt)) {
                if (state?.managedTls) managedRetryAt = Date.now() + 60_000;
                await start(!tls && trusted(chosen));
            }
            else if (initial && !state?.running)
                msg(translate(chosen ? 'Activa la conexión para conectar tu móvil de forma segura.' : 'No encontramos una red privada. Comprueba la conexión de Windows y abre Solucionar conexión.'));
        }
        catch {
            msg(translate('No pudimos comprobar la red. Abre Solucionar conexión.'));
        }
        finally {
            networkBusy = false;
        }
    }
    (el('direct-interface') as HTMLSelectElement).onchange = () => { manualAddress = (el('direct-interface') as HTMLSelectElement).value; };
    async function start(allowPlaintext: boolean) {
        const address = manualAddress || networks.find(n => n.recommended)?.address || '', port = Number((el('direct-port') as HTMLInputElement).value);
        if (!address) {
            dialog('direct-settings-dialog').showModal();
            const advanced = el('direct-interface').closest('details');
            if (advanced)
                advanced.open = true;
            el('direct-interface').focus();
            toast(translate('No encontramos una red privada'), translate('Conecta el PC y el móvil a la misma red. Abre Solucionar conexión para recibir ayuda.'));
            return;
        }
        if (!Number.isInteger(port) || port < 0 || port > 65535) {
            toast(translate('Puerto no válido'), translate('Introduce un número entre 0 y 65535.'));
            return;
        }
        try {
            await invoke('direct_start', { address, port, allowPlaintext });
            networkMissing = false;
            const selected = networks.find(n => n.address === address);
            boundNetwork=selected?.networkId||'';
            managedAddress=address;
            autoPaused=false;
            if (allowPlaintext && selected?.private) {
                try {
                    localStorage.setItem(trustKey(selected), 'true');
                }
                catch { }
            }
            msg(translate('Conexión activada. Escanea el QR para continuar.'));
            await refresh();
        }
        catch (e) {
            fail(e);
        }
    }
    el('direct-start').onclick = () => {
        if (!manualAddress && !networks.some(n => n.recommended)) {
            void start(false);
            return;
        }
        if (state?.managedTls || state?.settings.tlsCert)
            void start(false);
        else {
            (el('direct-plaintext') as HTMLInputElement).checked = false;
            dialog('direct-consent-dialog').showModal();
        }
    };
    el('direct-confirm-start').onclick = () => {
        if (!(el('direct-plaintext') as HTMLInputElement).checked) {
            consentNotice?.remove();
            consentNotice = toast(translate('Confirma el uso de HTTP'), translate('Lee el aviso y marca la casilla para continuar.'));
            return;
        }
        consentNotice?.remove();
        consentNotice = undefined;
        dialog('direct-consent-dialog').close();
        void start(true);
    };
    el('direct-stop').onclick = async () => {
        if (state?.transfers.some(t => !presentation(t).terminal)) {
            toast(translate('Hay transferencias pendientes'), translate('Espera a que terminen o cancélalas antes de detener Direct.'));
            return;
        }
        try {
            autoPaused=true;
            await invoke('direct_stop');
            msg(translate('Conexión detenida. Dispositivos revocados.'));
            await refresh();
        }
        catch (e) {
            fail(e);
        }
    };
    el('direct-rotate').onclick = () => void invoke('direct_rotate').then(() => refresh()).catch(fail);
    el('direct-copy').onclick = () => {
        if (state?.url)
            void navigator.clipboard.writeText(state.url).then(() => toast(translate('Dirección copiada'), translate('La invitación es temporal y de un solo uso.'))).catch(fail);
    };
    el('direct-open-folder').onclick = () => void openFolder().catch(fail);
    el('direct-folder').onclick = async () => {
        try {
            const path = await open({ directory: true, multiple: false, title: translate('Carpeta para los siguientes archivos recibidos') });
            if (typeof path === 'string') {
                await invoke('direct_destination', { destination: path });
                await refresh();
                toast(translate('Carpeta guardada'), translate('Las recepciones ya aceptadas mantienen su carpeta original. Las siguientes usarán la nueva.'));
            }
        }
        catch (e) {
            fail(e);
        }
    };
    async function select(paths: string[]) {
        if (busy)
            return;
        busy = true;
        (el('direct-choose') as HTMLButtonElement).disabled = true;
        msg(translate('Preparando originales y calculando SHA-256…'));
        try {
            await invoke('direct_share', { paths });
            msg(paths.length ? translate('Archivos listos para el dispositivo aprobado.') : translate('Selección retirada.'));
            await refresh();
        }
        catch (e) {
            fail(e);
        }
        finally {
            busy = false;
            (el('direct-choose') as HTMLButtonElement).disabled = false;
        }
    }
    el('direct-choose').onclick = async () => {
        try {
            const paths = await open({ multiple: true, directory: false, title: translate('Enviar archivos originales') });
            if (paths)
                await select(Array.isArray(paths) ? paths : [paths]);
        }
        catch (e) {
            fail(e);
        }
    };
    el('direct-clear').onclick = () => void select([]);
    for (const [id, key] of [['direct-cert', 'tlsCert'], ['direct-key', 'tlsKey']] as const)
        el(id).onclick = async () => {
            try {
                const path = await open({ multiple: false, directory: false, filters: [{ name: 'PEM', extensions: ['pem', 'crt', 'key'] }] });
                if (typeof path === 'string' && settings) {
                    settings[key] = path;
                    showTls();
                }
            }
            catch (e) {
                fail(e);
            }
        };
    el('direct-http').onclick = () => {
        if (settings) {
            settings.tlsCert = null;
            settings.tlsKey = null;
            settings.hostname = '';
            (el('direct-hostname') as HTMLInputElement).value = '';
            showTls();
        }
    };
    el('direct-save').onclick = async () => {
        try {
            if (!settings)
                return;
            const quota = Number((el('direct-quota') as HTMLInputElement).value);
            if (!Number.isFinite(quota) || quota < 0 || !Number.isSafeInteger(Math.round(quota * 1073741824)))
                throw new Error(translate('Cuota no válida'));
            settings.concurrency = Number((el('direct-concurrency') as HTMLInputElement).value);
            settings.quotaBytes = Math.round(quota * 1073741824);
            settings.hostname = (el('direct-hostname') as HTMLInputElement).value.trim();
            await invoke('direct_configure', { settings });
            try {localStorage.setItem('windrop.manualInterface',manualAddress);localStorage.setItem('windrop.port',(el('direct-port') as HTMLInputElement).value);}catch{}
            toast(translate('Conexión guardada'), translate('Puedes activar Direct.'));
            dialog('direct-settings-dialog').close();
            await refresh();
        }
        catch (e) {
            fail(e);
        }
    };
    el('direct-probe').onclick = async () => {
        probeBusy = true;
        try {
            el('direct-probe-result').textContent = await invoke<string>('direct_probe');
        }
        catch (e) {
            el('direct-probe-result').textContent = errorMessage(e);
        }
        finally {
            probeBusy = false;
        }
    };
    getCurrentWebviewWindow().onDragDropEvent(e => {
        if (isActive()) {
            el('direct-choose').classList.toggle('dragging', e.payload.type === 'enter' || e.payload.type === 'over');
            if (e.payload.type === 'drop')
                void select(e.payload.paths);
        }
    }).then(unlisten => window.addEventListener('beforeunload', unlisten, { once: true })).catch(fail);
    window.addEventListener('windrop-language', () => { lastView = ''; lastTransferStructure = ''; firewallAt=0; void inspectFirewall(true); void refresh(); });
    void refresh().then(() => scanNetwork(true));
    setInterval(() => void refresh(), 1000);
    setInterval(() => void scanNetwork(), 10000);
}
