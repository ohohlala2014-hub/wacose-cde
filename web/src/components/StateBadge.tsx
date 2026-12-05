import type { DocState } from "../api";
import { useT } from "../i18n";

export default function StateBadge({ state }: { state: DocState }) {
  const { t } = useT();
  return <span className={`badge ${state}`}>{t(`state.${state}`)}</span>;
}
