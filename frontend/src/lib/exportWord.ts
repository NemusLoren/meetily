import { invoke } from '@tauri-apps/api/core';
import { toast } from 'sonner';
import { t } from '@/i18n';

export interface WordSection {
  heading?: string;
  /** Testo in Markdown (titoli, elenchi, grassetto) */
  markdown?: string;
  /** Testo semplice, un paragrafo per riga */
  text?: string;
}

/** Esporta un testo già pronto in un documento Word, chiedendo dove salvarlo. */
export async function exportToWord(title: string, sections: WordSection[], suggestedName: string): Promise<void> {
  try {
    const path = await invoke<string | null>('export_word_document', { title, sections, suggestedName });
    if (path) toast.success(t("Document saved"), { description: path });
  } catch (e) {
    toast.error(typeof e === 'string' && e ? e : t("Operation failed. Please try again."));
  }
}
