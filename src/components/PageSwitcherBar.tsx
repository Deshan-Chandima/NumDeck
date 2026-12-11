import { useState } from "react";
import { Plus, Pencil, Trash2, ArrowLeft, ArrowRight, Check, X } from "lucide-react";
import type { DeckPage } from "../types/numdeck";

interface PageSwitcherBarProps {
  pages: DeckPage[];
  activeIndex: number;
  onSelectPage: (index: number) => void;
  onAddPage: (name: string) => Promise<void>;
  onRenamePage: (pageId: string, name: string) => Promise<void>;
  onDeletePage: (pageId: string) => Promise<void>;
  onReorderPages: (orderedIds: string[]) => Promise<void>;
}

export default function PageSwitcherBar({
  pages,
  activeIndex,
  onSelectPage,
  onAddPage,
  onRenamePage,
  onDeletePage,
  onReorderPages,
}: PageSwitcherBarProps) {
  const [adding, setAdding] = useState(false);
  const [newName, setNewName] = useState("");
  const [renamingId, setRenamingId] = useState<string | null>(null);
  const [renameValue, setRenameValue] = useState("");

  const activePage = pages[activeIndex];

  const handleAdd = async () => {
    if (!newName.trim()) return;
    await onAddPage(newName.trim());
    setNewName("");
    setAdding(false);
  };

  const handleRenameSubmit = async () => {
    if (!renamingId || !renameValue.trim()) return;
    await onRenamePage(renamingId, renameValue.trim());
    setRenamingId(null);
  };

  const moveActive = async (delta: -1 | 1) => {
    const target = activeIndex + delta;
    if (target < 0 || target >= pages.length) return;
    const ids = pages.map((p) => p.id);
    const [moved] = ids.splice(activeIndex, 1);
    ids.splice(target, 0, moved);
    await onReorderPages(ids);
  };

  return (
    <div className="flex flex-wrap items-center justify-between gap-2 rounded-2xl border border-deck-border bg-deck-surface/90 px-3 py-2">
      {/* Page Tabs */}
      <div className="flex flex-wrap items-center gap-1.5">
        {pages.map((page, idx) => {
          const isActive = idx === activeIndex;
          if (renamingId === page.id) {
            return (
              <div key={page.id} className="flex items-center gap-1">
                <input
                  type="text"
                  autoFocus
                  value={renameValue}
                  onChange={(e) => setRenameValue(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") handleRenameSubmit();
                    if (e.key === "Escape") setRenamingId(null);
                  }}
                  className="w-32 rounded-lg border border-indigo-500 bg-deck-card px-2.5 py-1 text-xs text-white focus:outline-none"
                />
                <button
                  type="button"
                  onClick={handleRenameSubmit}
                  className="rounded-md bg-emerald-600 p-1 text-white hover:bg-emerald-500"
                >
                  <Check className="h-3.5 w-3.5" />
                </button>
                <button
                  type="button"
                  onClick={() => setRenamingId(null)}
                  className="rounded-md bg-slate-700 p-1 text-slate-200 hover:bg-slate-600"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </div>
            );
          }

          return (
            <button
              key={page.id}
              type="button"
              onClick={() => onSelectPage(idx)}
              className={`rounded-xl px-3.5 py-1.5 text-xs font-semibold transition ${
                isActive
                  ? "bg-indigo-600 text-white shadow-md shadow-indigo-500/20"
                  : "bg-deck-card/70 text-slate-300 hover:bg-deck-card hover:text-white"
              }`}
            >
              {page.name}
            </button>
          );
        })}

        {adding ? (
          <div className="flex items-center gap-1">
            <input
              type="text"
              autoFocus
              value={newName}
              onChange={(e) => setNewName(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") handleAdd();
                if (e.key === "Escape") {
                  setAdding(false);
                  setNewName("");
                }
              }}
              placeholder="Page name..."
              className="w-32 rounded-lg border border-indigo-500 bg-deck-card px-2.5 py-1 text-xs text-white focus:outline-none"
            />
            <button
              type="button"
              onClick={handleAdd}
              className="rounded-md bg-indigo-600 p-1 text-white hover:bg-indigo-500"
            >
              <Check className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              onClick={() => {
                setAdding(false);
                setNewName("");
              }}
              className="rounded-md bg-slate-700 p-1 text-slate-200 hover:bg-slate-600"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        ) : (
          <button
            type="button"
            onClick={() => setAdding(true)}
            className="inline-flex items-center gap-1 rounded-xl border border-dashed border-deck-border px-2.5 py-1.5 text-xs font-medium text-slate-400 transition hover:border-indigo-500 hover:text-indigo-300"
          >
            <Plus className="h-3.5 w-3.5" />
            Add Page
          </button>
        )}
      </div>

      {/* Active Page Controls */}
      {activePage && (
        <div className="flex items-center gap-1">
          <button
            type="button"
            title="Move Page Left"
            disabled={activeIndex === 0}
            onClick={() => moveActive(-1)}
            className="rounded-lg p-1.5 text-slate-400 transition hover:bg-deck-card hover:text-slate-100 disabled:opacity-30"
          >
            <ArrowLeft className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            title="Move Page Right"
            disabled={activeIndex === pages.length - 1}
            onClick={() => moveActive(1)}
            className="rounded-lg p-1.5 text-slate-400 transition hover:bg-deck-card hover:text-slate-100 disabled:opacity-30"
          >
            <ArrowRight className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            title="Rename Active Page"
            onClick={() => {
              setRenamingId(activePage.id);
              setRenameValue(activePage.name);
            }}
            className="rounded-lg p-1.5 text-slate-400 transition hover:bg-deck-card hover:text-slate-100"
          >
            <Pencil className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            title="Delete Active Page"
            disabled={pages.length <= 1}
            onClick={() => onDeletePage(activePage.id)}
            className="rounded-lg p-1.5 text-slate-400 transition hover:bg-rose-500/15 hover:text-rose-300 disabled:opacity-30"
          >
            <Trash2 className="h-3.5 w-3.5" />
          </button>
        </div>
      )}
    </div>
  );
}
