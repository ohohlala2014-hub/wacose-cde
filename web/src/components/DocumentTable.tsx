import type { ContainerSummary } from "../api";
import { useT } from "../i18n";
import StateBadge from "./StateBadge";

type Props = { docs: ContainerSummary[]; selected?: string; onSelect: (id: string) => void };

export default function DocumentTable({ docs, selected, onSelect }: Props) {
  const { t } = useT();
  if (docs.length === 0) return <p>{t("docs.empty")}</p>;
  return (
    <table>
      <thead>
        <tr><th>{t("docs.name")}</th><th>{t("docs.title")}</th><th>{t("docs.revision")}</th><th>{t("docs.state")}</th><th>{t("docs.suitability")}</th><th>{t("docs.updated")}</th></tr>
      </thead>
      <tbody>
        {docs.map((d) => (
          <tr key={d.id} className="clickable" onClick={() => onSelect(d.id)} style={selected === d.id ? { background: "#eef3fb" } : {}}>
            <td style={{ fontFamily: "monospace" }}>{d.name}</td>
            <td>{d.title}</td>
            <td>{d.revision}</td>
            <td><StateBadge state={d.state} /></td>
            <td>{d.suitability}</td>
            <td>{new Date(d.updated_at).toLocaleString()}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
