import type { AuditEntry } from "../api";
import { useT } from "../i18n";

const str = (v: unknown) => (typeof v === "string" ? v : "");

/** Mô tả một dòng nhật ký bằng lời, không hiện mã định danh nội bộ. */
function describe(e: AuditEntry, t: (k: string) => string): string {
  const g = e.target;
  switch (e.action) {
    case "project.create": return `${str(g.code)} · ${str(g.name)}`;
    case "folder.create": return str(g.name);
    case "member.set": return g.role ? t(`role.${str(g.role)}`) : "—";
    case "version.upload": return `${str(g.filename)} · ${str(g.revision)}`;
    case "version.transition":
      return `${t(`state.${str(g.from)}`)} → ${t(`state.${str(g.to)}`)} · ${str(g.revision)} · ${str(g.suitability)}`;
    default: return "";
  }
}

export default function AuditLog({ entries }: { entries: AuditEntry[] }) {
  const { t } = useT();
  return (
    <table>
      <thead><tr><th>{t("audit.at")}</th><th>{t("audit.actor")}</th><th>{t("audit.action")}</th><th>{t("audit.detail")}</th></tr></thead>
      <tbody>
        {entries.map((e) => (
          <tr key={e.id}>
            <td style={{ whiteSpace: "nowrap" }}>{new Date(e.at).toLocaleString()}</td>
            <td style={{ whiteSpace: "nowrap" }}>{e.actor_name}</td>
            <td style={{ whiteSpace: "nowrap" }}>{t(`audit.${e.action}`)}</td>
            <td>{describe(e, t)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
