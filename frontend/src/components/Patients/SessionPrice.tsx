'use client';

import React, { useState } from 'react';
import { toast } from 'sonner';
import { centsToInput, patientErrorMessage, patientService } from '@/services/patientService';
import { t } from '@/i18n';

interface Props {
  meetingId: string;
  /** Prezzo che conta: quello predefinito del paziente (scheda Dettagli) */
  effectivePriceCents: number | null;
  paid: boolean;
  onSaved: () => void | Promise<void>;
}

/** Prezzo della seduta (preso dai Dettagli del paziente, non modificabile qui) e segno di "Pagato". */
export function SessionPrice({ meetingId, effectivePriceCents, paid, onSaved }: Props) {
  const [busy, setBusy] = useState(false);

  const togglePaid = async () => {
    setBusy(true);
    try {
      await patientService.setMeetingPaid(meetingId, !paid);
      await onSaved();
    } catch (e) {
      toast.error(patientErrorMessage(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="flex items-center gap-2">
      <span
        className="w-16 text-right text-xs text-gray-600"
        title={t("The price comes from the patient's Details tab.")}
      >
        {effectivePriceCents != null ? `€ ${centsToInput(effectivePriceCents)}` : '—'}
      </span>
      <button
        type="button"
        disabled={busy}
        aria-pressed={paid}
        onClick={() => void togglePaid()}
        title={paid ? t("Paid: click to mark as not paid") : t("Mark this session as paid")}
        className={paid
          ? 'rounded-md border border-green-300 bg-green-50 px-1.5 py-0.5 text-xs font-medium text-green-800 hover:bg-green-100'
          : 'rounded-md border border-gray-200 px-1.5 py-0.5 text-xs text-gray-600 hover:bg-gray-100'}
      >
        {paid ? `✓ ${t("Paid")}` : t("Paid")}
      </button>
    </div>
  );
}
