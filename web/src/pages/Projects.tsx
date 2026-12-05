import { useEffect, useState, type FormEvent } from "react";
import { Link } from "react-router-dom";
import { api, ApiError, type Project } from "../api";
import { useT } from "../i18n";

export default function Projects() {
  const { t } = useT();
  const [list, setList] = useState<Project[]>([]);
  const [code, setCode] = useState("");
  const [name, setName] = useState("");
  const [error, setError] = useState("");
  const load = () => api.projects().then(setList);
  useEffect(() => { load(); }, []);

  async function create(e: FormEvent) {
    e.preventDefault();
    setError("");
    try {
      await api.createProject(code, name);
      setCode(""); setName("");
      load();
    } catch (err) {
      setError(err instanceof ApiError ? err.message : t("error.generic"));
    }
  }

  return (
    <div className="page" style={{ display: "grid", gap: 16 }}>
      <div className="card">
        <h3>{t("projects.title")}</h3>
        {list.length === 0 ? <p>{t("projects.empty")}</p> : (
          <table>
            <thead><tr><th>{t("projects.code")}</th><th>{t("projects.name")}</th></tr></thead>
            <tbody>
              {list.map((p) => (
                <tr key={p.id}><td><Link to={`/projects/${p.id}`}>{p.code}</Link></td><td>{p.name}</td></tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
      <form className="card row" onSubmit={create}>
        <label>{t("projects.code")}<input value={code} onChange={(e) => setCode(e.target.value.toUpperCase())} placeholder="WCS01" required /></label>
        <label style={{ flex: 1 }}>{t("projects.name")}<input value={name} onChange={(e) => setName(e.target.value)} required /></label>
        <button type="submit">{t("projects.create")}</button>
        {error && <div className="field-error">{error}</div>}
      </form>
    </div>
  );
}
