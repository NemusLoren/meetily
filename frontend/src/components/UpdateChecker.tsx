'use client';

import { useEffect } from 'react';
import { toast } from 'sonner';
import { updateService } from '@/services/updateService';
import { t } from '@/i18n';

/**
 * All'avvio (se attivo) controlla se esiste una versione
 * più nuova e lo segnala con un avviso. Su richiesta dell'utente scarica e installa.
 */
export function UpdateChecker() {
  useEffect(() => {
    let cancelled = false;
    const run = async () => {
      if (!(await updateService.isAutoCheckEnabled())) return;
      try {
        const update = await updateService.check();
        await updateService.markChecked();
        if (cancelled || !update) return;
        if ((await updateService.dismissedVersion()) === update.version) return;
        toast.info(t("Version {version} is available", { version: update.version }), {
          description: t("Your sessions and settings are kept when you update."),
          duration: 20000,
          action: {
            label: t("Install and restart"),
            onClick: () => void updateService.install(update),
          },
          cancel: {
            label: t("Not now"),
            onClick: () => void updateService.dismiss(update.version),
          },
        });
      } catch (e) {
        // niente rete o GitHub non risponde: nessun avviso, si riprova al prossimo avvio
        console.warn('Controllo aggiornamenti non riuscito:', e);
      }
    };
    // piccolo ritardo: non rallenta l'apertura dell'app
    const timer = setTimeout(() => void run(), 4000);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, []);
  return null;
}
