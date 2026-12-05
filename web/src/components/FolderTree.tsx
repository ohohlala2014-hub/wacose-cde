import { useState, type FormEvent } from "react";
import type { Folder } from "../api";
import { useT } from "../i18n";

type Props = {
  folders: Folder[];
  selected?: string;
  onSelect: (id: string) => void;
  onCreate?: (name: string, parent: string | null) => Promise<void>;
};

export default function FolderTree({ folders, selected, onSelect, onCreate }: Props) {
  const { t } = useT();
  const [name, setName] = useState("");
  const [atRoot, setAtRoot] = useState(false);
  const children = (parent: string | null): Folder[] => folders.filter((f) => f.parent_id === parent);
  const render = (parent: string | null, depth: number): React.ReactNode =>
    children(parent).map((f) => (
      <div key={f.id}>
        <div className={`folder ${selected === f.id ? "active" : ""}`} style={{ paddingLeft: 8 + depth * 14 }} onClick={() => onSelect(f.id)}>
          📁 {f.name}
        </div>
        {render(f.id, depth + 1)}
      </div>
    ));

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (!onCreate || !name.trim()) return;
    await onCreate(name, atRoot ? null : selected ?? null);
    setName("");
  }

  return (
    <div className="card">
      <h4 style={{ marginTop: 0 }}>{t("folders.title")}</h4>
      {render(null, 0)}
      {onCreate && (
        <form onSubmit={submit} style={{ marginTop: 12, display: "grid", gap: 6 }}>
          <div className="row">
          <input value={name} onChange={(e) => setName(e.target.value)} placeholder={t("folders.new")} size={8} style={{ flex: 1, minWidth: 0 }} />
          <button type="submit">{t("folders.add")}</button>
          </div>
          {selected && (
            <label style={{ flexDirection: "row", display: "flex", gap: 4, alignItems: "center" }}>
              <input type="checkbox" checked={atRoot} onChange={(e) => setAtRoot(e.target.checked)} />
              {t("folders.root")}
            </label>
          )}
        </form>
      )}
    </div>
  );
}
