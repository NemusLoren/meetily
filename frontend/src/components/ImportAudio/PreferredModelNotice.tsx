'use client';

import React, { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { Download } from 'lucide-react';
import { toast } from 'sonner';
import { Button } from '@/components/ui/button';
import { IMPORT_WHISPER_MODEL } from '@/lib/transcriptionChoice';
import { t } from '@/i18n';

/**
 * Per i file caricati si consiglia Whisper large-v3. Se non è ancora installato propone di scaricarlo
 * (circa 3 GB) e, a scarico finito, avvisa il genitore per ricaricare l'elenco dei modelli.
 */
export function PreferredModelNotice({ installed, loading, onInstalled }: { installed: boolean; loading: boolean; onInstalled: () => void }) {
  const [downloading, setDownloading] = useState(false);
  const [progress, setProgress] = useState(0);

  useEffect(() => {
    let cancelled = false;
    const unlisten: Array<() => void> = [];
    const track = (p: Promise<() => void>) => p.then((fn) => (cancelled ? fn() : unlisten.push(fn))).catch(console.error);
    track(listen<{ modelName: string; progress: number }>('model-download-progress', ({ payload }) => {
      if (payload.modelName === IMPORT_WHISPER_MODEL) setProgress(payload.progress);
    }));
    track(listen<{ modelName: string }>('model-download-complete', ({ payload }) => {
      if (payload.modelName !== IMPORT_WHISPER_MODEL) return;
      setDownloading(false);
      toast.success(t("Whisper large-v3 is ready."));
      onInstalled();
    }));
    track(listen<{ modelName: string; error: string }>('model-download-error', ({ payload }) => {
      if (payload.modelName !== IMPORT_WHISPER_MODEL) return;
      setDownloading(false);
      toast.error(t("Download failed"), { description: payload.error });
    }));
    return () => {
      cancelled = true;
      unlisten.forEach((fn) => fn());
    };
  }, [onInstalled]);

  if (loading || installed) return null;

  const start = async () => {
    setDownloading(true);
    setProgress(0);
    try {
      await invoke('whisper_init');
      await invoke('whisper_download_model', { modelName: IMPORT_WHISPER_MODEL });
    } catch (e) {
      setDownloading(false);
      toast.error(t("Download failed"), { description: e instanceof Error ? e.message : String(e) });
    }
  };

  return (
    <div className="rounded-lg border border-blue-200 bg-blue-50 p-3 text-sm text-blue-900">
      <p className="font-medium">{t("For uploaded files we recommend Whisper large-v3")}</p>
      <p className="mt-1 text-blue-800">
        {t("It is the most accurate model and time is not a problem for a file. It is not installed yet: the download is about 3 GB.")}
      </p>
      <Button size="sm" className="mt-2" onClick={() => void start()} disabled={downloading}>
        <Download className="h-4 w-4" />
        {downloading ? t("Downloading... {percent}%", { percent: Math.round(progress) }) : t("Download large-v3")}
      </Button>
    </div>
  );
}
