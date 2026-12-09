import { useCallback, useEffect, useState } from "react";
import { RefreshCw, Plus } from "lucide-react";
import { api, type SdkStatus } from "../api";
import { useApp } from "../app-context";
import { bytes } from "../format";
import { Badge } from "../ui";
import { NewProjectDialog } from "../new-project";

export default function SdkManager({ goDownloads }: { goDownloads: () => void }) {
  const { t, fail } = useApp();
  const [st, setSt] = useState<SdkStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [creating, setCreating] = useState(false);
  const load = useCallback(async () => {
    setBusy(true);
    try { setSt(await api.sdkStatus()); } catch (e) { fail(e); } finally { setBusy(false); }
  }, [fail]);
  useEffect(() => { load(); }, [load]);
  const tone = st?.update === "Changed" ? "warn" : st?.update === "UpToDate" ? "ok" : undefined;

  return (
    <>
      <div className="page-head">
        <h1>{t("sdk.title")}</h1>
        <button className="btn" onClick={load} disabled={busy}><RefreshCw size={15} />{t("common.refresh")}</button>
        <button className="btn primary" onClick={() => setCreating(true)}><Plus size={15} />{t("sdk.create")}</button>
      </div>
      <div className="page-body stack" style={{ maxWidth: 820 }}>
        <div className="card card-pad stack">
          <div className="cluster"><span className="h2">{t("sdk.official")}</span>{st && <Badge tone={tone}>{t(`sdk.update.${st.update}`)}</Badge>}</div>
          {st?.error && <Badge tone="err">{t("sdk.offline", { m: st.error })}</Badge>}
          <dl className="kv">
            <dt>{t("sdk.url")}</dt><dd className="mono">{st?.url ?? "–"}</dd>
            <dt>{t("sdk.size")}</dt><dd>{bytes(st?.remote?.size)}</dd>
            <dt>{t("sdk.modified")}</dt><dd>{st?.remote?.last_modified ?? "–"}</dd>
            <dt>{t("sdk.etag")}</dt><dd className="mono">{st?.remote?.etag ?? "–"}</dd>
            <dt>{t("sdk.resume")}</dt><dd>{st?.remote ? (st.remote.accepts_ranges ? t("sdk.yes") : t("sdk.no")) : "–"}</dd>
            <dt>{t("sdk.cachedRelease")}</dt><dd>{st?.cached_release ? `SDK ${st.cached_release}` : t("sdk.none")}</dd>
          </dl>
        </div>
        <p className="muted">{t("sdk.note")}</p>
      </div>
      {creating && <NewProjectDialog onClose={() => setCreating(false)} onStarted={goDownloads} />}
    </>
  );
}
