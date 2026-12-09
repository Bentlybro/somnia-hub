import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { open } from "@tauri-apps/plugin-dialog";
import { FolderSearch, FolderPlus, Play, Search, Star, MoreHorizontal, Plus } from "lucide-react";
import { api, KINDS, type Kind, type Project } from "../api";
import { useApp } from "../app-context";
import { ago } from "../format";
import { Badge, ContextMenu, Dialog, Empty, Seg, type MenuItem } from "../ui";
import DiagDialog from "../diag";
import OpsDialog from "../ops";
import { NewProjectDialog } from "../new-project";

export default function Projects({ goDownloads }: { goDownloads: () => void }) {
  const { t, lang, fail, toast, ask, reloadKey, bump } = useApp();
  const [items, setItems] = useState<Project[] | null>(null);
  const [q, setQ] = useState("");
  const [filter, setFilter] = useState<"all" | "fav">("all");
  const [menu, setMenu] = useState<{ x: number; y: number; p: Project } | null>(null);
  const [props, setProps] = useState<Project | null>(null);
  const [op, setOp] = useState<{ mode: "copy" | "move" | "rename"; p: Project } | null>(null);
  const [diag, setDiag] = useState<Project | null>(null);
  const [creating, setCreating] = useState(false);
  const scroller = useRef<HTMLDivElement>(null);

  const load = useCallback(() => api.listProjects().then(setItems).catch((e) => { fail(e); setItems([]); }), [fail]);
  useEffect(() => { load(); }, [load, reloadKey]);
  // Refresh when the window regains focus (e.g. after closing Unity); no background polling.
  useEffect(() => { window.addEventListener("focus", bump); return () => window.removeEventListener("focus", bump); }, [bump]);

  const shown = useMemo(() => {
    const n = q.trim().toLowerCase();
    return (items ?? []).filter((p) => (filter === "all" || p.favorite) &&
      (!n || p.name.toLowerCase().includes(n) || p.path.toLowerCase().includes(n) || p.tags.some((x) => x.toLowerCase().includes(n))));
  }, [items, q, filter]);

  const virt = useVirtualizer({ count: shown.length, getScrollElement: () => scroller.current, estimateSize: () => 56, overscan: 8 });

  const addFolder = async () => {
    const p = await open({ directory: true, multiple: false });
    if (typeof p !== "string") return;
    try { await api.addProject(p); toast("ok", t("projects.added", { n: 1 })); bump(); }
    catch (e) { if ((e as { message?: string })?.message === "not_a_unity_project") await scan(p); else fail(e); }
  };
  const scan = async (path?: string) => {
    const p = path ?? (await open({ directory: true, multiple: false }));
    if (typeof p !== "string") return;
    try {
      const found = await api.scanFolder(p);
      if (!found.length) { toast("info", t("projects.noneFound")); return; }
      for (const f of found) await api.addProject(f);
      toast("ok", t("projects.added", { n: found.length })); bump();
    } catch (e) { fail(e); }
  };
  const launch = async (p: Project) => { try { await api.launch(p.id); bump(); setTimeout(bump, 6000); } catch (e) { fail(e); } };

  const menuItems = (p: Project): MenuItem[] => [
    { label: t("projects.open"), onClick: () => launch(p) },
    { label: t("projects.reveal"), onClick: () => api.reveal(p.id).catch(fail) },
    { label: p.favorite ? t("projects.unfav") : t("projects.fav"), onClick: () => api.setFavorite(p.id, !p.favorite).then(bump).catch(fail) },
    { label: t("backups.now"), onClick: async () => { if (p.open_state === "open" && !(await ask(t("backups.openWarn"), t("backups.now")))) return; api.backupProject(p.id).then(() => { toast("info", t("backups.started", { name: p.name })); goDownloads(); }).catch(fail); } },
    ...(p.inspect.is_sdk_project ? [{ label: t("sdkup.menu"), onClick: async () => { if (await ask(t("sdkup.confirm", { name: p.name }), t("sdkup.menu").replace("…", ""))) api.updateSdk(p.id).then(() => { toast("info", t("sdkup.started", { name: p.name })); goDownloads(); }).catch(fail); } }] : []),
    { label: t("diag.menu"), onClick: () => setDiag(p) },
    { label: t("projects.props"), onClick: () => setProps(p) },
    { label: t("ops.copy"), onClick: () => setOp({ mode: "copy", p }) },
    { label: t("ops.move"), onClick: () => setOp({ mode: "move", p }) },
    { label: t("ops.rename"), onClick: () => setOp({ mode: "rename", p }) },
    { label: "", sep: true, onClick: () => {} },
    { label: t("ops.delete"), danger: true, onClick: async () => { if (await ask(t("ops.confirmDelete", { name: p.name }), t("ops.delete"))) api.deleteProject(p.id, true).then(bump).catch(fail); } },
    { label: t("projects.unregister"), danger: true, onClick: async () => { if (await ask(t("projects.confirmRemove", { name: p.name }), t("common.remove"))) api.removeProject(p.id).then(bump).catch(fail); } },
  ];

  const unityCell = (p: Project) => {
    if (!p.path_exists) return <Badge tone="err">{t("projects.missingPath")}</Badge>;
    if (p.open_state === "open") return <Badge tone="accent">{t("projects.openElsewhere")}</Badge>;
    return (
      <div className="truncate">
        <span className="mono">{p.required_unity ?? "–"}</span>
        {p.required_unity && !p.editor_installed && <div><Badge tone="warn" title={t("projects.editorMissing", { v: p.required_unity })}>{t("projects.editorMissing", { v: p.required_unity })}</Badge></div>}
      </div>
    );
  };

  return (
    <>
      <div className="page-head">
        <h1>{t("projects.title")}</h1>
        <div className="search">
          <Search size={15} aria-hidden />
          <input className="input" aria-label={t("projects.search")} placeholder={t("projects.search")} value={q} onChange={(e) => setQ(e.target.value)} />
        </div>
        <Seg label={t("projects.title")} value={filter} onChange={setFilter} options={[{ v: "all", label: t("projects.all") }, { v: "fav", label: t("projects.favorites") }]} />
        <button className="btn" onClick={addFolder}><FolderPlus size={15} />{t("projects.add")}</button>
        <button className="btn" onClick={() => scan()}><FolderSearch size={15} />{t("projects.scan")}</button>
        <button className="btn primary" onClick={() => setCreating(true)}><Plus size={15} />{t("projects.new")}</button>
      </div>
      <div className="page-body flush">
        {items === null ? null : items.length === 0 ? (
          <Empty title={t("projects.empty.title")} body={t("projects.empty.body")}>
            <button className="btn primary" onClick={() => setCreating(true)}><Plus size={15} />{t("projects.new")}</button>
          </Empty>
        ) : shown.length === 0 ? (
          <Empty title={t("projects.noresult")} />
        ) : (
          <div className="list">
            <div className="list-head" role="row">
              <span>{t("projects.col.name")}</span><span>{t("projects.col.type")}</span><span>{t("projects.col.unity")}</span>
              <span className="col-hide">{t("projects.col.sdk")}</span><span>{t("projects.col.opened")}</span><span />
            </div>
            <div ref={scroller} style={{ flex: 1, overflow: "auto" }}>
              <div style={{ height: virt.getTotalSize(), position: "relative" }}>
                {virt.getVirtualItems().map((v) => {
                  const p = shown[v.index];
                  return (
                    <div key={p.id} className="row" tabIndex={0} role="row"
                      style={{ position: "absolute", top: 0, left: 0, right: 0, transform: `translateY(${v.start}px)` }}
                      onDoubleClick={() => launch(p)}
                      onKeyDown={(e) => { if (e.key === "Enter") launch(p); if (e.key === "ContextMenu") { const r = e.currentTarget.getBoundingClientRect(); setMenu({ x: r.left + 60, y: r.bottom, p }); } }}
                      onContextMenu={(e) => { e.preventDefault(); setMenu({ x: e.clientX, y: e.clientY, p }); }}>
                      <div className="cell-main">
                        <div className="name">{p.favorite && <Star size={13} fill="currentColor" style={{ color: "var(--warn)" }} aria-label={t("projects.favorites")} />}{p.name}
                          {p.tags.slice(0, 3).map((x) => <Badge key={x}>{x}</Badge>)}</div>
                        <div className="path" title={p.path}>{p.path}</div>
                      </div>
                      <div><Badge tone={p.kind === "unknown" ? undefined : "accent"}>{t(`kind.${p.kind}`)}</Badge></div>
                      <div className="cell">{unityCell(p)}</div>
                      <div className="col-hide truncate">
                        {p.sdk_release_resolved ? <Badge tone="ok">SDK {p.sdk_release_resolved}</Badge> : p.inspect.is_sdk_project ? <Badge>{t("projects.sdkUnknown")}</Badge> : <span className="muted">–</span>}
                        {p.inspect.direct_packages != null && <div className="muted" style={{ fontSize: "var(--fs-sm)" }}>{t("projects.packages", { n: p.inspect.direct_packages })}</div>}
                      </div>
                      <div className="muted truncate">{ago(p.last_opened_at, lang)}</div>
                      <div className="row-actions">
                        <button className="btn icon ghost" aria-label={p.favorite ? t("projects.unfav") : t("projects.fav")} title={p.favorite ? t("projects.unfav") : t("projects.fav")}
                          onClick={() => api.setFavorite(p.id, !p.favorite).then(bump).catch(fail)}><Star size={15} fill={p.favorite ? "currentColor" : "none"} /></button>
                        <button className="btn icon ghost" aria-label={t("projects.open")} title={t("projects.open")} disabled={!p.path_exists} onClick={() => launch(p)}><Play size={15} /></button>
                        <button className="btn icon ghost" aria-label="Menu" onClick={(e) => { const r = e.currentTarget.getBoundingClientRect(); setMenu({ x: r.left - 150, y: r.bottom, p }); }}><MoreHorizontal size={15} /></button>
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          </div>
        )}
      </div>
      {menu && <ContextMenu x={menu.x} y={menu.y} items={menuItems(menu.p)} onClose={() => setMenu(null)} />}
      {op && <OpsDialog mode={op.mode} p={op.p} onClose={() => setOp(null)} onDone={(toDownloads) => { setOp(null); bump(); if (toDownloads) goDownloads(); }} />}
      {diag && <DiagDialog p={diag} onClose={() => { setDiag(null); bump(); }} />}
      {props && <PropsDialog p={props} onClose={() => setProps(null)} onSaved={() => { setProps(null); bump(); }} />}
      {creating && <NewProjectDialog onClose={() => setCreating(false)} onStarted={goDownloads} />}
    </>
  );
}

function PropsDialog({ p, onClose, onSaved }: { p: Project; onClose: () => void; onSaved: () => void }) {
  const { t, fail } = useApp();
  const [name, setName] = useState(p.name);
  const [kind, setKind] = useState<Kind>(p.kind);
  const [tags, setTags] = useState(p.tags.join(", "));
  const save = async () => {
    try {
      if (name.trim() !== p.name) await api.rename(p.id, name);
      if (kind !== p.kind) await api.setKind(p.id, kind);
      await api.setTags(p.id, tags.split(",").map((x) => x.trim()).filter(Boolean));
      onSaved();
    } catch (e) { fail(e); }
  };
  return (
    <Dialog title={t("props.title")} onClose={onClose}
      footer={<><button className="btn" onClick={onClose}>{t("common.cancel")}</button><button className="btn primary" disabled={!name.trim()} onClick={save}>{t("common.save")}</button></>}>
      <div className="stack">
        <div className="field"><label htmlFor="pp-name">{t("props.name")}</label><input id="pp-name" className="input" value={name} onChange={(e) => setName(e.target.value)} /></div>
        <div className="field"><label htmlFor="pp-kind">{t("props.type")}</label>
          <select id="pp-kind" className="input" value={kind} onChange={(e) => setKind(e.target.value as Kind)}>{KINDS.map((k) => <option key={k} value={k}>{t(`kind.${k}`)}</option>)}</select></div>
        <div className="field"><label htmlFor="pp-tags">{t("props.tags")}</label><input id="pp-tags" className="input" value={tags} onChange={(e) => setTags(e.target.value)} /></div>
        <div className="muted mono truncate" title={p.path}>{p.path}</div>
      </div>
    </Dialog>
  );
}
