import type { AuditEntry } from "../api";
import { useT } from "../i18n";

export default function AuditLog({ entries }: { entries: AuditEntry[] }) {
  const { t } = useT();
  return (
    <table>
      <thead><tr><th>{t("audit.at")}</th><th>{t("audit.actor")}</th><th>{t("audit.action")}</th><th /></tr></thead>
      <tbody>
        {entries.map((e) => (
          <tr key={e.id}>
            <td>{new Date(e.at).toLocaleString()}</td>
            <td>{e.actor_name}</td>
            <td>{e.action}</td>
            <td style={{ fontFamily: "monospace", fontSize: 12 }}>{JSON.stringify(e.target)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
