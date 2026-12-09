import { useEffect, useRef, type ReactNode } from "react";

export function Badge({ tone, children, title }: { tone?: "ok" | "warn" | "err" | "accent"; children: ReactNode; title?: string }) {
  return <span className={`badge ${tone ?? ""}`} title={title}>{children}</span>;
}

export function Progress({ pct }: { pct: number | null }) {
  return (
    <div className={`progress ${pct == null ? "indet" : ""}`} role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={pct ?? undefined}>
      <i style={pct == null ? undefined : { width: `${Math.max(0, Math.min(100, pct))}%` }} />
    </div>
  );
}

export function Dialog({ title, children, footer, onClose }: { title: string; children: ReactNode; footer?: ReactNode; onClose: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const prev = document.activeElement as HTMLElement | null;
    const first = ref.current?.querySelector<HTMLElement>("input,select,button.primary,button");
    first?.focus();
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") { e.stopPropagation(); onClose(); }
      if (e.key === "Tab" && ref.current) {
        const f = [...ref.current.querySelectorAll<HTMLElement>("input,select,button:not(:disabled)")];
        if (!f.length) return;
        const a = f[0], z = f[f.length - 1];
        if (e.shiftKey && document.activeElement === a) { e.preventDefault(); z.focus(); }
        else if (!e.shiftKey && document.activeElement === z) { e.preventDefault(); a.focus(); }
      }
    };
    document.addEventListener("keydown", key, true);
    return () => { document.removeEventListener("keydown", key, true); prev?.focus(); };
  }, [onClose]);
  return (
    <div className="dialog-bg" onMouseDown={(e) => { if (e.target === e.currentTarget) onClose(); }}>
      <div className="dialog" role="dialog" aria-modal="true" aria-label={title} ref={ref}>
        <header>{title}</header>
        <div className="body">{children}</div>
        {footer && <footer>{footer}</footer>}
      </div>
    </div>
  );
}

export interface MenuItem { label: string; onClick: () => void; danger?: boolean; sep?: boolean }
export function ContextMenu({ x, y, items, onClose }: { x: number; y: number; items: MenuItem[]; onClose: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    ref.current?.querySelector<HTMLElement>("button")?.focus();
    const away = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) onClose(); };
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        const b = [...(ref.current?.querySelectorAll<HTMLElement>("button") ?? [])];
        const i = b.indexOf(document.activeElement as HTMLElement);
        b[(i + (e.key === "ArrowDown" ? 1 : b.length - 1)) % b.length]?.focus();
      }
    };
    document.addEventListener("mousedown", away); document.addEventListener("keydown", key);
    return () => { document.removeEventListener("mousedown", away); document.removeEventListener("keydown", key); };
  }, [onClose]);
  const left = Math.min(x, window.innerWidth - 210), top = Math.min(y, window.innerHeight - items.length * 32 - 16);
  return (
    <div className="ctx" ref={ref} style={{ left, top }} role="menu">
      {items.map((it, i) => it.sep ? <hr key={i} /> : (
        <button key={i} role="menuitem" className={it.danger ? "danger" : ""} style={it.danger ? { color: "var(--err)" } : undefined}
          onClick={() => { onClose(); it.onClick(); }}>{it.label}</button>
      ))}
    </div>
  );
}

export function Seg<T extends string>({ value, options, onChange, label }: { value: T; options: { v: T; label: string }[]; onChange: (v: T) => void; label: string }) {
  return (
    <div className="seg" role="group" aria-label={label}>
      {options.map((o) => <button key={o.v} aria-pressed={value === o.v} onClick={() => onChange(o.v)}>{o.label}</button>)}
    </div>
  );
}

export function Empty({ title, body, children }: { title: string; body?: string; children?: ReactNode }) {
  return <div className="empty"><h2>{title}</h2>{body && <p className="muted">{body}</p>}{children}</div>;
}
