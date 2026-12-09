import { AnimatePresence, motion } from "framer-motion";
import { Sparkles, X } from "lucide-react";
import React, { useEffect, useState } from "react";
import { TranslationKey } from "../i18n/translations";
import { useI18n } from "../i18n/useI18n";
import { NavCategory } from "../types/studio";

interface TourStep {
  selector: string;
  titleKey: TranslationKey;
  bodyKey: TranslationKey;
  navTarget?: NavCategory;
}

const TOUR_STEPS: TourStep[] = [
  {
    selector: '[data-tour="sidebar"]',
    titleKey: "tourStep1Title",
    bodyKey: "tourStep1Body",
    navTarget: "workspace",
  },
  {
    selector: '[data-tour="topbar-search"]',
    titleKey: "tourStep2Title",
    bodyKey: "tourStep2Body",
    navTarget: "workspace",
  },
  {
    selector: '[data-tour="workspace-main"]',
    titleKey: "tourStep3Title",
    bodyKey: "tourStep3Body",
    navTarget: "workspace",
  },
  {
    selector: '[data-tour="nav-comms"]',
    titleKey: "tourStep4Title",
    bodyKey: "tourStep4Body",
    navTarget: "comms",
  },
];

interface OnboardingTourProps {
  open: boolean;
  onSelectNav: (nav: NavCategory) => void;
  onFinish: () => void;
}

export const OnboardingTour: React.FC<OnboardingTourProps> = ({ open, onSelectNav, onFinish }) => {
  const { t } = useI18n();
  const [stepIdx, setStepIdx] = useState(0);
  const [rect, setRect] = useState<DOMRect | null>(null);

  const currentStep = TOUR_STEPS[stepIdx];

  useEffect(() => {
    if (!open) {
      setStepIdx(0);
      return;
    }
    if (currentStep.navTarget) {
      onSelectNav(currentStep.navTarget);
    }

    const measure = () => {
      const el = document.querySelector(currentStep.selector);
      if (el) {
        setRect(el.getBoundingClientRect());
      } else {
        setRect(null);
      }
    };

    const timer = window.setTimeout(measure, 120);
    window.addEventListener("resize", measure);
    return () => {
      window.clearTimeout(timer);
      window.removeEventListener("resize", measure);
    };
  }, [currentStep, onSelectNav, open]);

  if (!open) return null;

  const isLast = stepIdx === TOUR_STEPS.length - 1;

  // Smart tooltip positioning clamped safely inside the viewport
  const cardWidth = 340;
  const cardHeight = 190;
  let tooltipTop = window.innerHeight / 2 - cardHeight / 2;
  let tooltipLeft = window.innerWidth / 2 - cardWidth / 2;

  if (rect) {
    const preferBelow = rect.bottom + 18 + cardHeight < window.innerHeight;
    tooltipTop = preferBelow
      ? rect.bottom + 16
      : Math.max(16, rect.top - cardHeight - 16);
    tooltipLeft = Math.max(
      16,
      Math.min(rect.left + rect.width / 2 - cardWidth / 2, window.innerWidth - cardWidth - 16)
    );
  }

  return (
    <AnimatePresence>
      <motion.div
        initial={{ opacity: 0 }}
        animate={{ opacity: 1 }}
        exit={{ opacity: 0 }}
        transition={{ duration: 0.2 }}
        className="fixed inset-0 z-50 pointer-events-auto"
      >
        {/* Spotlight Highlight Ring with Soft Dimmed Backdrop */}
        {rect ? (
          <motion.div
            animate={{
              top: rect.top - 6,
              left: rect.left - 6,
              width: rect.width + 12,
              height: rect.height + 12,
            }}
            transition={{ type: "spring", stiffness: 360, damping: 32 }}
            style={{ boxShadow: "0 0 0 9999px rgba(4, 9, 18, 0.72)" }}
            className="fixed rounded-2xl border-2 border-studio-accent/80 pointer-events-none"
          />
        ) : (
          <div className="fixed inset-0 bg-[#040912]/72" />
        )}

        {/* Floating Glass Tour Card */}
        <motion.div
          key={stepIdx}
          initial={{ opacity: 0, y: 10, scale: 0.96 }}
          animate={{ opacity: 1, y: 0, scale: 1, top: tooltipTop, left: tooltipLeft }}
          transition={{ type: "spring", stiffness: 400, damping: 30 }}
          style={{ width: cardWidth }}
          className="fixed rounded-2xl glass-panel border border-studio-accent/50 p-4 shadow-2xl space-y-3"
        >
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2 text-studio-accent font-mono text-[10.5px]">
              <Sparkles className="w-3.5 h-3.5" />
              <span className="ltr-isolate">
                {stepIdx + 1} / {TOUR_STEPS.length}
              </span>
            </div>
            <button
              type="button"
              onClick={onFinish}
              aria-label={t("tourSkip")}
              className="p-1 rounded-md hover:bg-white/10 text-studio-muted hover:text-studio-text"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>

          <div>
            <h3 className="text-[14.5px] font-semibold text-studio-text">
              {t(currentStep.titleKey)}
            </h3>
            <p className="text-[12.5px] text-studio-muted mt-1 leading-relaxed">
              {t(currentStep.bodyKey)}
            </p>
          </div>

          <div className="pt-2 border-t border-white/10 flex items-center justify-between">
            <button
              type="button"
              onClick={onFinish}
              className="text-[11.5px] text-studio-subtle hover:text-studio-text transition-colors"
            >
              {t("tourSkip")}
            </button>

            <div className="flex items-center gap-2">
              {stepIdx > 0 && (
                <button
                  type="button"
                  onClick={() => setStepIdx((prev) => prev - 1)}
                  className="h-8 px-3 rounded-lg glass-card text-[12px] text-studio-text"
                >
                  {t("tourBack")}
                </button>
              )}
              <button
                type="button"
                onClick={() => {
                  if (isLast) onFinish();
                  else setStepIdx((prev) => prev + 1);
                }}
                className="h-8 px-4 rounded-lg bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk font-semibold text-[12px] transition-colors"
              >
                {isLast ? t("tourFinish") : t("tourNext")}
              </button>
            </div>
          </div>
        </motion.div>
      </motion.div>
    </AnimatePresence>
  );
};
