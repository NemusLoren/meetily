import React, { useEffect, useState } from 'react';
import { Info } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { OnboardingContainer } from '../OnboardingContainer';
import { useOnboarding } from '@/contexts/OnboardingContext';
import { describeChoice } from '@/lib/transcriptionChoice';
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from "@/components/ui/tooltip";

import { t } from '@/i18n';
export function SetupOverviewStep() {
  const { goNext, transcriptionChoice, setTranscriptionChoice } = useOnboarding();
  const [isMac, setIsMac] = useState(false);

  useEffect(() => {
    const checkPlatform = async () => {
      try {
        const { platform } = await import('@tauri-apps/plugin-os');
        setIsMac(platform() === 'macos');
      } catch (e) {
        setIsMac(navigator.userAgent.includes('Mac'));
      }
    };
    checkPlatform();
  }, []);

  const steps = [
    {
      number: 1,
      type: 'transcription',
      title: t("Download Transcription Engine"),
    },
    {
      number: 2,
      type: 'summarization',
      title: t("Download Summarization Engine"),
    },
  ];

  const handleContinue = () => {
    goNext();
  };

  return (
    <OnboardingContainer
      title={t("Setup Overview")}
      description={t("Trascrivi Seduta requires that you download the Transcription & Summarization AI models for the software to work.")}
      step={2}
      totalSteps={isMac ? 4 : 3}
    >
      <div className="flex flex-col items-center space-y-10">
        {/* Scelta del motore di trascrizione */}
        <fieldset className="w-full max-w-md space-y-3">
          <legend className="mb-1 text-sm font-medium text-gray-900">{t("How do you want to transcribe?")}</legend>
          {(['max', 'medium', 'realtime'] as const).map((id) => ({ id, ...describeChoice(id) })).map((o) => (
            <label
              key={o.id}
              className={`flex cursor-pointer gap-3 rounded-lg border p-4 transition-colors ${
                transcriptionChoice === o.id ? 'border-blue-500 bg-blue-50' : 'border-gray-200 bg-white hover:bg-gray-50'
              }`}
            >
              <input
                type="radio"
                name="transcription-engine"
                value={o.id}
                checked={transcriptionChoice === o.id}
                onChange={() => setTranscriptionChoice(o.id)}
                className="mt-1"
              />
              <span className="space-y-1">
                <span className="flex items-center gap-2 font-medium text-gray-900">
                  {o.title}
                  {o.badge && <span className="rounded-full bg-blue-600 px-2 py-0.5 text-xs font-normal text-white">{o.badge}</span>}
                </span>
                {o.lines.map((l) => (
                  <span key={l} className="block text-sm text-gray-600">{l}</span>
                ))}
              </span>
            </label>
          ))}
          <p className="text-xs text-gray-500">{t("You can change this later in Settings.")}</p>
        </fieldset>

        {/* Steps Card */}
        <div className="w-full max-w-md bg-white rounded-lg border border-gray-200 p-4">
          <div className="space-y-4">
            {steps.map((step, idx) => {
              return (
                <div
                  key={step.number}
                  className={`flex items-start gap-4 p-1`}
                >
                  <div className="flex-1 ml-1">
                    <h3 className="font-medium text-gray-900 flex items-center gap-2">{t("Step")} {step.number} :  {step.title}

                        {step.type === "summarization" && (
                            <TooltipProvider>
                            <Tooltip>
                                <TooltipTrigger asChild>
                                <button className="text-gray-400 hover:text-gray-600">
                                    <Info className="w-4 h-4" />
                                </button>
                                </TooltipTrigger>
                                <TooltipContent className="max-w-xs text-sm">{t("You can also use Ollama to generate summaries, from the settings.")}
                                </TooltipContent>
                            </Tooltip>
                            </TooltipProvider>
                        )}
                        </h3>
                  </div>
                </div>
              );
            })}
          </div>
        </div>


        {/* CTA Section */}
        <div className="w-full max-w-xs space-y-4">
          <Button
            onClick={handleContinue}
            className="w-full h-11 bg-gray-900 hover:bg-gray-800 text-white"
          >{t("Let's Go")}
          </Button>
          <div className="text-center">
            <a
              href="https://github.com/Zackriya-Solutions/meeting-minutes"
              target="_blank"
              rel="noopener noreferrer"
              className="text-xs text-gray-600 hover:underline"
            >{t("Report issues on GitHub")}
            </a>
          </div>
        </div>
      </div>
    </OnboardingContainer>
  );
}
