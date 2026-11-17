import { t as translate, tr, H } from '../shared/i18n';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { version } from '../package.json';
import { toast, formatBytes } from '../shared/ui';
type Status = {
    installed: string;
    configured: boolean;
    version: string | null;
    notes: string | null;
};
export function mountUpdates(container: HTMLElement) {
    container.innerHTML = H(`<h2>Actualizaciones</h2><p><span>Versión instalada:</span> ${version}</p><label class="check-line"><input id="update-auto" type="checkbox">Buscar actualizaciones automáticamente</label><p id="update-status" role="status"></p><button id="update-check" disabled>Buscar actualizaciones</button><section id="update-release" hidden><h3 id="update-version"></h3><pre id="update-notes"></pre><button id="update-now" disabled>Descargar e instalar</button></section><p id="update-progress" role="status"></p><details><summary>Acerca de WinDrop</summary><p>Autor: Álvaro C. Gualda</p><p>GitHub: <a href="https://github.com/acoro1" target="_blank" rel="noopener noreferrer">acoro1</a></p><p>Versión de evaluación. La compatibilidad física con Safari sigue pendiente de verificación.</p></details>`);
    const el = (id: string) => container.querySelector<HTMLElement>('#' + id)!;
    const auto = el('update-auto') as HTMLInputElement;
    try {
        auto.checked = localStorage.getItem('windrop.autoUpdates') !== 'false';
    }
    catch {
        auto.checked = true;
    }
    let busy = false, available: Status | undefined, announced = '';
    async function check(manual = false) {
        if (busy)
            return;
        busy = true;
        (el('update-check') as HTMLButtonElement).disabled = true;
        try {
            const s = await invoke<Status>('updates_check', { checkRemote: manual || auto.checked, manual });
            available = s;
            el('update-status').textContent = !s.configured ? translate('Las actualizaciones integradas no están disponibles: falta la configuración de firmas del distribuidor.') : s.version ? tr `Nueva versión disponible: ${s.version}` : translate('Sin versiones nuevas.');
            auto.disabled = !s.configured;
            el('update-release').hidden = !s.version;
            (el('update-now') as HTMLButtonElement).disabled = !s.configured || !s.version;
            if (s.version) {
                el('update-version').textContent = s.version;
                el('update-notes').textContent = s.notes || translate('Sin notas de publicación.');
                if (!manual && announced !== s.version) {
                    announced = s.version;
                    toast(tr `WinDrop ${s.version} disponible`, translate('Consulta las notas y decide cuándo instalar.'));
                }
            }
        }
        catch {
            el('update-status').textContent = translate('No se pudo buscar la actualización. WinDrop puede seguir funcionando.');
        }
        finally {
            busy = false;
            (el('update-check') as HTMLButtonElement).disabled = !available?.configured;
        }
    }
    auto.onchange = () => {
        try {
            localStorage.setItem('windrop.autoUpdates', String(auto.checked));
        }
        catch { }
        if (auto.checked)
            void check();
    };
    el('update-check').onclick = () => void check(true);
    el('update-now').onclick = async () => {
        if (busy || !available?.configured || !available.version)
            return;
        if (!window.confirm(tr `¿Descargar, verificar e instalar WinDrop ${available.version}? Las transferencias deben haber terminado.`))
            return;
        busy = true;
        (el('update-now') as HTMLButtonElement).disabled = true;
        try {
            await invoke('updates_install', { consent: true });
        }
        catch(error) {
            const detail=String(error);
            el('update-progress').textContent = translate(detail.includes('UPDATE_SIGNATURE_REJECTED')?'La firma de la actualización no es válida. No se ha instalado el paquete.':detail.includes('UPDATE_TRANSFER_BUSY')?'Termina o cancela las transferencias antes de instalar la actualización.':detail.includes('UPDATE_DOWNLOAD_FAILED')?'No se pudo descargar la actualización. Comprueba la conexión e inténtalo de nuevo.':'No se pudo instalar. Comprueba que las transferencias hayan terminado y vuelve a buscar actualizaciones.');
        }
        finally {
            busy = false;
            (el('update-now') as HTMLButtonElement).disabled = false;
        }
    };
    void listen<{
        phase: string;
        done?: number;
        total?: number;
    }>('update-progress', ({ payload: p }) => { el('update-progress').textContent = p.phase === 'downloading' ? tr `Descargando ${formatBytes(p.done || 0)} / ${p.total ? formatBytes(p.total) : '…'}` : p.phase === 'verifying' ? translate('Verificando firma criptográfica…') : translate('Firma válida. Iniciando instalación…'); }).then(unlisten => window.addEventListener('beforeunload', unlisten, { once: true }));
    setTimeout(() => void check(), 3000);
    setInterval(() => {
        if (auto.checked)
            void check();
    }, 6 * 60 * 60 * 1000);
    window.addEventListener('windrop-language', () => void check());
}
