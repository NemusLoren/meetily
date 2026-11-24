'use client';

import { useEffect } from 'react';
import { useRouter } from 'next/navigation';
import { toast } from 'sonner';
import { t } from '@/i18n';

const PREFS_FILE = 'preferences.json';
const KEY_LAST = 'backup_last_done_or_asked';
/** Ogni quanti giorni ricordare il backup. */
export const BACKUP_REMINDER_DAYS = 10;
const DAY_MS = 24 * 60 * 60 * 1000;

async function store() {
  const { Store } = await import('@tauri-apps/plugin-store');
  return Store.load(PREFS_FILE);
}

/** Da chiamare quando un backup riesce: azzera il conto dei giorni. */
export async function markBackupDone(): Promise<void> {
  try {
    const s = await store();
    await s.set(KEY_LAST, Date.now());
    await s.save();
  } catch {
    // senza archivio il promemoria potrebbe ripresentarsi prima
  }
}

/**
 * All'avvio, se sono passati almeno 10 giorni dall'ultimo backup (o dall'ultima volta che l'hai rimandato),
 * ti chiede se vuoi farlo ora. Non crea mai il backup da sola: serve la tua password e la cartella di destinazione.
 */
export function BackupReminder() {
  const router = useRouter();
  useEffect(() => {
    let cancelled = false;
    const run = async () => {
      try {
        const s = await store();
        const last = await s.get<number>(KEY_LAST);
        if (last === undefined || last === null) {
          // primo avvio con questa funzione: il conto parte da oggi
          await s.set(KEY_LAST, Date.now());
          await s.save();
          return;
        }
        if (Date.now() - last < BACKUP_REMINDER_DAYS * DAY_MS || cancelled) return;
        // si rimanda comunque di 10 giorni: l'avviso non deve tornare a ogni avvio
        await s.set(KEY_LAST, Date.now());
        await s.save();
        toast.info(t("Time for a backup?"), {
          description: t("It has been a while since your last backup. It takes a minute and protects your sessions."),
          duration: 30000,
          action: {
            label: t("Back up now"),
            onClick: () => {
              try {
                sessionStorage.setItem('settingsTab', 'backup');
              } catch {
                // si apre la scheda predefinita
              }
              router.push('/settings');
            },
          },
          cancel: { label: t("Not now"), onClick: () => undefined },
        });
      } catch {
        // niente archivio: nessun promemoria
      }
    };
    const timer = setTimeout(() => void run(), 9000);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [router]);
  return null;
}
