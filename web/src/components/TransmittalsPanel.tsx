import { useEffect, useState, type FormEvent } from "react";
import { api, ApiError, can, type Member, type Role, type SearchHit, type Transmittal, type TransmittalDetail } from "../api";
import { useT } from "../i18n";
import { useMe } from "../session";
import StateBadge from "./StateBadge";

type Props = { projectId: string; role?: Role; members: Member[]; openId?: string; onOpen: (id?: string) => void };

const code = (n: number) => `TR-${String(n).padStart(4, "0")}`;

export default function TransmittalsPanel({ projectId, role, members, openId, onOpen }: Props) {
  const { t } = useT();
  const [list, setList] = useState<Transmittal[]>([]);
  const [creating, setCreating] = useState(false);
  const load = () => api.transmittals(projectId).then(setList).catch(() => {});
  useEffect(() => { load(); }, [projectId]);

  if (openId) return <Detail id={openId} onBack={() => { onOpen(undefined); load(); }} />;
  return (
    <div className="stack">
      {can.transmit(role) && (creating
        ? <Create projectId={projectId} members={members} onDone={(id) => { setCreating(false); load(); if (id) onOpen(id); }} />
        : <div><button onClick={() => setCreating(true)}>{t("tr.new")}</button></div>)}
      <div className="card">
        {list.length === 0 ? <p>{t("tr.empty")}</p> : (
          <table>
            <thead><tr><th>{t("tr.number")}</th><th>{t("tr.subject")}</th><th>{t("tr.sender")}</th><th>{t("tr.date")}</th><th>{t("tr.documents")}</th><th>{t("tr.ack")}</th></tr></thead>
            <tbody>
              {list.map((x) => (
                <tr key={x.id} className="clickable" onClick={() => onOpen(x.id)}>
                  <td style={{ fontFamily: "monospace" }}>{code(x.number)}</td>
                  <td>{x.subject}</td>
                  <td>{x.sender_name}</td>
                  <td>{new Date(x.created_at).toLocaleDateString()}</td>
                  <td>{x.item_count}</td>
                  <td>{x.acknowledged_count}/{x.recipient_count}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </div>
  );
}

function Detail({ id, onBack }: { id: string; onBack: () => void }) {
  const { t } = useT();
  const me = useMe();
  const [d, setD] = useState<TransmittalDetail>();
  const [error, setError] = useState("");
  useEffect(() => { api.transmittal(id).then(setD).catch((e) => setError(e instanceof ApiError ? e.message : t("error.generic"))); }, [id]);
  const mine = d?.recipients.find((r) => r.user_id === me?.id);
  return (
    <div className="card stack">
      <div><button className="secondary" onClick={onBack}>{t("tr.back")}</button></div>
      {error && <div className="field-error">{error}</div>}
      {d && (
        <>
          <h3 style={{ margin: 0 }}>{code(d.number)} · {d.subject}</h3>
          <div style={{ color: "var(--muted)" }}>{d.sender_name} · {new Date(d.created_at).toLocaleString()}</div>
          {d.message && <p style={{ whiteSpace: "pre-wrap" }}>{d.message}</p>}
          <h4 style={{ margin: 0 }}>{t("tr.documents")}</h4>
          <table>
            <tbody>
              {d.items.map((i) => (
                <tr key={i.version_id}>
                  <td style={{ fontFamily: "monospace" }}>{i.document_name}</td><td>{i.revision}</td>
                  <td><StateBadge state={i.state} /></td><td>{i.suitability}</td><td>{i.original_filename}</td>
                  <td><a href={api.downloadUrl(i.version_id)}>{t("versions.download")}</a></td>
                </tr>
              ))}
            </tbody>
          </table>
          <h4 style={{ margin: 0 }}>{t("tr.recipients")}</h4>
          <table>
            <tbody>
              {d.recipients.map((r) => (
                <tr key={r.user_id}><td>{r.display_name}</td><td>{r.acknowledged_at ? `${t("tr.ack")} ${new Date(r.acknowledged_at).toLocaleString()}` : t("tr.notAck")}</td></tr>
              ))}
            </tbody>
          </table>
          {mine && !mine.acknowledged_at && (
            <div><button onClick={async () => setD(await api.acknowledge(id))}>{t("tr.acknowledge")}</button></div>
          )}
        </>
      )}
    </div>
  );
}

type Picked = { versionId: string; label: string };

function Create({ projectId, members, onDone }: { projectId: string; members: Member[]; onDone: (id?: string) => void }) {
  const { t } = useT();
  const [subject, setSubject] = useState("");
  const [message, setMessage] = useState("");
  const [q, setQ] = useState("");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [docs, setDocs] = useState<Picked[]>([]);
  const [recipients, setRecipients] = useState<string[]>([]);
  const [error, setError] = useState("");

  useEffect(() => {
    if (!q.trim()) { setHits([]); return; }
    let live = true;
    const h = setTimeout(() => api.search(projectId, q).then((r) => { if (live) setHits(r); }).catch(() => {}), 250);
    return () => { live = false; clearTimeout(h); };
  }, [q, projectId]);

  async function add(hit: SearchHit) {
    // Lấy phiên bản mới nhất đã chia sẻ/phát hành của hồ sơ
    setError("");
    const vs = await api.versions(hit.container_id).catch(() => []);
    const v = vs.find((x) => x.state !== "wip");
    if (!v) { setError(t("tr.wipSkipped")); return; }
    if (!docs.some((d) => d.versionId === v.id)) setDocs([...docs, { versionId: v.id, label: `${hit.name} · ${v.revision}` }]);
    setQ("");
  }

  async function submit(e: FormEvent) {
    e.preventDefault();
    setError("");
    try {
      const d = await api.createTransmittal(projectId, subject, message, docs.map((d) => d.versionId), recipients);
      onDone(d.id);
    } catch (x) {
      setError(x instanceof ApiError ? x.message : t("error.generic"));
    }
  }

  return (
    <form className="card stack" onSubmit={submit}>
      <h4 style={{ margin: 0 }}>{t("tr.new")}</h4>
      <label>{t("tr.subject")}<input value={subject} onChange={(e) => setSubject(e.target.value)} required maxLength={300} /></label>
      <label>{t("tr.message")}<textarea value={message} onChange={(e) => setMessage(e.target.value)} maxLength={5000} /></label>
      <div>
        <div style={{ fontSize: 14, color: "var(--muted)" }}>{t("tr.documents")}</div>
        {docs.map((d) => (
          <span key={d.versionId} className="chip">{d.label}
            <button type="button" aria-label="x" onClick={() => setDocs(docs.filter((x) => x.versionId !== d.versionId))}>×</button>
          </span>
        ))}
        <input style={{ width: "100%", marginTop: 6 }} placeholder={t("tr.findDoc")} value={q} onChange={(e) => setQ(e.target.value)} />
        {hits.length > 0 && (
          <div className="card" style={{ padding: 4 }}>
            {hits.map((h) => (
              <div key={h.container_id} className="folder" onClick={() => add(h)}>
                <span style={{ fontFamily: "monospace" }}>{h.name}</span> {h.title} · {h.revision} <StateBadge state={h.state} />
              </div>
            ))}
          </div>
        )}
      </div>
      <div>
        <div style={{ fontSize: 14, color: "var(--muted)" }}>{t("tr.recipients")}</div>
        {members.map((m) => (
          <label key={m.user_id} style={{ display: "inline-flex", gap: 4, marginRight: 12, alignItems: "center", color: "var(--ink)" }}>
            <input type="checkbox" checked={recipients.includes(m.user_id)}
              onChange={(e) => setRecipients(e.target.checked ? [...recipients, m.user_id] : recipients.filter((x) => x !== m.user_id))} />
            {m.display_name}
          </label>
        ))}
      </div>
      {error && <div className="field-error">{error}</div>}
      <div className="row">
        <button type="submit" disabled={!subject.trim() || docs.length === 0 || recipients.length === 0}>{t("tr.send")}</button>
        <button type="button" className="secondary" onClick={() => onDone()}>{t("viewer.close")}</button>
      </div>
    </form>
  );
}
