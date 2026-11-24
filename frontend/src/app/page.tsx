'use client';

import React, { useMemo, useState } from 'react';
import { useRouter } from 'next/navigation';
import { LayoutGrid, List, Mic, Search, UserPlus } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { useSidebar } from '@/components/Sidebar/SidebarProvider';
import { useRecordingState } from '@/contexts/RecordingStateContext';
import { PatientNameDialog, PatientUnlockDialog } from '@/components/Patients/PatientDialogs';
import { PatientFolderCard, PatientListRow, lastDayOf } from '@/components/Patients/PatientFolderCard';
import { formatDay, writeRecordingChoice, type PatientFolder } from '@/services/patientService';
import { t } from '@/i18n';

/** Home: una cartellina per ogni paziente. Aprendola si gestiscono le sedute per data. */
export default function HomePage() {
  const router = useRouter();
  const { patientsTree, refetchPatients, showArchivedPatients, setShowArchivedPatients, searchTranscripts, searchResults, isSearching, setCurrentMeeting } = useSidebar();
  const { isRecording } = useRecordingState();
  const [query, setQuery] = useState('');
  const [view, setViewState] = useState<'grid' | 'list'>(() => {
    try {
      return localStorage.getItem('patientsView') === 'list' ? 'list' : 'grid';
    } catch {
      return 'grid';
    }
  });
  const setView = (v: 'grid' | 'list') => {
    setViewState(v);
    try {
      localStorage.setItem('patientsView', v);
    } catch {
      // la scelta vale solo per questa apertura
    }
  };
  const [creating, setCreating] = useState(false);
  const [unlocking, setUnlocking] = useState<PatientFolder | null>(null);

  const matchedMeetingIds = useMemo(() => new Set(searchResults.map((r: { id: string }) => r.id)), [searchResults]);
  const q = query.trim().toLowerCase();

  const patients = useMemo(() => {
    const all = patientsTree?.patients ?? [];
    if (!q) return all;
    return all.filter((p) => {
      if (p.name.toLowerCase().includes(q)) return true;
      // le cartelle bloccate non mostrano il contenuto: la ricerca non lo guarda
      return p.days.some((d) => d.sessions.some((s) => s.title.toLowerCase().includes(q) || matchedMeetingIds.has(s.id)));
    });
  }, [patientsTree, q, matchedMeetingIds]);

  // Sedute trovate nel testo (trascrizioni), con il paziente a cui appartengono
  const foundSessions = useMemo(() => {
    if (!q || searchResults.length === 0 || !patientsTree) return [];
    const byId = new Map<string, { owner: string; day: string; title: string }>();
    for (const p of patientsTree.patients) {
      for (const d of p.days) for (const s of d.sessions) byId.set(s.id, { owner: p.name, day: d.date, title: s.title });
    }
    for (const d of patientsTree.unassigned) for (const s of d.sessions) byId.set(s.id, { owner: t("No patient"), day: d.date, title: s.title });
    const seen = new Set<string>();
    const out: Array<{ id: string; owner: string; day: string; title: string; context: string }> = [];
    for (const r of searchResults as Array<{ id: string; matchContext: string }>) {
      const info = byId.get(r.id);
      if (!info || seen.has(r.id)) continue;
      seen.add(r.id);
      out.push({ id: r.id, ...info, context: r.matchContext });
    }
    return out;
  }, [q, searchResults, patientsTree]);

  const unassignedCount = patientsTree?.unassignedCount ?? 0;
  const showUnassigned = !q || t("No patient").toLowerCase().includes(q);

  const onSearch = (value: string) => {
    setQuery(value);
    void searchTranscripts(value);
  };

  const openPatient = (p: PatientFolder) => {
    if (p.locked) setUnlocking(p);
    else router.push(`/patient?id=${encodeURIComponent(p.id)}`);
  };

  const startWithoutPatient = () => {
    writeRecordingChoice(null, null);
    try {
      sessionStorage.setItem('autoStartRecording', 'true');
    } catch {
      // senza sessionStorage la registrazione si avvia dal pulsante nella pagina
    }
    router.push('/record');
  };

  return (
    <div className="h-screen overflow-y-auto">
    <div className="mx-auto w-full max-w-5xl p-6 pb-16">
      <div className="mb-5 flex flex-wrap items-center gap-3">
        <h1 className="flex-1 text-2xl font-semibold text-gray-900">{t("Patients")}</h1>
        <Button variant="outline" onClick={startWithoutPatient}>
          <Mic className="h-4 w-4" />
          {t("Record without a patient")}
        </Button>
        <Button onClick={() => setCreating(true)}>
          <UserPlus className="h-4 w-4" />
          {t("New patient")}
        </Button>
      </div>

      {isRecording && (
        <button
          type="button"
          onClick={() => router.push('/record')}
          className="mb-4 flex w-full items-center gap-2 rounded-lg border border-red-200 bg-red-50 px-4 py-2 text-left text-sm text-red-800 hover:bg-red-100"
        >
          <span className="h-2 w-2 animate-pulse rounded-full bg-red-600" aria-hidden="true" />
          {t("A recording is in progress. Click to go back to it.")}
        </button>
      )}

      <div className="mb-5 flex flex-wrap items-center gap-4">
        <div className="relative min-w-[220px] flex-1">
          <Search className="pointer-events-none absolute left-2.5 top-2.5 h-4 w-4 text-gray-400" aria-hidden="true" />
          <Input
            value={query}
            onChange={(e) => onSearch(e.target.value)}
            placeholder={t("Search patients and sessions...")}
            aria-label={t("Search patients and sessions...")}
            className="pl-8"
          />
        </div>
        <div className="flex overflow-hidden rounded-md border border-gray-300" role="group" aria-label={t("View")}>
          <button
            type="button"
            onClick={() => setView('grid')}
            aria-pressed={view === 'grid'}
            title={t("Folders")}
            className={`p-2 ${view === 'grid' ? 'bg-gray-900 text-white' : 'bg-white text-gray-600 hover:bg-gray-50'}`}
          >
            <LayoutGrid className="h-4 w-4" />
          </button>
          <button
            type="button"
            onClick={() => setView('list')}
            aria-pressed={view === 'list'}
            title={t("List")}
            className={`p-2 ${view === 'list' ? 'bg-gray-900 text-white' : 'bg-white text-gray-600 hover:bg-gray-50'}`}
          >
            <List className="h-4 w-4" />
          </button>
        </div>
        <label className="flex items-center gap-2 text-sm text-gray-600">
          <input type="checkbox" checked={showArchivedPatients} onChange={(e) => setShowArchivedPatients(e.target.checked)} />
          {t("Show archived")}
        </label>
      </div>

      {patientsTree && patientsTree.patients.length === 0 && unassignedCount === 0 && (
        <div className="rounded-lg border border-dashed border-gray-300 bg-white p-8 text-center">
          <p className="text-gray-700">{t("No patient folders yet.")}</p>
          <p className="mt-1 text-sm text-gray-500">{t("Create the first folder: you can protect it with its own password.")}</p>
          <Button className="mt-4" onClick={() => setCreating(true)}>
            <UserPlus className="h-4 w-4" />
            {t("New patient")}
          </Button>
        </div>
      )}

      {view === 'grid' ? (
        <div className="grid grid-cols-2 gap-x-3 gap-y-4 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5">
          {patients.map((p) => (
            <PatientFolderCard
              key={p.id}
              name={p.name}
              sessionCount={p.sessionCount}
              lastDay={lastDayOf(p)}
              protectedFolder={p.protected}
              locked={p.locked}
              archived={p.archived}
              onOpen={() => openPatient(p)}
            />
          ))}
          {showUnassigned && unassignedCount > 0 && (
            <PatientFolderCard
              neutral
              name={t("No patient")}
              sessionCount={unassignedCount}
              lastDay={patientsTree?.unassigned[0]?.date ?? null}
              onOpen={() => router.push('/patient?id=none')}
            />
          )}
        </div>
      ) : (
        <div className="overflow-hidden rounded-lg border border-gray-200 bg-white">
          {patients.map((p) => (
            <PatientListRow
              key={p.id}
              name={p.name}
              sessionCount={p.sessionCount}
              lastDay={lastDayOf(p)}
              protectedFolder={p.protected}
              locked={p.locked}
              archived={p.archived}
              onOpen={() => openPatient(p)}
            />
          ))}
          {showUnassigned && unassignedCount > 0 && (
            <PatientListRow
              name={t("No patient")}
              sessionCount={unassignedCount}
              lastDay={patientsTree?.unassigned[0]?.date ?? null}
              onOpen={() => router.push('/patient?id=none')}
            />
          )}
        </div>
      )}

      {q && (foundSessions.length > 0 || isSearching) && (
        <div className="mb-5 rounded-lg border border-gray-200 bg-white">
          <h2 className="border-b border-gray-100 px-4 py-2 text-sm font-semibold text-gray-800">
            {isSearching ? t("Searching...") : t("Sessions with this text")}
          </h2>
          <ul>
            {foundSessions.map((f) => (
              <li key={f.id}>
                <button
                  type="button"
                  className="block w-full px-4 py-2 text-left hover:bg-gray-50"
                  onClick={() => {
                    setCurrentMeeting({ id: f.id, title: f.title });
                    router.push(`/meeting-details?id=${f.id}`);
                  }}
                >
                  <span className="block truncate text-sm text-gray-900">
                    {f.owner} · {formatDay(f.day)}
                  </span>
                  <span className="block truncate text-xs text-gray-500">{f.context}</span>
                </button>
              </li>
            ))}
          </ul>
        </div>
      )}

      {q && patients.length === 0 && !(showUnassigned && unassignedCount > 0) && (
        <p className="mt-6 text-center text-sm text-gray-500">{t("No folders found.")}</p>
      )}

      <PatientNameDialog
        open={creating}
        onClose={() => setCreating(false)}
        onDone={(id) => {
          void refetchPatients().then(() => router.push(`/patient?id=${encodeURIComponent(id)}`));
        }}
      />
      <PatientUnlockDialog
        open={!!unlocking}
        patient={unlocking}
        onClose={() => setUnlocking(null)}
        onUnlocked={(id) => {
          void refetchPatients().then(() => router.push(`/patient?id=${encodeURIComponent(id)}`));
        }}
      />
    </div>
    </div>
  );
}
