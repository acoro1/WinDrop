import { errorMessage, messageKey, mountLanguage, t as translate, tr, H } from '../shared/i18n';
import { BatchQueue, batchProgress, mergeTransfer } from '../shared/batch';
import { sha256 } from '@noble/hashes/sha2.js';
import { mountTheme, presentation, terminalPhases, toast, TransferTracker, formatBytes, type TransferView } from '../shared/ui';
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
    error: string | null;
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
    running: boolean;
    resumeRequested?: boolean;
    row: HTMLElement;
    text: HTMLElement;
    progress: HTMLProgressElement;
}>();
const queue = new BatchQueue(() => remote?.concurrency || 2);
const statusQueue = new BatchQueue(() => 4);
type Batch = { files: TransferView[]; cancelled: boolean };
const activeBatches = new Set<Batch>();
let displayedBatch: Batch | undefined;
let nextOffer = 0;
const receipts = new Map<string, Transfer>();
const liveTransfers = new Map<string, Transfer>();
const batchedIds = new Set<string>();
const checkingMissing = new Set<string>();
const cancellations = new Map<string, Promise<void>>();
const otherBatches = document.createElement('div');
el('batch-cancel').after(otherBatches);

function renderBatches() {
    for (const batch of activeBatches) {
        const summary = batchProgress(batch.files);
        if (summary.finished) {
            activeBatches.delete(batch);
            toast(translate('Lote finalizado'), summary.completed + translate(' completados · ') + summary.failed + translate(' fallidos/cancelados'));
        }
    }
    const status = (batch: Batch) => {
        const summary = batchProgress(batch.files);
        return batch.files.length + translate(' archivos · ') + summary.completed + translate(' completados · ') + summary.pending + translate(' pendientes · ') + summary.failed + translate(' fallidos/cancelados · ') + size(summary.done) + ' / ' + size(summary.total);
    };
    if (displayedBatch) {
        el('batch-status').textContent = status(displayedBatch);
        (el('batch-progress') as HTMLProgressElement).value = batchProgress(displayedBatch.files).percent;
    }
    (el('batch-cancel') as HTMLButtonElement).disabled = !displayedBatch || !activeBatches.has(displayedBatch) || displayedBatch.cancelled;
    otherBatches.replaceChildren();
    for (const batch of activeBatches) {
        if (batch === displayedBatch)
            continue;
        const row = document.createElement('p');
        const cancel = button(translate('Cancelar lote'), () => cancelBatch(batch));
        cancel.disabled = batch.cancelled;
        row.append(status(batch), ' ', cancel);
        otherBatches.append(row);
    }
}

function ingest(transfers: Transfer[], snapshot = false) {
    for (const incoming of transfers) {
        const t = mergeTransfer(liveTransfers.get(incoming.id), incoming);
        if (terminalPhases.has(t.phase) && !receipts.has(t.id))
            receipts.set(t.id, t);
        if (receipts.has(t.id))
            liveTransfers.delete(t.id);
        else
            liveTransfers.set(t.id, t);
        for (const batch of activeBatches) {
            const index = batch.files.findIndex(f => f.id === t.id);
            if (index !== -1)
                batch.files[index] = mergeTransfer(batch.files[index], receipts.get(t.id) ?? t);
        }
    }
    if (snapshot) {
        const seen = new Set(transfers.map(t => t.id));
        for (const id of liveTransfers.keys()) {
            if (seen.has(id))
                continue;
            const job = jobs.get(id);
            if (job) {
                if (!job.running && !cancellations.has(id) && !checkingMissing.has(id)) {
                    checkingMissing.add(id);
                    void reconcileUpload(id).catch(() => {}).finally(() => checkingMissing.delete(id));
                }
                continue;
            }
            liveTransfers.delete(id);
            document.getElementById(`transfer-${id}`)?.remove();
        }
    }
    while (receipts.size > 200) {
        const id = receipts.keys().next().value!;
        receipts.delete(id);
        batchedIds.delete(id);
    }
    const records = [...liveTransfers.values(), ...receipts.values()];
    showTransfers(records);
    renderBatches();
    for (const t of tracker.update(records)) {
        if (batchedIds.has(t.id))
            continue;
        const title = t.phase === 'completed' ? (t.direction === 'incoming' ? translate('Archivo enviado') : translate('Archivo recibido')) : presentation(t).label;
        toast(title, `${t.name} · ${transferLabel(t)}`);
        message(`${title}: ${t.name}`);
    }
}

function transferLabel(t: Transfer) {
    return t.error ? `${presentation(t).label} · ${translate(t.error)}` : presentation(t).label;
}

async function runUpload(id: string) {
    const job = jobs.get(id);
    if (!job || cancellations.has(id))
        return;
    if (job.running) {
        if (job.stopped)
            job.resumeRequested = true;
        return;
    }
    job.running = true;
    job.stopped = false;
    job.controller = new AbortController();
    const signal = job.controller.signal;
    try {
        let status: UploadStatus;
        for (;;) {
            checkAbort(signal);
            status = await whenStreamAvailable(() => uploadStatus(id, signal), signal);
            if (terminalPhases.has(status.transfer.phase)) {
                ingest([status.transfer]);
                return;
            }
            checkAbort(signal);
            if (!['pending', 'verifying'].includes(status.transfer.phase)
                && (status.transfer.done === 0 || status.prefixSha256))
                break;
            job.text.textContent = presentation(status.transfer).label;
            await new Promise(r => setTimeout(r, 1000));
        }
        job.text.textContent = presentation(status.transfer).label;
        await queue.run(async () => {
            checkAbort(signal);
            await runUploadNow(id, job, status, signal);
        });
    }
    catch (e) {
        if (!receipts.has(id) && !job.stopped) {
            job.text.textContent = tr `Interrumpida: ${requestError(e)}. Reanuda para verificar el prefijo.`;
            try {
                await reconcileUpload(id, signal);
            }
            catch { /* A later state poll can reconcile a lost response. */ }
            if (!receipts.has(id))
                toast(translate('No se pudo completar el envío'), requestError(e));
        }
    }
    finally {
        job.running = false;
        if (job.resumeRequested) {
            job.resumeRequested = false;
            void runUpload(id);
        }
        void refresh();
    }
}
class HttpError extends Error {
    constructor(readonly status: number, message: string) { super(message); }
}
function requestError(error: unknown) {
    if (error instanceof Error)
        return translate(messageKey(error.message) ?? error.message);
    return errorMessage(error);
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
            throw new HttpError(response.status, await response.text());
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
type UploadStatus = { transfer: Transfer; prefixSha256: string | null };
const uploadStatus = (id: string, signal?: AbortSignal) => statusQueue.run(() =>
    api<UploadStatus>(`/api/uploads/${id}`, 'GET', undefined, signal));
async function reconcileUpload(id: string, signal?: AbortSignal) {
    try {
        ingest([(await uploadStatus(id, signal)).transfer]);
    }
    catch (e) {
        if (!(e instanceof HttpError) || e.status !== 404)
            throw e;
        const transfer = liveTransfers.get(id);
        if (transfer)
            ingest([{...transfer, phase: 'failed', error: e.message}]);
    }
}
function checkAbort(signal: AbortSignal) {
    if (signal.aborted)
        throw new DOMException('Aborted', 'AbortError');
}
async function whenStreamAvailable<T>(send: () => Promise<T>, signal: AbortSignal) {
    for (let retry = 0; ; retry++) {
        checkAbort(signal);
        try {
            return await send();
        }
        catch (e) {
            if (!(e instanceof HttpError) || e.status !== 429 || retry >= 20)
                throw e;
            await new Promise(r => setTimeout(r, 250));
        }
    }
}
function button(text: string, action: () => void | Promise<void>) { const b = document.createElement('button'); b.textContent = text; const key=messageKey(text);if(key)b.dataset.i18n=key;b.type = 'button'; b.onclick = () => void Promise.resolve().then(action).catch(e => message(requestError(e))); return b; }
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
                    if (!file || verifying.has(t.id))
                        return;
                    verifying.add(t.id);
                    try {
                        const current = liveTransfers.get(t.id) ?? t;
                        row!.dataset.phase = 'verifying';
                        row!.querySelector('.info')!.textContent = translate('Verificando integridad');
                        input.disabled = true;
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
                        const receipt = await api<Transfer>(`/api/downloads/${t.id}/verify`, 'POST', { sha256: digest });
                        ingest([receipt]);
                        message(tr `${file.name}: identidad binaria SHA-256 confirmada`);
                    }
                    catch (e) {
                        message(requestError(e));
                    }
                    finally {
                        verifying.delete(t.id);
                        input.value = '';
                        input.disabled = false;
                        ingest([]);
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
        const checking = !view.terminal && verifying.has(t.id);
        row.classList.toggle('final', view.terminal);
        row.dataset.phase = checking ? 'verifying' : t.phase;
        row.querySelector('.info')!.textContent = `${checking ? translate('Verificando integridad') : transferLabel(t)} · ${size(t.done)} / ${size(t.size)}${view.busy && t.phase !== 'verifying' ? ` · ${size(t.bytesPerSecond)}/s` : ''}`;
        row.querySelector('progress')!.value = view.percent / 100;
        for (const b of row.querySelectorAll('button'))
            b.disabled = view.terminal;
        const input = row.querySelector('label');
        if (input)
            input.hidden = t.phase !== 'awaiting_verification';
        const parent = el(view.terminal ? 'mobile-history-items' : 'transfers');
        if (row.parentElement !== parent)
            parent.prepend(row);
        row.hidden = !view.terminal && t.direction === 'incoming' && jobs.has(t.id);
        const job = jobs.get(t.id);
        if (job && t.phase === 'verifying')
            job.text.textContent = translate('Verificando integridad');
        if (job && view.terminal) {
            job.stopped = true;
            job.controller.abort();
            job.row.remove();
            jobs.delete(t.id);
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
            ingest(remote.transfers, true);
        }
    }
    catch (e) {
        if (e instanceof HttpError && e.status === 401)
            ingest([...liveTransfers.values()].map(t => ({...t, phase: 'failed', error: requestError(e)})), true);
        message(tr `Conexión no disponible: ${requestError(e)}. Escanea un QR nuevo si la sesión ha caducado.`);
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
type UploadJob = NonNullable<ReturnType<typeof jobs.get>>;
async function runUploadNow(id: string, job: UploadJob, status: UploadStatus, signal: AbortSignal) {
    let offset = status.transfer.done;
    const h = sha256.create();
    const blockSize = remote?.blockSize || 4 * 1024 * 1024;
    for (let pos = 0; pos < offset; pos += blockSize) {
        checkAbort(signal);
        h.update(new Uint8Array(await job.file.slice(pos, Math.min(pos + blockSize, offset)).arrayBuffer()));
        checkAbort(signal);
        job.text.textContent = tr `Verificando prefijo para reanudar: ${size(pos)}`;
    }
    if (offset > 0 && hex(h.clone().digest()) !== status.prefixSha256)
        throw new Error(translate('Prefijo distinto: selecciona el archivo original; no se reanuda'));
    const start = performance.now(), base = offset;
    while (offset < job.file.size) {
        checkAbort(signal);
        const chunk = new Uint8Array(await job.file.slice(offset, offset + blockSize).arrayBuffer());
        const result = await whenStreamAvailable(() => request<{offset: number; prefixSha256: string}>(
            `/api/uploads/${id}/block?offset=${offset}`, { method: 'PUT', credentials: 'same-origin', headers: { 'X-WinDrop': '1', 'X-Block-Sha256': hex(sha256(chunk)), 'Content-Type': 'application/octet-stream' }, body: chunk, signal }
        ), signal);
        checkAbort(signal);
        h.update(chunk);
        offset += chunk.length;
        if (result.offset !== offset || result.prefixSha256 !== hex(h.clone().digest()))
            throw new Error(translate('El receptor no confirmó el bloque esperado'));
        const rate = (offset - base) / Math.max((performance.now() - start) / 1000, .001);
        job.progress.value = offset / job.file.size;
        job.text.textContent = `${size(offset)} / ${size(job.file.size)} · ${size(rate)}/s · ~${Math.ceil((job.file.size - offset) / rate)}s`;
    }
    checkAbort(signal);
    job.text.textContent = translate('Verificando integridad');
    const digest = hex(h.digest());
    const receipt = await whenStreamAvailable(() => api<Transfer>(`/api/uploads/${id}/complete`, 'POST', { sha256: digest }, signal), signal);
    if (receipt.id !== id || receipt.phase !== 'completed' || receipt.sha256 !== digest)
        throw new Error(translate('El receptor no confirmó el SHA-256 final'));
    ingest([receipt]);
}
function pauseUpload(job: UploadJob) {
    job.stopped = true;
    job.resumeRequested = false;
    job.controller.abort();
    job.text.textContent = translate('Pausada. Puedes reanudar verificando el prefijo.');
}
function cancelUpload(id: string) {
    const pending = cancellations.get(id);
    if (pending)
        return pending;
    const cancellation = cancelUploadOnce(id).finally(() => { cancellations.delete(id); });
    cancellations.set(id, cancellation);
    return cancellation;
}
async function cancelUploadOnce(id: string) {
    const job = jobs.get(id);
    if (job)
        pauseUpload(job);
    try {
        try {
            await statusQueue.run(() => api(`/api/uploads/${id}`, 'DELETE'));
        }
        catch (e) {
            if (!(e instanceof HttpError) || e.status !== 404)
                throw e;
        }
        await reconcileUpload(id);
    }
    catch (e) {
        if (!receipts.has(id) && job)
            job.text.textContent = translate('Cancelación no confirmada. Reintenta cuando vuelva la conexión.');
        throw e;
    }
}
function createUploadJob(id: string, file: File) {
    const row = document.createElement('article');
    const title = document.createElement('strong');
    title.textContent = file.name;
    const text = detail(translate('Solicitud enviada'));
    const progress = document.createElement('progress');
    progress.max = 1;
    progress.value = 0;
    const job: UploadJob = {file, controller: new AbortController(), stopped: false, running: false, row, text, progress};
    jobs.set(id, job);
    row.append(title, text, progress, button(translate('Pausar'), () => pauseUpload(job)), button(translate('Reanudar'), () => runUpload(id)), button(translate('Cancelar y borrar temporal'), () => cancelUpload(id)));
    el('jobs').append(row);
}
async function cancelBatch(batch: Batch) {
    batch.cancelled = true;
    renderBatches();
    const results = await Promise.allSettled(batch.files
        .filter(t => !terminalPhases.has(t.phase) && !t.id.startsWith('offer-'))
        .map(t => cancelUpload(t.id)));
    const failures = results.filter(r => r.status === 'rejected').length;
    if (failures) {
        batch.cancelled = false;
        message(failures + translate(' cancelaciones sin confirmar. Reintenta al recuperar la conexión.'));
    }
    renderBatches();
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
    const batch: Batch = {files: selected.map(file => ({
        id: `offer-${++nextOffer}`, name: file.name, size: file.size, done: 0, phase: 'pending', direction: 'incoming'
    })), cancelled: false};
    activeBatches.add(batch);
    displayedBatch = batch;
    renderBatches();
    const b = el('send') as HTMLButtonElement;
    b.disabled = true;
    try {
        for (const [index, file] of selected.entries()) {
            if (batch.cancelled) {
                batch.files[index].phase = 'cancelled';
                continue;
            }
            try {
                const t = await api<Transfer>('/api/uploads', 'POST', { name: file.name, size: file.size });
                batch.files[index] = t;
                batchedIds.add(t.id);
                createUploadJob(t.id, file);
                ingest([t]);
                if (batch.cancelled) {
                    try { await cancelUpload(t.id); }
                    catch (e) {
                        batch.cancelled = false;
                        message(requestError(e));
                    }
                } else {
                    void runUpload(t.id);
                }
            }
            catch (e) {
                const failure = {...batch.files[index], phase: 'failed', sha256: null, bytesPerSecond: 0, etaSeconds: null, error: requestError(e)};
                batchedIds.add(failure.id);
                ingest([failure]);
            }
        }
    }
    finally {
        renderBatches();
        b.disabled = false;
    }
};
// After a reload, reselecting the same file resumes only after a prefix hash check.
el('uploads').addEventListener('change', () => {
    if (!remote)
        return;
    for (const file of Array.from((el('uploads') as HTMLInputElement).files || [])) {
        const t = remote.transfers.find(t => t.direction === 'incoming' && t.name === file.name && t.size === file.size && ['ready', 'receiving', 'interrupted'].includes(t.phase));
        if (t && !jobs.has(t.id) && !receipts.has(t.id))
            createUploadJob(t.id, file);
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
el('batch-cancel').onclick = () => { if (displayedBatch) void cancelBatch(displayedBatch); };
renderBatches();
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
