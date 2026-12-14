import { Check, Code2, Copy, FileCode2, History, Pencil, Plus, Search, Terminal, Trash2 } from "lucide-react";
import React, { useEffect, useMemo, useRef, useState } from "react";
import { useI18n } from "../../i18n/useI18n";
import { VaultSnippet } from "../../types/studio";

interface CodeVaultViewProps {
  snippets: VaultSnippet[];
  username: string;
  onUpsertSnippet: (snippet: VaultSnippet) => void;
  onDeleteSnippet: (id: string) => void;
}

const LANGUAGES = ["ts", "js", "bash", "powershell", "json", "sql", "css", "python"];
type VaultVersion = VaultSnippet & { versionId: string; savedAt: number };
const VERSION_KEY = "ra_studio_vault_versions_v1";

export const CodeVaultView: React.FC<CodeVaultViewProps> = React.memo(
  ({ snippets, username, onUpsertSnippet, onDeleteSnippet }) => {
    const { t } = useI18n();
    const [search, setSearch] = useState("");
    const [filterKind, setFilterKind] = useState<"all" | "code" | "command" | "template">("all");
    const [composerOpen, setComposerOpen] = useState(false);
    const [editingId, setEditingId] = useState<string | null>(null);

    const [title, setTitle] = useState("");
    const [kind, setKind] = useState<"code" | "command" | "template">("command");
    const [language, setLanguage] = useState("powershell");
    const [content, setContent] = useState("");
    const [copiedId, setCopiedId] = useState<string | null>(null);
    const previousSnippets = useRef<VaultSnippet[]>(snippets);
    const [versions, setVersions] = useState<Record<string, VaultVersion[]>>(() => { try { return JSON.parse(localStorage.getItem(VERSION_KEY) || "{}") as Record<string, VaultVersion[]>; } catch { return {}; } });
    const [historyFor, setHistoryFor] = useState<string | null>(null);
    useEffect(() => {
      const next = { ...versions }; let changed = false;
      for (const current of snippets) {
        const old = previousSnippets.current.find((item) => item.id === current.id);
        if (old && (old.content !== current.content || old.title !== current.title || old.language !== current.language)) {
          const list = next[current.id] || [];
          if (!list.length || list[list.length - 1].content !== old.content || list[list.length - 1].updatedAt !== old.updatedAt) {
            next[current.id] = [...list, { ...old, versionId: `v-${old.updatedAt}-${list.length + 1}`, savedAt: Date.now() }].slice(-30); changed = true;
          }
        }
      }
      previousSnippets.current = snippets;
      if (changed) { setVersions(next); try { localStorage.setItem(VERSION_KEY, JSON.stringify(next)); } catch { /* preserve the current view if storage is full */ } }
    }, [snippets]);

    const filtered = useMemo(() => {
      const q = search.trim().toLowerCase();
      return snippets.filter((item) => {
        if (filterKind !== "all" && item.kind !== filterKind) return false;
        if (!q) return true;
        return (
          item.title.toLowerCase().includes(q) ||
          item.content.toLowerCase().includes(q) ||
          item.language.toLowerCase().includes(q)
        );
      });
    }, [filterKind, search, snippets]);

    const handleCreate = (e: React.FormEvent) => {
      e.preventDefault();
      if (!title.trim() || !content.trim()) return;
      onUpsertSnippet({
        id: editingId || `vault-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
        title: title.trim(),
        kind,
        language,
        content: content.trim(),
        author: username,
        updatedAt: Date.now(),
      });
      setTitle("");
      setContent("");
      setEditingId(null);
      setComposerOpen(false);
    };

    const handleEdit = (item: VaultSnippet) => {
      setEditingId(item.id);
      setTitle(item.title);
      setKind(item.kind);
      setLanguage(item.language);
      setContent(item.content);
      setComposerOpen(true);
    };

    const handleCopy = async (item: VaultSnippet) => {
      await navigator.clipboard.writeText(item.content);
      setCopiedId(item.id);
      window.setTimeout(() => setCopiedId((curr) => (curr === item.id ? null : curr)), 1500);
    };

    return (
      <div className="h-full overflow-y-auto p-6 space-y-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h1 className="text-[18px] font-semibold text-studio-text">{t("vaultTitle")}</h1>
            <p className="text-[13px] text-studio-muted mt-0.5">{t("vaultSubtitle")}</p>
          </div>

          <button
            type="button"
            onClick={() => setComposerOpen((prev) => !prev)}
            className="h-9 px-3.5 rounded-xl bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk text-[12.5px] font-semibold flex items-center gap-1.5 transition-colors"
          >
            <Plus className="w-4 h-4" />
            <span>{t("vaultNewItem")}</span>
          </button>
        </div>

        <div className="rounded-xl border border-studio-accent/25 bg-studio-accent/5 px-4 py-3 text-[12px] leading-relaxed text-studio-muted">
          <span className="font-semibold text-studio-text">{t("vaultGuideTitle")}</span> {t("vaultGuideBody")}
          <ol className="mt-2 ml-4 list-decimal space-y-1 text-[11.5px]">
            <li>Select <strong>New Item</strong> to save a reusable command, code snippet, or template.</li>
            <li>Give it a clear title, choose its type and language, then paste the content and save.</li>
            <li>Use the search box and type filters to find saved items; select <strong>Copy</strong> to copy the full content.</li>
            <li>Use the delete action only when you no longer need an item.</li>
          </ol>
          <p className="mt-2 text-[11px] text-studio-subtle">Treat saved commands as executable code: review them before running, especially commands copied from teammates.</p>
        </div>

        {/* Add New Snippet Form */}
        {composerOpen && (
          <form onSubmit={handleCreate} className="p-4 rounded-2xl glass-panel space-y-3">
            <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
              <input
                type="text"
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                placeholder={t("vaultTitlePlaceholder")}
                className="sm:col-span-2 h-9 px-3 rounded-xl glass-card text-[13px] text-studio-text outline-none focus:border-studio-accent"
              />
              <div className="flex gap-2">
                <select
                  value={kind}
                  onChange={(e) => setKind(e.target.value as "code" | "command" | "template")}
                  className="flex-1 h-9 px-2.5 rounded-xl bg-studio-surface border border-white/15 text-[12px] text-studio-text outline-none"
                >
                  <option value="command">{t("vaultKindCommand")}</option>
                  <option value="code">{t("vaultKindCode")}</option>
                  <option value="template">{t("vaultKindTemplate")}</option>
                </select>
                <select
                  value={language}
                  onChange={(e) => setLanguage(e.target.value)}
                  className="w-24 h-9 px-2 rounded-xl bg-studio-surface border border-white/15 font-mono text-[11.5px] text-studio-text outline-none ltr-isolate"
                >
                  {LANGUAGES.map((lang) => (
                    <option key={lang} value={lang}>
                      {lang}
                    </option>
                  ))}
                </select>
              </div>
            </div>

            <textarea
              dir="ltr"
              rows={4}
              value={content}
              onChange={(e) => setContent(e.target.value)}
              placeholder={t("vaultBodyPlaceholder")}
              className="w-full p-3 rounded-xl bg-black/30 border border-white/10 font-mono text-[12px] text-studio-text outline-none focus:border-studio-accent resize-y"
            />

            <div className="flex justify-end gap-2">
              <button
                type="button"
                onClick={() => { setComposerOpen(false); setEditingId(null); setTitle(""); setContent(""); }}
                className="h-8 px-3 rounded-lg glass-card text-[12px] text-studio-muted hover:text-studio-text"
              >
                {t("cancel")}
              </button>
              <button
                type="submit"
                className="h-8 px-4 rounded-lg bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk text-[12px] font-semibold"
              >
                {t("vaultSaveItem")}
              </button>
            </div>
          </form>
        )}

        {/* Filter & Search Bar */}
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-1.5">
            {(["all", "command", "code", "template"] as const).map((k) => (
              <button
                key={k}
                type="button"
                onClick={() => setFilterKind(k)}
                className={`h-8 px-3 rounded-lg text-[12px] font-medium border transition-colors ${
                  filterKind === k
                    ? "bg-studio-accent/15 border-studio-accent/50 text-studio-accent"
                    : "glass-card text-studio-muted hover:text-studio-text"
                }`}
              >
                {k === "all"
                  ? t("vaultFilterAll")
                  : k === "command"
                  ? t("vaultKindCommand")
                  : k === "code"
                  ? t("vaultKindCode")
                  : t("vaultKindTemplate")}
              </button>
            ))}
          </div>

          <div className="relative w-full sm:w-64">
            <Search className="w-3.5 h-3.5 text-studio-subtle absolute top-1/2 -translate-y-1/2 start-3" />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder={t("vaultSearchPlaceholder")}
              className="w-full h-8 ps-8 pe-3 rounded-lg glass-card text-[12px] text-studio-text outline-none focus:border-studio-accent"
            />
          </div>
        </div>

        {/* Snippets Grid */}
        {filtered.length === 0 ? (
          <div className="py-16 rounded-2xl glass-panel text-center space-y-2">
            <Code2 className="w-8 h-8 text-studio-accent/70 mx-auto" />
            <div className="text-[14px] font-semibold text-studio-text">{t("vaultEmptyTitle")}</div>
            <p className="text-[12.5px] text-studio-muted max-w-md mx-auto">
              {t("vaultEmptyDesc")}
            </p>
          </div>
        ) : (
          <div className="grid grid-cols-1 lg:grid-cols-2 gap-3.5">
            {filtered.map((item) => (
              <div
                key={item.id}
                className="rounded-2xl glass-panel p-4 flex flex-col justify-between gap-3"
              >
                <div className="flex items-start justify-between gap-2">
                  <div className="flex items-center gap-2 min-w-0">
                    {item.kind === "command" ? (
                      <Terminal className="w-4 h-4 text-studio-accent shrink-0" />
                    ) : (
                      <FileCode2 className="w-4 h-4 text-studio-accent shrink-0" />
                    )}
                    <div className="min-w-0">
                      <div className="text-[13.5px] font-semibold text-studio-text truncate">
                        {item.title}
                      </div>
                      <div className="text-[11px] text-studio-subtle">{item.author}</div>
                    </div>
                  </div>

                  <div className="flex items-center gap-1.5 shrink-0">
                    <span className="font-mono text-[10px] uppercase px-1.5 py-0.5 rounded bg-white/[0.06] text-studio-accent ltr-isolate">
                      {item.language}
                    </span>
                    <button type="button" onClick={() => handleEdit(item)} title="Edit snippet" className="h-7 w-7 rounded-lg glass-card text-studio-muted hover:text-studio-accent flex items-center justify-center"><Pencil className="w-3 h-3"/></button>
                    <button type="button" onClick={() => setHistoryFor(item.id)} title="Version history" className="h-7 px-2 rounded-lg glass-card hover:border-studio-accent/50 text-[11px] text-studio-muted flex items-center gap-1"><History className="w-3 h-3"/><span>{(versions[item.id] || []).length}</span></button>
                    <button
                      type="button"
                      onClick={() => void handleCopy(item)}
                      className="h-7 px-2.5 rounded-lg glass-card hover:border-studio-accent/50 text-[11px] font-medium text-studio-text flex items-center gap-1 transition-colors"
                    >
                      {copiedId === item.id ? (
                        <>
                          <Check className="w-3 h-3 text-studio-emerald" />
                          <span className="text-studio-emerald">{t("copiedLabel")}</span>
                        </>
                      ) : (
                        <>
                          <Copy className="w-3 h-3" />
                          <span>{t("copyLabel")}</span>
                        </>
                      )}
                    </button>
                    <button
                      type="button"
                      onClick={() => onDeleteSnippet(item.id)}
                      className="h-7 w-7 rounded-lg hover:bg-studio-crimson/15 text-studio-subtle hover:text-studio-crimson flex items-center justify-center transition-colors"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                </div>

                <pre
                  dir="ltr"
                  className="p-3 rounded-xl bg-black/35 border border-white/[0.08] font-mono text-[11.5px] text-slate-200 overflow-x-auto max-h-44 whitespace-pre-wrap break-all"
                >
                  {item.content}
                </pre>
              </div>
            ))}
          </div>
        )}
      {historyFor && (
        <div className="fixed inset-0 z-[90] bg-black/65 flex items-center justify-center p-4" onMouseDown={(e)=>{if(e.target===e.currentTarget)setHistoryFor(null);}}>
          <section className="w-full max-w-2xl max-h-[80vh] overflow-y-auto rounded-2xl border border-studio-accent/30 bg-[#111820] p-5 space-y-3">
            <div className="flex items-center justify-between"><h2 className="text-sm font-semibold text-studio-text">Version history</h2><button onClick={()=>setHistoryFor(null)} className="text-xs text-studio-muted">Close</button></div>
            {(versions[historyFor] || []).length === 0 ? <p className="text-xs text-studio-muted">No previous versions recorded yet. Future edits will appear here.</p> :
              [...(versions[historyFor] || [])].reverse().map((version)=>(
                <div key={version.versionId} className="rounded-xl border border-white/10 p-3 space-y-2">
                  <div className="flex items-center justify-between gap-2"><div><div className="text-xs font-semibold text-studio-text">{version.title}</div><div className="text-[10px] text-studio-muted">{new Date(version.savedAt).toLocaleString()} · {version.language}</div></div>
                    <button onClick={()=>{onUpsertSnippet({...version,id:historyFor!,updatedAt:Date.now()});setHistoryFor(null);}} className="px-3 py-1.5 rounded-lg bg-studio-accent/15 text-studio-accent text-[11px]">Restore this version</button>
                  </div>
                  <pre dir="ltr" className="max-h-28 overflow-auto whitespace-pre-wrap break-all rounded-lg bg-black/30 p-2 text-[10px] text-slate-300">{version.content}</pre>
                </div>
              ))}
          </section>
        </div>
      )}
      </div>
    );
  }
);
