import { AnimatePresence, motion } from "framer-motion";
import {
  Check,
  Code2,
  Copy,
  Pencil,
  GripVertical,
  LayoutGrid,
  MessageSquareCode,
  Plus,
  Send,
  StickyNote,
  Trash2,
} from "lucide-react";
import React, { useLayoutEffect, useRef, useState } from "react";
import { useI18n } from "../../i18n/useI18n";
import { BoardCard, BoardColumnId, ChatMessage } from "../../types/studio";

interface WorkspaceViewProps {
  cards: BoardCard[];
  messages: ChatMessage[];
  username: string;
  onUpsertCard: (card: BoardCard) => void;
  onMoveCard: (cardId: string, col: BoardColumnId) => void;
  onDeleteCard: (cardId: string) => void;
  onSendMessage: (text: string, codeSnippet?: string) => void;
}

export const WorkspaceView: React.FC<WorkspaceViewProps> = React.memo(
  ({ cards, messages, username, onUpsertCard, onMoveCard, onDeleteCard, onSendMessage }) => {
    const { t } = useI18n();
    const [composerOpen, setComposerOpen] = useState(false);
    const [chatOpen, setChatOpen] = useState(false);
    const [kind, setKind] = useState<"note" | "code">("note");
    const [column, setColumn] = useState<BoardColumnId>("todo");
    const [title, setTitle] = useState("");
    const [body, setBody] = useState("");
    const [dueDate, setDueDate] = useState("");
    const [priority, setPriority] = useState<"low" | "medium" | "high">("medium");
    const [labelsText, setLabelsText] = useState("");
    const [dragOverCol, setDragOverCol] = useState<BoardColumnId | null>(null);
    const [copiedId, setCopiedId] = useState<string | null>(null);
    const [chatText, setChatText] = useState("");
    const [editingCardId, setEditingCardId] = useState<string | null>(null);
    const chatFeedRef = useRef<HTMLDivElement | null>(null);

    useLayoutEffect(() => {
      const feed = chatFeedRef.current;
      if (!chatOpen || !feed) return;

      // Wait until React has committed the newest messages before measuring height.
      const frame = window.requestAnimationFrame(() => {
        feed.scrollTo({ top: feed.scrollHeight, behavior: "smooth" });
      });
      return () => window.cancelAnimationFrame(frame);
    }, [chatOpen, messages]);

    const columns: Array<{ id: BoardColumnId; label: string; dot: string }> = [
      { id: "todo", label: t("colTodo"), dot: "bg-studio-muted" },
      { id: "in_progress", label: t("colInProgress"), dot: "bg-studio-accent" },
      { id: "done", label: t("colDone"), dot: "bg-studio-emerald" },
    ];

    const handleCreate = (e: React.FormEvent) => {
      e.preventDefault();
      if (!title.trim()) return;
      onUpsertCard({
        id: editingCardId || `card-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
        column,
        kind,
        title: title.trim(),
        body: body.trim(),
        dueDate: dueDate || undefined,
        priority,
        labels: labelsText.split(",").map((label) => label.trim()).filter(Boolean).slice(0, 8),
        language: kind === "code" ? "ts" : undefined,
        author: username,
        updatedAt: Date.now(),
      });
      setTitle("");
      setBody("");
      setDueDate("");
      setPriority("medium");
      setLabelsText("");
      setEditingCardId(null);
      setComposerOpen(false);
    };

    const handleEdit = (card: BoardCard) => {
      setEditingCardId(card.id);
      setKind(card.kind);
      setColumn(card.column);
      setTitle(card.title);
      setBody(card.body);
      setDueDate(card.dueDate || "");
      setPriority(card.priority || "medium");
      setLabelsText((card.labels || []).join(", "));
      setComposerOpen(true);
    };

    const handleCopy = async (card: BoardCard) => {
      try {
        await navigator.clipboard.writeText(card.body);
        setCopiedId(card.id);
        window.setTimeout(() => setCopiedId(null), 1500);
      } catch {
        // Ignore
      }
    };

    return (
      <div data-tour="workspace-main" className="h-full flex overflow-hidden">
        <div className="flex-1 min-w-0 flex flex-col">
          {/* Header */}
          <div className="h-12 px-5 border-b border-white/10 bg-white/[0.015] flex items-center justify-between shrink-0">
            <div className="flex items-center gap-3">
              <h1 className="text-[14.5px] font-semibold text-studio-text">{t("boardTitle")}</h1>
              <span className="font-mono text-[11px] text-studio-subtle tabular-nums">
                {cards.length} {t("boardItemsCount")}
              </span>
            </div>

            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => setChatOpen((prev) => !prev)}
                className={`h-8 px-3 rounded-lg border text-[12px] font-medium flex items-center gap-1.5 transition-colors ${
                  chatOpen
                    ? "bg-studio-accent/15 border-studio-accent/50 text-studio-accent"
                    : "glass-card text-studio-muted hover:text-studio-text"
                }`}
              >
                <MessageSquareCode className="w-3.5 h-3.5" />
                <span>{t("quickChat")}</span>
              </button>

              <button
                type="button"
                    onClick={() => {
                      setEditingCardId(null);
                      setTitle("");
                      setBody("");
                      setDueDate("");
                      setPriority("medium");
                      setLabelsText("");
                      setComposerOpen((prev) => !prev);
                    }}
                className="h-8 px-3.5 rounded-lg bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk font-semibold text-[12px] flex items-center gap-1.5 transition-colors"
              >
                <Plus className="w-3.5 h-3.5" />
                <span>{t("newCard")}</span>
              </button>
            </div>
          </div>

          {/* Inline Card Composer */}
          <AnimatePresence>
            {composerOpen && (
              <motion.form
                initial={{ opacity: 0, y: -8 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: -8 }}
                transition={{ duration: 0.16 }}
                onSubmit={handleCreate}
                className="p-4 border-b border-white/10 glass-panel border-x-0 border-t-0 space-y-2.5"
              >
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() => setKind("note")}
                    className={`h-7 px-2.5 rounded-md border text-[11.5px] flex items-center gap-1.5 ${
                      kind === "note"
                        ? "bg-studio-accent/15 border-studio-accent text-studio-accent"
                        : "glass-card text-studio-muted"
                    }`}
                  >
                    <StickyNote className="w-3 h-3" />
                    <span>{t("cardNote")}</span>
                  </button>
                  <button
                    type="button"
                    onClick={() => setKind("code")}
                    className={`h-7 px-2.5 rounded-md border text-[11.5px] flex items-center gap-1.5 ${
                      kind === "code"
                        ? "bg-studio-accent/15 border-studio-accent text-studio-accent"
                        : "glass-card text-studio-muted"
                    }`}
                  >
                    <Code2 className="w-3 h-3" />
                    <span>{t("cardCode")}</span>
                  </button>
                  <select
                    value={column}
                    onChange={(e) => setColumn(e.target.value as BoardColumnId)}
                    className="h-7 px-2.5 rounded-md bg-studio-surface border border-white/10 text-[11.5px] text-studio-text outline-none"
                  >
                    <option value="todo">{t("colTodo")}</option>
                    <option value="in_progress">{t("colInProgress")}</option>
                    <option value="done">{t("colDone")}</option>
                  </select>
                </div>

                <input
                  type="text"
                  autoFocus
                  dir="auto"
                  value={title}
                  onChange={(e) => setTitle(e.target.value)}
                  placeholder={t("cardTitlePlaceholder")}
                  className="w-full h-9 px-3 rounded-lg bg-studio-surface/90 border border-white/10 text-[13px] text-studio-text outline-none focus:border-studio-accent"
                />
                <div className="grid grid-cols-1 sm:grid-cols-3 gap-2">
                  <label className="text-[10px] text-studio-muted space-y-1"><span>תאריך יעד</span><input type="date" value={dueDate} onChange={(e)=>setDueDate(e.target.value)} className="w-full h-8 px-2 rounded-lg bg-studio-surface border border-white/10 text-[11px] text-studio-text"/></label>
                  <label className="text-[10px] text-studio-muted space-y-1"><span>עדיפות</span><select value={priority} onChange={(e)=>setPriority(e.target.value as "low"|"medium"|"high")} className="w-full h-8 px-2 rounded-lg bg-studio-surface border border-white/10 text-[11px] text-studio-text"><option value="low">נמוכה</option><option value="medium">בינונית</option><option value="high">גבוהה</option></select></label>
                  <label className="text-[10px] text-studio-muted space-y-1"><span>תוויות (מופרדות בפסיק)</span><input value={labelsText} onChange={(e)=>setLabelsText(e.target.value)} placeholder="bug, frontend, urgent" className="w-full h-8 px-2 rounded-lg bg-studio-surface border border-white/10 text-[11px] text-studio-text"/></label>
                </div>
                <textarea
                  rows={3}
                  dir={kind === "code" ? "ltr" : "auto"}
                  value={body}
                  onChange={(e) => setBody(e.target.value)}
                  placeholder={kind === "code" ? t("cardBodyCodePlaceholder") : t("cardBodyNotePlaceholder")}
                  className={`w-full p-2.5 rounded-lg bg-studio-surface/90 border border-white/10 text-[12.5px] text-studio-text outline-none focus:border-studio-accent resize-none ${
                    kind === "code" ? "font-mono text-[11.5px] text-left" : ""
                  }`}
                />
                <div className="flex justify-end gap-2">
                  <button
                    type="button"
                    onClick={() => setComposerOpen(false)}
                    className="h-8 px-3 rounded-lg glass-card text-[12px] text-studio-muted"
                  >
                    {t("cancel")}
                  </button>
                  <button
                    type="submit"
                    className="h-8 px-4 rounded-lg bg-studio-accent text-studio-accentInk font-semibold text-[12px]"
                  >
                    {editingCardId ? t("editCard") : t("createCard")}
                  </button>
                </div>
              </motion.form>
            )}
          </AnimatePresence>

          {/* Clean Empty State vs. 3-Column Glass Board */}
          {cards.length === 0 && !composerOpen ? (
            <div className="flex-1 flex flex-col items-center justify-center p-8 text-center">
              <div className="w-14 h-14 rounded-2xl glass-card flex items-center justify-center mb-4">
                <LayoutGrid className="w-6 h-6 text-studio-accent" />
              </div>
              <h2 className="text-[16px] font-semibold text-studio-text">{t("emptyBoardTitle")}</h2>
              <p className="text-[13px] text-studio-muted mt-1 max-w-sm leading-relaxed">
                {t("emptyBoardDesc")}
              </p>
              <button
                type="button"
                onClick={() => setComposerOpen(true)}
                className="mt-5 h-9 px-4 rounded-lg bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk font-semibold text-[12.5px] flex items-center gap-1.5 transition-colors"
              >
                <Plus className="w-4 h-4" />
                <span>{t("newCard")}</span>
              </button>
            </div>
          ) : (
            <div className="flex-1 min-h-0 grid grid-cols-3 gap-4 p-4 overflow-hidden">
              {columns.map((col) => {
                const colCards = cards.filter((c) => c.column === col.id);
                return (
                  <div
                    key={col.id}
                    onDragOver={(e) => {
                      e.preventDefault();
                      setDragOverCol(col.id);
                    }}
                    onDragLeave={() => setDragOverCol(null)}
                    onDrop={(e) => {
                      e.preventDefault();
                      setDragOverCol(null);
                      const id = e.dataTransfer.getData("text/plain");
                      if (id) onMoveCard(id, col.id);
                    }}
                    className={`flex flex-col min-h-0 rounded-2xl transition-colors ${
                      dragOverCol === col.id
                        ? "glass-panel border-studio-accent/60"
                        : "glass-panel"
                    }`}
                  >
                    <div className="px-4 py-3 border-b border-white/10 flex items-center justify-between">
                      <div className="flex items-center gap-2">
                        <span className={`w-2 h-2 rounded-full ${col.dot}`} />
                        <span className="text-[13px] font-semibold text-studio-text">{col.label}</span>
                      </div>
                      <span className="font-mono text-[11px] text-studio-subtle tabular-nums">
                        {colCards.length}
                      </span>
                    </div>

                    <div className="flex-1 overflow-y-auto p-3 space-y-2.5">
                      {colCards.length === 0 ? (
                        <div className="h-24 rounded-xl border border-dashed border-white/10 flex items-center justify-center text-[11.5px] text-studio-subtle">
                          {t("emptyColumnHint")}
                        </div>
                      ) : (
                        colCards.map((card) => (
                          <div
                            key={card.id}
                            draggable
                            onDragStart={(e) => e.dataTransfer.setData("text/plain", card.id)}
                            className="group rounded-xl glass-card hover:border-studio-accent/40 p-3.5 cursor-grab active:cursor-grabbing transition-colors"
                          >
                            <div className="flex items-center justify-between gap-2 mb-1.5">
                              <div className="flex items-center gap-1.5">
                                <GripVertical className="w-3.5 h-3.5 text-studio-subtle" />
                                {card.kind === "code" && (
                                  <span className="font-mono text-[9.5px] uppercase px-1.5 py-0.5 rounded bg-studio-accent/15 text-studio-accent ltr-isolate">
                                    {card.language || "CODE"}
                                  </span>
                                )}
                              </div>
                              <div className="flex items-center gap-1 opacity-100 sm:opacity-0 sm:group-hover:opacity-100 focus-within:opacity-100 transition-opacity">
                                <button
                                  type="button"
                                  onClick={() => void handleCopy(card)}
                                  aria-label={t("copyCardContent")}
                                  className="p-1 rounded hover:bg-white/10 text-studio-muted"
                                >
                                  {copiedId === card.id ? (
                                    <Check className="w-3 h-3 text-studio-emerald" />
                                  ) : (
                                    <Copy className="w-3 h-3" />
                                  )}
                                </button>
                                <button
                                  type="button"
                                  onClick={() => handleEdit(card)}
                                  aria-label={t("editCard")}
                                  className="p-1 rounded hover:bg-white/10 text-studio-muted"
                                >
                                  <Pencil className="w-3 h-3" />
                                </button>
                                <button
                                  type="button"
                                  onClick={() => onDeleteCard(card.id)}
                                  className="p-1 rounded hover:bg-studio-crimson/20 text-studio-muted hover:text-studio-crimson"
                                >
                                  <Trash2 className="w-3 h-3" />
                                </button>
                              </div>
                            </div>

                            <h3 dir="auto" className="text-[13px] font-semibold text-studio-text leading-snug">
                              {card.title}
                            </h3>
                            <div className="mt-2 flex flex-wrap items-center gap-1.5">
                              {card.priority && <span className={`px-1.5 py-0.5 rounded text-[9px] font-semibold ${card.priority==="high"?"bg-rose-500/15 text-rose-300":card.priority==="low"?"bg-slate-500/15 text-slate-300":"bg-amber-500/15 text-amber-300"}`}>{card.priority==="high"?"עדיפות גבוהה":card.priority==="low"?"עדיפות נמוכה":"עדיפות בינונית"}</span>}
                              {card.dueDate && <span className="px-1.5 py-0.5 rounded text-[9px] bg-white/5 text-studio-muted">יעד: {card.dueDate}</span>}
                              {(card.labels||[]).map((label)=><span key={label} className="px-1.5 py-0.5 rounded text-[9px] bg-studio-accent/10 text-studio-accent">#{label}</span>)}
                            </div>

                            {card.body &&
                              (card.kind === "code" ? (
                                <pre
                                  dir="ltr"
                                  className="mt-2 p-2.5 rounded-lg bg-black/35 border border-white/10 font-mono text-[11px] text-studio-text/90 text-left overflow-x-auto ltr-isolate"
                                >
                                  <code>{card.body}</code>
                                </pre>
                              ) : (
                                <p
                                  dir="auto"
                                  className="mt-1.5 text-[12px] text-studio-muted leading-relaxed whitespace-pre-wrap"
                                >
                                  {card.body}
                                </p>
                              ))}
                          </div>
                        ))
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        {/* Collapsible Quick Code Chat */}
        {chatOpen && (
          <div className="w-[300px] shrink-0 glass-panel border-y-0 border-e-0 flex flex-col">
            <div className="h-12 px-4 border-b border-white/10 flex items-center text-[12.5px] font-semibold text-studio-text">
              {t("quickChat")}
            </div>
            <div ref={chatFeedRef} className="flex-1 overflow-y-auto p-3 space-y-2">
              {messages.length === 0 ? (
                <div className="p-4 text-center text-[12px] text-studio-subtle">{t("emptyChatHint")}</div>
              ) : (
                messages.map((m) => (
                  <div key={m.id} className="p-2.5 rounded-xl glass-card space-y-1">
                    <div className="font-mono text-[10px] text-studio-accent">{m.sender}</div>
                    {m.text && (
                      <p dir="auto" className="text-[12.5px] text-studio-text">
                        {m.text}
                      </p>
                    )}
                    {m.codeSnippet && (
                      <pre dir="ltr" className="p-2 rounded bg-black/30 border border-white/10 font-mono text-[10.5px] text-left overflow-x-auto ltr-isolate">
                        <code>{m.codeSnippet}</code>
                      </pre>
                    )}
                  </div>
                ))
              )}
            </div>
            <form
              onSubmit={(e) => {
                e.preventDefault();
                if (!chatText.trim()) return;
                onSendMessage(chatText.trim());
                setChatText("");
              }}
              className="p-2.5 border-t border-white/10 flex items-center gap-1.5"
            >
              <input
                type="text"
                dir="auto"
                value={chatText}
                onChange={(e) => setChatText(e.target.value)}
                placeholder={t("chatPlaceholder")}
                className="flex-1 h-8 px-2.5 rounded-lg bg-studio-surface/90 border border-white/10 text-[12px] text-studio-text outline-none focus:border-studio-accent"
              />
              <button
                type="submit"
                className="h-8 w-8 rounded-lg bg-studio-accent text-studio-accentInk flex items-center justify-center shrink-0"
              >
                <Send className="w-3.5 h-3.5" />
              </button>
            </form>
          </div>
        )}
      </div>
    );
  }
);
