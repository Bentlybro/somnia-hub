import { useCallback, useEffect, useState } from "react";
import { RefreshCw } from "lucide-react";
import { api, type AvailableEditor, type EditorsView, type InstallPlan, type Project } from "../api";
import { bytes } from "../format";
import { useApp } from "../app-context";
import { Badge, Dialog, Empty } from "../ui";

export default function Editors({ goDownloads }: { goDownloads: () => void }) {
  const { t, fail, reloadKey, toast } = useApp();
  const [installing, setInstalling] = useState(false);
  const [view, setView] = useState<EditorsView | null>(null);
  const [projects, setProjects] = useState<Project[]>([]);
  const [busy, setBusy] = useState(false);
  const load = useCallback(async () => {
    setBusy(true);
    try { const [v, p] = await Promise.all([api.listEditors(), api.listProjects()]); setView(v); setProjects(p); }
    catch (e) { fail(e); } finally { setBusy(false); }
  }, [fail]);
  useEffect(() => { load(); }, [load, reloadKey]);
  const used = (ver: string) => projects.filter((p) => p.required_unity === ver).length;

  return (
    <>
      <div className="page-head">
        <h1>{t("editors.title")}</h1>
        <div className="cluster"><button className="btn primary" onClick={() => setInstalling(true)}>{t("ed.install")}</button>
        <button className="btn" onClick={load} disabled={busy}><RefreshCw size={15} />{t("common.refresh")}</button></div>
      </div>
      <div className="page-body stack">
        {view && (
          <div className="card card-pad cluster">
            <span className="h2">{t("editors.cli")}</span>
            {view.cli_path ? <span className="mono truncate" title={view.cli_path}>{view.cli_path}</span> : <Badge tone="warn">{t("editors.cliMissing")}</Badge>}
          </div>
        )}
        {view && view.editors.length === 0 ? <Empty title={t("editors.empty")} /> : view && (
          <div className="card" style={{ overflow: "auto" }}>
            <table className="table">
              <thead><tr><th>{t("editors.col.version")}</th><th>{t("editors.col.path")}</th><th>{t("editors.col.modules")}</th><th>{t("editors.col.source")}</th><th>{t("editors.col.used")}</th></tr></thead>
              <tbody>
                {view.editors.map((e) => (
                  <tr key={e.version}>
                    <td className="mono">{e.version}</td>
                    <td className="mono" style={{ overflowWrap: "anywhere" }}>{e.path}</td>
                    <td>{e.modules.length ? e.modules.join(", ") : <span className="muted">–</span>}</td>
                    <td>{t(`editors.source.${e.source}` as "editors.source.unity_cli")}</td>
                    <td>{used(e.version) || <span className="muted">0</span>}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>
      {installing && <InstallDialog onClose={() => setInstalling(false)} onStarted={(v) => { setInstalling(false); toast("info", t("ed.started", { v })); goDownloads(); }} />}
    </>
  );
}

function InstallDialog({ onClose, onStarted }: { onClose: () => void; onStarted: (v: string) => void }) {
  const { t, fail, settings } = useApp();
  const [list, setList] = useState<AvailableEditor[] | null>(null);
  const [pre, setPre] = useState(settings?.show_prerelease ?? false);
  const [ver, setVer] = useState("");
  const [cs, setCs] = useState("");
  const [plan, setPlan] = useState<InstallPlan | "busy" | null>(null);
  useEffect(() => { api.editorsAvailable().then(setList).catch((e) => { fail(e); setList([]); }); }, [fail]);
  const options = (list ?? []).filter((e) => !e.installed && (pre || /f\d+$/.test(e.version)));
  useEffect(() => { if (!options.some((o) => o.version === ver)) setVer(options[0]?.version ?? ""); }, [options, ver]);
  useEffect(() => {
    if (!ver) return setPlan(null);
    let live = true;
    setPlan("busy");
    api.planEditorInstall(ver, cs.trim() || undefined).then((p) => live && setPlan(p)).catch((e) => { if (live) { setPlan(null); fail(e); } });
    return () => { live = false; };
  }, [ver, cs, fail]);
  const go = () => api.installEditor(ver, cs.trim() || undefined).then(() => onStarted(ver)).catch(fail);
  const ready = plan && plan !== "busy" && !plan.already_installed;
  return (
    <Dialog title={t("ed.installTitle")} onClose={onClose}
      footer={<><button className="btn" onClick={onClose}>{t("common.cancel")}</button><button className="btn primary" disabled={!ready} onClick={go}>{t("ed.start")}</button></>}>
      <div className="stack">
        {list && options.length === 0 && <p>{t("ed.none")}</p>}
        <div className="field"><label htmlFor="ed-ver">{t("ed.version")}</label>
          <select id="ed-ver" className="input" value={ver} onChange={(e) => setVer(e.target.value)}>{options.map((o) => <option key={o.version} value={o.version}>{o.version}</option>)}</select></div>
        <label className="cluster"><input type="checkbox" checked={pre} onChange={(e) => setPre(e.target.checked)} />{t("ed.prerelease")}</label>
        <div className="field"><label htmlFor="ed-cs">{t("ed.changeset")}</label>
          <input id="ed-cs" className="input mono" value={cs} onChange={(e) => setCs(e.target.value)} placeholder="8f082d2fe476" />
          <span className="muted">{t("ed.changesetHint")}</span></div>
        <p>{plan === "busy" ? t("ed.planning") : plan ? (plan.already_installed ? t("ed.already") : plan.total_download_size ? t("ed.size", { size: bytes(plan.total_download_size) }) : "") : ""}</p>
        <p className="muted">{t("ed.hint")}</p>
      </div>
    </Dialog>
  );
}
