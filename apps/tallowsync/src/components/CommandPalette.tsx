/**
 * CommandPalette — Ctrl+K command palette with fuzzy search.
 * Every single app action is available here.
 */
import { useState, useEffect, useRef, useMemo, useCallback } from "react";

export interface Command {
  id: string;
  label: string;
  description: string;
  category: string;
  shortcut?: string;
  action: () => void;
}

interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
  commands: Command[];
}

export function CommandPalette({ open, onClose, commands: cmds }: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (open) {
      setQuery("");
      setSelected(0);
      setTimeout(() => inputRef.current?.focus(), 50);
    }
  }, [open]);

  const filtered = useMemo(() => {
    if (!query.trim()) return cmds;
    const q = query.toLowerCase();
    return cmds.filter(
      (c) =>
        c.label.toLowerCase().includes(q) ||
        c.description.toLowerCase().includes(q) ||
        c.category.toLowerCase().includes(q)
    );
  }, [query, cmds]);

  // Keep selected in bounds
  useEffect(() => {
    if (selected >= filtered.length) setSelected(Math.max(0, filtered.length - 1));
  }, [filtered.length, selected]);

  // Scroll selected into view — find the actual item element by data attribute
  useEffect(() => {
    if (listRef.current) {
      const el = listRef.current.querySelector(`[data-idx="${selected}"]`) as HTMLElement;
      if (el) el.scrollIntoView({ block: "nearest", behavior: "smooth" });
    }
  }, [selected]);

  const execute = useCallback(
    (cmd: Command) => {
      onClose();
      // Delay to let dialog close animation finish
      setTimeout(() => cmd.action(), 50);
    },
    [onClose]
  );

  const handleKeyDown = useCallback(
    (e: React.KeyboardEvent) => {
      if (e.key === "Escape") { onClose(); return; }
      if (e.key === "ArrowDown") { e.preventDefault(); setSelected((s) => Math.min(s + 1, filtered.length - 1)); return; }
      if (e.key === "ArrowUp") { e.preventDefault(); setSelected((s) => Math.max(s - 1, 0)); return; }
      if (e.key === "PageDown") { e.preventDefault(); setSelected((s) => Math.min(s + 8, filtered.length - 1)); return; }
      if (e.key === "PageUp") { e.preventDefault(); setSelected((s) => Math.max(s - 8, 0)); return; }
      if (e.key === "Home") { e.preventDefault(); setSelected(0); return; }
      if (e.key === "End") { e.preventDefault(); setSelected(filtered.length - 1); return; }
      if (e.key === "Enter" && filtered[selected]) { execute(filtered[selected]); return; }
    },
    [filtered, selected, execute, onClose]
  );

  if (!open) return null;

  // Group by category
  const categories = new Map<string, Command[]>();
  for (const cmd of filtered) {
    const list = categories.get(cmd.category) || [];
    list.push(cmd);
    categories.set(cmd.category, list);
  }

  let globalIndex = 0;

  return (
    <div className="cp-overlay" onClick={onClose}>
      <div className="cp-dialog" onClick={(e) => e.stopPropagation()} onKeyDown={handleKeyDown}>
        <div className="cp-search-wrap">
          <svg className="cp-search-icon" width="16" height="16" viewBox="0 0 16 16" fill="none">
            <circle cx="7" cy="7" r="5" stroke="currentColor" strokeWidth="1.5"/>
            <path d="M11 11l3 3" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round"/>
          </svg>
          <input
            ref={inputRef}
            className="cp-search"
            value={query}
            onChange={(e) => { setQuery(e.target.value); setSelected(0); }}
            placeholder="Type a command..."
            spellCheck={false}
          />
          <kbd className="cp-kbd">ESC</kbd>
        </div>

        <div className="cp-list" ref={listRef}>
          {filtered.length === 0 && (
            <div className="cp-empty">No commands match "{query}"</div>
          )}
          {[...categories.entries()].map(([cat, items]) => (
            <div key={cat}>
              <div className="cp-category">{cat}</div>
              {items.map((cmd) => {
                const idx = globalIndex++;
                return (
                  <div
                    key={cmd.id}
                    data-idx={idx}
                    className={`cp-item${idx === selected ? " selected" : ""}`}
                    onMouseEnter={() => setSelected(idx)}
                    onClick={() => execute(cmd)}
                  >
                    <div className="cp-item-main">
                      <span className="cp-item-label">{cmd.label}</span>
                      <span className="cp-item-desc">{cmd.description}</span>
                    </div>
                    {cmd.shortcut && <kbd className="cp-shortcut">{cmd.shortcut}</kbd>}
                  </div>
                );
              })}
            </div>
          ))}
        </div>

        <div className="cp-footer">
          <span><kbd>↑↓</kbd> Navigate</span>
          <span><kbd>↵</kbd> Execute</span>
          <span><kbd>Esc</kbd> Close</span>
        </div>
      </div>
    </div>
  );
}
