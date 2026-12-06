import { useEffect, useState } from "react";
import { api, type Dashboard, type DocState } from "../api";
import { useT } from "../i18n";
import AuditLog from "./AuditLog";

type Props = { projectId: string; onGo: (tab: "reviews" | "issues" | "transmittals" | "docs") => void };
const STATES: DocState[] = ["wip", "shared", "published", "archived"];

export default function DashboardPanel({ projectId, onGo }: Props) {
  const { t } = useT();
  const [d, setD] = useState<Dashboard>();
  useEffect(() => { api.dashboard(projectId).then(setD).catch(() => {}); }, [projectId]);
  if (!d) return null;
  const tile = (num: number, lbl: string, go: Parameters<Props["onGo"]>[0], alert = false) => (
    <div className={`tile clickable${alert && num > 0 ? " alert" : ""}`} onClick={() => onGo(go)} style={{ cursor: "pointer" }}>
      <div className="num">{num}</div><div className="lbl">{lbl}</div>
    </div>
  );
  return (
    <div className="stack">
      <h4 style={{ margin: 0 }}>{t("dash.documents")}</h4>
      <div className="tiles">
        {STATES.filter((s) => d.documents_by_state[s] !== undefined || s !== "wip").map((s) => tile(d.documents_by_state[s] ?? 0, t(`state.${s}`), "docs"))}
      </div>
      <div className="tiles">
        {tile(d.my_pending_reviews, t("dash.myReviews"), "reviews", true)}
        {tile(d.pending_reviews, t("dash.pendingReviews"), "reviews")}
        {tile(d.my_open_issues, t("dash.myIssues"), "issues", true)}
        {tile(d.open_issues, t("dash.openIssues"), "issues")}
        {tile(d.overdue_issues, t("dash.overdue"), "issues", true)}
        {tile(d.unacknowledged_for_me, t("dash.unack"), "transmittals", true)}
        {tile(d.transmittals, t("dash.transmittals"), "transmittals")}
      </div>
      {d.recent_activity.length > 0 && (
        <div className="card"><h4 style={{ marginTop: 0 }}>{t("dash.recent")}</h4><AuditLog entries={d.recent_activity} /></div>
      )}
    </div>
  );
}
