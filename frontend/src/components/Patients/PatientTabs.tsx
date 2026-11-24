'use client';

import React, { useCallback, useEffect, useRef, useState } from 'react';
import ReactMarkdown from 'react-markdown';
import remarkGfm from 'remark-gfm';
import { Copy, FileDown, Sparkles } from 'lucide-react';
import { exportToWord } from '@/lib/exportWord';
import { toast } from 'sonner';
import { invoke } from '@tauri-apps/api/core';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { useConfig } from '@/contexts/ConfigContext';
import { DateRangePicker } from './DateRangePicker';
import { presetRange } from '@/lib/dateRange';
import { applyTranscriptionQuality, isQualityActive } from '@/lib/applyTranscriptionQuality';
import { TRANSCRIPTION_CHOICES, describeChoice, type TranscriptionChoice } from '@/lib/transcriptionChoice';
import {
  TIME_OPTIONS,
  centsToInput,
  parsePriceToCents,
  patientErrorMessage,
  patientService,
  weekdayName,
  type DateRange,
  type PatientProfile,
  type PatientStats,
} from '@/services/patientService';
import { PatientStatsView } from './PatientStatsView';
import { approachById, approachInstructions, clinicalApproaches, getDefaultApproach, NO_APPROACH } from '@/lib/clinicalApproaches';
import { t } from '@/i18n';

const labelClass = 'mb-1 block text-xs font-medium uppercase tracking-wide text-gray-500';
const cardClass = 'rounded-lg border border-gray-200 bg-white p-5 shadow-sm';

/** Dettagli: giorno e ora abituali, contatti, nota breve. */
export function DetailsTab({ patientId, profile, onSaved }: { patientId: string; profile: PatientProfile; onSaved: () => void }) {
  const [weekday, setWeekday] = useState<number | null>(profile.usualWeekday);
  const [time, setTime] = useState<string | null>(profile.usualTime);
  const [price, setPrice] = useState(centsToInput(profile.defaultPriceCents));
  const [phone, setPhone] = useState(profile.phone ?? '');
  const [email, setEmail] = useState(profile.email ?? '');
  const [notes, setNotes] = useState(profile.notes ?? '');
  const [busy, setBusy] = useState(false);

  const save = async () => {
    const cents = parsePriceToCents(price);
    if (cents === undefined) {
      toast.error(t("The price is not valid. Use a number like 60 or 60,50."));
      return;
    }
    setBusy(true);
    try {
      await patientService.updateDetails(patientId, { email, phone, usualWeekday: weekday, usualTime: time, defaultPriceCents: cents, notes });
      toast.success(t("Details saved"));
      onSaved();
    } catch (e) {
      toast.error(patientErrorMessage(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className={cardClass}>
      <div className="mb-4 flex items-start justify-between gap-3">
        <div>
          <h2 className="text-lg font-semibold text-gray-900">{t("Details")}</h2>
          <p className="text-sm text-gray-500">{t("Usual day and time of the sessions, price, contacts and a short note.")}</p>
        </div>
        <Button onClick={() => void save()} disabled={busy}>{t("Save")}</Button>
      </div>
      <div className="grid gap-4 sm:grid-cols-2">
        <div>
          <label className={labelClass} htmlFor="p-weekday">{t("Usual day")}</label>
          <select
            id="p-weekday"
            value={weekday ?? ''}
            onChange={(e) => setWeekday(e.target.value ? Number(e.target.value) : null)}
            className="h-9 w-full rounded-md border border-gray-300 px-2 text-sm"
          >
            <option value="">{t("Not set")}</option>
            {[1, 2, 3, 4, 5, 6, 7].map((d) => (
              <option key={d} value={d}>{weekdayName(d)}</option>
            ))}
          </select>
        </div>
        <div>
          <label className={labelClass} htmlFor="p-time">{t("Usual time")}</label>
          <select
            id="p-time"
            value={time ?? ''}
            onChange={(e) => setTime(e.target.value || null)}
            className="h-9 w-full rounded-md border border-gray-300 px-2 text-sm"
          >
            <option value="">{t("Not set")}</option>
            {(time && !TIME_OPTIONS.includes(time) ? [time, ...TIME_OPTIONS] : TIME_OPTIONS).map((h) => (
              <option key={h} value={h}>{h}</option>
            ))}
          </select>
        </div>
        {profile.usualSchedule && (
          <p className="text-xs text-gray-500 sm:col-span-2">
            {t("You had written: \"{text}\". Check day and time above and save.", { text: profile.usualSchedule })}
          </p>
        )}
        <div className="sm:col-span-2">
          <label className={labelClass} htmlFor="p-price">{t("Default price per session (€)")}</label>
          <Input id="p-price" inputMode="decimal" value={price} onChange={(e) => setPrice(e.target.value)} placeholder={t("e.g. 60")} maxLength={12} className="max-w-[160px]" />
          <p className="mt-1 text-xs text-gray-500">{t("It applies to every session without its own price. You can change the price of a single session in the history.")}</p>
        </div>
        <div>
          <label className={labelClass} htmlFor="p-phone">{t("Phone")}</label>
          <Input id="p-phone" value={phone} onChange={(e) => setPhone(e.target.value)} maxLength={200} autoComplete="off" />
        </div>
        <div>
          <label className={labelClass} htmlFor="p-email">{t("Email")}</label>
          <Input id="p-email" type="email" value={email} onChange={(e) => setEmail(e.target.value)} maxLength={200} autoComplete="off" />
        </div>
        <div className="sm:col-span-2">
          <label className={labelClass} htmlFor="p-notes">{t("Short note")}</label>
          <textarea
            id="p-notes"
            value={notes}
            onChange={(e) => setNotes(e.target.value)}
            rows={3}
            maxLength={2000}
            className="w-full rounded-md border border-gray-300 px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
          />
        </div>
      </div>
    </div>
  );
}

/** Appunti delle versioni precedenti: blocchi dell'editor in JSON. Si convertono in testo semplice. */
function notesToText(raw: string | null): string {
  if (!raw) return '';
  const trimmed = raw.trim();
  if (!trimmed.startsWith('[')) return raw;
  try {
    const blocks = JSON.parse(trimmed);
    if (!Array.isArray(blocks)) return raw;
    const textOf = (b: { content?: unknown; children?: unknown }): string[] => {
      const own = Array.isArray(b.content)
        ? (b.content as Array<{ text?: string }>).map((c) => c?.text ?? '').join('')
        : '';
      const kids = Array.isArray(b.children) ? (b.children as Array<{ content?: unknown; children?: unknown }>).flatMap(textOf) : [];
      return [own, ...kids];
    };
    return blocks.flatMap(textOf).join('\n').replace(/\n{3,}/g, '\n\n').trim();
  } catch {
    return raw;
  }
}

/** Appunti liberi sul paziente: testo semplice, si salva da solo. */
export function NotesTab({ patientId, profile }: { patientId: string; profile: PatientProfile }) {
  const [text, setText] = useState(() => notesToText(profile.clinicalNotes));
  const [state, setState] = useState<'saved' | 'saving' | 'error'>('saved');
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const pending = useRef<string | null>(null);

  const flush = useCallback(async () => {
    const value = pending.current;
    if (value === null) return;
    pending.current = null;
    setState('saving');
    try {
      await patientService.setClinicalNotes(patientId, value.trim() === '' ? null : value);
      setState('saved');
    } catch (e) {
      setState('error');
      toast.error(patientErrorMessage(e));
    }
  }, [patientId]);

  const onChange = (value: string) => {
    setText(value);
    pending.current = value;
    setState('saving');
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(() => void flush(), 1000);
  };

  // all'uscita dalla scheda si salva subito quello che è rimasto in sospeso
  useEffect(() => () => {
    if (timer.current) clearTimeout(timer.current);
    void flush();
  }, [flush]);

  return (
    <div className={cardClass}>
      <div className="mb-3 flex items-start justify-between gap-3">
        <div>
          <h2 className="text-lg font-semibold text-gray-900">{t("Notes")}</h2>
          <p className="text-sm text-gray-500">{t("Free notes on this patient. They are saved automatically.")}</p>
        </div>
        <span className="text-xs text-gray-500" aria-live="polite">
          {state === 'saving' ? t("Saving...") : state === 'error' ? t("Not saved") : t("Saved")}
        </span>
      </div>
      <textarea
        value={text}
        onChange={(e) => onChange(e.target.value)}
        rows={16}
        maxLength={100000}
        aria-label={t("Notes")}
        placeholder={t("Write your notes here...")}
        className="min-h-[320px] w-full resize-y rounded-md border border-gray-300 px-3 py-2 text-sm leading-relaxed focus:outline-none focus:ring-2 focus:ring-blue-500"
      />
    </div>
  );
}

const RECAP_COUNTS = [1, 2, 3, 5, 10, 20];
/** Massimo di sedute in un riepilogo. */
const RECAP_MAX = 100;

/** Riepilogo AI delle ultime N sedute. */
export function RecapTab({ patientId, profile, sessionCount, onDone }: { patientId: string; profile: PatientProfile; sessionCount: number; onDone: () => void }) {
  const { modelConfig, isModelConfigLoading } = useConfig();
  const [count, setCount] = useState(3);
  const [busy, setBusy] = useState(false);
  const maxCount = Math.min(sessionCount, RECAP_MAX);
  const choices = Array.from(new Set(RECAP_COUNTS.filter((n) => n < maxCount).concat(maxCount > 0 ? [maxCount] : []))).sort((a, b) => a - b);
  const [custom, setCustom] = useState(false);
  const effective = Math.max(1, Math.min(count, maxCount || 1));

  const generate = async () => {
    setBusy(true);
    try {
      const approachPrompt = await approachInstructions(profile.aiApproach);
      await patientService.aiRecap(patientId, effective, modelConfig.provider, modelConfig.model, approachPrompt || null);
      toast.success(t("Recap ready"));
      onDone();
    } catch (e) {
      toast.error(patientErrorMessage(e));
    } finally {
      setBusy(false);
    }
  };

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(profile.aiRecap ?? '');
      toast.success(t("Copied"));
    } catch {
      toast.error(t("Operation failed. Please try again."));
    }
  };

  return (
    <div className={cardClass}>
      <h2 className="text-lg font-semibold text-gray-900">{t("Recap")}</h2>
      <p className="mb-4 text-sm text-gray-500">
        {t("The AI summarizes the last sessions you choose, to help you prepare the next one. It is a draft: read it before relying on it.")}
      </p>
      {sessionCount === 0 ? (
        <p className="text-sm text-gray-600">{t("This patient has no sessions yet.")}</p>
      ) : (
        <div className="mb-4 flex flex-wrap items-center gap-3">
          <label className="flex items-center gap-2 text-sm text-gray-700">
            {t("Last")}
            {custom ? (
              <input
                type="number"
                min={1}
                max={maxCount}
                value={count}
                onChange={(e) => setCount(Math.max(1, Math.min(maxCount, Math.floor(Number(e.target.value)) || 1)))}
                className="w-20 rounded-md border border-gray-300 px-2 py-1 text-sm"
                aria-label={t("Number of sessions")}
              />
            ) : (
              <select
                value={effective}
                onChange={(e) => {
                  if (e.target.value === 'custom') {
                    setCustom(true);
                  } else {
                    setCount(Number(e.target.value));
                  }
                }}
                className="rounded-md border border-gray-300 px-2 py-1 text-sm"
                aria-label={t("Number of sessions")}
              >
                {choices.map((n) => (
                  <option key={n} value={n}>{n === maxCount && n > 1 ? t("All ({count})", { count: n }) : n}</option>
                ))}
                <option value="custom">{t("Custom...")}</option>
              </select>
            )}
            {effective === 1 ? t("session") : t("sessions")}
          </label>
          <Button onClick={() => void generate()} disabled={busy || isModelConfigLoading}>
            <Sparkles className="h-4 w-4" />
            {busy ? t("Generating...") : profile.aiRecap ? t("Generate again") : t("Generate recap")}
          </Button>
          {effective > 20 && (
            <span className="basis-full text-xs text-amber-700">
              {t("With many sessions each one is shortened to fit the model: the recap will be less detailed.")}
            </span>
          )}
          {busy && <span className="text-xs text-gray-500">{t("It can take a few minutes with a local model.")}</span>}
        </div>
      )}
      {profile.aiRecap && (
        <div className="rounded-md border border-gray-200 bg-gray-50 p-4">
          <div className="mb-2 flex items-center justify-between gap-2 text-xs text-gray-500">
            <span>
              {t("Based on the last {count} sessions, generated on {date}", {
                count: profile.aiRecapCount ?? 0,
                date: profile.aiRecapAt ? new Date(profile.aiRecapAt).toLocaleString() : '',
              })}
            </span>
            <span className="flex items-center gap-1">
              <button type="button" onClick={() => void copy()} className="inline-flex items-center gap-1 rounded-md px-2 py-1 hover:bg-gray-200">
                <Copy className="h-3.5 w-3.5" />{t("Copy")}
              </button>
              <button
                type="button"
                onClick={() => void exportToWord(t("Recap"), [{ markdown: profile.aiRecap ?? '' }], `${t("Recap")} ${profile.name}`)}
                className="inline-flex items-center gap-1 rounded-md px-2 py-1 hover:bg-gray-200"
              >
                <FileDown className="h-3.5 w-3.5" />{t("Word")}
              </button>
            </span>
          </div>
          <div className="prose prose-sm max-w-none text-gray-900">
            <ReactMarkdown remarkPlugins={[remarkGfm]}>{profile.aiRecap}</ReactMarkdown>
          </div>
        </div>
      )}
    </div>
  );
}

const PROMPT_SNIPPETS = [
  () => t("Use a concise, neutral tone."),
  () => t("Highlight recurring themes across sessions."),
  () => t("List the topics to bring up in the next session."),
  () => t("Note changes in mood, sleep and anxiety."),
];

interface SummaryModelChoice {
  value: string;
  provider: string;
  model: string;
  label: string;
}

/** Velocità e qualità attese, ricavate dalla taglia del modello (es. "qwen3.5:4b" → 4 miliardi di parametri). */
function modelHint(name: string): string {
  const m = name.match(/(\d+(?:\.\d+)?)\s*b\b/i);
  if (!m) return '';
  const size = parseFloat(m[1]);
  if (size <= 2.5) return t("fast, good");
  if (size <= 5) return t("balanced, very good");
  if (size <= 10) return t("slow, excellent");
  return t("very slow, top quality");
}

const withHint = (name: string, rest: string) => {
  const hint = modelHint(name);
  return hint ? `${hint} · ${rest}` : rest;
};

/** Impostazioni AI del paziente: istruzioni, riassunto automatico, modello di riassunto e precisione di trascrizione. */
export function AiSettingsTab({ patientId, profile, onSaved }: { patientId: string; profile: PatientProfile; onSaved: () => void }) {
  const { models, modelConfig, transcriptModelConfig, setTranscriptModelConfig } = useConfig();
  const [prompt, setPrompt] = useState(profile.aiPrompt ?? '');
  const [autoSummary, setAutoSummary] = useState(profile.aiAutoSummary ?? true);
  const [summaryModel, setSummaryModel] = useState(
    profile.aiSummaryProvider && profile.aiSummaryModel ? `${profile.aiSummaryProvider}::${profile.aiSummaryModel}` : '',
  );
  const [quality, setQuality] = useState<TranscriptionChoice | ''>(profile.transcriptionQuality ?? '');
  const [template, setTemplate] = useState(profile.aiTemplate ?? '');
  const [approach, setApproach] = useState(profile.aiApproach ?? '');
  const [generalApproach, setGeneralApproach] = useState<string | null>(null);
  useEffect(() => {
    void getDefaultApproach().then(setGeneralApproach);
  }, []);
  const [templates, setTemplates] = useState<Array<{ id: string; name: string; description: string }>>([]);
  useEffect(() => {
    invoke<Array<{ id: string; name: string; description: string }>>('api_list_templates').then(setTemplates).catch(() => undefined);
  }, []);
  const [builtin, setBuiltin] = useState<Array<{ name: string; status?: { type?: string } }>>([]);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    invoke<Array<{ name: string; status?: { type?: string } }>>('builtin_ai_list_models')
      .then(setBuiltin)
      .catch(() => undefined);
  }, []);

  const choices: SummaryModelChoice[] = [
    ...builtin
      .filter((m) => m.status?.type === 'available')
      .map((m) => ({ value: `builtin-ai::${m.name}`, provider: 'builtin-ai', model: m.name, label: withHint(m.name, `${m.name} (${t("built in")})`) })),
    ...(models ?? []).map((m: { name: string }) => ({ value: `ollama::${m.name}`, provider: 'ollama', model: m.name, label: withHint(m.name, `${m.name} (Ollama)`) })),
  ];
  // il modello scelto prima resta visibile anche se ora non è tra quelli disponibili
  if (summaryModel && !choices.some((c) => c.value === summaryModel)) {
    const [provider, model] = summaryModel.split('::');
    choices.unshift({ value: summaryModel, provider, model, label: model });
  }

  const addSnippet = (text: string) => {
    setPrompt((p) => (p.includes(text) ? p : p.trim() ? `${p.trim()}\n${text}` : text));
  };

  const save = async () => {
    setBusy(true);
    try {
      const chosen = choices.find((c) => c.value === summaryModel);
      await patientService.setAiOptions(patientId, {
        prompt,
        autoSummary: autoSummary ? null : false,
        summaryProvider: chosen?.provider ?? null,
        summaryModel: chosen?.model ?? null,
        transcriptionQuality: quality || null,
        template: template || null,
        approach: approach || null,
      });
      toast.success(t("AI settings saved"));
      onSaved();
      // il modello di trascrizione si attiva da solo, scaricandolo se serve (e te lo dice)
      if (quality && !isQualityActive(quality, transcriptModelConfig)) {
        void applyTranscriptionQuality(quality, (cfg) => setTranscriptModelConfig({ ...transcriptModelConfig, ...cfg }));
      }
    } catch (e) {
      toast.error(patientErrorMessage(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className={cardClass}>
      <div className="mb-4 flex items-start justify-between gap-3">
        <div>
          <h2 className="text-lg font-semibold text-gray-900">{t("AI settings")}</h2>
          <p className="text-sm text-gray-500">{t("Choices for this patient only. Everything else follows the general Settings.")}</p>
        </div>
        <Button onClick={() => void save()} disabled={busy}>{t("Save")}</Button>
      </div>

      <div className="space-y-6">
        <section>
          <h3 className="mb-2 text-sm font-semibold text-gray-900">{t("Summary")}</h3>
          <label className="mb-3 flex items-start gap-2 text-sm text-gray-800">
            <input type="checkbox" checked={autoSummary} onChange={(e) => setAutoSummary(e.target.checked)} className="mt-0.5" />
            <span>
              {t("Generate the summary automatically at the end of each session")}
              <span className="block text-xs text-gray-500">{t("Turn it off to generate the summary only when you ask for it.")}</span>
            </span>
          </label>
          <label className={labelClass} htmlFor="p-ai-approach">{t("Clinical approach")}</label>
          <select
            id="p-ai-approach"
            value={approach}
            onChange={(e) => setApproach(e.target.value)}
            className="mb-1 h-9 w-full max-w-md rounded-md border border-gray-300 px-2 text-sm"
          >
            <option value="">
              {t("Default from Settings ({model})", {
                model: generalApproach && generalApproach !== NO_APPROACH ? (approachById(generalApproach)?.name ?? t("None")) : t("None"),
              })}
            </option>
            <option value={NO_APPROACH}>{t("None in particular")}</option>
            {clinicalApproaches().map((a) => (
              <option key={a.id} value={a.id}>{a.name}</option>
            ))}
          </select>
          <p className="mb-3 text-xs text-gray-500">
            {approachById(approach || generalApproach)?.description ?? ''}{' '}
            {t("It shapes summaries and recaps for this patient. You can edit the texts in Settings, and add your own instructions below.")}
          </p>
          <label className={labelClass} htmlFor="p-ai-template">{t("Summary template")}</label>
          <select
            id="p-ai-template"
            value={template}
            onChange={(e) => setTemplate(e.target.value)}
            className="mb-1 h-9 w-full max-w-md rounded-md border border-gray-300 px-2 text-sm"
          >
            <option value="">{t("Default (session note)")}</option>
            {templates.map((tpl) => (
              <option key={tpl.id} value={tpl.id}>{tpl.name}</option>
            ))}
          </select>
          <p className="mb-3 text-xs text-gray-500">{t("The structure of the summary for this patient's sessions. You can still change it in each session.")}</p>
          <label className={labelClass} htmlFor="p-ai-model">{t("Summary model")}</label>
          <select
            id="p-ai-model"
            value={summaryModel}
            onChange={(e) => setSummaryModel(e.target.value)}
            className="h-9 w-full max-w-md rounded-md border border-gray-300 px-2 text-sm"
          >
            <option value="">{withHint(modelConfig.model, t("Default from Settings ({model})", { model: modelConfig.model }))}</option>
            {choices.map((c) => (
              <option key={c.value} value={c.value}>{c.label}</option>
            ))}
          </select>
        </section>

        <section>
          <label className={labelClass} htmlFor="p-ai-prompt">{t("Instructions for the AI")}</label>
          <div className="mb-2 flex flex-wrap gap-1.5">
            {PROMPT_SNIPPETS.map((snippet) => {
              const text = snippet();
              return (
                <button
                  key={text}
                  type="button"
                  onClick={() => addSnippet(text)}
                  className="rounded-full border border-gray-200 px-2.5 py-1 text-xs text-gray-700 hover:bg-gray-100"
                >
                  + {text}
                </button>
              );
            })}
          </div>
          <textarea
            id="p-ai-prompt"
            value={prompt}
            onChange={(e) => setPrompt(e.target.value)}
            rows={6}
            maxLength={4000}
            placeholder={t("e.g. Pay attention to the work-related anxiety and to changes in sleep. Use a concise, neutral tone.")}
            className="w-full rounded-md border border-gray-300 px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-blue-500"
          />
          <p className="mt-1 text-xs text-gray-500">
            {t("They are added to the recap and to the summary of every session of this patient. The app does not add the patient's name to the text it sends to the model.")}
          </p>
        </section>

        <section>
          <h3 className="mb-1 text-sm font-semibold text-gray-900">{t("Transcription: accuracy or speed")}</h3>
          <p className="mb-2 text-xs text-gray-500">
            {t("The right model is downloaded and activated automatically if needed, and I will tell you.")}
          </p>
          <div className="space-y-2">
            {([['', null], ['max', 'max'], ['medium', 'medium'], ['realtime', 'realtime']] as const).map(([value, id]) => {
              const info = id ? describeChoice(id) : null;
              return (
                <label key={value} className={`flex cursor-pointer items-start gap-2 rounded-md border p-3 text-sm ${quality === value ? 'border-blue-400 bg-blue-50' : 'border-gray-200'}`}>
                  <input type="radio" name="p-quality" checked={quality === value} onChange={() => setQuality(value)} className="mt-0.5" />
                  <span>
                    <span className="font-medium text-gray-900">{info ? info.title : t("As in the general Settings")}</span>
                    {info?.badge && <span className="ml-2 rounded bg-blue-100 px-1.5 py-0.5 text-xs text-blue-800">{info.badge}</span>}
                    {id && <span className="ml-2 text-xs text-gray-500">{TRANSCRIPTION_CHOICES[id].sizeLabel}</span>}
                    {info?.lines.map((l) => (
                      <span key={l} className="block text-xs text-gray-600">{l}</span>
                    ))}
                  </span>
                </label>
              );
            })}
          </div>
        </section>
      </div>
    </div>
  );
}

/** Statistiche del paziente nell'intervallo scelto (predefinito: ultimi 3 mesi). */
export function StatsTab({ patientId, version }: { patientId: string; version: string }) {
  const [range, setRange] = useState<DateRange>(() => presetRange('last3m'));
  const [stats, setStats] = useState<PatientStats | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setFailed(false);
    patientService
      .stats(patientId, range)
      .then((s) => !cancelled && setStats(s))
      .catch((e) => {
        if (cancelled) return;
        setFailed(true);
        toast.error(patientErrorMessage(e));
      });
    return () => {
      cancelled = true;
    };
  }, [patientId, version, range]);

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center gap-3">
        <DateRangePicker value={range} onChange={setRange} />
        <Button
          variant="outline"
          size="sm"
          title={t("A Word document with the sessions of this period, amounts and what is paid")}
          onClick={() =>
            void patientService
              .exportStatement(patientId, range)
              .then((path) => path && toast.success(t("Document saved"), { description: path }))
              .catch((e) => toast.error(patientErrorMessage(e)))
          }
        >
          <FileDown className="h-3.5 w-3.5" />{t("Statement for the period (Word)")}
        </Button>
      </div>
      {failed ? (
        <p className="p-4 text-sm text-gray-500">{t("Statistics are not available.")}</p>
      ) : !stats ? (
        <p className="p-4 text-sm text-gray-500">{t("Loading...")}</p>
      ) : (
        <PatientStatsView stats={stats} />
      )}
    </div>
  );
}
