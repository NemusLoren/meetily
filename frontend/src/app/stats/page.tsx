'use client';

import React, { useCallback, useEffect, useState } from 'react';
import { useRouter } from 'next/navigation';
import { Lock } from 'lucide-react';
import { toast } from 'sonner';
import { PatientStatsView } from '@/components/Patients/PatientStatsView';
import { DateRangePicker } from '@/components/Patients/DateRangePicker';
import { presetRange } from '@/lib/dateRange';
import {
  formatDuration,
  formatEuro,
  patientErrorMessage,
  patientService,
  type DateRange,
  type PatientStats,
  type StatsOverview,
} from '@/services/patientService';
import { t } from '@/i18n';

const ALL = '__all__';

/** Statistiche di tutti i pazienti, con scelta del paziente. */
export default function StatsPage() {
  const router = useRouter();
  const [overview, setOverview] = useState<StatsOverview | null>(null);
  const [selected, setSelected] = useState(ALL);
  const [patientStats, setPatientStats] = useState<PatientStats | null>(null);
  const [showArchived, setShowArchived] = useState(false);
  const [range, setRange] = useState<DateRange>(() => presetRange('last3m'));

  const load = useCallback(async () => {
    try {
      setOverview(await patientService.statsOverview(range));
    } catch (e) {
      toast.error(patientErrorMessage(e));
    }
  }, [range]);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    if (selected === ALL) {
      setPatientStats(null);
      return;
    }
    let cancelled = false;
    patientService
      .stats(selected, range)
      .then((s) => !cancelled && setPatientStats(s))
      .catch((e) => !cancelled && toast.error(patientErrorMessage(e)));
    return () => {
      cancelled = true;
    };
  }, [selected, range]);

  const rows = (overview?.patients ?? []).filter((p) => showArchived || !p.archived);
  const current = selected === ALL ? overview?.combined ?? null : patientStats;
  const currentName = selected === ALL ? t("All patients") : rows.find((p) => p.id === selected)?.name ?? '';

  return (
    <div className="h-screen overflow-y-auto">
    <div className="mx-auto w-full max-w-5xl p-6 pb-16">
      <div className="mb-4 flex flex-wrap items-center gap-3">
        <h1 className="flex-1 text-2xl font-semibold text-gray-900">{t("Statistics")}</h1>
        <label className="flex items-center gap-2 text-sm text-gray-600">
          <input type="checkbox" checked={showArchived} onChange={(e) => setShowArchived(e.target.checked)} />
          {t("Show archived")}
        </label>
      </div>

      <div className="mb-4">
        <DateRangePicker value={range} onChange={setRange} />
      </div>

      {!overview ? (
        <p className="text-sm text-gray-500">{t("Loading...")}</p>
      ) : rows.length === 0 ? (
        <div className="rounded-lg border border-dashed border-gray-300 bg-white p-8 text-center text-gray-600">
          {t("No patient folders yet.")}
        </div>
      ) : (
        <>
          <div className="mb-5 overflow-x-auto rounded-lg border border-gray-200 bg-white shadow-sm">
            <table className="w-full text-sm">
              <thead>
                <tr className="border-b border-gray-200 text-left text-xs uppercase tracking-wide text-gray-500">
                  <th className="px-3 py-2 font-medium">{t("Patient")}</th>
                  <th className="px-3 py-2 text-right font-medium">{t("Sessions")}</th>
                  <th className="px-3 py-2 text-right font-medium">{t("Last 30 days")}</th>
                  <th className="px-3 py-2 text-right font-medium">{t("Time")}</th>
                  <th className="px-3 py-2 text-right font-medium">{t("Total to date")}</th>
                </tr>
              </thead>
              <tbody>
                <tr
                  className={`cursor-pointer border-b border-gray-100 hover:bg-gray-50 ${selected === ALL ? 'bg-blue-50' : ''}`}
                  onClick={() => setSelected(ALL)}
                >
                  <td className="px-3 py-2 font-medium text-gray-900">{t("All patients")}</td>
                  <td className="px-3 py-2 text-right tabular-nums">{overview.combined.totalSessions}</td>
                  <td className="px-3 py-2 text-right tabular-nums">{overview.patients.reduce((a, p) => a + p.last30Days, 0)}</td>
                  <td className="px-3 py-2 text-right tabular-nums">{formatDuration(overview.combined.totalSeconds)}</td>
                  <td className="px-3 py-2 text-right tabular-nums">{overview.combined.pricedSessions > 0 ? formatEuro(overview.combined.totalCentsToDate) : '–'}</td>
                </tr>
                {rows.map((p) => (
                  <tr
                    key={p.id}
                    className={`border-b border-gray-100 ${p.locked ? 'text-gray-400' : 'cursor-pointer hover:bg-gray-50'} ${selected === p.id ? 'bg-blue-50' : ''}`}
                    onClick={() => !p.locked && setSelected(p.id)}
                  >
                    <td className="px-3 py-2">
                      <span className="inline-flex items-center gap-1.5">
                        {p.locked && <Lock className="h-3.5 w-3.5" aria-label={t("Locked folder")} />}
                        {p.name}
                        {p.archived && <span className="text-xs italic text-gray-400">({t("Archived")})</span>}
                      </span>
                    </td>
                    <td className="px-3 py-2 text-right tabular-nums">{p.locked ? '–' : p.totalSessions}</td>
                    <td className="px-3 py-2 text-right tabular-nums">{p.locked ? '–' : p.last30Days}</td>
                    <td className="px-3 py-2 text-right tabular-nums">{p.locked ? '–' : formatDuration(p.totalSeconds)}</td>
                    <td className="px-3 py-2 text-right tabular-nums">{p.locked || p.totalCentsToDate === 0 ? '–' : formatEuro(p.totalCentsToDate)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <p className="mb-4 text-xs text-gray-500">{t("Locked folders are not included: unlock them from the patient list to see their numbers.")}</p>

          <div className="mb-3 flex items-center gap-3">
            <h2 className="flex-1 text-lg font-semibold text-gray-900">{currentName}</h2>
            {selected !== ALL && (
              <button
                type="button"
                className="text-sm text-blue-700 underline underline-offset-2"
                onClick={() => router.push(`/patient?id=${encodeURIComponent(selected)}`)}
              >
                {t("Open the patient folder")}
              </button>
            )}
          </div>
          {current ? <PatientStatsView stats={current} /> : <p className="text-sm text-gray-500">{t("Loading...")}</p>}
        </>
      )}
    </div>
    </div>
  );
}
