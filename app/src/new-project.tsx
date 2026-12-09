import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, KINDS, type Kind } from "./api";
import { useApp } from "./app-context";
import { Dialog } from "./ui";

export function NewProjectDialog({ onClose, onStarted }: { onClose: () => void; onStarted: () => void }) {
  const { t, settings, fail, toast } = useApp();
  const [name, setName] = useState("MySomniumProject");
  const [parent, setParent] = useState(settings?.default_project_dir ?? "");
  const [kind, setKind] = useState<Kind>("world");
  const [busy, setBusy] = useState(false);
  const bad = /[\\/:*?"<>|]/.test(name) || !name.trim();

  const browse = async () => {
    const p = await open({ directory: true, multiple: false, defaultPath: parent || undefined });
    if (typeof p === "string") setParent(p);
  };
  const go = async () => {
    setBusy(true);
    try {
      await api.createFromSdk({ name: name.trim(), parent_dir: parent, kind });
      toast("info", t("new.started", { name: name.trim() }));
      onStarted(); onClose();
    } catch (e) { fail(e); setBusy(false); }
  };
  return (
    <Dialog title={t("new.title")} onClose={onClose}
      footer={<>
        <button className="btn" onClick={onClose}>{t("common.cancel")}</button>
        <button className="btn primary" disabled={bad || !parent || busy} onClick={go}>{t("common.create")}</button>
      </>}>
      <div className="stack">
        <div className="field">
          <label htmlFor="np-name">{t("new.name")}</label>
          <input id="np-name" className="input" value={name} onChange={(e) => setName(e.target.value)} aria-invalid={bad} />
          {bad && <span className="err">{t("err.bad_name")}</span>}
        </div>
        <div className="field">
          <label htmlFor="np-parent">{t("new.parent")}</label>
          <div className="cluster" style={{ flexWrap: "nowrap" }}>
            <input id="np-parent" className="input" style={{ flex: 1 }} value={parent} onChange={(e) => setParent(e.target.value)} />
            <button className="btn" onClick={browse}>{t("common.browse")}</button>
          </div>
        </div>
        <div className="field">
          <label htmlFor="np-kind">{t("new.type")}</label>
          <select id="np-kind" className="input" value={kind} onChange={(e) => setKind(e.target.value as Kind)}>
            {KINDS.map((k) => <option key={k} value={k}>{t(`kind.${k}`)}</option>)}
          </select>
        </div>
        <p className="muted">{t("new.hint")}</p>
      </div>
    </Dialog>
  );
}
