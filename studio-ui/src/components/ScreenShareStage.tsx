import { AnimatePresence, motion } from "framer-motion";
import { Maximize2, Minimize2, Monitor, X } from "lucide-react";
import React, { useEffect, useRef, useState } from "react";

interface ScreenShareStageProps {
  stream: MediaStream | null;
  peerLabel: string;
  isLocalPreview: boolean;
  onClose: () => void;
}

export const ScreenShareStage: React.FC<ScreenShareStageProps> = ({
  stream,
  peerLabel,
  isLocalPreview,
  onClose,
}) => {
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const [expanded, setExpanded] = useState(false);

  useEffect(() => {
    const video = videoRef.current;
    if (!video) return;

    video.srcObject = stream;
    if (stream) {
      // Local previews must never feed audio back into the call.
      video.muted = isLocalPreview;
      void video.play().catch(() => {
        // Playback can be deferred by Chromium until the next user gesture.
      });
    }

    return () => {
      if (video.srcObject === stream) {
        video.pause();
        video.srcObject = null;
      }
    };
  }, [stream, isLocalPreview]);

  useEffect(() => {
    setExpanded(false);
  }, [stream]);

  return (
    <AnimatePresence>
      {stream && (
        <motion.div
          initial={{ opacity: 0, y: -12, height: 0 }}
          animate={{ opacity: 1, y: 0, height: expanded ? 480 : 280 }}
          exit={{ opacity: 0, y: -12, height: 0 }}
          transition={{ type: "spring", stiffness: 320, damping: 30 }}
          className="shrink-0 border-b border-studio-border bg-[#07080A] flex flex-col overflow-hidden"
        >
          <div className="h-9 px-3 border-b border-studio-border bg-studio-panel flex items-center justify-between">
            <div className="flex items-center gap-2 font-mono text-[11px]">
              <span className="w-2 h-2 rounded-full bg-studio-accent animate-pulse" />
              <Monitor className="w-3.5 h-3.5 text-studio-muted" />
              <span className="text-studio-text font-medium">
                {isLocalPreview ? "YOUR SCREEN · PREVIEW" : `LIVE SCREEN · ${peerLabel}`}
              </span>
              <span className="text-studio-subtle">WEBRTC P2P</span>
            </div>

            <div className="flex items-center gap-1">
              <button
                type="button"
                onClick={() => setExpanded((prev) => !prev)}
                aria-label="Toggle Stage Size"
                className="h-6 w-6 rounded hover:bg-studio-elevated text-studio-muted hover:text-studio-text flex items-center justify-center"
              >
                {expanded ? <Minimize2 className="w-3.5 h-3.5" /> : <Maximize2 className="w-3.5 h-3.5" />}
              </button>
              <button
                type="button"
                onClick={onClose}
                aria-label="Close Screen Stage"
                className="h-6 w-6 rounded hover:bg-studio-crimson/20 text-studio-muted hover:text-studio-crimson flex items-center justify-center"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            </div>
          </div>

          <div className="flex-1 min-h-0 flex items-center justify-center p-2 bg-[#060709]">
            <video
              ref={videoRef}
              autoPlay
              playsInline
              muted={isLocalPreview}
              className="w-full h-full object-contain rounded border border-studio-border"
            />
          </div>
        </motion.div>
      )}
    </AnimatePresence>
  );
};
