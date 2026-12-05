import { useEffect, useState } from "react";
import { api, ApiError, type Member, type Role, type User } from "../api";
import { useT } from "../i18n";

const ROLES: Role[] = ["admin", "lead", "member", "viewer"];

export default function Members({ projectId }: { projectId: string }) {
  const { t } = useT();
  const [members, setMembers] = useState<Member[]>([]);
  const [users, setUsers] = useState<User[]>([]);
  const [pick, setPick] = useState("");
  const [error, setError] = useState("");
  const load = () => api.members(projectId).then(setMembers);
  useEffect(() => { load(); api.users().then(setUsers); }, [projectId]);

  async function set(uid: string, role: Role | null) {
    setError("");
    try { await api.setMember(projectId, uid, role); load(); }
    catch (err) { setError(err instanceof ApiError ? err.message : t("error.generic")); }
  }

  const outside = users.filter((u) => !members.some((m) => m.user_id === u.id));
  return (
    <div>
      {error && <div className="field-error">{error}</div>}
      <table>
        <tbody>
          {members.map((m) => (
            <tr key={m.user_id}>
              <td>{m.display_name}</td><td>{m.email}</td>
              <td>
                <select value={m.role} onChange={(e) => set(m.user_id, e.target.value as Role)}>
                  {ROLES.map((r) => <option key={r} value={r}>{t(`role.${r}`)}</option>)}
                </select>
              </td>
              <td><button className="secondary" onClick={() => set(m.user_id, null)}>✕</button></td>
            </tr>
          ))}
        </tbody>
      </table>
      <div className="row" style={{ marginTop: 12 }}>
        <select value={pick} onChange={(e) => setPick(e.target.value)}>
          <option value="">—</option>
          {outside.map((u) => <option key={u.id} value={u.id}>{u.display_name} ({u.email})</option>)}
        </select>
        <button disabled={!pick} onClick={() => { set(pick, "member"); setPick(""); }}>{t("members.add")}</button>
      </div>
    </div>
  );
}
