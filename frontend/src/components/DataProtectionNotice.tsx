'use client';

import React, { useEffect, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { ShieldCheck, X } from 'lucide-react';
import { toast } from 'sonner';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import {
  appLockService,
  lockErrorMessage,
  MIN_PASSWORD_LENGTH,
  type DataProtectionProgress,
  type DataProtectionStatus,
} from '@/services/appLockService';
import { t } from '@/i18n';

/**
 * Avvisi sulla cifratura dei dati: avanzamento della protezione dei file già presenti,
 * conversione del database ancora da completare e richiesta (una tantum) della risposta segreta
 * per chi aveva già una password prima della cifratura.
 */
export function DataProtectionNotice({ suppress = false }: { suppress?: boolean }) {
  const [status, setStatus] = useState<DataProtectionStatus | null>(null);
  const [progress, setProgress] = useState<DataProtectionProgress | null>(null);
  const [answer, setAnswer] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [askLater, setAskLater] = useState(false);
  const [lockConfigured, setLockConfigured] = useState(true);
  const [pw, setPw] = useState('');
  const [pw2, setPw2] = useState('');
  const [question, setQuestion] = useState('');
  const [setupAnswer, setSetupAnswer] = useState('');
  const [skipSetup, setSkipSetup] = useState(false);
  // Gli avvisi si possono chiudere: tornano al prossimo avvio dell'app (lo stato non viene salvato)
  const [hideNotEncrypted, setHideNotEncrypted] = useState(false);
  const [hidePlainDb, setHidePlainDb] = useState(false);

  useEffect(() => {
    let cancelled = false;
    appLockService.protectionStatus().then((s) => !cancelled && setStatus(s)).catch(() => undefined);
    appLockService.status().then((s) => !cancelled && setLockConfigured(s.configured)).catch(() => undefined);
    let unlisten: (() => void) | undefined;
    listen<DataProtectionProgress>('data-protection-progress', ({ payload }) => {
      if (cancelled) return;
      setProgress(payload.done >= payload.total ? null : payload);
      if (payload.done >= payload.total) toast.success(t("Your recordings are now protected."));
    })
      .then((fn) => (cancelled ? fn() : (unlisten = fn)))
      .catch(console.error);
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  const confirmAnswer = async () => {
    setBusy(true);
    setError(null);
    try {
      if (await appLockService.setAnswer(answer)) {
        setStatus((s) => (s ? { ...s, needsAnswer: false } : s));
        toast.success(t("Done. You can now reset the password with the secret question."));
      } else {
        setError(t("Wrong answer."));
      }
    } catch (e) {
      setError(lockErrorMessage(e));
    } finally {
      setBusy(false);
      setAnswer('');
    }
  };

  const setupProtection = async () => {
    if (pw.length < MIN_PASSWORD_LENGTH) {
      setError(t("The password must have at least {MIN_PASSWORD_LENGTH} characters.", { MIN_PASSWORD_LENGTH }));
      return;
    }
    if (pw !== pw2) {
      setError(t("The two passwords do not match."));
      return;
    }
    if (question.trim().length < 5) {
      setError(t("Write a secret question (at least 5 characters)."));
      return;
    }
    if (setupAnswer.trim().length < 3) {
      setError(t("Write the answer to the secret question."));
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await appLockService.setup(pw, question, setupAnswer);
      setLockConfigured(true);
      setStatus(await appLockService.protectionStatus());
      toast.success(t("Your data is now encrypted."));
    } catch (e) {
      setError(lockErrorMessage(e));
    } finally {
      setBusy(false);
      setPw('');
      setPw2('');
      setSetupAnswer('');
    }
  };

  if (suppress) return null;

  return (
    <>
      {!lockConfigured && !skipSetup && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/30 px-6">
          <form
            className="w-full max-w-md space-y-3 rounded-lg border border-gray-200 bg-white p-6 shadow-lg"
            onSubmit={(e) => {
              e.preventDefault();
              void setupProtection();
            }}
          >
            <h2 className="flex items-center gap-2 text-lg font-semibold text-gray-900">
              <ShieldCheck className="h-5 w-5 text-green-700" aria-hidden="true" />
              {t("Protect your data with a password")}
            </h2>
            <p className="text-sm text-gray-600">
              {t("Your sessions and recordings are not encrypted yet. Choose a master password: it will encrypt the database and the recordings. If you forget both the password and the secret answer, your data cannot be recovered.")}
            </p>
            <Input type="password" autoComplete="new-password" value={pw} onChange={(e) => setPw(e.target.value)} placeholder={t("Master password")} aria-label={t("Master password")} />
            <Input type="password" autoComplete="new-password" value={pw2} onChange={(e) => setPw2(e.target.value)} placeholder={t("Repeat the password")} aria-label={t("Repeat the password")} />
            <Input value={question} onChange={(e) => setQuestion(e.target.value)} placeholder={t("Secret question")} aria-label={t("Secret question")} />
            <Input type="password" autoComplete="off" value={setupAnswer} onChange={(e) => setSetupAnswer(e.target.value)} placeholder={t("Answer to the secret question")} aria-label={t("Answer to the secret question")} />
            {error && <p role="alert" className="text-sm text-red-600">{error}</p>}
            <div className="flex justify-end gap-2">
              <Button type="button" variant="outline" onClick={() => setSkipSetup(true)}>{t("Later")}</Button>
              <Button type="submit" disabled={busy}>{busy ? t("Protecting...") : t("Encrypt my data")}</Button>
            </div>
          </form>
        </div>
      )}
      {progress && (
        <div className="fixed bottom-4 right-4 z-40 flex items-center gap-2 rounded-lg border border-gray-200 bg-white px-4 py-2 text-sm shadow-md" role="status">
          <ShieldCheck className="h-4 w-4 text-green-700" aria-hidden="true" />
          {t("Protecting your recordings: {done} of {total}", { done: progress.done, total: progress.total })}
        </div>
      )}
      {status?.enabled && status.databasePlain && !hidePlainDb && (
        // la protezione è attiva ma la conversione del database non è riuscita: si riprova al prossimo sblocco
        <div className="fixed left-1/2 top-3 z-[100] flex w-[min(40rem,calc(100vw-2rem))] -translate-x-1/2 items-center gap-3 rounded-lg border border-amber-300 bg-amber-50 px-4 py-3 text-sm text-amber-900 shadow-lg" role="alert">
          <span className="flex-1">{t("The database is not encrypted yet. Close and reopen the app to finish the protection of your data.")}</span>
          <button type="button" onClick={() => setHidePlainDb(true)} aria-label={t("Close")} className="rounded p-1 hover:bg-amber-100">
            <X className="h-4 w-4" />
          </button>
        </div>
      )}
      {status && !status.enabled && !lockConfigured && skipSetup && !hideNotEncrypted && (
        <div className="fixed left-1/2 top-3 z-[100] flex w-[min(40rem,calc(100vw-2rem))] -translate-x-1/2 items-center gap-3 rounded-lg border border-amber-300 bg-amber-50 px-4 py-3 text-sm text-amber-900 shadow-lg" role="status">
          <ShieldCheck className="h-4 w-4 shrink-0" aria-hidden="true" />
          <span className="flex-1">{t("Your data is not encrypted.")}</span>
          <Button size="sm" onClick={() => setSkipSetup(false)}>{t("Encrypt now")}</Button>
          <button type="button" onClick={() => setHideNotEncrypted(true)} aria-label={t("Close")} className="rounded p-1 hover:bg-amber-100">
            <X className="h-4 w-4" />
          </button>
        </div>
      )}
      {status?.needsAnswer && !askLater && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/30 px-6">
          <form
            className="w-full max-w-md space-y-3 rounded-lg border border-gray-200 bg-white p-6 shadow-lg"
            onSubmit={(e) => {
              e.preventDefault();
              void confirmAnswer();
            }}
          >
            <h2 className="flex items-center gap-2 text-lg font-semibold text-gray-900">
              <ShieldCheck className="h-5 w-5 text-green-700" aria-hidden="true" />
              {t("Your data is now encrypted")}
            </h2>
            <p className="text-sm text-gray-600">
              {t("Database and recordings are now protected with your master password. To be able to reset the password with the secret question, write the answer again once. Without it, if you forget the password your data cannot be recovered.")}
            </p>
            <Input
              type="password"
              autoComplete="off"
              autoFocus
              value={answer}
              onChange={(e) => setAnswer(e.target.value)}
              placeholder={t("Answer to the secret question")}
              aria-label={t("Answer to the secret question")}
            />
            {error && <p role="alert" className="text-sm text-red-600">{error}</p>}
            <div className="flex justify-end gap-2">
              <Button type="button" variant="outline" onClick={() => setAskLater(true)}>{t("Later")}</Button>
              <Button type="submit" disabled={busy || !answer.trim()}>{t("Confirm")}</Button>
            </div>
          </form>
        </div>
      )}
    </>
  );
}
