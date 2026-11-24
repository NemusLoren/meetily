import { invoke } from '@tauri-apps/api/core';
import { toast } from 'sonner';
import { TRANSCRIPTION_CHOICES, describeChoice, type TranscriptionChoice } from '@/lib/transcriptionChoice';
import { t } from '@/i18n';

const PARAKEET_MODEL = 'parakeet-tdt-0.6b-v3-int8';

export interface TranscriptConfigLike {
  provider: 'parakeet' | 'localWhisper';
  model: string;
  apiKey?: string | null;
}

/** La configurazione di trascrizione che corrisponde a una precisione. */
export function configForQuality(q: TranscriptionChoice): TranscriptConfigLike {
  const info = TRANSCRIPTION_CHOICES[q];
  return info.engine === 'parakeet'
    ? { provider: 'parakeet', model: PARAKEET_MODEL, apiKey: null }
    : { provider: 'localWhisper', model: info.model as string, apiKey: null };
}

export function isQualityActive(q: TranscriptionChoice, current: { provider: string; model: string }): boolean {
  const want = configForQuality(q);
  return current.provider === want.provider && current.model === want.model;
}

/**
 * Attiva il modello della precisione scelta. Se non è ancora scaricato lo scarica (avvisando),
 * poi lo imposta e lo comunica. Restituisce true se alla fine il modello è attivo.
 */
export async function applyTranscriptionQuality(
  q: TranscriptionChoice,
  setConfig?: (config: TranscriptConfigLike) => void,
): Promise<boolean> {
  const info = TRANSCRIPTION_CHOICES[q];
  const title = describeChoice(q).title;
  try {
    if (info.engine === 'whisper') {
      await invoke('whisper_init');
      const models = await invoke<Array<{ name: string; status: unknown }>>('whisper_get_available_models');
      const ready = models.some((m) => m.name === info.model && m.status === 'Available');
      if (!ready) {
        toast.info(t("Downloading the model for \"{choice}\" ({size})", { choice: title, size: info.sizeLabel }), {
          description: t("I will tell you when it is ready and active."),
          duration: 8000,
        });
        await invoke('whisper_download_model', { modelName: info.model });
      }
    } else {
      await invoke('parakeet_init');
      const ready = await invoke<boolean>('parakeet_has_available_models');
      if (!ready) {
        toast.info(t("Downloading the model for \"{choice}\" ({size})", { choice: title, size: info.sizeLabel }), {
          description: t("I will tell you when it is ready and active."),
          duration: 8000,
        });
        await invoke('parakeet_download_model', { modelName: PARAKEET_MODEL });
      }
    }
    const cfg = configForQuality(q);
    await invoke('api_save_transcript_config', { provider: cfg.provider, model: cfg.model, apiKey: null });
    setConfig?.(cfg);
    toast.success(t("Transcription model active: {choice}", { choice: title }));
    return true;
  } catch (e) {
    console.error('Attivazione del modello di trascrizione non riuscita:', e);
    toast.error(t("Could not activate the transcription model."), {
      description: typeof e === 'string' ? e : undefined,
    });
    return false;
  }
}
