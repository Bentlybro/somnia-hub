import { useCallback, useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { RefreshCw, ShieldCheck, ArchiveRestore, Trash2 } from "lucide-react";
import { api, type BackupInfo } from "../api";
import { useApp } from "../app-context";
import { ago, bytes } from "../format";
import { Badge, Dialog, Empty } from "../ui";

export default function Backups({ goDownloads }: { goDownloads: () => void }) {
  const { t, lang, fail, toast, ask, reloadKey, bump, settings } = useApp();
  const [items, setItems] = useState<BackupInfo[] | null>(null);
  const [restoring, setRestoring] = useState<BackupInfo | null>(null);
  const load = useCallback(() => api.listBackups().then(setItems).catch((e) => { fail(e); setItems([]); }), [fail]);
  useEffect(() => { load(); }, [load, reloadKey]);

  const verify = (b: BackupInfo) => api.verifyBackup(b.path).then(goDownloads).catch(fail);
  const del = async (b: BackupInfo) => {
    if (await ask(t("backups.confirmDelete", { name: b.file_name }), t("backups.delete"))) api.deleteBackup(b.path).then(bump).catch(fail);
  };
  return (
    <>
      <div className="page-head">
        <h1>{t("backups.title")}</h1>
        <button className="btn" onClick={load}><RefreshCw size={15} />{t("common.refresh")}</button>
      </div>
      <div className="page-body">
        {items === null ? null : items.length === 0 ? <Empty title={t("backups.empty")} /> : (
          <div className="card" style={{ overflow: "auto" }}>
            <table className="table">
              <thead><tr><th>{t("backups.col.project")}</th><th>{t("backups.col.created")}</th><th>{t("backups.col.size")}</th><th>{t("backups.col.files")}</th><th>{t("backups.col.reason")}</th><th /></tr></thead>
              <tbody>
                {items.map((b) => (
                  <tr key={b.path}>
                    <td><div style={{ fontWeight: 600 }}>{b.manifest?.project_name ?? b.file_name}</div>
                      <div className="muted truncate" style={{ fontSize: "var(--fs-sm)" }} title={b.manifest ? t("backups.excluded", { list: b.manifest.excluded.join(", ") }) : ""}>{b.file_name}</div></td>
                    <td>{ago(b.manifest?.created_at, lang)}</td>
                    <td>{bytes(b.zip_bytes)}</td>
                    <td>{b.manifest?.file_count ?? "–"}</td>
                    <td><Badge>{b.manifest?.reason === "manual" ? t("backups.reason.manual") : b.manifest?.reason ?? t("backups.noManifest")}</Badge></td>
                    <td>
                      <div className="row-actions">
                        <button className="btn icon ghost" title={t("backups.verify")} aria-label={t("backups.verify")} onClick={() => verify(b)}><ShieldCheck size={15} /></button>
                        <button className="btn icon ghost" title={t("backups.restore")} aria-label={t("backups.restore")} onClick={() => setRestoring(b)}><ArchiveRestore size={15} /></button>
                        <button className="btn icon ghost" title={t("backups.delete")} aria-label={t("backups.delete")} onClick={() => del(b)}><Trash2 size={15} /></button>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>
      {restoring && <RestoreDialog b={restoring} parentDefault={settings?.default_project_dir ?? ""} onClose={() => setRestoring(null)}
        onStarted={() => { toast("info", t("task.restore")); goDownloads(); }} />}
    </>
  );
}

function RestoreDialog({ b, parentDefault, onClose, onStarted }: { b: BackupInfo; parentDefault: string; onClose: () => void; onStarted: () => void }) {
  const { t, fail } = useApp();
  const [name, setName] = useState(`${b.manifest?.project_name ?? "project"}-restored`);
  const [parent, setParent] = useState(parentDefault);
  const bad = /[\\/:*?"<>|]/.test(name) || !name.trim();
  const browse = async () => { const p = await open({ directory: true, multiple: false, defaultPath: parent || undefined }); if (typeof p === "string") setParent(p); };
  const go = async () => { try { await api.restoreBackup({ path: b.path, parent_dir: parent, name: name.trim() }); onStarted(); onClose(); } catch (e) { fail(e); } };
  return (
    <Dialog title={t("backups.restoreTitle")} onClose={onClose}
      footer={<><button className="btn" onClick={onClose}>{t("common.cancel")}</button><button className="btn primary" disabled={bad || !parent} onClick={go}>{t("backups.restore")}</button></>}>
      <div className="stack">
        <div className="field"><label htmlFor="rs-name">{t("backups.restoreName")}</label>
          <input id="rs-name" className="input" value={name} onChange={(e) => setName(e.target.value)} aria-invalid={bad} />
          {bad && <span className="err">{t("err.bad_name")}</span>}</div>
        <div className="field"><label htmlFor="rs-parent">{t("backups.restoreParent")}</label>
          <div className="cluster" style={{ flexWrap: "nowrap" }}>
            <input id="rs-parent" className="input" style={{ flex: 1 }} value={parent} onChange={(e) => setParent(e.target.value)} />
            <button className="btn" onClick={browse}>{t("common.browse")}</button></div></div>
        <p className="muted">{t("backups.restoreHint")}</p>
      </div>
    </Dialog>
  );
}
