'use client';

import React, { Suspense, useCallback, useEffect, useState } from 'react';
import { useRouter, useSearchParams } from 'next/navigation';
import {
  Archive, ArchiveRestore, ArrowLeft, CalendarDays, Clock, FileText, FileDown, FolderInput, KeyRound, Lock, LockOpen, Mic, Pencil, PenLine, Trash2, Upload,
} from 'lucide-react';
import { toast } from 'sonner';
import { Button } from '@/components/ui/button';
import { useSidebar } from '@/components/Sidebar/SidebarProvider';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { AiSettingsTab, DetailsTab, NotesTab, RecapTab, StatsTab } from '@/components/Patients/PatientTabs';
import { useImportDialog } from '@/contexts/ImportDialogContext';
import { setImportTarget } from '@/lib/importTarget';
import { useConfig } from '@/contexts/ConfigContext';
import { applyTranscriptionQuality, isQualityActive } from '@/lib/applyTranscriptionQuality';
import { SessionPrice } from '@/components/Patients/SessionPrice';
import { HighlightsCard } from '@/components/Patients/HighlightsCard';
import { SessionWordButton } from '@/components/Patients/SessionWordButton';
import {
  MoveSessionDialog,
  PatientDeleteDialog,
  PatientNameDialog,
  PatientPasswordDialog,
  PatientUnlockDialog,
} from '@/components/Patients/PatientDialogs';
import {
  formatDay,
  formatDuration,
  sessionDisplayTitle,
  formatUsualSlot,
  patientErrorMessage,
  patientService,
  defaultSessionTitle,
  todayIso,
  writeRecordingChoice,
  type PatientProfile,
  type SessionDay,
} from '@/services/patientService';
import { invoke } from '@tauri-apps/api/core';
import { ExportWordDialog } from '@/components/Patients/ExportWordDialog';
import { ConfirmationModal } from '@/components/ConfirmationModel/confirmation-modal';
import { t } from '@/i18n';

const NONE_ID = 'none';

function timeOf(createdAt: string): string {
  const d = new Date(createdAt);
  return Number.isNaN(d.getTime()) ? '' : d.toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' });
}

function PatientDetail() {
  const router = useRouter();
  const id = useSearchParams().get('id') ?? '';
  const { patientsTree, refetchPatients, setCurrentMeeting } = useSidebar();
  const { transcriptModelConfig, setTranscriptModelConfig } = useConfig();
  const { openImportDialog } = useImportDialog();
  const [day, setDay] = useState(todayIso());
  const [renaming, setRenaming] = useState(false);
  const [passwordOpen, setPasswordOpen] = useState(false);
  const [unlocking, setUnlocking] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [exporting, setExporting] = useState(false);

  const [deletingSession, setDeletingSession] = useState<string | null>(null);
  const [moving, setMoving] = useState<{ id: string; date: string } | null>(null);

  const isNone = id === NONE_ID;
  const patient = patientsTree?.patients.find((p) => p.id === id) ?? null;
  const allPatients = patientsTree?.patients ?? [];

  const goHome = () => router.push('/');

  // Scheda completa: si legge solo a cartella aperta
  const [profile, setProfile] = useState<PatientProfile | null>(null);
  const [tab, setTab] = useState('details');
  const openFolder = !isNone && !!patient && !patient.locked;
  const loadProfile = useCallback(async () => {
    if (!openFolder) {
      setProfile(null);
      return;
    }
    try {
      setProfile(await patientService.getProfile(id));
    } catch (e) {
      toast.error(patientErrorMessage(e));
    }
  }, [openFolder, id]);
  useEffect(() => {
    void loadProfile();
  }, [loadProfile]);

  if (!patientsTree) {
    return <div className="p-8 text-gray-500">{t("Loading...")}</div>;
  }
  if (!isNone && !patient) {
    return (
      <div className="p-8">
        <p className="text-gray-700">{t("This folder does not exist (anymore).")}</p>
        <Button className="mt-4" variant="outline" onClick={goHome}>{t("Back to patients")}</Button>
      </div>
    );
  }

  const title = isNone ? t("No patient") : patient!.name;
  const locked = !isNone && patient!.locked;
  const days: SessionDay[] = isNone ? patientsTree.unassigned : patient!.days;
  const total = isNone ? patientsTree.unassignedCount : patient!.sessionCount;

  const guard = async (fn: () => Promise<unknown>, success?: string) => {
    try {
      await fn();
      if (success) toast.success(success);
      await refetchPatients();
    } catch (e) {
      toast.error(patientErrorMessage(e));
    }
  };

  const deleteSession = async () => {
    const meetingId = deletingSession;
    setDeletingSession(null);
    if (!meetingId) return;
    try {
      await invoke('api_delete_meeting', { meetingId });
      toast.success(t("Meeting deleted successfully"));
      await refetchPatients();
      void loadProfile();
    } catch (e) {
      toast.error(patientErrorMessage(e));
    }
  };

  const startRecording = async () => {
    // la precisione scelta per questo paziente: si attiva il modello giusto (scaricandolo se serve) e te lo dico
    const q = !isNone ? profile?.transcriptionQuality : null;
    if (q && !isQualityActive(q, transcriptModelConfig)) {
      await applyTranscriptionQuality(q, (cfg) => setTranscriptModelConfig({ ...transcriptModelConfig, ...cfg }));
    }
    writeRecordingChoice(isNone ? null : id, day || todayIso());
    try {
      sessionStorage.setItem('autoStartRecording', 'true');
    } catch {
      // senza sessionStorage la registrazione si avvia dal pulsante nella pagina
    }
    router.push('/record');
  };

  const startTextSession = async () => {
    try {
      const meetingId = await patientService.createTextSession(defaultSessionTitle(), isNone ? null : id, day || todayIso());
      await refetchPatients();
      setCurrentMeeting({ id: meetingId, title: defaultSessionTitle() });
      router.push(`/meeting-details?id=${meetingId}`);
    } catch (e) {
      toast.error(patientErrorMessage(e));
    }
  };

  const shownDays: SessionDay[] = days;

  const sessionsList = (
    <>
    {days.length === 0 ? (
      <div className="rounded-lg border border-dashed border-gray-300 bg-white p-8 text-center text-gray-600">
        {t("No sessions yet.")} {t("Start the first recording with the button above.")}
      </div>
    ) : (
      <div className="space-y-4">
        {shownDays.map((d) => (
          <section key={d.date} className="rounded-lg border border-gray-200 bg-white shadow-sm">
            <h2 className="flex items-center gap-2 border-b border-gray-100 px-4 py-2 text-sm font-semibold capitalize text-gray-800">
              <CalendarDays className="h-4 w-4 text-gray-500" aria-hidden="true" />
              {formatDay(d.date)}
              <span className="ml-auto text-xs font-normal text-gray-400">{d.sessions.length}</span>
            </h2>
            <ul>
              {d.sessions.map((s) => (
                <li key={s.id} className="group flex items-center gap-2 px-4 py-2 hover:bg-gray-50">
                  <FileText className="h-4 w-4 flex-shrink-0 text-gray-400" aria-hidden="true" />
                  <button
                    type="button"
                    className="min-w-0 flex-1 truncate text-left text-sm text-gray-900"
                    onClick={() => {
                      setCurrentMeeting({ id: s.id, title: s.title });
                      router.push(`/meeting-details?id=${s.id}`);
                    }}
                  >
                    {sessionDisplayTitle(s.title, d.date)}
                  </button>
                  <span className="text-xs text-gray-400">{timeOf(s.createdAt)}</span>
                  <span className="w-14 text-right text-xs text-gray-500" title={t("Length of the session, from the transcript")}>
                    {formatDuration(s.durationSeconds)}
                  </span>
                  {!isNone && (
                    <SessionPrice
                      meetingId={s.id}
                      effectivePriceCents={s.effectivePriceCents}
                      paid={s.paid}
                      onSaved={() => { void refetchPatients(); void loadProfile(); }}
                    />
                  )}
                  <SessionWordButton meetingId={s.id} />
                  <button
                    type="button"
                    title={t("Move to another folder or day")}
                    aria-label={t("Move to another folder or day")}
                    className="rounded-md p-1 text-gray-400 hover:bg-gray-200 hover:text-gray-700"
                    onClick={() => setMoving({ id: s.id, date: d.date })}
                  >
                    <FolderInput className="h-4 w-4" />
                  </button>
                  <button
                    type="button"
                    title={t("Delete meeting")}
                    aria-label={t("Delete meeting")}
                    className="rounded-md p-1 text-gray-400 hover:bg-red-50 hover:text-red-600"
                    onClick={() => setDeletingSession(s.id)}
                  >
                    <Trash2 className="h-4 w-4" />
                  </button>
                </li>
              ))}
            </ul>
          </section>
        ))}
      </div>
    )}
    </>
  );

  return (
    <div className="h-screen overflow-y-auto">
    <div className="mx-auto w-full max-w-4xl p-6 pb-16">
      <div className="mb-4 flex items-start gap-3">
        <button onClick={goHome} className="mt-1 rounded-md p-1 hover:bg-gray-100" aria-label={t("Back to patients")}>
          <ArrowLeft className="h-5 w-5" />
        </button>
        <div className="min-w-0 flex-1">
          <h1 className="flex items-center gap-2 break-words text-2xl font-semibold text-gray-900">
            {title}
            {!isNone && patient!.protected && <Lock className="h-5 w-5 text-sky-700" aria-label={t("Protected folder")} />}
          </h1>
          {!isNone && patient!.notes && <p className="mt-1 whitespace-pre-line text-sm text-gray-600">{patient!.notes}</p>}
          {profile && formatUsualSlot(profile.usualWeekday, profile.usualTime) && (
            <p className="mt-1 flex items-center gap-1 text-sm text-gray-600">
              <Clock className="h-3.5 w-3.5" aria-hidden="true" />
              {formatUsualSlot(profile.usualWeekday, profile.usualTime)}
            </p>
          )}
          {!locked && (
            <p className="mt-1 text-sm text-gray-500">
              {total === 1 ? t("1 session") : t("{count} sessions", { count: total })}
            </p>
          )}
        </div>
        {!locked && (
          <div className="flex w-52 flex-shrink-0 flex-col items-stretch gap-2 rounded-lg border border-gray-200 bg-white p-3 shadow-sm">
            <label className="flex flex-col gap-1 text-xs text-gray-600">
              <span className="flex items-center gap-1.5">
                <CalendarDays className="h-3.5 w-3.5 text-gray-500" aria-hidden="true" />
                {t("Session day")}
              </span>
              <input
                type="date"
                value={day}
                onChange={(e) => setDay(e.target.value || todayIso())}
                className="rounded-md border border-gray-300 px-2 py-1 text-sm"
              />
            </label>
            <Button
              variant="outline"
              size="sm"
              className="justify-start"
              onClick={() => {
                setImportTarget(isNone ? null : id, day || todayIso());
                openImportDialog();
              }}
            >
              <Upload className="h-4 w-4" />
              {t("Import audio")}
            </Button>
            <Button variant="outline" size="sm" className="justify-start" onClick={() => void startTextSession()}>
              <PenLine className="h-4 w-4" />
              {t("Text-only session")}
            </Button>
            <Button size="sm" className="justify-start" onClick={() => void startRecording()}>
              <Mic className="h-4 w-4" />
              {t("New recording")}
            </Button>
          </div>
        )}
      </div>

      {locked ? (
        <div className="rounded-lg border border-sky-200 bg-sky-50 p-6 text-center">
          <Lock className="mx-auto h-8 w-8 text-sky-700" aria-hidden="true" />
          <p className="mt-2 text-gray-800">{t("This folder is locked. Unlock it with its password first.")}</p>
          <Button className="mt-4" onClick={() => setUnlocking(true)}>
            <LockOpen className="h-4 w-4" />
            {t("Unlock")}
          </Button>
        </div>
      ) : (
        <>
          {!isNone && (
            <div className="mb-5 flex flex-wrap gap-2">
              <Button variant="outline" size="sm" onClick={() => setRenaming(true)}>
                <Pencil className="h-3.5 w-3.5" />{t("Rename")}
              </Button>
              <Button variant="outline" size="sm" onClick={() => setPasswordOpen(true)}>
                <KeyRound className="h-3.5 w-3.5" />{patient!.protected ? t("Change password") : t("Protect with a password")}
              </Button>
              {patient!.protected && (
                <Button
                  variant="outline"
                  size="sm"
                  onClick={() => void guard(async () => { await patientService.lock(id); goHome(); })}
                >
                  <Lock className="h-3.5 w-3.5" />{t("Lock now")}
                </Button>
              )}
              <Button
                variant="outline"
                size="sm"
                onClick={() => void guard(() => patientService.setArchived(id, !patient!.archived))}
              >
                {patient!.archived ? <ArchiveRestore className="h-3.5 w-3.5" /> : <Archive className="h-3.5 w-3.5" />}
                {patient!.archived ? t("Restore") : t("Archive")}
              </Button>
              <Button variant="outline" size="sm" onClick={() => setExporting(true)}>
                <FileDown className="h-3.5 w-3.5" />{t("Export to Word")}
              </Button>
              <Button variant="outline" size="sm" className="text-red-600" onClick={() => setDeleting(true)}>
                <Trash2 className="h-3.5 w-3.5" />{t("Delete folder")}
              </Button>
            </div>
          )}

          {isNone ? (
            sessionsList
          ) : (
            <Tabs value={tab} onValueChange={setTab}>
              <TabsList className="mb-4 h-auto flex-wrap justify-start gap-1">
                <TabsTrigger value="details">{t("Details")}</TabsTrigger>
                <TabsTrigger value="sessions">{t("Session history")}</TabsTrigger>
                <TabsTrigger value="stats">{t("Statistics")}</TabsTrigger>
                <TabsTrigger value="recap">{t("Recap")}</TabsTrigger>
                <TabsTrigger value="notes">{t("Notes")}</TabsTrigger>
                <TabsTrigger value="ai">{t("AI settings")}</TabsTrigger>
              </TabsList>
              {!profile ? (
                <p className="p-4 text-sm text-gray-500">{t("Loading...")}</p>
              ) : (
                <>
                  <TabsContent value="details">
                    <DetailsTab key={`${id}-${profile.notes}-${profile.email}-${profile.phone}-${profile.usualSchedule}`} patientId={id} profile={profile} onSaved={() => { void loadProfile(); void refetchPatients(); }} />
                  </TabsContent>
                  <TabsContent value="sessions">{sessionsList}</TabsContent>
                  <TabsContent value="stats">
                    <StatsTab patientId={id} version={`${total}-${profile.defaultPriceCents}-${days.map((d) => d.sessions.map((x) => `${x.priceCents}${x.paid ? 'p' : ''}`).join(',')).join('|')}`} />
                  </TabsContent>
                  <TabsContent value="recap">
                    <RecapTab patientId={id} profile={profile} sessionCount={total} onDone={() => void loadProfile()} />
                  </TabsContent>
                  <TabsContent value="notes">
                    <NotesTab key={id} patientId={id} profile={profile} />
                    <HighlightsCard key={`h-${id}`} patientId={id} profile={profile} />
                  </TabsContent>
                  <TabsContent value="ai">
                    <AiSettingsTab key={`${id}-${profile.aiPrompt}-${profile.aiAutoSummary}-${profile.aiSummaryModel}-${profile.transcriptionQuality}-${profile.aiTemplate}-${profile.aiApproach}`} patientId={id} profile={profile} onSaved={() => void loadProfile()} />
                  </TabsContent>
                </>
              )}
            </Tabs>
          )}
        </>
      )}

      {!isNone && (
        <>
          <PatientNameDialog open={renaming} patient={patient} onClose={() => setRenaming(false)} onDone={() => { void refetchPatients(); }} />
          <PatientPasswordDialog
            open={passwordOpen}
            patient={patient}
            onClose={() => setPasswordOpen(false)}
            onDone={() => { toast.success(t("Folder password updated")); void refetchPatients(); }}
          />
          <PatientUnlockDialog
            open={unlocking}
            patient={patient}
            onClose={() => setUnlocking(false)}
            onUnlocked={() => { void refetchPatients(); }}
          />
          <PatientDeleteDialog
            open={deleting}
            patient={patient}
            onClose={() => setDeleting(false)}
            onDone={() => {
              toast.success(t("Folder deleted. Its sessions are now under \"No patient\"."));
              void refetchPatients();
              goHome();
            }}
          />
        </>
      )}
      {!isNone && <ExportWordDialog open={exporting} patientId={id} onClose={() => setExporting(false)} />}
      <ConfirmationModal
        isOpen={!!deletingSession}
        text={t("Delete this session? Its transcript, summary and recording will be removed. This cannot be undone.")}
        onConfirm={() => void deleteSession()}
        onCancel={() => setDeletingSession(null)}
      />
      <MoveSessionDialog
        open={!!moving}
        meetingId={moving?.id ?? null}
        currentPatientId={isNone ? null : id}
        currentDate={moving?.date ?? null}
        patients={allPatients}
        onClose={() => setMoving(null)}
        onDone={() => { toast.success(t("Session moved")); void refetchPatients(); }}
      />
    </div>
    </div>
  );
}

export default function PatientPage() {
  return (
    <Suspense fallback={<div className="p-8 text-gray-500">{t("Loading...")}</div>}>
      <PatientDetail />
    </Suspense>
  );
}
