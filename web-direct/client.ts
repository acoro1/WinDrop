import { errorMessage, messageKey, mountLanguage, t as translate, tr, H } from '../shared/i18n';
import { BatchQueue, batchProgress } from '../shared/batch';
import { sha256 } from '@noble/hashes/sha2.js';
import { mountTheme, presentation, toast, TransferTracker, formatBytes } from '../shared/ui';
type Transfer = {
    id: string;
    name: string;
    size: number;
    done: number;
    phase: string;
    direction: string;
    sha256: string | null;
    bytesPerSecond: number;
    etaSeconds: number | null;
};
type Shared = {
    id: string;
    name: string;
    size: number;
    sha256: string;
    mediaType: string;
};
type RemoteState = {
    device: {
        id: string;
        name: string;
        code: string;
        phase: string;
    };
    secure: boolean;
    blockSize: number;
    concurrency: number;
    files: Shared[];
    transfers: Transfer[];
};
document.body.innerHTML = H(document.body.innerHTML);
const language = document.createElement('select');
language.setAttribute('aria-label', translate('Idioma'));
language.dataset.i18nAriaLabel='Idioma';document.querySelector('.mobile-header')!.append(language);
mountLanguage(language);
const el = (id: string) => document.getElementById(id)!;
mountTheme(el('mobile-theme') as HTMLSelectElement);
const tracker = new TransferTracker();
const hex = (bytes: Uint8Array) => Array.from(bytes, b => b.toString(16).padStart(2, '0')).join('');
const size = formatBytes;
const label: Record<string, string> = { verifying: 'Verificando archivo en disco', pending: 'Esperando aceptación', ready: 'Aceptada', receiving: 'Recibiendo', sending: 'Enviando', completed: 'SHA-256 verificado', rejected: 'Rechazada', cancelled: 'Cancelada', expired: 'Caducada', failed: 'Fallida', interrupted: 'Interrumpida; puedes reanudar', accepted: 'Recepción aceptada', awaiting_verification: 'Bytes enviados; verifica el archivo guardado', partial: 'Descarga parcial' };
const message = (text: string) => {
    if (el('status').textContent !== text)
        el('status').textContent = text;
};
let invitation = location.hash.slice(1);
history.replaceState(null, '', location.pathname);
let remote: RemoteState | undefined;
let lastFiles = '';
const prepared = new Map<string, string>();
const verifying = new Set<string>();
const jobs = new Map<string, {
    file: File;
    controller: AbortController;
    stopped: boolean;
    cancelled?: boolean;
    running: boolean;
    row: HTMLElement;
    text: HTMLElement;
    progress: HTMLProgressElement;
}>();
const cleanedJobs = new Set<string>();
const queue = new BatchQueue(() => remote?.concurrency || 2);
const queued = new Set<string>();
let batchIds = new Set<string>(), batchNotified = false;
async function runUpload(id: string) {
    if (queued.has(id))
        return;
    queued.add(id);
    try {
        await queue.run(async () => {
            if (!jobs.get(id)?.stopped)
                await runUploadNow(id);
        });
    }
    finally {
        queued.delete(id);
    }
}
// A dropped Wi-Fi connection must not leave Safari waiting without an end.
async function request<T>(path: string, options: RequestInit = {}): Promise<T> {
    const controller = new AbortController();
    const abort = () => controller.abort();
    if (options.signal?.aborted)
        abort();
    options.signal?.addEventListener('abort', abort, { once: true });
    const timer = setTimeout(abort, path.endsWith('/complete') ? 615000 : 95000);
    try {
        const response = await fetch(path, { ...options, signal: controller.signal });
        if (!response.ok)
            throw new Error(await response.text());
        return response.status === 204 ? undefined as T : await response.json() as T;
    }
    catch (e) {
        if (controller.signal.aborted && !options.signal?.aborted)
            throw new Error(translate('Tiempo de conexión agotado. Comprueba la Wi-Fi, la dirección y que Direct siga activo en Windows.'));
        if(e instanceof TypeError)throw new Error(translate(location.protocol==='https:'?'No se pudo establecer HTTPS. Comprueba la red y que Safari confíe en el certificado de Windows.':'No se pudo contactar con WinDrop. Comprueba la misma red, que Windows tenga la conexión activada y el permiso de red.'));
        throw e;
    }
    finally {
        clearTimeout(timer);
        options.signal?.removeEventListener('abort', abort);
    }
}
async function api<T>(path: string, method = 'GET', body?: unknown, signal?: AbortSignal): Promise<T> {
    return request<T>(path, { method, credentials: 'same-origin', headers: { 'X-WinDrop': '1', ...(body === undefined ? {} : { 'Content-Type': 'application/json' }) }, body: body === undefined ? undefined : JSON.stringify(body), signal });
}
function button(text: string, action: () => void | Promise<void>) { const b = document.createElement('button'); b.textContent = text; const key=messageKey(text);if(key)b.dataset.i18n=key;b.type = 'button'; b.onclick = () => void Promise.resolve(action()).catch(e => message(errorMessage(e))); return b; }
function detail(text: string) { const p = document.createElement('small'); p.textContent = text; return p; }
function showFiles(files: Shared[]) {
    const key = JSON.stringify(files);
    if (key === lastFiles)
        return;
    lastFiles = key;
    el('files').replaceChildren();
    el('zip-prepare').hidden = !files.length;
    if (!files.length)
        el('files').textContent = translate('El PC todavía no ha compartido archivos.');
    for (const file of files) {
        const row = document.createElement('article');
        const name = document.createElement('strong');
        name.textContent = file.name;
        const integrity = document.createElement('details'), summary = document.createElement('summary');
        summary.textContent = translate('Integridad SHA-256');
        integrity.append(summary, detail(file.sha256));
        row.append(name, detail(tr `${size(file.size)} · Original sin modificar`), integrity);
        row.append(button(translate('Preparar descarga'), async () => {
            const t = await api<Transfer>('/api/downloads', 'POST', { fileId: file.id });
            prepared.set(file.id, t.id);
            const link = document.createElement('a');
            link.className = 'download';
            link.textContent = translate('Descargar original');
            link.href = `/download/${t.id}`;
            link.download = file.name;
            row.querySelectorAll('.download,audio').forEach(x => x.remove());
            row.append(link);
            if (file.mediaType.startsWith('audio/'))
                row.append(button(translate('Escuchar vista previa'), () => {
                    const audio = document.createElement('audio');
                    audio.controls = true;
                    audio.preload = 'none';
                    audio.src = `/download/${t.id}?preview=true`;
                    audio.onerror = () => message(translate('Este navegador no reproduce el formato. Descarga el original; no se convierte.'));
                    row.append(audio);
                }));
            message(translate('Descarga preparada. Guarda el original y verifícalo en Actividad.'));
        }));
        el('files').append(row);
    }
}
function showTransfers(transfers: Transfer[]) {
    const batch = transfers.filter(t => batchIds.has(t.id)), summary = batchProgress(batch);
    (el('batch-progress') as HTMLProgressElement).value = summary.percent;
    el('batch-status').textContent = batch.length ? batch.length + translate(' archivos · ') + summary.completed + translate(' completados · ') + summary.pending + translate(' pendientes · ') + summary.failed + translate(' fallidos/cancelados · ') + size(summary.done) + ' / ' + size(summary.total) : '';
    if (summary.finished && !batchNotified) {
        batchNotified = true;
        toast(translate('Lote finalizado'), summary.completed + translate(' completados · ') + summary.failed + translate(' fallidos/cancelados'));
    }
    // Keep active file selectors intact while the person is choosing a saved file.
    for (const t of transfers) {
        let row = document.getElementById(`transfer-${t.id}`);
        if (!row) {
            row = document.createElement('article');
            row.id = `transfer-${t.id}`;
            row.className = 'transfer';
            const title = document.createElement('strong');
            title.textContent = t.name;
            const info = detail('');
            info.className = 'info';
            const progress = document.createElement('progress');
            progress.max = 1;
            progress.value = 0;
            progress.setAttribute('aria-label', tr `Progreso de ${t.name}`);
            row.append(title, info, progress, button(translate('Cancelar'), async () => { await api(`/api/${t.direction === 'incoming' ? 'uploads' : 'downloads'}/${t.id}`, 'DELETE'); }));
            if (t.direction === 'outgoing') {
                const input = document.createElement('input');
                input.type = 'file';
                input.setAttribute('aria-label', tr `Verificar archivo guardado ${t.name}`);
                input.onchange = async () => {
                    const file = input.files?.[0];
                    if (!file)
                        return;
                    verifying.add(t.id);
                    try {
                        const current = remote?.transfers.find(x => x.id === t.id) || t;
                        if (file.size !== current.size)
                            throw new Error(translate('El tamaño del archivo guardado no coincide'));
                        const h = sha256.create();
                        for (let offset = 0; offset < file.size; offset += 4 * 1024 * 1024) {
                            h.update(new Uint8Array(await file.slice(offset, offset + 4 * 1024 * 1024).arrayBuffer()));
                            message(tr `Verificando ${file.name}: ${size(offset)} / ${size(file.size)}`);
                        }
                        const digest = hex(h.digest());
                        if (digest !== current.sha256)
                            throw new Error(translate('SHA-256 distinto: el archivo no es idéntico'));
                        await api(`/api/downloads/${t.id}/verify`, 'POST', { sha256: digest });
                        message(tr `${file.name}: identidad binaria SHA-256 confirmada`);
                    }
                    catch (e) {
                        message(errorMessage(e));
                    }
                    finally {
                        verifying.delete(t.id);
                    }
                };
                const l = document.createElement('label');
                l.textContent = translate('Verificar archivo descargado ');
                l.append(input);
                row.append(l);
            }
            el('transfers').prepend(row);
        }
        const view = presentation(t);
        row.classList.toggle('final', view.terminal);
        row.dataset.phase = t.phase;
        row.querySelector('.info')!.textContent = `${view.label} · ${size(t.done)} / ${size(t.size)}${view.busy && t.phase !== 'verifying' ? ` · ${size(t.bytesPerSecond)}/s` : ''}`;
        row.querySelector('progress')!.value = view.percent / 100;
        for (const b of row.querySelectorAll('button'))
            b.disabled = view.terminal;
        const input = row.querySelector('label');
        if (input)
            input.hidden = view.terminal;
        const parent = el(view.terminal ? 'mobile-history-items' : 'transfers');
        if (row.parentElement !== parent)
            parent.prepend(row);
        row.hidden = !view.terminal && t.direction === 'incoming' && jobs.has(t.id);
        const job = jobs.get(t.id);
        if (job && view.terminal) {
            job.text.textContent = view.label;
            job.progress.value = view.percent / 100;
            for (const b of job.row.querySelectorAll('button'))
                b.disabled = true;
            if (!cleanedJobs.has(t.id)) {
                cleanedJobs.add(t.id);
                setTimeout(() => {
                    job.row.remove();
                    if (!job.running)
                        jobs.delete(t.id);
                }, 6500);
            }
        }
    }
    el('mobile-active').hidden = !transfers.some(t => !presentation(t).terminal && !(t.direction === 'incoming' && jobs.has(t.id)));
    const history = el('mobile-history-items');
    while (history.children.length > 200)
        history.lastElementChild?.remove();
}
let refreshing = false;
async function refresh() {
    if (refreshing)
        return;
    refreshing = true;
    try {
        const wasApproved = remote?.device.phase === 'approved';
        remote = await api<RemoteState>('/api/state');
        el('code').textContent = remote.device.code;
        const approved = remote.device.phase === 'approved';
        el('pair').hidden = approved;
        el('connected').hidden = !approved;
        if (!approved)
            message(translate('Solicitud enviada. Confirma el código en la ventana de Windows.'));
        else {
            if (!wasApproved)
                message(translate('Conectado al PC. Ya puedes enviar y recibir originales.'));
            showFiles(remote.files);
            showTransfers(remote.transfers);
            for (const t of tracker.update(remote.transfers)) {
                const title = t.phase === 'completed' ? (t.direction === 'incoming' ? translate('Archivo enviado') : translate('Archivo recibido')) : presentation(t).label;
                toast(title, `${t.name} · ${presentation(t).label}`);
                message(`${title}: ${t.name}`);
            }
        }
    }
    catch (e) {
        message(tr `Conexión no disponible: ${errorMessage(e)}. Escanea un QR nuevo si la sesión ha caducado.`);
    }
    finally {
        refreshing = false;
    }
}
el('security').textContent = location.protocol === 'https:' ? translate('HTTPS: conexión cifrada. Comprueba el nombre del PC y el código de emparejamiento.') : translate('HTTP local sin cifrado: archivos y sesión pueden ser observados o alterados por alguien en la red. Úsalo solo en una red privada de confianza. Para datos sensibles, configura HTTPS en Windows.');
el('mobile-security-label').textContent = location.protocol === 'https:' ? translate('◇ HTTPS · conexión cifrada') : translate('◇ HTTP · sin cifrado · más información');
el('connect').onclick = async () => {
    const connect = el('connect') as HTMLButtonElement;
    connect.disabled = true;
    try {
        if (!invitation)
            throw new Error(translate('Escanea un QR nuevo en Windows'));
        const d = await api<RemoteState['device']>('/api/pair', 'POST', { token: invitation, name: (el('device-name') as HTMLInputElement).value });
        invitation = '';
        el('code').textContent = d.code;
        (el('connect') as HTMLButtonElement).disabled = true;
        await refresh();
    }
    catch (e) {
        message(errorMessage(e));
        connect.disabled = false;
    }
};
async function runUploadNow(id: string) {
    const job = jobs.get(id)!;
    if (job.running)
        return;
    job.running = true;
    job.stopped = false;
    job.controller = new AbortController();
    const signal = job.controller.signal;
    try {
        let status = await api<{
            transfer: Transfer;
            prefixSha256: string | null;
        }>(`/api/uploads/${id}`);
        while (['pending', 'verifying'].includes(status.transfer.phase)) {
            if (job.stopped)
                return;
            job.text.textContent = status.transfer.phase === 'verifying' ? translate('Windows está verificando el archivo en disco...') : translate('Esperando aceptación en Windows…');
            await new Promise(r => setTimeout(r, 1000));
            status = await api(`/api/uploads/${id}`);
        }
        if (['rejected', 'cancelled', 'expired', 'failed'].includes(status.transfer.phase))
            throw new Error(translate(label[status.transfer.phase]||status.transfer.phase));
        if (status.transfer.phase === 'completed') {
            job.text.textContent = translate('Ya completada y verificada');
            return;
        }
        let offset = status.transfer.done;
        const h = sha256.create();
        for (let pos = 0; pos < offset; pos += 4 * 1024 * 1024) {
            if (job.stopped)
                return;
            h.update(new Uint8Array(await job.file.slice(pos, Math.min(pos + 4 * 1024 * 1024, offset)).arrayBuffer()));
            job.text.textContent = tr `Verificando prefijo para reanudar: ${size(pos)}`;
        }
        if (offset > 0 && hex(h.clone().digest()) !== status.prefixSha256)
            throw new Error(translate('Prefijo distinto: selecciona el archivo original; no se reanuda'));
        const start = performance.now(), base = offset;
        while (offset < job.file.size) {
            if (job.stopped)
                return;
            const chunk = new Uint8Array(await job.file.slice(offset, offset + 4 * 1024 * 1024).arrayBuffer());
            const result = await request<{
                offset: number;
                prefixSha256: string;
            }>(`/api/uploads/${id}/block?offset=${offset}`, { method: 'PUT', credentials: 'same-origin', headers: { 'X-WinDrop': '1', 'X-Block-Sha256': hex(sha256(chunk)), 'Content-Type': 'application/octet-stream' }, body: chunk, signal });
            h.update(chunk);
            offset += chunk.length;
            if (result.offset !== offset || result.prefixSha256 !== hex(h.clone().digest()))
                throw new Error(translate('El receptor no confirmó el bloque esperado'));
            const rate = (offset - base) / Math.max((performance.now() - start) / 1000, .001);
            job.progress.value = job.file.size ? offset / job.file.size : 1;
            job.text.textContent = `${size(offset)} / ${size(job.file.size)} · ${size(rate)}/s · ~${Math.ceil((job.file.size - offset) / rate)}s`;
        }
        job.text.textContent = translate('Todos los bloques recibidos. Windows está verificando SHA-256 del archivo en disco...');
        const done = await api<Transfer>(`/api/uploads/${id}/complete`, 'POST', { sha256: hex(h.digest()) }, signal);
        job.text.textContent = tr `Guardado en Windows · SHA-256 ${done.sha256}`;
        job.progress.value = 1;
    }
    catch (e) {
        job.text.textContent = job.cancelled ? translate('Cancelada') : job.stopped ? translate('Pausada. Puedes reanudar verificando el prefijo.') : tr `Interrumpida: ${errorMessage(e)}. Reanuda para verificar el prefijo.`;
        if (!job.stopped)
            toast(translate('No se pudo completar el envío'), errorMessage(e));
    }
    finally {
        job.running = false;
        await refresh();
        if (cleanedJobs.has(id) && !job.row.isConnected)
            jobs.delete(id);
    }
}
el('send').onclick = async () => {
    const files = (el('uploads') as HTMLInputElement).files;
    if (!files?.length)
        return;
    const selected = Array.from(files);
    if (selected.length > 64) {
        message(translate('Máximo 64 archivos por lote.'));
        return;
    }
    if ([...batchIds].some(id => !remote?.transfers.find(t => t.id === id) || !presentation(remote!.transfers.find(t => t.id === id)!).terminal)) {
        message(translate('Finaliza o cancela el lote actual.'));
        return;
    }
    batchIds = new Set();
    batchNotified = false;
    const b = el('send') as HTMLButtonElement;
    b.disabled = true;
    try {
        for (const file of selected) {
            try {
                const t = await api<Transfer>('/api/uploads', 'POST', { name: file.name, size: file.size });
                const row = document.createElement('article');
                const title = document.createElement('strong');
                title.textContent = file.name;
                const text = detail(translate('Solicitud enviada'));
                const progress = document.createElement('progress');
                progress.max = 1;
                progress.value = 0;
                const job = { file, controller: new AbortController(), stopped: false, cancelled: false, running: false, row, text, progress };
                jobs.set(t.id, job);
                batchIds.add(t.id);
                row.append(title, text, progress, button(translate('Pausar'), () => { job.stopped = true; job.controller.abort(); }), button(translate('Reanudar'), () => { job.stopped = false; return runUpload(t.id); }), button(translate('Cancelar y borrar temporal'), async () => {
                    job.stopped = true;
                    job.controller.abort();
                    try {
                        await api(`/api/uploads/${t.id}`, 'DELETE');
                        job.cancelled = true;
                        text.textContent = translate('Cancelada');
                        await refresh();
                    }
                    catch (e) {
                        job.cancelled = false;
                        text.textContent = translate('Cancelación no confirmada. Reintenta cuando vuelva la conexión.');
                        throw e;
                    }
                }));
                el('jobs').append(row);
                void runUpload(t.id);
            }
            catch (e) {
                const row = document.createElement('article');
                row.textContent = file.name + translate(': solicitud fallida: ') + errorMessage(e);
                el('jobs').append(row);
            }
        }
    }
    finally {
        b.disabled = false;
    }
};
// After a reload, reselecting the same file resumes only after a prefix hash check.
el('uploads').addEventListener('change', () => {
    if (!remote)
        return;
    for (const file of Array.from((el('uploads') as HTMLInputElement).files || [])) {
        const t = remote.transfers.find(t => t.direction === 'incoming' && t.name === file.name && t.size === file.size && ['ready', 'receiving', 'interrupted'].includes(t.phase));
        if (t && !jobs.has(t.id)) {
            const row = document.createElement('article'), text = detail(tr `Reanudar ${file.name}`), progress = document.createElement('progress');
            progress.max = 1;
            const job = { file, controller: new AbortController(), stopped: false, running: false, row, text, progress };
            jobs.set(t.id, job);
            row.append(text, progress, button(translate('Reanudar archivo verificado'), () => runUpload(t.id)), button('Pausar', () => { job.stopped = true; job.controller.abort(); }));
            el('jobs').append(row);
        }
    }
});
window.addEventListener('beforeunload', e => {
    if (Array.from(jobs.values()).some(j => j.running) || verifying.size) {
        e.preventDefault();
        e.returnValue = '';
    }
});
if (invitation)
    message(translate('Introduce el nombre de este dispositivo y solicita conexión.'));
else
    void refresh();
setInterval(() => {
    if (!invitation)
        void refresh();
}, 1000);
document.addEventListener('visibilitychange', () => {
    if (!document.hidden && !invitation)
        void refresh();
});
window.addEventListener('error', () => message(translate('Error del cliente web. Recarga Safari y comprueba que /client.js se sirve desde Windows.')));
el('batch-cancel').onclick = async () => {
    let failures = 0;
    for (const id of batchIds) {
        const job = jobs.get(id);
        if (job) {
            job.stopped = true;
            job.controller.abort();
        }
        try {
            await api('/api/uploads/' + id, 'DELETE');
        }
        catch {
            failures++;
        }
    }
    if (failures)
        message(failures + translate(' cancelaciones sin confirmar. Reintenta al recuperar la conexión.'));
    await refresh();
};
el('zip-prepare').onclick = () => {
    void (async () => {
        if (!remote?.files.length)
            return;
        const t = await api<Transfer>('/api/bundles', 'POST', { fileIds: remote.files.map(f => f.id) });
        const link = el('zip-download') as HTMLAnchorElement;
        link.href = '/bundle/' + t.id;
        link.hidden = false;
        message(translate('ZIP preparado. Pulsa Descargar ZIP. Incluye SHA256SUMS.txt para verificar los originales.'));
    })().catch(e => message(errorMessage(e)));
};
window.addEventListener("windrop-language", () => {if(!remote)message(translate('Introduce el nombre de este dispositivo y solicita conexión.')); lastFiles = ""; if (remote)
    showFiles(remote.files); });
