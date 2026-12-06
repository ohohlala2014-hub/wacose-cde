import { lazy, Suspense, useEffect, useState } from "react";
import { api, ApiError, type ViewInfo } from "../api";
import { useT } from "../i18n";
import type { Picked } from "./IfcViewer";

const IfcViewer = lazy(() => import("./IfcViewer"));

type Props = { versionId: string; title: string; onClose: () => void; onIssue?: (p: Picked) => void };

/** Xem hồ sơ ngay trên trình duyệt: PDF, ảnh, văn bản và mô hình IFC 3D. */
export default function Viewer({ versionId, title, onClose, onIssue }: Props) {
  const { t } = useT();
  const [info, setInfo] = useState<ViewInfo>();
  const [error, setError] = useState("");
  useEffect(() => {
    api.view(versionId).then(setInfo).catch((e) => setError(e instanceof ApiError ? e.message : t("error.generic")));
  }, [versionId]);
  useEffect(() => {
    const esc = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", esc);
    return () => window.removeEventListener("keydown", esc);
  }, [onClose]);

  let body = <p style={{ padding: 16 }}>{error || t("viewer.loading")}</p>;
  if (info) {
    if (info.kind === "pdf" || info.kind === "text") body = <iframe title={info.filename} src={info.url} />;
    else if (info.kind === "image") body = <img alt={info.filename} src={info.url} />;
    else if (info.kind === "ifc") body = <Suspense fallback={body}><IfcViewer url={info.url} onIssue={onIssue} /></Suspense>;
    else body = <p style={{ padding: 16 }}>{t("viewer.unsupported")} <a href={api.downloadUrl(versionId)}>{t("versions.download")}</a></p>;
  }
  return (
    <div className="modal-back" onClick={onClose}>
      <div className="modal" role="dialog" aria-label={title} onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <strong>{title}</strong>
          <span style={{ color: "var(--muted)" }}>{info?.filename}</span>
          <div className="spacer" />
          <a href={api.downloadUrl(versionId)}>{t("versions.download")}</a>
          <button className="secondary" onClick={onClose}>{t("viewer.close")}</button>
        </div>
        {body}
      </div>
    </div>
  );
}
