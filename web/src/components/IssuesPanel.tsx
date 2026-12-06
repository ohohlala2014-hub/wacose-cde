import { useEffect, useState, type FormEvent } from "react";
import { api, ApiError, can, type Issue, type IssueDetail, type IssueStatus, type Member, type NewIssue, type Priority, type Role } from "../api";
import { useT } from "../i18n";
import { useMe } from "../session";

export type IssueDraft = Partial<NewIssue> & { label?: string };

type Props = {
  projectId: string; role?: Role; members: Member[]; openId?: string;
  onOpen: (id?: string) => void; draft?: IssueDraft; onDraftUsed: () => void;
  onOpenDocument: (containerId: string) => void;
};

const STATUSES: IssueStatus[] = ["open", "in_progress", "resolved", "closed"];
const PRIORITIES: Priority[] = ["low", "normal", "high", "critical"];
export const issueCode = (i: Pick<Issue, "kind" | "number">) => `${i.kind === "rfi" ? "RFI" : "VĐ"}-${String(i.number).padStart(4, "0")}`;
const today = () => new Date().toISOString().slice(0, 10);
const overdue = (i: Issue) => !!i.due_date && i.due_date < today() && (i.status === "open" || i.status === "in_progress");

export default function IssuesPanel({ projectId, role, members, openId, onOpen, draft, onDraftUsed, onOpenDocument }: Props) {
  const { t } = useT();
  const [status, setStatus] = useState<IssueStatus | "">("");
  const [list, setList] = useState<Issue[]>([]);
  const [creating, setCreating] = useState(false);
  const load = () => api.issues(projectId, status || undefined).then(setList).catch(() => {});
  useEffect(() => { load(); }, [projectId, status]);
  useEffect(() => { if (draft) setCreating(true); }, [draft]);

  if (openId) return <Detail id={openId} role={role} members={members} onBack={() => { onOpen(undefined); load(); }} onOpenDocument={onOpenDocument} />;
  return (
    <div className="stack">
      {can.upload(role) && (creating
        ? <Create projectId={projectId} members={members} draft={draft}
            onDone={(id) => { setCreating(false); onDraftUsed(); load(); if (id) onOpen(id); }} />
        : <div><button onClick={() => setCreating(true)}>{t("issue.new")}</button></div>)}
      <div className="card">
        <div className="row" style={{ marginBottom: 8 }}>
          <label>{t("issue.status")}
            <select value={status} onChange={(e) => setStatus(e.target.value as IssueStatus | "")}>
              <option value="">{t("issue.all")}</option>
              {STATUSES.map((s) => <option key={s} value={s}>{t(`issue.status.${s}`)}</option>)}
            </select>
          </label>
        </div>
        {list.length === 0 ? <p>{t("issue.empty")}</p> : (
          <table>
            <thead><tr><th>#</th><th>{t("issue.title")}</th><th>{t("issue.priority")}</th><th>{t("issue.status")}</th><th>{t("issue.assignee")}</th><th>{t("issue.due")}</th><th>💬</th></tr></thead>
            <tbody>
              {list.map((i) => (
                <tr key={i.id} className="clickable" onClick={() => onOpen(i.id)}>
                  <td style={{ fontFamily: "monospace", whiteSpace: "nowrap" }}>{issueCode(i)}</td>
                  <td>{i.title}{i.document_name && <div style={{ fontSize: 12, color: "var(--muted)", fontFamily: "monospace" }}>{i.document_name}</div>}</td>
                  <td><span className={`prio ${i.priority}`}>{t(`issue.priority.${i.priority}`)}</span></td>
                  <td>{t(`issue.status.${i.status}`)}</td>
                  <td>{i.assignee_name ?? "—"}</td>
                  <td style={overdue(i) ? { color: "var(--red)", fontWeight: 600 } : {}}>{i.due_date ?? ""}{overdue(i) && ` · ${t("issue.overdue")}`}</td>
                  <td>{i.comment_count}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
}

function Create({ projectId, members, draft, onDone }: { projectId: string; members: Member[]; draft?: IssueDraft; onDone: (id?: string) => void }) {
  const { t } = useT();
  const [f, setF] = useState<NewIssue>({ kind: "issue", title: "", description: "", priority: "normal", assignee_id: "", due_date: "", ...draft });
  const [error, setError] = useState("");
  const set = (k: keyof NewIssue) => (e: { target: { value: string } }) => setF({ ...f, [k]: e.target.value });
  async function submit(e: FormEvent) {
    e.preventDefault();
    setError("");
    try {
      const i = await api.createIssue(projectId, { ...f, assignee_id: f.assignee_id || null, due_date: f.due_date || null });
      onDone(i.id);
    } catch (x) {
      setError(x instanceof ApiError ? x.message : t("error.generic"));
    }
  }
  return (
    <form className="card stack" onSubmit={submit}>
      <h4 style={{ margin: 0 }}>{t("issue.new")}</h4>
      {draft?.label && <div style={{ fontSize: 13, color: "var(--muted)" }}>{draft.label}</div>}
      <div className="row">
        <label>{t("issue.kind")}
          <select value={f.kind} onChange={set("kind")}>
            <option value="issue">{t("issue.kind.issue")}</option><option value="rfi">{t("issue.kind.rfi")}</option>
          </select>
        </label>
        <label style={{ flex: 1 }}>{t("issue.title")}<input value={f.title} onChange={set("title")} required maxLength={300} /></label>
      </div>
      <label>{t("issue.description")}<textarea value={f.description} onChange={set("description")} maxLength={10000} /></label>
      <div className="row">
        <label>{t("issue.priority")}
          <select value={f.priority} onChange={set("priority")}>{PRIORITIES.map((p) => <option key={p} value={p}>{t(`issue.priority.${p}`)}</option>)}</select>
        </label>
        <label>{t("issue.assignee")}
          <select value={f.assignee_id ?? ""} onChange={set("assignee_id")}>
            <option value="">{t("issue.unassigned")}</option>
            {members.map((m) => <option key={m.user_id} value={m.user_id}>{m.display_name}</option>)}
          </select>
        </label>
        <label>{t("issue.due")}<input type="date" value={f.due_date ?? ""} onChange={set("due_date")} /></label>
      </div>
      {error && <div className="field-error">{error}</div>}
      <div className="row">
        <button type="submit" disabled={!f.title.trim()}>{t("issue.create")}</button>
        <button type="button" className="secondary" onClick={() => onDone()}>{t("viewer.close")}</button>
      </div>
    </form>
  );
}

function Detail({ id, role, members, onBack, onOpenDocument }: { id: string; role?: Role; members: Member[]; onBack: () => void; onOpenDocument: (cid: string) => void }) {
  const { t } = useT();
  const me = useMe();
  const [d, setD] = useState<IssueDetail>();
  const [body, setBody] = useState("");
  const [error, setError] = useState("");
  const fail = (x: unknown) => setError(x instanceof ApiError ? x.message : t("error.generic"));
  useEffect(() => { api.issue(id).then(setD).catch(fail); }, [id]);
  if (!d) return <div className="card">{error || t("viewer.loading")}</div>;
  const canEdit = can.share(role) || d.created_by === me?.id || d.assignee_id === me?.id;
  const patch = async (p: Parameters<typeof api.updateIssue>[1]) => {
    setError("");
    try { await api.updateIssue(id, p); setD(await api.issue(id)); } catch (x) { fail(x); }
  };
  return (
    <div className="card stack">
      <div><button className="secondary" onClick={onBack}>{t("tr.back")}</button></div>
      <h3 style={{ margin: 0 }}>{issueCode(d)} · {d.title}</h3>
      <div style={{ color: "var(--muted)", fontSize: 14 }}>
        {t("issue.creator")}: {d.creator_name} · {new Date(d.created_at).toLocaleString()}
        {d.document_name && d.container_id && <> · {t("issue.document")}: <a href="#" onClick={(e) => { e.preventDefault(); onOpenDocument(d.container_id!); }} style={{ fontFamily: "monospace" }}>{d.document_name}</a></>}
        {d.ifc_guid && <> · {t("issue.element")}: <code>{d.ifc_guid}</code></>}
      </div>
      {d.description && <p style={{ whiteSpace: "pre-wrap", margin: 0 }}>{d.description}</p>}
      <div className="row">
        <label>{t("issue.status")}
          <select disabled={!canEdit} value={d.status} onChange={(e) => patch({ status: e.target.value as IssueStatus })}>
            {STATUSES.map((s) => <option key={s} value={s}>{t(`issue.status.${s}`)}</option>)}
          </select>
        </label>
        <label>{t("issue.priority")}
          <select disabled={!canEdit} value={d.priority} onChange={(e) => patch({ priority: e.target.value as Priority })}>
            {PRIORITIES.map((p) => <option key={p} value={p}>{t(`issue.priority.${p}`)}</option>)}
          </select>
        </label>
        <label>{t("issue.assignee")}
          <select disabled={!canEdit} value={d.assignee_id ?? ""} onChange={(e) => patch({ assignee_id: e.target.value || null })}>
            <option value="">{t("issue.unassigned")}</option>
            {members.map((m) => <option key={m.user_id} value={m.user_id}>{m.display_name}</option>)}
          </select>
        </label>
        <label>{t("issue.due")}
          <input type="date" disabled={!canEdit} value={d.due_date ?? ""} onChange={(e) => patch({ due_date: e.target.value || null })} />
        </label>
      </div>
      {error && <div className="field-error">{error}</div>}
      <h4 style={{ margin: 0 }}>{t("issue.comments")}</h4>
      {d.comments.map((c) => (
        <div key={c.id} className="comment"><small>{c.author_name} · {new Date(c.created_at).toLocaleString()}</small><div style={{ whiteSpace: "pre-wrap" }}>{c.body}</div></div>
      ))}
      <form className="stack" onSubmit={async (e) => {
        e.preventDefault();
        try { setD(await api.comment(id, body)); setBody(""); } catch (x) { fail(x); }
      }}>
        <textarea aria-label={t("issue.addComment")} value={body} onChange={(e) => setBody(e.target.value)} maxLength={10000} />
        <div><button type="submit" disabled={!body.trim()}>{t("issue.addComment")}</button></div>
      </form>
    </div>
  );
}
