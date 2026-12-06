import { useState, type FormEvent } from "react";
import { ApiError, canApproveTo, type DocState, type Member, type Version } from "../api";
import { useT } from "../i18n";
import { PUBLISH_CODES, SHARE_CODES } from "./codes";

type Props = {
  version: Version;
  members: Member[];
  onSubmit: (to: DocState, suitability: string, reviewerId: string, message: string) => Promise<void>;
};

/** Gửi phiên bản mới nhất cho người có thẩm quyền duyệt (Chia sẻ hoặc Phát hành). */
export default function ReviewRequest({ version, members, onSubmit }: Props) {
  const { t } = useT();
  const to: DocState = version.state === "wip" ? "shared" : "published";
  const codes = to === "shared" ? SHARE_CODES : PUBLISH_CODES;
  const reviewers = members.filter((m) => canApproveTo(m.role, to));
  const [code, setCode] = useState(codes[0]);
  const [reviewer, setReviewer] = useState(reviewers[0]?.user_id ?? "");
  const [message, setMessage] = useState("");
  const [msg, setMsg] = useState("");
  const [err, setErr] = useState("");

  async function submit(e: FormEvent) {
    e.preventDefault();
    setErr(""); setMsg("");
    try {
      await onSubmit(to, code, reviewer || reviewers[0].user_id, message.trim());
      setMsg(t("review.sent"));
      setMessage("");
    } catch (x) {
      setErr(x instanceof ApiError ? x.message : t("error.generic"));
    }
  }

  if (reviewers.length === 0) return <p className="field-error">{t("review.noReviewer")}</p>;
  return (
    <form onSubmit={submit} className="row" style={{ margin: "8px 0" }}>
      <label>{t("review.to")}
        <select aria-label={t("action.suitability")} value={code} onChange={(e) => setCode(e.target.value)}>
          {codes.map((c) => <option key={c} value={c}>{t(`state.${to}`)} · {c}</option>)}
        </select>
      </label>
      <label>{t("review.reviewer")}
        <select aria-label={t("review.reviewer")} value={reviewer || reviewers[0].user_id} onChange={(e) => setReviewer(e.target.value)}>
          {reviewers.map((m) => <option key={m.user_id} value={m.user_id}>{m.display_name}</option>)}
        </select>
      </label>
      <label style={{ flex: 1 }}>{t("review.message")}
        <input value={message} onChange={(e) => setMessage(e.target.value)} maxLength={2000} />
      </label>
      <button type="submit">{t("review.request")}</button>
      {msg && <span style={{ color: "green" }}>{msg}</span>}
      {err && <span className="field-error">{err}</span>}
    </form>
  );
}
