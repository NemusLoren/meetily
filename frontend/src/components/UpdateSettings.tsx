'use client';

import { useEffect, useState } from 'react';
import { toast } from 'sonner';
import { Switch } from './ui/switch';
import { Button } from './ui/button';
import { updateService, updateErrorMessage, type Update } from '@/services/updateService';
import { t } from '@/i18n';

/** Impostazioni: controllo aggiornamenti automatico e "Controlla ora". */
export function UpdateSettings() {
  const [enabled, setEnabled] = useState<boolean | null>(null);
  const [checking, setChecking] = useState(false);
  // undefined = non ancora controllato, null = nessun aggiornamento
  const [result, setResult] = useState<Update | null | undefined>(undefined);
  const [installing, setInstalling] = useState(false);

  useEffect(() => {
    void updateService.isAutoCheckEnabled().then(setEnabled);
  }, []);

  const toggle = async (value: boolean) => {
    setEnabled(value);
    try {
      await updateService.setAutoCheckEnabled(value);
    } catch {
      toast.error(t("Operation failed. Please try again."));
    }
  };

  const checkNow = async () => {
    setChecking(true);
    setResult(undefined);
    try {
      setResult(await updateService.check());
      await updateService.markChecked();
    } catch {
      toast.error(updateErrorMessage());
    } finally {
      setChecking(false);
    }
  };

  return (
    <div className="bg-white rounded-lg border border-gray-200 p-6 shadow-sm">
      <div className="flex items-center justify-between">
        <div>
          <h3 className="text-lg font-semibold text-gray-900 mb-2">{t("Updates")}</h3>
          <p className="text-sm text-gray-600">
            {t("Check for a new version when the app starts. Only the version number is requested from GitHub: no data about you or your sessions is sent.")}
          </p>
        </div>
        <Switch checked={enabled ?? true} disabled={enabled === null} onCheckedChange={(v) => void toggle(v)} aria-label={t("Check for updates")} />
      </div>
      <div className="mt-4 flex flex-wrap items-center gap-3">
        <Button variant="outline" onClick={() => void checkNow()} disabled={checking}>
          {checking ? t("Checking...") : t("Check now")}
        </Button>
        {result === null && (
          <span className="text-sm text-green-700">{t("You have the latest version.")}</span>
        )}
        {result && (
          <>
            <span className="text-sm text-gray-800">{t("Version {version} is available", { version: result.version })}</span>
            <Button
              disabled={installing}
              onClick={async () => {
                setInstalling(true);
                await updateService.install(result);
                setInstalling(false);
              }}
            >
              {t("Install and restart")}
            </Button>
          </>
        )}
      </div>
      <p className="mt-3 text-xs text-gray-500">
        {t("The update is downloaded from GitHub, its signature is checked, and the app restarts. Your sessions, patients and settings are stored outside the app and are kept.")}
      </p>
    </div>
  );
}
