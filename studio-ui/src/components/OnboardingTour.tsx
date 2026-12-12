import { AnimatePresence, motion } from "framer-motion";
import { CheckCircle2, Sparkles, X } from "lucide-react";
import React, { useEffect, useRef, useState } from "react";
import { TranslationKey } from "../i18n/translations";
import { useI18n } from "../i18n/useI18n";
import { NavCategory } from "../types/studio";

export interface OnboardingProgress {
  createdCard: boolean;
  movedToInProgress: boolean;
  openedSearch: boolean;
}

interface MissionStep {
  id: keyof OnboardingProgress;
  selector: string;
  titleKey: TranslationKey;
  bodyKey: TranslationKey;
  actionHintKey: TranslationKey;
  navTarget?: NavCategory;
}

const MISSION_STEPS: MissionStep[] = [
  {
    id: "createdCard",
    selector: '[data-tour="workspace-main"]',
    titleKey: "tourMission1Title",
    bodyKey: "tourMission1Body",
    actionHintKey: "tourMission1Hint",
    navTarget: "workspace",
  },
  {
    id: "movedToInProgress",
    selector: '[data-tour="workspace-main"]',
    titleKey: "tourMission2Title",
    bodyKey: "tourMission2Body",
    actionHintKey: "tourMission2Hint",
    navTarget: "workspace",
  },
  {
    id: "openedSearch",
    selector: '[data-tour="topbar-search"]',
    titleKey: "tourMission3Title",
    bodyKey: "tourMission3Body",
    actionHintKey: "tourMission3Hint",
  },
];

interface OnboardingTourProps {
  open: boolean;
  progress: OnboardingProgress;
  onSelectNav: (nav: NavCategory) => void;
  onStepCompleteSound: () => void;
  onFinish: () => void;
}

export const OnboardingTour: React.FC<OnboardingTourProps> = ({
  open,
  progress,
  onSelectNav,
  onStepCompleteSound,
  onFinish,
}) => {
  const { t } = useI18n();
  const [stepIdx, setStepIdx] = useState(0);
  const [celebrating, setCelebrating] = useState(false);
  const [rect, setRect] = useState<DOMRect | null>(null);
  const callbacksRef = useRef({ onStepCompleteSound, onFinish });
  callbacksRef.current = { onStepCompleteSound, onFinish };

  const currentStep = MISSION_STEPS[stepIdx];
  const isCurrentDone = currentStep ? progress[currentStep.id] : false;

  useEffect(() => {
    if (!open) {
      setStepIdx(0);
      setCelebrating(false);
      return;
    }
    if (currentStep?.navTarget) {
      onSelectNav(currentStep.navTarget);
    }

    const measure = () => {
      if (!currentStep) return;
      const el = document.querySelector(currentStep.selector);
      setRect(el ? el.getBoundingClientRect() : null);
    };

    const timer = window.setTimeout(measure, 120);
    window.addEventListener("resize", measure);
    return () => {
      window.clearTimeout(timer);
      window.removeEventListener("resize", measure);
    };
  }, [currentStep, onSelectNav, open]);

  // Auto-advance with celebration banner when the user completes the active real-world action
  useEffect(() => {
    if (!open || !isCurrentDone) return;

    // Do not depend on "celebrating": setting it here must not cancel its own timer.
    setCelebrating(true);
    callbacksRef.current.onStepCompleteSound();

    const advanceTimer = window.setTimeout(() => {
      setCelebrating(false);
      if (stepIdx >= MISSION_STEPS.length - 1) {
        callbacksRef.current.onFinish();
      } else {
        setStepIdx((prev) => prev + 1);
      }
    }, 1050);

    return () => window.clearTimeout(advanceTimer);
  }, [isCurrentDone, open, stepIdx]);

  if (!open || !currentStep) return null;

  return (
    <AnimatePresence>
      <div className="fixed inset-0 z-40 pointer-events-none">
        {/* Non-blocking Glowing Highlight Ring around Target Element */}
        {rect && (
          <motion.div
            animate={{
              top: rect.top - 4,
              left: rect.left - 4,
              width: rect.width + 8,
              height: rect.height + 8,
              borderColor: celebrating
                ? "rgba(16, 185, 129, 0.9)"
                : "rgba(56, 189, 248, 0.85)",
            }}
            transition={{ type: "spring", stiffness: 360, damping: 32 }}
            className="fixed rounded-2xl border-2 pointer-events-none shadow-[0_0_28px_rgba(56,189,248,0.22)]"
          />
        )}

        {/* Interactive Mission Dock (Non-blocking floating HUD card at bottom-center) */}
        <motion.div
          key={stepIdx}
          initial={{ opacity: 0, y: 18, scale: 0.96 }}
          animate={{ opacity: 1, y: 0, scale: 1 }}
          exit={{ opacity: 0, y: 12, scale: 0.96 }}
          transition={{ type: "spring", stiffness: 420, damping: 30 }}
          className="pointer-events-auto fixed bottom-5 left-1/2 -translate-x-1/2 w-[420px] max-w-[calc(100vw-32px)] rounded-2xl glass-panel border border-studio-accent/50 p-4 shadow-2xl space-y-3"
        >
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2 text-studio-accent font-mono text-[10.5px]">
              <Sparkles className="w-3.5 h-3.5" />
              <span className="ltr-isolate">
                {t("tourMissionBadge")} {stepIdx + 1} / {MISSION_STEPS.length}
              </span>
            </div>
            <button
              type="button"
              onClick={onFinish}
              className="text-[11px] text-studio-subtle hover:text-studio-text flex items-center gap-1 transition-colors"
            >
              <span>{t("tourSkip")}</span>
              <X className="w-3.5 h-3.5" />
            </button>
          </div>

          <AnimatePresence mode="wait">
            {celebrating ? (
              <motion.div
                key="done"
                initial={{ opacity: 0, scale: 0.94 }}
                animate={{ opacity: 1, scale: 1 }}
                exit={{ opacity: 0 }}
                className="py-2 flex items-center gap-3 text-studio-emerald"
              >
                <CheckCircle2 className="w-7 h-7 shrink-0" />
                <div>
                  <div className="text-[14px] font-bold">{t("tourMissionCompleted")}</div>
                  <div className="text-[12px] text-studio-muted">
                    {stepIdx === MISSION_STEPS.length - 1
                      ? t("tourAllDone")
                      : t("tourNextMissionLoading")}
                  </div>
                </div>
              </motion.div>
            ) : (
              <motion.div key="active" initial={{ opacity: 0 }} animate={{ opacity: 1 }} className="space-y-2">
                <h3 className="text-[14.5px] font-semibold text-studio-text">
                  {t(currentStep.titleKey)}
                </h3>
                <p className="text-[12.5px] text-studio-muted leading-relaxed">
                  {t(currentStep.bodyKey)}
                </p>
                <div className="px-3 py-2 rounded-xl bg-studio-accent/10 border border-studio-accent/30 text-[11.5px] font-medium text-studio-accent">
                  {t(currentStep.actionHintKey)}
                </div>
              </motion.div>
            )}
          </AnimatePresence>

          {/* Progress Dots */}
          <div className="pt-1 flex items-center justify-center gap-1.5">
            {MISSION_STEPS.map((s, idx) => (
              <span
                key={s.id}
                className={`h-1.5 rounded-full transition-all ${
                  idx < stepIdx || (idx === stepIdx && celebrating)
                    ? "w-6 bg-studio-emerald"
                    : idx === stepIdx
                    ? "w-6 bg-studio-accent"
                    : "w-2 bg-white/15"
                }`}
              />
            ))}
          </div>
        </motion.div>
      </div>
    </AnimatePresence>
  );
};
