import { useCallback, useEffect, useState } from "react";
import { useParams } from "react-router-dom";
import { api, ApiError, can, type AuditEntry, type ContainerSummary, type Folder, type Project, type Version } from "../api";
import AuditLog from "../components/AuditLog";
import DocumentTable from "../components/DocumentTable";
import FolderTree from "../components/FolderTree";
import Members from "../components/Members";
import UploadForm from "../components/UploadForm";
import VersionTable from "../components/VersionTable";
import { useT } from "../i18n";

type Tab = "docs" | "members" | "audit";

export default function ProjectPage() {
  const { id = "" } = useParams();
  const { t } = useT();
  const [project, setProject] = useState<Project>();
  const [folders, setFolders] = useState<Folder[]>([]);
  const [folder, setFolder] = useState<string>();
  const [docs, setDocs] = useState<ContainerSummary[]>([]);
  const [container, setContainer] = useState<string>();
  const [versions, setVersions] = useState<Version[]>([]);
  const [audit, setAudit] = useState<AuditEntry[]>([]);
  const [tab, setTab] = useState<Tab>("docs");
  const [error, setError] = useState("");
  const fail = (e: unknown) => setError(e instanceof ApiError ? e.message : t("error.generic"));
  const role = project?.my_role;

  useEffect(() => {
    api.project(id).then(setProject).catch(fail);
    api.folders(id).then(setFolders).catch(fail);
  }, [id]);
  const loadDocs = useCallback(() => {
    if (!folder) return;
    let live = true;
    api.containers(folder).then((d) => { if (live) setDocs(d); }).catch(fail);
    return () => { live = false; };
  }, [folder]);
  const loadVersions = useCallback(() => {
    if (!container) return;
    let live = true; // bỏ kết quả cũ khi người dùng đã chọn hồ sơ khác
    api.versions(container).then((v) => { if (live) setVersions(v); }).catch(fail);
    return () => { live = false; };
  }, [container]);
  useEffect(loadDocs, [loadDocs]);
  useEffect(loadVersions, [loadVersions]);
  useEffect(() => { if (tab === "audit") api.audit(id).then(setAudit).catch(fail); }, [tab, id]);

  if (!project) return <div className="page">{error && <div className="card field-error">{error}</div>}</div>;
  return (
    <div className="page">
      <h2 style={{ color: "var(--navy)" }}>{project.code} · {project.name}</h2>
      <div className="tabs">
        <button className={tab === "docs" ? "" : "secondary"} onClick={() => setTab("docs")}>{t("folders.title")}</button>
        {can.members(role) && <button className={tab === "members" ? "" : "secondary"} onClick={() => setTab("members")}>{t("members.title")}</button>}
        {can.share(role) && <button className={tab === "audit" ? "" : "secondary"} onClick={() => setTab("audit")}>{t("audit.title")}</button>}
      </div>
      {tab === "members" && <div className="card"><Members projectId={id} /></div>}
      {tab === "audit" && <div className="card"><AuditLog entries={audit} /></div>}
      {tab === "docs" && (
        <div className="grid">
          <FolderTree
            folders={folders}
            selected={folder}
            onSelect={(f) => { setFolder(f); setContainer(undefined); setVersions([]); }}
            onCreate={can.share(role) ? async (name, parent) => { await api.createFolder(id, name, parent); setFolders(await api.folders(id)); } : undefined}
          />
          <div style={{ display: "grid", gap: 16, alignContent: "start" }}>
            {folder && can.upload(role) && (
              <UploadForm onUpload={async (name, file) => {
                const v = await api.upload(id, folder, name, file);
                loadDocs();
                setContainer(v.container_id);
                loadVersions();
                return v;
              }} />
            )}
            <div className="card">
              {folder ? <DocumentTable docs={docs} selected={container} onSelect={setContainer} /> : <p>{t("folders.pick")}</p>}
            </div>
            {container && versions.length > 0 && (
              <div className="card">
                <VersionTable versions={versions} role={role} downloadUrl={api.downloadUrl}
                  onTransition={async (vid, to, s) => { await api.transition(vid, to, s); loadVersions(); loadDocs(); }} />
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
