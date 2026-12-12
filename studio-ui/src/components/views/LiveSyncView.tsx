import { Archive, FolderGit2, FolderOpen } from "lucide-react";
import React from "react";
import { useI18n } from "../../i18n/useI18n";
import { FileActivityItem, SnapshotNotification } from "../../types/studio";

interface LiveSyncViewProps {
  watchedFolder: string | null;
  lastSnapshot: SnapshotNotification | null;
  activities: FileActivityItem[];
  onSelectFolder: () => void;
  onCreateSnapshot: () => void;
}

export const LiveSyncView: React.FC<LiveSyncViewProps> = React.memo(
  ({ watchedFolder, lastSnapshot, activities, onSelectFolder, onCreateSnapshot }) => {
    const { t } = useI18n();

    return (
      <div className="h-full overflow-y-auto p-6 space-y-5 studio-grid-bg">
        <div>
          <h1 className="text-[18px] font-semibold text-studio-text">{t("syncTitle")}</h1>
          <p className="text-[12.5px] text-studio-muted mt-0.5">{t("syncSubtitle")}</p>
        </div>

        <div className="rounded-xl border border-studio-accent/25 bg-studio-accent/5 px-4 py-3 text-[12px] leading-relaxed text-studio-muted">
          <span className="font-semibold text-studio-text">{t("syncGuideTitle")}</span> {t("syncGuideBody")}
          <ol className="mt-2 ml-4 list-decimal space-y-1 text-[11.5px]">
            <li>Choose <strong>Mount Folder</strong> and select the local project/repository folder you want to monitor.</li>
            <li>Keep R&A Studio running while you edit files. New file activity appears in the live feed below.</li>
            <li>Use <strong>Save Snapshot</strong> to create a ZIP backup of the current watched folder.</li>
            <li>Check the activity path and origin host to identify which teammate/device made a change.</li>
          </ol>
          <p className="mt-2 text-[11px] text-studio-subtle">Live Sync monitors the folder on this computer; it does not replace Git commits or remote backups.</p>
        </div>

        {/* Repository Mount & Snapshot Bar */}
        <div className="p-4 rounded-xl bg-studio-panel border border-studio-border flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-center gap-3 min-w-0">
            <div className="w-10 h-10 rounded-lg bg-studio-accent/15 border border-studio-accent/40 flex items-center justify-center shrink-0">
              <FolderGit2 className="w-5 h-5 text-studio-accent" />
            </div>
            <div className="min-w-0">
              <div className="font-mono text-[10px] uppercase tracking-wider text-studio-subtle">
                {t("watchedDirectory")}
              </div>
              <div className="font-mono text-[12.5px] text-studio-text truncate">
                {watchedFolder || t("noFolderMounted")}
              </div>
            </div>
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={onSelectFolder}
              className="h-9 px-3.5 rounded-lg bg-studio-surface border border-studio-borderStrong hover:border-studio-accent text-[12px] text-studio-text flex items-center gap-1.5 transition-colors"
            >
              <FolderOpen className="w-4 h-4" />
              <span>{t("mountFolder")}</span>
            </button>

            <button
              type="button"
              onClick={onCreateSnapshot}
              className="h-9 px-4 rounded-lg bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk font-semibold text-[12px] flex items-center gap-1.5 transition-colors"
            >
              <Archive className="w-4 h-4" />
              <span>{t("saveSnapshot")}</span>
            </button>
          </div>
        </div>

        {lastSnapshot && (
          <div
            className={`px-3.5 py-2.5 rounded-lg border font-mono text-[11.5px] ${
              lastSnapshot.success
                ? "bg-studio-emerald/10 border-studio-emerald/30 text-studio-emerald"
                : "bg-studio-crimson/10 border-studio-crimson/30 text-studio-crimson"
            }`}
          >
            {lastSnapshot.success ? `ZIP: ${lastSnapshot.fileName}` : lastSnapshot.error}
          </div>
        )}

        {/* Live File Activity Feed */}
        <div className="rounded-xl bg-studio-panel border border-studio-border overflow-hidden">
          <div className="px-4 py-3 border-b border-studio-border font-mono text-[11px] uppercase tracking-wider text-studio-muted">
            {t("liveFileStream")}
          </div>
          <div className="divide-y divide-studio-border max-h-[440px] overflow-y-auto">
            {activities.length === 0 ? (
              <div className="p-6 text-center font-mono text-[12px] text-studio-subtle">
                {t("waitingForChanges")}
              </div>
            ) : (
              activities.map((item) => (
                <div
                  key={item.id}
                  className="px-4 py-2.5 flex items-center justify-between gap-3 text-[12px] hover:bg-studio-surface/50"
                >
                  <div className="flex items-center gap-2.5 min-w-0">
                    <span
                      className={`font-mono text-[10px] uppercase px-1.5 py-0.5 rounded border ${
                        item.action === "add"
                          ? "text-studio-emerald bg-studio-emerald/10 border-studio-emerald/30"
                          : item.action === "unlink"
                          ? "text-studio-crimson bg-studio-crimson/10 border-studio-crimson/30"
                          : "text-studio-accent bg-studio-accent/10 border-studio-accent/30"
                      }`}
                    >
                      {item.action}
                    </span>
                    <span className="font-mono text-studio-text truncate">{item.relativePath}</span>
                  </div>
                  <div className="font-mono text-[10.5px] text-studio-subtle shrink-0">
                    {item.originHost} ·{" "}
                    {new Date(item.timestamp).toLocaleTimeString([], {
                      hour: "2-digit",
                      minute: "2-digit",
                      second: "2-digit",
                    })}
                  </div>
                </div>
              ))
            )}
          </div>
        </div>
      </div>
    );
  }
);
