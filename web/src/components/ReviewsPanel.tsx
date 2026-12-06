import { useEffect, useState } from "react";
import { api, ApiError, type Review, type Role } from "../api";
import { useT } from "../i18n";
import { useMe } from "../session";
import StateBadge from "./StateBadge";

type Props = { projectId: string; role?: Role; onOpenDocument: (containerId: string) => void; onChanged?: () => void };

export default function ReviewsPanel({ projectId, role, onOpenDocument, onChanged }: Props) {
  const { t } = useT();
  const me = useMe();
  const [pendingOnly, setPendingOnly] = useState(true);
  const [rows, setRows] = useState<Review[]>([]);
  const [comment, setComment] = useState<Record<string, string>>({});
  const [error, setError] = useState("");
  const load = () => api.reviews(projectId, pendingOnly ? "pending" : undefined).then(setRows).catch(() => setError(t("error.generic")));
  useEffect(() => { load(); }, [projectId, pendingOnly]);

  async function decide(r: Review, approve: boolean) {
    setError("");
    try {
      await api.decide(r.id, approve, comment[r.id] ?? "");
      await load();
      onChanged?.();
    } catch (e) {
      setError(e instanceof ApiError ? e.message : t("error.generic"));
    }
  }

  return (
    <div className="card">
      <label style={{ display: "flex", gap: 6, alignItems: "center" }}>
        <input type="checkbox" checked={pendingOnly} onChange={(e) => setPendingOnly(e.target.checked)} /> {t("review.pendingOnly")}
      </label>
      {error && <div className="field-error">{error}</div>}
      {rows.length === 0 ? <p>{t("review.empty")}</p> : (
        <table>
          <thead><tr>
            <th>{t("review.document")}</th><th>{t("review.to")}</th><th>{t("review.requester")}</th>
            <th>{t("review.reviewer")}</th><th>{t("review.status")}</th><th />
          </tr></thead>
          <tbody>
            {rows.map((r) => {
              const mine = r.status === "pending" && (r.reviewer_id === me?.id || role === "admin");
              return (
                <tr key={r.id}>
                  <td>
                    <a href="#" onClick={(e) => { e.preventDefault(); onOpenDocument(r.container_id); }} style={{ fontFamily: "monospace" }}>{r.document_name}</a>
                    <div style={{ fontSize: 12, color: "var(--muted)" }}>{r.revision} · {new Date(r.created_at).toLocaleString()}</div>
                    {r.message && <div style={{ fontSize: 13 }}>“{r.message}”</div>}
                  </td>
                  <td><StateBadge state={r.target_state} /> {r.target_suitability}</td>
                  <td>{r.requester_name}</td>
                  <td>{r.reviewer_name}</td>
                  <td>
                    {t(`review.status.${r.status}`)}
                    {r.comment && <div style={{ fontSize: 13 }}>{r.comment}</div>}
                  </td>
                  <td>
                    {mine && (
                      <div className="stack" style={{ gap: 6, minWidth: 220 }}>
                        <input aria-label={t("review.comment")} placeholder={t("review.comment")} value={comment[r.id] ?? ""}
                          onChange={(e) => setComment({ ...comment, [r.id]: e.target.value })} />
                        <div className="row">
                          <button onClick={() => decide(r, true)}>{t("review.approve")}</button>
                          <button className="danger" onClick={() => decide(r, false)}>{t("review.reject")}</button>
                        </div>
                      </div>
                    )}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      )}
    </div>
  );
}
