import { t } from '@/i18n';

/** Le tre scelte di trascrizione proposte all'installazione. */
export type TranscriptionChoice = 'max' | 'medium' | 'realtime';

export interface TranscriptionChoiceInfo {
  id: TranscriptionChoice;
  engine: 'whisper' | 'parakeet';
  /** Nome del modello Whisper (solo engine 'whisper') */
  model: string | null;
  sizeMb: number;
  sizeLabel: string;
}

/** Whisper large-v3 completo: usato per i file audio caricati (si scarica quando serve). */
export const IMPORT_WHISPER_MODEL = 'large-v3';

export const TRANSCRIPTION_CHOICES: Record<TranscriptionChoice, TranscriptionChoiceInfo> = {
  max: { id: 'max', engine: 'whisper', model: 'large-v3-turbo', sizeMb: 1549, sizeLabel: '~1,5 GB' },
  medium: { id: 'medium', engine: 'whisper', model: 'large-v3-q5_0', sizeMb: 1031, sizeLabel: '~1 GB' },
  realtime: { id: 'realtime', engine: 'parakeet', model: null, sizeMb: 670, sizeLabel: '~670 MB' },
};

export const DEFAULT_TRANSCRIPTION_CHOICE: TranscriptionChoice = 'max';

/** Legge una scelta salvata, compresa quella delle versioni precedenti ("accuracy" = massima precisione). */
export function parseTranscriptionChoice(raw: string | null | undefined): TranscriptionChoice | null {
  if (raw === 'max' || raw === 'medium' || raw === 'realtime') return raw;
  if (raw === 'accuracy') return 'max';
  return null;
}

export function describeChoice(id: TranscriptionChoice): { title: string; badge: string | null; lines: string[] } {
  switch (id) {
    case 'max':
      return {
        title: t("Maximum accuracy"),
        badge: t("Recommended"),
        lines: [
          t("Whisper large-v3-turbo: very accurate, also in Italian."),
          t("It needs more time and a more powerful computer. Download of about 1.5 GB."),
        ],
      };
    case 'medium':
      return {
        title: t("Medium accuracy"),
        badge: null,
        lines: [
          t("Whisper large-v3 quantized: a good balance between quality and speed."),
          t("It needs less memory and time. Download of about 1 GB."),
        ],
      };
    default:
      return {
        title: t("Real-time transcription"),
        badge: null,
        lines: [
          t("Parakeet: the text appears while you record."),
          t("It needs less power. Download of about 670 MB. A little less accurate."),
        ],
      };
  }
}
