'use client';

import React, { useCallback, useEffect, useRef, useState } from 'react';
import { toast } from 'sonner';
import { patientErrorMessage, patientService } from '@/services/patientService';
import { t } from '@/i18n';

interface Props {
  meetingId: string;
  initialText: string;
  /** Chiamata dopo ogni salvataggio, per aggiornare il testo che usa il riassunto */
  onSaved?: () => void | Promise<void>;
  /** Il pannello registra qui la funzione che salva subito il testo in sospeso */
  registerFlush?: (flush: () => Promise<void>) => void;
}

/** Seduta solo testo: appunti scritti a mano (si salvano da soli). Il riassunto AI si genera da questo testo. */
export function TextSessionPanel({ meetingId, initialText, onSaved, registerFlush }: Props) {
  const [text, setText] = useState(initialText);
  const [state, setState] = useState<'saved' | 'saving' | 'error'>('saved');
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const pending = useRef<string | null>(null);

  const flush = useCallback(async () => {
    if (timer.current) clearTimeout(timer.current);
    const value = pending.current;
    if (value === null) return;
    pending.current = null;
    setState('saving');
    try {
      await patientService.setSessionText(meetingId, value);
      setState('saved');
      await onSaved?.();
    } catch (e) {
      setState('error');
      toast.error(patientErrorMessage(e));
    }
  }, [meetingId, onSaved]);

  useEffect(() => {
    registerFlush?.(flush);
  }, [flush, registerFlush]);

  // all'uscita dalla seduta si salva subito quello che è rimasto in sospeso
  useEffect(() => () => {
    if (timer.current) clearTimeout(timer.current);
    void flush();
  }, [flush]);

  const onChange = (value: string) => {
    setText(value);
    pending.current = value;
    setState('saving');
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(() => void flush(), 800);
  };

  return (
    <div className="flex h-full min-h-0 flex-col bg-white p-4">
      <div className="mb-2 flex items-center justify-between gap-3">
        <div>
          <h2 className="text-base font-semibold text-gray-900">{t("Session notes")}</h2>
          <p className="text-xs text-gray-500">{t("Text-only session: no audio. Write your notes, then generate the summary.")}</p>
        </div>
        <span className="text-xs text-gray-500" aria-live="polite">
          {state === 'saving' ? t("Saving...") : state === 'error' ? t("Not saved") : t("Saved")}
        </span>
      </div>
      <textarea
        value={text}
        onChange={(e) => onChange(e.target.value)}
        maxLength={200000}
        aria-label={t("Session notes")}
        placeholder={t("Write the notes of this session here...")}
        className="min-h-0 w-full flex-1 resize-none rounded-md border border-gray-300 px-3 py-2 text-sm leading-relaxed focus:outline-none focus:ring-2 focus:ring-blue-500"
      />
    </div>
  );
}
