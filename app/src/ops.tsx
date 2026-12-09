import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, type Project } from "./api";
import { useApp } from "./app-context";
import { Dialog } from "./ui";

type Mode = "copy" | "move" | "rename";
const dirOf = (p: string) => p.replace(/[\\/][^\\/]*$/, "");

export default function OpsDialog({ mode, p, onClose, onDone }: { mode: Mode; p: Project; onClose: () => void; onDone: (toDownloads: boolean) => void }) {
  const { t, fail, toast, settings } = useApp();
  const [name, setName] = useState(mode === "copy" ? `${p.name}-copy` : p.name);
  const [parent, setParent] = useState(mode === "copy" ? settings?.default_project_dir ?? dirOf(p.path) : dirOf(p.path));
  const bad = mode !== "move" && (/[\\/:*?"<>|]/.test(name) || !name.trim());
  const browse = async () => { const d = await open({ directory: true, multiple: false, defaultPath: parent || undefined }); if (typeof d === "string") setParent(d); };
  const go = async () => {
    try {
      if (mode === "rename") await api.renameProjectFolder(p.id, name.trim());
      else if (mode === "move") await api.moveProject(p.id, parent);
      else { await api.copyProject(p.id, parent, name.trim()); toast("info", t("ops.copyStarted", { name: p.name })); }
      if (mode !== "copy") toast("info", t("ops.done"));
      onDone(mode === "copy");
    } catch (e) { fail(e); }
  };
  const title = mode === "copy" ? t("ops.copyTitle") : mode === "move" ? t("ops.moveTitle") : t("ops.renameTitle");
  const hint = mode === "copy" ? t("ops.copyHint") : mode === "move" ? t("ops.moveHint") : t("ops.renameHint");
  const label = mode === "copy" ? t("ops.copy") : mode === "move" ? t("ops.move") : t("ops.rename");
  return (
    <Dialog title={title} onClose={onClose}
      footer={<><button className="btn" onClick={onClose}>{t("common.cancel")}</button><button className="btn primary" disabled={bad || (mode !== "rename" && !parent)} onClick={go}>{label.replace("…", "")}</button></>}>
      <div className="stack">
        {mode !== "move" && <div className="field"><label htmlFor="op-name">{t("ops.newName")}</label>
          <input id="op-name" className="input" value={name} onChange={(e) => setName(e.target.value)} aria-invalid={bad} />
          {bad && <span className="err">{t("err.bad_name")}</span>}</div>}
        {mode !== "rename" && <div className="field"><label htmlFor="op-parent">{t("ops.parent")}</label>
          <div className="cluster" style={{ flexWrap: "nowrap" }}>
            <input id="op-parent" className="input" style={{ flex: 1 }} value={parent} onChange={(e) => setParent(e.target.value)} />
            <button className="btn" onClick={browse}>{t("common.browse")}</button></div></div>}
        <p className="muted">{hint}</p>
      </div>
    </Dialog>
  );
}
