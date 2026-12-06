import { useEffect, useState } from "react";
import { api, type SearchHit } from "../api";
import { useT } from "../i18n";
import StateBadge from "./StateBadge";

export default function SearchBox({ projectId, onPick }: { projectId: string; onPick: (hit: SearchHit) => void }) {
  const { t } = useT();
  const [q, setQ] = useState("");
  const [hits, setHits] = useState<SearchHit[] | null>(null);
  useEffect(() => {
    if (!q.trim()) { setHits(null); return; }
    let live = true;
    const h = setTimeout(() => api.search(projectId, q).then((r) => { if (live) setHits(r); }).catch(() => {}), 250);
    return () => { live = false; clearTimeout(h); };
  }, [q, projectId]);
  return (
    <div style={{ position: "relative", flex: 1, maxWidth: 520 }}>
      <input aria-label={t("search.placeholder")} placeholder={t("search.placeholder")} value={q} onChange={(e) => setQ(e.target.value)} style={{ width: "100%" }} />
      {hits && (
        <div className="dropdown" style={{ left: 0, right: "auto", width: "100%" }}>
          {hits.length === 0 && <div className="item">{t("search.none")}</div>}
          {hits.map((h) => (
            <div key={h.container_id} className="item" onClick={() => { onPick(h); setQ(""); }}>
              <span style={{ fontFamily: "monospace" }}>{h.name}</span> · {h.revision} <StateBadge state={h.state} />
              <small>{h.title || h.original_filename} · {h.folder_name}</small>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
