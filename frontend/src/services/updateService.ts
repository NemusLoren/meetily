import { invoke } from '@tauri-apps/api/core';
import { check, type Update } from '@tauri-apps/plugin-updater';
import { relaunch } from '@tauri-apps/plugin-process';
import { toast } from 'sonner';
import { t } from '@/i18n';

export type { Update };

const PREFS_FILE = 'preferences.json';
const KEY_ENABLED = 'update_check_enabled';
const KEY_LAST_CHECK = 'update_last_check';
const KEY_DISMISSED = 'update_dismissed_version';
/** Controllo automatico al massimo una volta al giorno. */
const DAY_MS = 24 * 60 * 60 * 1000;

async function store() {
  const { Store } = await import('@tauri-apps/plugin-store');
  return Store.load(PREFS_FILE);
}

export const updateService = {
  /** Controlla GitHub Releases: restituisce l'aggiornamento disponibile, oppure null. Richiede la rete. */
  check: (): Promise<Update | null> => check(),
  openDownloadPage: () => invoke<void>('updates_open_download_page'),

  /**
   * Scarica, verifica la firma, installa e riavvia l'app. Non parte se una registrazione è in corso.
   * Se qualcosa va storto resta l'app attuale e si propone il download a mano.
   */
  async install(update: Update): Promise<void> {
    try {
      if (await invoke<boolean>('is_recording')) {
        toast.error(t("A recording is in progress. Stop it before updating."));
        return;
      }
    } catch {
      // se non si riesce a saperlo si procede: l'installazione non tocca i dati
    }
    const id = toast.loading(t("Downloading version {version}...", { version: update.version }));
    let total = 0;
    let done = 0;
    try {
      await update.downloadAndInstall((event) => {
        if (event.event === 'Started') {
          total = event.data.contentLength ?? 0;
        } else if (event.event === 'Progress') {
          done += event.data.chunkLength;
          if (total > 0) {
            toast.loading(t("Downloading version {version}: {percent}%", { version: update.version, percent: Math.min(100, Math.round((done / total) * 100)) }), { id });
          }
        } else if (event.event === 'Finished') {
          toast.loading(t("Installing..."), { id });
        }
      });
      toast.success(t("Update installed. Restarting..."), { id });
      await relaunch();
    } catch (e) {
      console.error('Aggiornamento non riuscito:', e);
      toast.error(t("The update could not be installed. Your data is untouched."), {
        id,
        duration: 12000,
        action: { label: t("Download by hand"), onClick: () => void updateService.openDownloadPage() },
      });
    }
  },

  async isAutoCheckEnabled(): Promise<boolean> {
    try {
      return (await (await store()).get<boolean>(KEY_ENABLED)) ?? true;
    } catch {
      return true;
    }
  },
  async setAutoCheckEnabled(enabled: boolean): Promise<void> {
    const s = await store();
    await s.set(KEY_ENABLED, enabled);
    await s.save();
  },
  /** true se è passato più di un giorno dall'ultimo controllo automatico. */
  async isCheckDue(): Promise<boolean> {
    try {
      const last = (await (await store()).get<number>(KEY_LAST_CHECK)) ?? 0;
      return Date.now() - last > DAY_MS;
    } catch {
      return true;
    }
  },
  async markChecked(): Promise<void> {
    try {
      const s = await store();
      await s.set(KEY_LAST_CHECK, Date.now());
      await s.save();
    } catch {
      // senza archivio il controllo viene solo ripetuto al prossimo avvio
    }
  },
  async dismissedVersion(): Promise<string | null> {
    try {
      return (await (await store()).get<string>(KEY_DISMISSED)) ?? null;
    } catch {
      return null;
    }
  },
  async dismiss(version: string): Promise<void> {
    try {
      const s = await store();
      await s.set(KEY_DISMISSED, version);
      await s.save();
    } catch {
      // l'avviso potrebbe ricomparire al prossimo controllo
    }
  },
};

export function updateErrorMessage(): string {
  return t("Could not check for updates. Check your internet connection and try again.");
}
