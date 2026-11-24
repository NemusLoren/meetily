'use client';

import React, { useCallback, useEffect, useState } from 'react';
import { useRouter } from 'next/navigation';
import { listen } from '@tauri-apps/api/event';
import { toast } from 'sonner';
import { Sparkles, Trash2 } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { useConfig } from '@/contexts/ConfigContext';
import { useSidebar } from '@/components/Sidebar/SidebarProvider';
import { approachInstructions } from '@/lib/clinicalApproaches';
import {
  formatDay,
  patientErrorMessage,
  patientService,
  sessionDisplayTitle,
  type Highlight,
  type PatientProfile,
} from '@/services/patientService';
import { t } from '@/i18n';

function minutes(seconds: number | null): string {
  if (seconds == null) return '';
  const s = Math.max(0, Math.floor(seconds));
  return `${String(Math.floor(s / 60)).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`;
}

/** "Cose importanti secondo l'AI": citazioni e momenti da attenzionare, seduta per seduta. */
export function HighlightsCard({ patientId, profile }: { patientId: string; profile: PatientProfile }) {
  const router = useRouter();
  const { setCurrentMeeting } = useSidebar();
  const { modelConfig, isModelConfigLoading } = useConfig();
  const [items, setItems] = useState<Highlight[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<{ done: number; total: number } | null>(null);

  const load = useCallback(async () => {
    try {
      setItems(await patientService.highlights(patientId));
    } catch (e) {
      toast.error(patientErrorMessage(e));
    }
  }, [patientId]);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    let off: (() => void) | undefined;
    void listen<{ done: number; total: number }>('highlights-progress', (e) => setProgress(e.payload)).then((f) => {
      off = f;
    });
    return () => off?.();
  }, []);

  const run = async (all: boolean) => {
    // il modello scelto per il paziente, altrimenti quello delle impostazioni
    const provider = profile.aiSummaryProvider && profile.aiSummaryModel ? profile.aiSummaryProvider : modelConfig.provider;
    const model = profile.aiSummaryProvider && profile.aiSummaryModel ? profile.aiSummaryModel : modelConfig.model;
    setBusy(true);
    setProgress(null);
    try {
      const approach = await approachInstructions(profile.aiApproach);
      const res = await patientService.generateHighlights(patientId, provider, model, approach || null, all);
      if (res.analyzed === 0 && res.failed === 0) toast.info(t("All sessions have already been analysed."));
      else if (res.failed > 0) toast.warning(t("{count} sessions could not be analysed: the model did not answer in the expected way. Try again or choose another model.", { count: res.failed }));
      else toast.success(t("Analysis complete"));
      await load();
    } catch (e) {
      const msg = String(e).includes('HIGHLIGHTS_BUSY') ? t("An analysis is already running.") : patientErrorMessage(e);
      toast.error(msg);
    } finally {
      setBusy(false);
      setProgress(null);
    }
  };

  const open = (h: Highlight) => {
    setCurrentMeeting({ id: h.meetingId, title: h.meetingTitle });
    router.push(`/meeting-details?id=${h.meetingId}`);
  };

  return (
    <div className="mt-6 rounded-lg border border-gray-200 bg-white p-6 shadow-sm">
      <div className="mb-1 flex flex-wrap items-start justify-between gap-3">
        <div>
          <h2 className="text-lg font-semibold text-gray-900">{t("Important things according to the AI")}</h2>
          <p className="text-sm text-gray-500">
            {t("Quotes and moments worth your attention, picked by the chosen model from each session. They are suggestions: check them in the session.")}
          </p>
        </div>
        <div className="flex gap-2">
          <Button onClick={() => void run(false)} disabled={busy || isModelConfigLoading}>
            <Sparkles className="h-4 w-4" />
            {busy ? t("Analysing...") : t("Analyse new sessions")}
          </Button>
          {items && items.length > 0 && (
            <Button variant="outline" onClick={() => void run(true)} disabled={busy || isModelConfigLoading}>
              {t("Analyse all again")}
            </Button>
          )}
        </div>
      </div>
      {busy && (
        <p className="mb-2 text-xs text-gray-500">
          {progress ? t("Session {done} of {total}", { done: Math.min(progress.done + 1, progress.total), total: progress.total }) : t("Starting...")}{' '}
          {t("It can take a few minutes with a local model.")}
        </p>
      )}
      {items && items.length === 0 && !busy && (
        <p className="mt-3 text-sm text-gray-600">{t("Nothing yet. Press \"Analyse new sessions\".")}</p>
      )}
      <ul className="mt-3 divide-y divide-gray-100">
        {(items ?? []).map((h) => (
          <li key={h.id} className="group flex items-start gap-3 py-3">
            <div className="min-w-0 flex-1">
              <button
                type="button"
                onClick={() => open(h)}
                className="text-left text-xs font-medium text-blue-700 hover:underline"
                title={t("Open the session")}
              >
                {formatDay(h.day)} · {sessionDisplayTitle(h.meetingTitle, h.day)}
                {h.seconds != null ? ` · ${minutes(h.seconds)}` : ''}
              </button>
              <blockquote className="mt-1 border-l-2 border-amber-300 pl-3 text-sm italic text-gray-900">«{h.quote}»</blockquote>
              {h.note && <p className="mt-1 text-xs text-gray-600">{h.note}</p>}
            </div>
            <button
              type="button"
              title={t("Remove")}
              aria-label={t("Remove")}
              className="rounded-md p-1 text-gray-300 hover:bg-red-50 hover:text-red-600 group-hover:text-gray-500"
              onClick={() => void patientService.deleteHighlight(patientId, h.id).then(load).catch((e) => toast.error(patientErrorMessage(e)))}
            >
              <Trash2 className="h-4 w-4" />
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}
