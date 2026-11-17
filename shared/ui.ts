import { t as translate, tr, H } from './i18n';
export type Theme = 'system' | 'light' | 'dark';
export const themeKey = 'windrop.appearance';
export function formatBytes(bytes: number) {
    if (bytes < 1024)
        return `${bytes} B`;
    const units = ['KiB', 'MiB', 'GiB', 'TiB'];
    let value = bytes / 1024, index = 0;
    while (value >= 1024 && index < units.length - 1) {
        value /= 1024;
        index++;
    }
    return `${value.toLocaleString(undefined, { maximumFractionDigits: 1 })} ${units[index]}`;
}
export function invitationState(running: boolean, url: string | null, expiresAt: number, now = Math.floor(Date.now() / 1000)) {
    const seconds = Math.max(0, expiresAt - now), valid = running && !!url && seconds > 0;
    return { valid, seconds, label: valid ? tr `Invitación válida · ${seconds} s` : running ? translate('Invitación usada o caducada · puedes renovarla') : translate('Conexión local, sin nube') };
}
export function readTheme(storage: Pick<Storage, 'getItem'>): Theme {
    try {
        const value = storage.getItem(themeKey);
        return value === 'light' || value === 'dark' ? value : 'system';
    }
    catch {
        return 'system';
    }
}
export function saveTheme(storage: Pick<Storage, 'setItem'>, value: Theme) {
    try {
        storage.setItem(themeKey, value);
    }
    catch { /* Private storage can be unavailable. */ }
}
export function mountTheme(select: HTMLSelectElement) {
    const media = matchMedia('(prefers-color-scheme: dark)');
    let preference: Theme = 'system';
    try {
        preference = readTheme(localStorage);
    }
    catch { /* Storage disabled. */ }
    const apply = () => { document.documentElement.dataset.theme = preference === 'system' ? (media.matches ? 'dark' : 'light') : preference; select.value = preference; };
    select.innerHTML = H('<option value="system">Automático</option><option value="light">Claro</option><option value="dark">Oscuro</option>');
    select.onchange = () => {
        preference = select.value as Theme;
        try {
            saveTheme(localStorage, preference);
        }
        catch { /* Storage disabled. */ }
        apply();
        window.dispatchEvent(new CustomEvent('windrop-theme', { detail: preference }));
    };
    window.addEventListener('windrop-theme', e => { preference = (e as CustomEvent<Theme>).detail; apply(); });
    media.addEventListener('change', apply);
    apply();
}
export type TransferView = {
    id: string;
    phase: string;
    name: string;
    direction: string;
    done: number;
    size: number;
};
export const terminalPhases = new Set(['completed', 'cancelled', 'rejected', 'failed', 'expired']);
export const phaseLabel: Record<string, string> = { pending: 'Esperando aprobación', ready: 'Esperando archivo', receiving: 'Recibiendo', sending: 'Enviando', verifying: 'Verificando integridad', accepted: 'Descarga preparada', awaiting_verification: 'Enviado · falta verificar el archivo guardado', partial: 'Descarga parcial', interrupted: 'Pausada · permite reanudar', completed: 'Completada · SHA-256 verificado', cancelled: 'Cancelada', rejected: 'Rechazada', failed: 'Error', expired: 'Caducada', approved: 'Conectado' };
export function presentation(t: TransferView) { return { terminal: terminalPhases.has(t.phase), label: translate(phaseLabel[t.phase] || t.phase), percent: t.phase === 'completed' ? 100 : Math.max(0, Math.min(100, t.size ? t.done / t.size * 100 : 0)), busy: ['receiving', 'sending', 'verifying'].includes(t.phase) }; }
export class TransferTracker {
    private primed = false;
    private notified = new Set<string>();
    update<T extends TransferView>(records: T[]): T[] {
        const unique = new Map(records.map(t => [t.id, t]));
        const result: T[] = [];
        for (const t of unique.values())
            if (terminalPhases.has(t.phase) && !this.notified.has(t.id)) {
                this.notified.add(t.id);
                if (this.primed)
                    result.push(t);
            }
        this.primed = true;
        return result;
    }
}
export function toast(title: string, detail = '', action?: {
    label: string;
    run: () => void | Promise<void>;
}) {
    try {
        if (localStorage.getItem('windrop.notifications') === 'false')
            return document.createElement('section');
    }
    catch { }
    let stack = document.getElementById('toast-stack');
    if (!stack) {
        stack = document.createElement('div');
        stack.id = 'toast-stack';
        stack.setAttribute('aria-live', 'polite');
        stack.setAttribute('aria-relevant', 'additions');
        document.body.append(stack);
    }
    const card = document.createElement('section');
    card.className = 'toast';
    card.setAttribute('role', 'status');
    const strong = document.createElement('strong');
    strong.textContent = title;
    const text = document.createElement('p');
    text.textContent = detail;
    const close = document.createElement('button');
    close.className = 'icon-button';
    close.textContent = '×';
    close.setAttribute('aria-label', translate('Cerrar notificación'));
    close.onclick = () => card.remove();
    card.append(strong, text, close);
    if (action) {
        const b = document.createElement('button');
        b.textContent = action.label;
        b.onclick = () => void Promise.resolve(action.run()).catch(e => toast(translate('No se pudo abrir'), String(e)));
        card.append(b);
    }
    const limit = matchMedia('(max-width:650px), (max-height:620px)').matches ? 1 : 3;
    stack.append(card);
    while (stack.children.length > limit) {
        const first = stack.firstElementChild;
        if (first?.contains(document.activeElement))
            break;
        first?.remove();
    }
    const timer = setTimeout(() => {
        if (!card.contains(document.activeElement))
            card.remove();
    }, 10000);
    close.addEventListener('click', () => clearTimeout(timer), { once: true });
    return card;
}
