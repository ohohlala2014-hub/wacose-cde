import { Link } from "react-router-dom";
import type { User } from "../api";
import { useT } from "../i18n";
import NotificationBell from "./NotificationBell";

export default function Header({ user, onLogout }: { user: User; onLogout: () => void }) {
  const { t, lang, setLang } = useT();
  return (
    <header className="header">
      <Link to="/"><img src="/logo-wacose.jpg" alt="Wacose" /></Link>
      <div>
        <div className="title">Wacose CDE · {t("app.title")}</div>
        <div className="sub">{t("company")}</div>
      </div>
      <div className="spacer" />
      <NotificationBell />
      <span>{user.display_name}</span>
      <button onClick={() => setLang(lang === "vi" ? "en" : "vi")}>{lang === "vi" ? "EN" : "VI"}</button>
      <button onClick={onLogout}>{t("logout")}</button>
    </header>
  );
}
