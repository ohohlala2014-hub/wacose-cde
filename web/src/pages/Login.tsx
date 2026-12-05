import { useState, type FormEvent } from "react";
import { api, ApiError, type User } from "../api";
import { useT } from "../i18n";

export default function Login({ onLogin }: { onLogin: (u: User) => void }) {
  const { t } = useT();
  const [first, setFirst] = useState(false);
  const [email, setEmail] = useState("");
  const [name, setName] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");

  async function submit(e: FormEvent) {
    e.preventDefault();
    setError("");
    try {
      if (first) await api.register(email, name, password);
      onLogin(await api.login(email, password));
    } catch (err) {
      setError(err instanceof ApiError ? err.message : t("error.generic"));
    }
  }

  return (
    <div className="login">
      <form className="card" onSubmit={submit}>
        <img src="/logo-wacose.jpg" alt="Wacose" />
        <h2 style={{ margin: 0, color: "var(--navy)" }}>Wacose CDE</h2>
        <div style={{ color: "var(--muted)", fontSize: 13 }}>{t("company")}</div>
        {first && (
          <label>{t("login.name")}<input value={name} onChange={(e) => setName(e.target.value)} required /></label>
        )}
        <label>{t("login.email")}<input type="email" value={email} onChange={(e) => setEmail(e.target.value)} required /></label>
        <label>{t("login.password")}<input type="password" value={password} onChange={(e) => setPassword(e.target.value)} required /></label>
        {error && <div className="field-error">{error}</div>}
        <button type="submit">{first ? t("login.create") : t("login.submit")}</button>
        <button type="button" className="secondary" onClick={() => setFirst(!first)}>
          {first ? t("login.submit") : t("login.first")}
        </button>
      </form>
    </div>
  );
}
