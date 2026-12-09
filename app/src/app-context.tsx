import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { api, asErr, onTask, type Settings, type TaskEvent } from "./api";
import { makeT, resolveLang, type Lang, type TKey } from "./i18n";
import { Dialog } from "./ui";

export interface Toast { id: number; kind: "info" | "ok" | "err"; text: string }
interface Ctx {
  lang: Lang; t: ReturnType<typeof makeT>; settings: Settings | null;
  saveSettings: (s: Settings) => Promise<void>;
  tasks: TaskEvent[]; toast: (kind: Toast["kind"], text: string) => void;
  fail: (e: unknown) => void; ask: (message: string, confirmLabel: string) => Promise<boolean>;
  reloadKey: number; bump: () => void;
}
const C = createContext<Ctx>(null as unknown as Ctx);
export const useApp = () => useContext(C);

export function AppProvider({ children }: { children: ReactNode }) {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [tasks, setTasks] = useState<TaskEvent[]>([]);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [reloadKey, setReload] = useState(0);
  const [dlg, setDlg] = useState<{ message: string; label: string; done: (v: boolean) => void } | null>(null);
  const seq = useRef(0);
  const lang = resolveLang(settings?.language ?? "auto");
  const t = useMemo(() => makeT(lang), [lang]);

  useEffect(() => { api.getSettings().then(setSettings).catch(() => setSettings(null)); }, []);
  useEffect(() => {
    const th = settings?.theme ?? "system";
    if (th === "system") document.documentElement.removeAttribute("data-theme");
    else document.documentElement.setAttribute("data-theme", th);
    document.documentElement.lang = lang;
  }, [settings?.theme, lang]);

  const toast = useCallback((kind: Toast["kind"], text: string) => {
    const id = ++seq.current;
    setToasts((x) => [...x, { id, kind, text }]);
    setTimeout(() => setToasts((x) => x.filter((m) => m.id !== id)), kind === "err" ? 9000 : 4500);
  }, []);
  const bump = useCallback(() => setReload((n) => n + 1), []);

  const fail = useCallback((e: unknown) => {
    const { code, message } = asErr(e);
    const tr = makeT(lang);
    // Backend messages look like "conflict: project_open" or "not_a_unity_project": try the bare key first.
    const bare = message.replace(/^(conflict|not found): /, "");
    for (const k of [`err.${bare}`, `err.${code}`] as TKey[]) {
      const text = tr(k, { m: message });
      if (text !== k && k !== "err.other") { toast("err", text); return; }
    }
    toast("err", tr("err.other", { m: message }));
  }, [lang, toast]);

  useEffect(() => {
    const un = onTask((e) => {
      setTasks((prev) => {
        const i = prev.findIndex((x) => x.id === e.id);
        if (i < 0) return [e, ...prev];
        const n = prev.slice(); n[i] = e; return n;
      });
      if (e.state === "done") { bump(); toast("ok", `${e.title}: ${t("task.state.done")}`); }
      if (e.state === "failed" && e.error) fail(e.error);
    });
    return () => { un.then((f) => f()); };
  }, [bump, fail, t, toast]);

  const saveSettings = useCallback(async (s: Settings) => { await api.saveSettings(s); setSettings(s); }, []);
  const ask = useCallback((message: string, label: string) => new Promise<boolean>((res) => setDlg({ message, label, done: res })), []);

  const value: Ctx = { lang, t, settings, saveSettings, tasks, toast, fail, ask, reloadKey, bump };
  return (
    <C.Provider value={value}>
      {children}
      <div className="toasts" role="status" aria-live="polite">
        {toasts.map((m) => (
          <div key={m.id} className={`toast ${m.kind}`}><div className="t">{m.text}</div></div>
        ))}
      </div>
      {dlg && (
        <Dialog title={dlg.label} onClose={() => { dlg.done(false); setDlg(null); }}
          footer={<>
            <button className="btn" onClick={() => { dlg.done(false); setDlg(null); }}>{t("common.cancel")}</button>
            <button className="btn primary" autoFocus onClick={() => { dlg.done(true); setDlg(null); }}>{dlg.label}</button>
          </>}>
          <p>{dlg.message}</p>
        </Dialog>
      )}
    </C.Provider>
  );
}
