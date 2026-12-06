import { useState } from "react";
import { ApiError, can, type DocState, type Member, type Role, type Version } from "../api";
import { useT } from "../i18n";
import { PUBLISH_CODES, SHARE_CODES } from "./codes";
import ReviewRequest from "./ReviewRequest";
import StateBadge from "./StateBadge";

type Props = {
  versions: Version[];
  role?: Role;
  downloadUrl: (id: string) => string;
  onTransition: (versionId: string, to: DocState, suitability: string) => Promise<void>;
  onView?: (version: Version) => void;
  members?: Member[];
  onRequestReview?: (versionId: string, to: DocState, suitability: string, reviewerId: string, message: string) => Promise<void>;
};

export default function VersionTable({ versions, role, downloadUrl, onTransition, onView, members, onRequestReview }: Props) {
  const { t } = useT();
  const [code, setCode] = useState("S2");
  const [error, setError] = useState("");
  const latest = versions[0];

  async function go(to: DocState, suitability: string) {
    setError("");
    try {
      await onTransition(latest.id, to, suitability);
    } catch (err) {
      setError(err instanceof ApiError ? err.message : t("error.generic"));
    }
  }

  const actions = latest && (
    <div className="row" style={{ margin: "8px 0" }}>
      {latest.state === "wip" && can.share(role) && (
        <>
          <select aria-label={t("action.suitability")} value={code} onChange={(e) => setCode(e.target.value)}>
            {SHARE_CODES.map((c) => <option key={c}>{c}</option>)}
          </select>
          <button onClick={() => go("shared", code)}>{t("action.share")}</button>
        </>
      )}
      {latest.state === "shared" && can.publish(role) && (
        <>
          <select aria-label={t("action.suitability")} value={PUBLISH_CODES.includes(code) ? code : "A1"} onChange={(e) => setCode(e.target.value)}>
            {PUBLISH_CODES.map((c) => <option key={c}>{c}</option>)}
          </select>
          <button onClick={() => go("published", PUBLISH_CODES.includes(code) ? code : "A1")}>{t("action.publish")}</button>
          <button className="secondary" onClick={() => go("wip", "S0")}>{t("action.unshare")}</button>
        </>
      )}
      {(latest.state === "published" || latest.state === "shared") && can.publish(role) && (
        <button className="danger" onClick={() => go("archived", "")}>{t("action.archive")}</button>
      )}
    </div>
  );

  return (
    <div>
      <h4>{t("versions.title")}</h4>
      {actions}
      {error && <div className="field-error">{error}</div>}
      {latest && onRequestReview && members && can.upload(role) && (latest.state === "wip" || latest.state === "shared") && (
        <details>
          <summary style={{ cursor: "pointer", color: "var(--navy)" }}>{t("review.request")}</summary>
          <ReviewRequest key={latest.id} version={latest} members={members}
            onSubmit={(to, s, r, m) => onRequestReview(latest.id, to, s, r, m)} />
        </details>
      )}
      <table>
        <thead>
          <tr><th>{t("docs.revision")}</th><th>{t("docs.state")}</th><th>{t("docs.suitability")}</th><th>{t("versions.file")}</th><th>{t("versions.by")}</th><th /></tr>
        </thead>
        <tbody>
          {versions.map((v) => (
            <tr key={v.id}>
              <td>{v.revision}</td>
              <td><StateBadge state={v.state} /></td>
              <td>{v.suitability}</td>
              <td>{v.original_filename}</td>
              <td>{new Date(v.ready_at).toLocaleString()}</td>
              <td style={{ whiteSpace: "nowrap" }}>
                {onView && <button className="secondary" style={{ marginRight: 8 }} onClick={() => onView(v)}>{t("versions.view")}</button>}
                <a href={downloadUrl(v.id)}>{t("versions.download")}</a>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
