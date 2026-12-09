import { X } from "lucide-react";
import { api } from "../api";
import { useApp } from "../app-context";
import { bytes, eta } from "../format";
import { Badge, Empty, Progress } from "../ui";
import type { TKey } from "../i18n";

export default function Downloads() {
  const { t, tasks, fail } = useApp();
  return (
    <>
      <div className="page-head"><h1>{t("downloads.title")}</h1></div>
      <div className="page-body stack">
        {tasks.length === 0 ? <Empty title={t("downloads.empty")} /> : tasks.map((k) => {
          const running = k.state === "running";
          return (
            <div key={k.id} className="card card-pad stack-sm">
              <div className="cluster">
                <span className="h2 truncate" style={{ marginRight: "auto" }}>{k.title}</span>
                <Badge tone={k.state === "done" ? "ok" : k.state === "failed" ? "err" : k.state === "cancelled" ? "warn" : "accent"}>{t(`task.state.${k.state}` as TKey)}</Badge>
                {running && <button className="btn icon ghost" aria-label={t("common.cancel")} title={t("common.cancel")} onClick={() => api.cancelTask(k.id).catch(fail)}><X size={15} /></button>}
              </div>
              <div className="muted">
                {t(`task.${k.kind}` as TKey)}{k.detail && running ? ` · ${t(`task.phase.${k.detail}` as TKey)}` : ""}
                {running && k.bytes_per_sec != null && ` · ${bytes(k.bytes_per_sec)}/s · ${eta(k.eta_secs)}`}
              </div>
              {running && <Progress pct={k.pct} />}
              {k.error && <div style={{ color: "var(--err)" }}>{k.error.message}</div>}
            </div>
          );
        })}
      </div>
    </>
  );
}
