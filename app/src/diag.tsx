import { useCallback, useEffect, useState } from "react";
import { api, type Finding, type Project } from "./api";
import { useApp } from "./app-context";
import { Badge, Dialog } from "./ui";
import type { TKey } from "./i18n";

const TONE = { error: "err", warn: "warn", info: undefined } as const;

export default function DiagDialog({ p, onClose }: { p: Project; onClose: () => void }) {
  const { t, fail, toast } = useApp();
  const [items, setItems] = useState<Finding[] | null>(null);
  const load = useCallback(() => { api.diagnoseProject(p.id).then(setItems).catch((e) => { fail(e); setItems([]); }); }, [p.id, fail]);
  useEffect(load, [load]);
  const fix = (f: Finding) => api.fixDiagnostic(p.id, f.fix!).then(() => { toast("info", t("diag.fixed")); load(); }).catch(fail);
  return (
    <Dialog title={t("diag.title", { name: p.name })} onClose={onClose} footer={<button className="btn" onClick={onClose}>{t("common.close")}</button>}>
      <div className="stack">
        {items?.length === 0 && <p>{t("diag.ok")}</p>}
        {items?.map((f) => (
          <div key={f.code} className="cluster" style={{ flexWrap: "nowrap", alignItems: "flex-start", justifyContent: "space-between" }}>
            <div className="stack" style={{ gap: 4 }}>
              <div className="cluster"><Badge tone={TONE[f.severity]}>{f.severity}</Badge><span>{t(`diag.${f.code}` as TKey)}</span></div>
              {f.detail && <div className="mono muted truncate" style={{ fontSize: "var(--fs-sm)" }} title={f.detail}>{f.detail}</div>}
            </div>
            {f.fix && <button className="btn" onClick={() => fix(f)}>{t("diag.fix")}</button>}
          </div>))}
      </div>
    </Dialog>
  );
}
