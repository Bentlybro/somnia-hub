import { open } from "@tauri-apps/plugin-dialog";
import { useApp } from "../app-context";
import { Seg } from "../ui";

export default function SettingsScreen() {
  const { t, settings, saveSettings, fail } = useApp();
  if (!settings) return null;
  const set = (patch: Partial<typeof settings>) => saveSettings({ ...settings, ...patch }).catch(fail);
  const pick = async () => { const p = await open({ directory: true, multiple: false }); if (typeof p === "string") set({ default_project_dir: p }); };
  const pickBackup = async () => { const p = await open({ directory: true, multiple: false }); if (typeof p === "string") set({ backup_dir: p }); };
  return (
    <>
      <div className="page-head"><h1>{t("settings.title")}</h1></div>
      <div className="page-body stack" style={{ maxWidth: 720 }}>
        <div className="card card-pad stack">
          <div className="field"><label>{t("settings.language")}</label>
            <Seg label={t("settings.language")} value={settings.language as "auto" | "ja" | "en"} onChange={(v) => set({ language: v })}
              options={[{ v: "auto", label: t("settings.auto") }, { v: "ja", label: "日本語" }, { v: "en", label: "English" }]} /></div>
          <div className="field"><label>{t("settings.theme")}</label>
            <Seg label={t("settings.theme")} value={settings.theme as "system" | "light" | "dark"} onChange={(v) => set({ theme: v })}
              options={[{ v: "system", label: t("settings.system") }, { v: "light", label: t("settings.light") }, { v: "dark", label: t("settings.dark") }]} /></div>
          <div className="field"><label>{t("settings.projectDir")}</label>
            <div className="cluster" style={{ flexWrap: "nowrap" }}>
              <span className="mono truncate" style={{ flex: 1 }}>{settings.default_project_dir ?? t("settings.unset")}</span>
              <button className="btn" onClick={pick}>{t("common.browse")}</button>
            </div></div>
          <div className="field"><label>{t("settings.backupDir")}</label>
            <div className="cluster" style={{ flexWrap: "nowrap" }}>
              <span className="mono truncate" style={{ flex: 1 }}>{settings.backup_dir ?? t("settings.unset")}</span>
              <button className="btn" onClick={pickBackup}>{t("common.browse")}</button>
            </div></div>
          <div className="field"><label htmlFor="bk-keep">{t("settings.backupKeep")}</label>
            <input id="bk-keep" className="input" style={{ width: 90 }} type="number" min={1} max={99} value={settings.backup_keep_count}
              onChange={(e) => set({ backup_keep_count: Math.max(1, Math.min(99, Number(e.target.value) || 1)) })} /></div>
          <label className="cluster"><input type="checkbox" checked={settings.backup_exclude_library} onChange={(e) => set({ backup_exclude_library: e.target.checked })} />{t("settings.backupLibrary")}</label>
        </div>
      </div>
    </>
  );
}
