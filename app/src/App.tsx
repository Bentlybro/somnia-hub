import { useEffect, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { Archive, Blocks, Boxes, Download, FolderKanban, Package, Settings as Cog } from "lucide-react";
import { AppProvider, useApp } from "./app-context";
import { api } from "./api";
import Projects from "./screens/Projects";
import Editors from "./screens/Editors";
import SdkManager from "./screens/SdkManager";
import Downloads from "./screens/Downloads";
import Backups from "./screens/Backups";
import Packages from "./screens/Packages";
import SettingsScreen from "./screens/SettingsScreen";
import type { TKey } from "./i18n";
import "./styles/app.css";

type Page = "projects" | "editors" | "sdk" | "packages" | "backups" | "downloads" | "settings";
const NAV: { id: Page; icon: typeof Boxes; key: TKey }[] = [
  { id: "projects", icon: FolderKanban, key: "nav.projects" },
  { id: "editors", icon: Boxes, key: "nav.editors" },
  { id: "sdk", icon: Package, key: "nav.sdk" },
  { id: "packages", icon: Blocks, key: "nav.packages" },
  { id: "backups", icon: Archive, key: "nav.backups" },
  { id: "downloads", icon: Download, key: "nav.downloads" },
];

function Shell() {
  const { t, tasks, toast, fail, bump } = useApp();
  const [page, setPage] = useState<Page>("projects");
  const [dragging, setDragging] = useState(false);
  const running = tasks.filter((k) => k.state === "running").length;

  useEffect(() => {
    const un = getCurrentWebview().onDragDropEvent(async (ev) => {
      const p = ev.payload;
      if (p.type === "enter" || p.type === "over") setDragging(true);
      else if (p.type === "leave") setDragging(false);
      else if (p.type === "drop") {
        setDragging(false);
        try {
          const found = new Set<string>();
          for (const path of p.paths) for (const f of await api.scanFolder(path).catch(() => [])) found.add(f);
          for (const f of found) await api.addProject(f);
          if (found.size) { toast("ok", t("projects.added", { n: found.size })); setPage("projects"); bump(); }
          else toast("info", t("projects.noneFound"));
        } catch (e) { fail(e); }
      }
    });
    return () => { un.then((f) => f()); };
  }, [t, toast, fail, bump]);

  return (
    <div className="app">
      <a className="skip" href="#main" onClick={(e) => { e.preventDefault(); document.getElementById("main")?.focus(); }}>Skip to content</a>
      <nav className="nav" aria-label="Main">
        <div className="brand"><span className="brand-mark" aria-hidden />Somnia Hub</div>
        {NAV.map(({ id, icon: Icon, key }) => (
          <button key={id} className="nav-item" aria-current={page === id ? "page" : undefined} onClick={() => setPage(id)}>
            <Icon size={16} aria-hidden />{t(key)}
            {id === "downloads" && running > 0 && <span className="count">{running}</span>}
          </button>
        ))}
        <div className="nav-spacer" />
        <button className="nav-item" aria-current={page === "settings" ? "page" : undefined} onClick={() => setPage("settings")}><Cog size={16} aria-hidden />{t("nav.settings")}</button>
      </nav>
      <main className="main" id="main" tabIndex={-1}>
        {page === "projects" && <Projects goDownloads={() => setPage("downloads")} />}
        {page === "editors" && <Editors goDownloads={() => setPage("downloads")} />}
        {page === "sdk" && <SdkManager goDownloads={() => setPage("downloads")} />}
        {page === "packages" && <Packages />}
        {page === "backups" && <Backups goDownloads={() => setPage("downloads")} />}
        {page === "downloads" && <Downloads />}
        {page === "settings" && <SettingsScreen />}
      </main>
      {dragging && <div className="drop" role="status">{t("projects.drop")}</div>}
    </div>
  );
}

export default function App() {
  return <AppProvider><Shell /></AppProvider>;
}
