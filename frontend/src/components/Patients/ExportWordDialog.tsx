'use client';

import React, { useState } from 'react';
import { toast } from 'sonner';
import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogTitle } from '@/components/ui/dialog';
import { patientErrorMessage, patientService, type ExportOptions } from '@/services/patientService';
import { t } from '@/i18n';

/** Sceglie cosa mettere nel documento Word di un paziente e lo salva dove vuoi. */
export function ExportWordDialog({ open, patientId, onClose }: { open: boolean; patientId: string; onClose: () => void }) {
  const [opts, setOpts] = useState<ExportOptions>({ details: true, notes: true, recap: true, summaries: true, transcripts: true });
  const [busy, setBusy] = useState(false);

  const rows: Array<[keyof ExportOptions, string]> = [
    ['details', t("Details (notes, contacts)")],
    ['notes', t("Notes")],
    ['recap', t("AI recap")],
    ['summaries', t("Session summaries")],
    ['transcripts', t("Transcripts and written texts")],
  ];

  const run = async () => {
    setBusy(true);
    try {
      const path = await patientService.exportWord(patientId, opts);
      if (path) {
        toast.success(t("Document saved"), { description: path });
        onClose();
      }
    } catch (e) {
      toast.error(patientErrorMessage(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={(o) => { if (!o && !busy) onClose(); }}>
      <DialogContent>
        <DialogTitle>{t("Export to Word")}</DialogTitle>
        <DialogDescription>
          {t("Creates a .docx document with the patient's sessions in date order. The file is not encrypted: keep it somewhere safe.")}
        </DialogDescription>
        <div className="space-y-2">
          {rows.map(([key, label]) => (
            <label key={key} className="flex items-center gap-2 text-sm text-gray-800">
              <input type="checkbox" checked={opts[key]} onChange={(e) => setOpts({ ...opts, [key]: e.target.checked })} />
              {label}
            </label>
          ))}
        </div>
        <DialogFooter>
          <Button variant="outline" onClick={onClose} disabled={busy}>{t("Cancel")}</Button>
          <Button onClick={() => void run()} disabled={busy || !Object.values(opts).some(Boolean)}>
            {busy ? t("Exporting...") : t("Export")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
