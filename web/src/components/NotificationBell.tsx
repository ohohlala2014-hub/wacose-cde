import { useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import { api, type Notification } from "../api";
import { useT } from "../i18n";

/** Chuông thông báo: kiểm tra mỗi phút, bấm vào để đến đúng chỗ cần xử lý. */
export default function NotificationBell() {
  const { t } = useT();
  const nav = useNavigate();
  const [open, setOpen] = useState(false);
  const [data, setData] = useState<{ unread: number; items: Notification[] }>({ unread: 0, items: [] });
  const load = () => api.notifications().then(setData).catch(() => {});
  useEffect(() => {
    load();
    const h = setInterval(load, 60_000);
    return () => clearInterval(h);
  }, []);

  async function go(n: Notification) {
    if (!n.read_at) await api.readNotification(n.id).catch(() => {});
    setOpen(false);
    load();
    if (n.link) nav(n.link);
  }

  return (
    <div className="bell">
      <button aria-label={t("notif.title")} onClick={() => { setOpen(!open); if (!open) load(); }}>
        🔔{data.unread > 0 && <span className="count">{data.unread}</span>}
      </button>
      {open && (
        <div className="dropdown">
          <div className="row" style={{ padding: 8, justifyContent: "space-between" }}>
            <strong>{t("notif.title")}</strong>
            {data.unread > 0 && <button className="secondary" onClick={async () => { await api.readAllNotifications(); load(); }}>{t("notif.readAll")}</button>}
          </div>
          {data.items.length === 0 && <div className="item">{t("notif.empty")}</div>}
          {data.items.map((n) => (
            <div key={n.id} className={`item${n.read_at ? "" : " unread"}`} onClick={() => go(n)}>
              {n.title}<small>{new Date(n.created_at).toLocaleString()}</small>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
