'use client';

import React, { useEffect, useState } from 'react';
import { toast } from 'sonner';
import { Button } from '@/components/ui/button';
import {
  NO_APPROACH,
  clinicalApproaches,
  getCustomPrompts,
  getDefaultApproach,
  setCustomPrompt,
  setDefaultApproach,
  type ClinicalApproach,
} from '@/lib/clinicalApproaches';
import { t } from '@/i18n';

function ApproachEditor({ approach, custom, onChanged }: { approach: ClinicalApproach; custom?: string; onChanged: () => void }) {
  const [text, setText] = useState(custom ?? approach.prompt);
  useEffect(() => setText(custom ?? approach.prompt), [custom, approach.prompt]);
  const modified = text.trim() !== (custom ?? approach.prompt).trim();

  return (
    <details className="rounded-md border border-gray-200 bg-white">
      <summary className="cursor-pointer select-none px-3 py-2 text-sm">
        <span className="font-medium text-gray-900">{approach.name}</span>
        {custom && <span className="ml-2 rounded bg-blue-50 px-1.5 py-0.5 text-xs text-blue-700">{t("Customised")}</span>}
        <span className="block text-xs text-gray-500">{approach.description}</span>
      </summary>
      <div className="space-y-2 border-t border-gray-100 p-3">
        <textarea
          value={text}
          onChange={(e) => setText(e.target.value)}
          rows={9}
          maxLength={5000}
          aria-label={approach.name}
          className="w-full rounded-md border border-gray-300 p-2 text-xs leading-relaxed"
        />
        <div className="flex gap-2">
          <Button
            size="sm"
            disabled={!modified}
            onClick={() =>
              void setCustomPrompt(approach.id, text.trim() === approach.prompt.trim() ? null : text).then(() => {
                toast.success(t("Saved"));
                onChanged();
              })
            }
          >
            {t("Save")}
          </Button>
          {custom && (
            <Button
              size="sm"
              variant="outline"
              onClick={() => void setCustomPrompt(approach.id, null).then(() => { toast.success(t("Restored")); onChanged(); })}
            >
              {t("Restore original")}
            </Button>
          )}
        </div>
      </div>
    </details>
  );
}

/** Impostazioni generali: orientamento clinico predefinito e testo delle istruzioni di ciascuno. */
export function ClinicalApproachSettings() {
  const [current, setCurrent] = useState<string>('');
  const [custom, setCustom] = useState<Record<string, string>>({});
  const reload = () => void getCustomPrompts().then(setCustom);
  useEffect(() => {
    void getDefaultApproach().then((v) => setCurrent(v ?? ''));
    reload();
  }, []);

  const all = clinicalApproaches();
  const groups: Array<[string, ClinicalApproach[]]> = [
    [t("Therapeutic approaches"), all.filter((a) => a.group === 'approach')],
    [t("Session types"), all.filter((a) => a.group === 'format')],
  ];

  return (
    <div className="mb-8 rounded-lg border border-gray-200 bg-white p-6 shadow-sm">
      <h2 className="text-lg font-semibold text-gray-900">{t("Clinical approach")}</h2>
      <p className="mb-4 text-sm text-gray-500">
        {t("The approach guides how the AI writes summaries and recaps. Each patient can use a different one (patient folder, AI settings).")}
      </p>
      <label className="mb-1 block text-xs font-semibold uppercase tracking-wide text-gray-500" htmlFor="general-approach">
        {t("Default approach")}
      </label>
      <select
        id="general-approach"
        value={current}
        onChange={(e) => {
          setCurrent(e.target.value);
          void setDefaultApproach(e.target.value || NO_APPROACH);
          toast.success(t("Saved"));
        }}
        className="mb-6 h-9 w-full max-w-md rounded-md border border-gray-300 px-2 text-sm"
      >
        <option value="">{t("Not chosen yet")}</option>
        <option value={NO_APPROACH}>{t("None in particular")}</option>
        {all.map((a) => (
          <option key={a.id} value={a.id}>{a.name}</option>
        ))}
      </select>

      {groups.map(([title, items]) => (
        <div key={title} className="mb-4">
          <h3 className="mb-2 text-sm font-semibold text-gray-900">{title}</h3>
          <div className="space-y-2">
            {items.map((a) => (
              <ApproachEditor key={a.id} approach={a} custom={custom[a.id]} onChanged={reload} />
            ))}
          </div>
        </div>
      ))}
      <p className="text-xs text-gray-500">
        {t("The texts are instructions for the AI. General safety rules (no inventions, no diagnoses, risk reported faithfully) are always added.")}
      </p>
    </div>
  );
}
