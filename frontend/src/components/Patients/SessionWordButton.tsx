'use client';

import React, { useEffect, useRef, useState } from 'react';
import { toast } from 'sonner';
import { FileDown } from 'lucide-react';
import { patientErrorMessage, patientService } from '@/services/patientService';
import { t } from '@/i18n';

/** Icona Word di una seduta: esporta riassunto, trascrizione o entrambi in un documento. */
export function SessionWordButton({ meetingId }: { meetingId: string }) {
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const box = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => {
      if (box.current && !box.current.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener('mousedown', close);
    return () => document.removeEventListener('mousedown', close);
  }, [open]);

  const run = async (summary: boolean, transcript: boolean) => {
    setOpen(false);
    setBusy(true);
    try {
      const path = await patientService.exportMeetingWord(meetingId, summary, transcript);
      if (path) toast.success(t("Document saved"), { description: path });
    } catch (e) {
      const msg = patientErrorMessage(e);
      toast.error(String(e).includes('NOTHING_TO_EXPORT') ? t("There is nothing to export for this session yet.") : msg);
    } finally {
      setBusy(false);
    }
  };

  const item = 'block w-full whitespace-nowrap px-3 py-1.5 text-left text-sm text-gray-800 hover:bg-gray-100';
  return (
    <div ref={box} className="relative">
      <button
        type="button"
        disabled={busy}
        onClick={() => setOpen((o) => !o)}
        title={t("Export to Word")}
        aria-label={t("Export to Word")}
        aria-expanded={open}
        className="rounded-md p-1 text-blue-600 hover:bg-blue-50 disabled:opacity-50"
      >
        <FileDown className="h-4 w-4" />
      </button>
      {open && (
        <div className="absolute right-0 z-20 mt-1 rounded-md border border-gray-200 bg-white py-1 shadow-lg">
          <button type="button" className={item} onClick={() => void run(true, false)}>{t("Summary")}</button>
          <button type="button" className={item} onClick={() => void run(false, true)}>{t("Transcript")}</button>
          <button type="button" className={item} onClick={() => void run(true, true)}>{t("Summary and transcript")}</button>
        </div>
      )}
    </div>
  );
}
