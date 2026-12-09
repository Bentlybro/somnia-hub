import { useCallback, useEffect, useMemo, useState } from "react";
import { Trash2 } from "lucide-react";
import { api, asErr, type ManifestView, type PackageInfo, type Project, type Snapshot } from "../api";
import { useApp } from "../app-context";
import { Badge, Dialog, Empty, Seg } from "../ui";
import { ago } from "../format";

type Tab = "installed" | "add" | "registries";
const UNITY = "https://packages.unity.com";
const OPENUPM = { name: "OpenUPM", url: "https://package.openupm.com", scopes: ["com.openupm"] };

export default function Packages() {
  const { t, fail, toast, ask, reloadKey } = useApp();
  const [projects, setProjects] = useState<Project[] | null>(null);
  const [pid, setPid] = useState("");
  const [tab, setTab] = useState<Tab>("installed");
  const [mf, setMf] = useState<ManifestView | null>(null);
  const [hist, setHist] = useState(false);

  useEffect(() => {
    api.listProjects().then((l) => {
      const u = l.filter((p) => p.inspect.is_unity_project && p.path_exists);
      setProjects(u);
      setPid((cur) => (u.some((p) => p.id === cur) ? cur : u[0]?.id ?? ""));
    }).catch((e) => { fail(e); setProjects([]); });
  }, [fail, reloadKey]);

  const load = useCallback(() => {
    if (!pid) return setMf(null);
    api.upmManifest(pid).then(setMf).catch((e) => { setMf(null); fail(e); });
  }, [pid, fail]);
  useEffect(load, [load]);

  const run = (p: Promise<void>, msg = true) => p.then(() => { load(); if (msg) toast("info", t("pkg.changed")); }).catch(fail);

  if (projects && projects.length === 0) return <><div className="page-head"><h1>{t("pkg.title")}</h1></div><div className="page-body"><Empty title={t("pkg.noProjects")} /></div></>;
  return (
    <>
      <div className="page-head">
        <h1>{t("pkg.title")}</h1>
        <div className="cluster" style={{ flexWrap: "nowrap" }}>
          <label htmlFor="pk-proj" className="muted">{t("pkg.project")}</label>
          <select id="pk-proj" className="input" value={pid} onChange={(e) => setPid(e.target.value)}>
            {(projects ?? []).map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
          </select>
          <button className="btn" disabled={!pid} onClick={() => setHist(true)}>{t("pkg.history")}</button>
          <Seg label={t("pkg.title")} value={tab} onChange={setTab}
            options={[{ v: "installed", label: t("pkg.tab.installed") }, { v: "add", label: t("pkg.tab.add") }, { v: "registries", label: t("pkg.tab.registries") }]} />
        </div>
      </div>
      <div className="page-body">
        {mf && tab === "installed" && <Installed mf={mf} onRemove={async (n) => { if (await ask(t("pkg.confirmRemove", { name: n }), t("pkg.remove"))) run(api.upmRemoveDependency(pid, n)); }} />}
        {mf && tab === "add" && <Add mf={mf} installed={mf.dependencies} onAdd={(n, v) => run(api.upmSetDependency(pid, n, v))} />}
        {mf && tab === "registries" && <Registries mf={mf} onSave={(r) => run(api.upmSaveRegistry(pid, r))} onRemove={(n) => run(api.upmRemoveRegistry(pid, n))} />}
      </div>
      {hist && <History id={pid} onClose={() => setHist(false)} onRestored={() => { load(); toast("info", t("pkg.changed")); }} />}
    </>
  );
}

function Installed({ mf, onRemove }: { mf: ManifestView; onRemove: (n: string) => void }) {
  const { t } = useApp();
  const [builtin, setBuiltin] = useState(false);
  const rows = mf.dependencies.filter((d) => builtin || d.source !== "builtin");
  return (
    <div className="stack">
      <label className="cluster"><input type="checkbox" checked={builtin} onChange={(e) => setBuiltin(e.target.checked)} />{t("pkg.showBuiltin")}</label>
      {rows.length === 0 ? <Empty title={t("pkg.empty")} /> : (
        <div className="card" style={{ overflow: "auto" }}>
          <table className="table">
            <thead><tr><th>{t("pkg.col.name")}</th><th>{t("pkg.col.version")}</th><th>{t("pkg.col.source")}</th><th /></tr></thead>
            <tbody>{rows.map((d) => (
              <tr key={d.name}>
                <td className="mono">{d.name}</td>
                <td className="mono truncate" style={{ maxWidth: 360 }} title={d.version}>{d.version}</td>
                <td><Badge>{t(`pkg.src.${d.source}`)}</Badge></td>
                <td><div className="row-actions"><button className="btn icon ghost" title={t("pkg.remove")} aria-label={`${t("pkg.remove")} ${d.name}`} onClick={() => onRemove(d.name)}><Trash2 size={15} /></button></div></td>
              </tr>))}
            </tbody>
          </table>
        </div>)}
    </div>
  );
}

function Add({ mf, installed, onAdd }: { mf: ManifestView; installed: { name: string; version: string }[]; onAdd: (n: string, v: string) => void }) {
  const { t, fail } = useApp();
  const registries = useMemo(() => [{ name: t("pkg.unity"), url: UNITY }, ...mf.scoped_registries.map((r) => ({ name: r.name, url: r.url }))], [mf, t]);
  const [reg, setReg] = useState(UNITY);
  const [text, setText] = useState("");
  const [results, setResults] = useState<PackageInfo[] | null>(null);
  const [searchable, setSearchable] = useState<boolean | null>(null);
  const [info, setInfo] = useState<PackageInfo | null>(null);
  const [ver, setVer] = useState("");
  const [gitName, setGitName] = useState("");
  const [gitUrl, setGitUrl] = useState("");

  const pick = (p: PackageInfo) => { setInfo(p); setVer(p.latest ?? p.versions[0] ?? ""); };
  const lookup = (name: string) => api.upmLookup(reg, name.trim()).then(pick).catch((e) => { setInfo(null); fail(e); });
  const search = async () => {
    setInfo(null);
    const q = text.trim();
    if (!q) return;
    try {
      const r = await api.upmSearch(reg, q);
      setSearchable(r.supported);
      setResults(r.supported ? r.items : null);
      if (!r.supported) await lookup(q);
    } catch (e) { setResults(null); if (asErr(e).code !== "not_found") fail(e); else setSearchable(false); }
  };
  const current = info && installed.find((d) => d.name === info.name)?.version;

  return (
    <div className="stack" style={{ maxWidth: 760 }}>
      <div className="cluster" style={{ flexWrap: "nowrap" }}>
        <select className="input" aria-label={t("pkg.registry")} value={reg} onChange={(e) => { setReg(e.target.value); setResults(null); setSearchable(null); setInfo(null); }}>
          {registries.map((r) => <option key={r.url} value={r.url}>{r.name}</option>)}
        </select>
        <input className="input" style={{ flex: 1 }} aria-label={t("pkg.searchPh")} placeholder={reg === UNITY ? t("pkg.exactPh") : t("pkg.searchPh")}
          value={text} onChange={(e) => setText(e.target.value)} onKeyDown={(e) => e.key === "Enter" && search()} />
        <button className="btn" onClick={search}>{reg === UNITY ? t("pkg.lookup") : t("pkg.searchBtn")}</button>
      </div>
      {(reg === UNITY || searchable === false) && <p className="muted">{t("pkg.noSearch")}</p>}
      {results && (results.length === 0 ? <p className="muted">{t("pkg.noResults")}</p> : (
        <div className="card" style={{ maxHeight: 260, overflow: "auto" }}>
          {results.map((r) => (
            <button key={r.name} className="btn ghost" style={{ display: "block", width: "100%", textAlign: "left", height: "auto", padding: "8px 12px" }} onClick={() => lookup(r.name)}>
              <div style={{ fontWeight: 600 }}>{r.display_name ?? r.name}</div>
              <div className="mono muted" style={{ fontSize: "var(--fs-sm)" }}>{r.name}{r.latest ? ` · ${r.latest}` : ""}</div>
            </button>))}
        </div>))}
      {info && (
        <div className="card stack" style={{ padding: 16 }}>
          <div><div style={{ fontWeight: 600 }}>{info.display_name ?? info.name}</div><div className="mono muted">{info.name}</div></div>
          {info.description && <p>{info.description}</p>}
          <div className="cluster">
            <label htmlFor="pk-ver">{t("pkg.versionToAdd")}</label>
            <select id="pk-ver" className="input" value={ver} onChange={(e) => setVer(e.target.value)}>
              {info.versions.map((v) => <option key={v} value={v}>{v}{v === info.latest ? ` (${t("pkg.latest")})` : ""}</option>)}
            </select>
            <button className="btn primary" disabled={!ver || ver === current} onClick={() => onAdd(info.name, ver)}>{current ? t("pkg.update", { v: ver }) : t("pkg.addBtn")}</button>
            {current && <span className="muted">{t("pkg.current", { v: current })}</span>}
          </div>
        </div>)}
      <div className="card stack" style={{ padding: 16 }}>
        <div style={{ fontWeight: 600 }}>{t("pkg.git")}</div>
        <input className="input mono" aria-label={t("pkg.gitName")} placeholder={t("pkg.gitName")} value={gitName} onChange={(e) => setGitName(e.target.value)} />
        <input className="input mono" aria-label={t("pkg.gitPh")} placeholder={t("pkg.gitPh")} value={gitUrl} onChange={(e) => setGitUrl(e.target.value)} />
        <div className="cluster"><button className="btn" disabled={!gitName.trim() || !gitUrl.trim()} onClick={() => onAdd(gitName.trim(), gitUrl.trim())}>{t("pkg.addBtn")}</button><span className="muted">{t("pkg.gitHint")}</span></div>
      </div>
    </div>
  );
}

function Registries({ mf, onSave, onRemove }: { mf: ManifestView; onSave: (r: { name: string; url: string; scopes: string[] }) => void; onRemove: (n: string) => void }) {
  const { t } = useApp();
  const [name, setName] = useState("");
  const [url, setUrl] = useState("https://");
  const [scopes, setScopes] = useState("");
  const parsed = scopes.split(",").map((s) => s.trim()).filter(Boolean);
  return (
    <div className="stack" style={{ maxWidth: 760 }}>
      <p className="muted">{t("pkg.reg.hint")}</p>
      {mf.scoped_registries.length === 0 ? <p className="muted">{t("pkg.reg.empty")}</p> : (
        <div className="card">
          <table className="table"><tbody>{mf.scoped_registries.map((r) => (
            <tr key={r.name}><td><div style={{ fontWeight: 600 }}>{r.name}</div><div className="mono muted truncate">{r.url}</div></td>
              <td className="mono">{r.scopes.join(", ")}</td>
              <td><div className="row-actions"><button className="btn icon ghost" title={t("pkg.remove")} aria-label={`${t("pkg.remove")} ${r.name}`} onClick={() => onRemove(r.name)}><Trash2 size={15} /></button></div></td></tr>))}
          </tbody></table>
        </div>)}
      <div className="card stack" style={{ padding: 16 }}>
        <div className="field"><label htmlFor="rg-name">{t("pkg.reg.name")}</label><input id="rg-name" className="input" value={name} onChange={(e) => setName(e.target.value)} /></div>
        <div className="field"><label htmlFor="rg-url">{t("pkg.reg.url")}</label><input id="rg-url" className="input mono" value={url} onChange={(e) => setUrl(e.target.value)} /></div>
        <div className="field"><label htmlFor="rg-scopes">{t("pkg.reg.scopes")}</label><input id="rg-scopes" className="input mono" value={scopes} onChange={(e) => setScopes(e.target.value)} /></div>
        <div className="cluster">
          <button className="btn primary" disabled={!name.trim() || !parsed.length} onClick={() => onSave({ name: name.trim(), url: url.trim(), scopes: parsed })}>{t("pkg.reg.add")}</button>
          <button className="btn" onClick={() => { setName(OPENUPM.name); setUrl(OPENUPM.url); setScopes(OPENUPM.scopes.join(", ")); }}>{t("pkg.reg.openupm")}</button>
        </div>
      </div>
    </div>
  );
}

function History({ id, onClose, onRestored }: { id: string; onClose: () => void; onRestored: () => void }) {
  const { t, lang, fail, ask } = useApp();
  const [items, setItems] = useState<Snapshot[] | null>(null);
  const load = useCallback(() => { api.upmListSnapshots(id).then(setItems).catch((e) => { fail(e); setItems([]); }); }, [id, fail]);
  useEffect(load, [load]);
  const restore = async (f: Snapshot) => {
    if (!(await ask(t("pkg.restoreConfirm"), t("pkg.restore")))) return;
    api.upmRestoreSnapshot(id, f.file).then(() => { onRestored(); load(); }).catch(fail);
  };
  return (
    <Dialog title={t("pkg.historyTitle")} onClose={onClose} footer={<button className="btn" onClick={onClose}>{t("common.close")}</button>}>
      <div className="stack">
        <p className="muted">{t("pkg.historyHint")}</p>
        {items?.length === 0 && <p>{t("pkg.historyEmpty")}</p>}
        {items?.map((f) => (
          <div key={f.file} className="cluster" style={{ justifyContent: "space-between", flexWrap: "nowrap" }}>
            <div><div>{ago(f.created_at, lang)}</div><div className="muted" style={{ fontSize: "var(--fs-sm)" }}>{t("pkg.nDeps", { n: f.dependencies })}</div></div>
            <button className="btn" onClick={() => restore(f)}>{t("pkg.restore")}</button>
          </div>))}
      </div>
    </Dialog>
  );
}
