import { Archive, FolderOpen, History, RotateCcw } from "lucide-react";
import React, { useState } from "react";
import { useI18n } from "../../i18n/useI18n";
import { SnapshotRecord } from "../../types/studio";

interface SnapshotsTimelineViewProps {
  watchedFolder: string | null;
  snapshots: SnapshotRecord[];
  onCreateSnapshot: (note?: string) => void;
  onUpdateNote: (id: string, note: string) => void;
  onRestoreVersion: (snapshot: SnapshotRecord) => void;
}

function formatBytes(bytes?: number): string {
  if (!bytes || bytes <= 0) return "—";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export const SnapshotsTimelineView: React.FC<SnapshotsTimelineViewProps> = React.memo(
  ({ watchedFolder, snapshots, onCreateSnapshot, onUpdateNote, onRestoreVersion }) => {
    const { language, t } = useI18n();
    const [newNote, setNewNote] = useState("");
    const [search, setSearch] = useState("");
    const query = search.trim().toLocaleLowerCase(language);
    const visibleSnapshots = query
      ? snapshots.filter(({ fileName, note, author }) =>
          [fileName, note, author].some((value) => value?.toLocaleLowerCase(language).includes(query))
        )
      : snapshots;

    const handleCreate = (e: React.FormEvent) => {
      e.preventDefault();
      onCreateSnapshot(newNote.trim());
      setNewNote("");
    };

    const openInExplorer = (filePath?: string) => {
      if (filePath && window.studioBridge) {
        void window.studioBridge.showItemInFolder(filePath);
      }
    };

    return (
      <div className="h-full overflow-y-auto p-6 space-y-5">
        <div>
          <h1 className="text-[18px] font-semibold text-studio-text">{t("timelineTitle")}</h1>
          <p className="text-[13px] text-studio-muted mt-0.5">{t("timelineSubtitle")}</p>
        </div>

        {/* Create New Snapshot with Version Note */}
        <form onSubmit={handleCreate} className="p-4 rounded-2xl glass-panel flex flex-col sm:flex-row gap-2.5">
          <input
            type="text"
            value={newNote}
            onChange={(e) => setNewNote(e.target.value)}
            placeholder={t("timelineNotePlaceholder")}
            className="flex-1 h-10 px-3.5 rounded-xl glass-card text-[13px] text-studio-text outline-none focus:border-studio-accent"
          />
          <button
            type="submit"
            disabled={!watchedFolder}
            className="h-10 px-4 rounded-xl bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk text-[12.5px] font-semibold flex items-center justify-center gap-2 shrink-0 transition-colors disabled:opacity-40"
          >
            <Archive className="w-4 h-4" />
            <span>{t("timelineCreateBtn")}</span>
          </button>
        </form>

        {snapshots.length > 0 && (
          <label className="block">
            <span className="sr-only">{t("timelineSearch")}</span>
            <input
              type="search"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder={t("timelineSearch")}
              className="w-full h-10 px-3.5 rounded-xl glass-card text-[13px] text-studio-text outline-none focus:border-studio-accent"
            />
          </label>
        )}

        {/* Timeline List */}
        {snapshots.length === 0 ? (
          <div className="py-16 rounded-2xl glass-panel text-center space-y-2">
            <History className="w-8 h-8 text-studio-accent/70 mx-auto" />
            <div className="text-[14px] font-semibold text-studio-text">
              {t("timelineEmptyTitle")}
            </div>
            <p className="text-[12.5px] text-studio-muted max-w-md mx-auto">
              {t("timelineEmptyDesc")}
            </p>
          </div>
        ) : visibleSnapshots.length === 0 ? (
          <p role="status" className="py-10 rounded-2xl glass-panel text-center text-[13px] text-studio-muted">
            {t("timelineNoSearchResults")}
          </p>
        ) : (
          <div className="space-y-3">
            {visibleSnapshots.map((snap) => (
              <div
                key={snap.id}
                className="p-4 rounded-2xl glass-panel flex flex-col md:flex-row md:items-center justify-between gap-4"
              >
                <div className="space-y-1.5 min-w-0 flex-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <Archive className="w-4 h-4 text-studio-accent shrink-0" />
                    <span className="font-mono text-[13px] font-semibold text-studio-text truncate ltr-isolate">
                      {snap.fileName}
                    </span>
                    <span className="font-mono text-[10.5px] px-2 py-0.5 rounded bg-white/[0.06] text-studio-muted ltr-isolate">
                      {formatBytes(snap.sizeBytes)}
                    </span>
                  </div>

                  <div className="text-[11.5px] text-studio-subtle flex flex-wrap items-center gap-2">
                    <span>
                      {t("timelineAuthorLabel")}: {snap.author}
                    </span>
                    <span>·</span>
                    <span className="ltr-isolate">
                      {new Date(snap.timestamp).toLocaleString(language === "he" ? "he-IL" : "en-US")}
                    </span>
                  </div>

                  <input
                    type="text"
                    value={snap.note}
                    onChange={(e) => onUpdateNote(snap.id, e.target.value)}
                    placeholder={t("timelineAddNoteInline")}
                    className="w-full max-w-md h-8 px-2.5 rounded-lg bg-white/[0.03] border border-white/10 text-[12px] text-studio-text placeholder:text-studio-subtle outline-none focus:border-studio-accent"
                  />
                </div>

                <div className="flex items-center gap-2 shrink-0">
                  <button
                    type="button"
                    disabled={!snap.filePath}
                    onClick={() => openInExplorer(snap.filePath)}
                    className="h-9 px-3 rounded-xl glass-card hover:border-studio-accent/50 text-[12px] font-medium text-studio-text flex items-center gap-1.5 disabled:opacity-40 transition-colors"
                  >
                    <FolderOpen className="w-3.5 h-3.5 text-studio-accent" />
                    <span>{t("timelineOpenFolder")}</span>
                  </button>

                  <button
                    type="button"
                    onClick={() => onRestoreVersion(snap)}
                    className="h-9 px-3 rounded-xl bg-studio-accent/15 border border-studio-accent/40 text-studio-accent hover:bg-studio-accent/25 text-[12px] font-semibold flex items-center gap-1.5 transition-colors"
                  >
                    <RotateCcw className="w-3.5 h-3.5" />
                    <span>{t("timelineRestoreBtn")}</span>
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    );
  }
);
