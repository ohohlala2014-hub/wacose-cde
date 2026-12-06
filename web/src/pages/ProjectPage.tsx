import { useCallback, useEffect, useState } from "react";
import { useParams, useSearchParams } from "react-router-dom";
import { api, ApiError, can, type AuditEntry, type ContainerSummary, type Folder, type Member, type Project, type Version } from "../api";
import AuditLog from "../components/AuditLog";
import DashboardPanel from "../components/DashboardPanel";
import DocumentTable from "../components/DocumentTable";
import FolderTree from "../components/FolderTree";
import IssuesPanel, { type IssueDraft } from "../components/IssuesPanel";
import Members from "../components/Members";
import ReviewsPanel from "../components/ReviewsPanel";
import SearchBox from "../components/SearchBox";
import TransmittalsPanel from "../components/TransmittalsPanel";
import UploadForm from "../components/UploadForm";
import VersionTable from "../components/VersionTable";
import Viewer from "../components/Viewer";
import { useT } from "../i18n";

const TABS = ["dashboard", "docs", "reviews", "transmittals", "issues", "members", "audit"] as const;
type Tab = (typeof TABS)[number];

export default function ProjectPage() {
  const { id = "" } = useParams();
  const { t } = useT();
  const [params, setParams] = useSearchParams();
  const tab: Tab = (TABS as readonly string[]).includes(params.get("tab") ?? "") ? (params.get("tab") as Tab) : "dashboard";
  const openId = params.get("id") ?? undefined;
  const go = (next: Tab, itemId?: string) => setParams(itemId ? { tab: next, id: itemId } : { tab: next });

  const [project, setProject] = useState<Project>();
  const [folders, setFolders] = useState<Folder[]>([]);
  const [members, setMembers] = useState<Member[]>([]);
  const [folder, setFolder] = useState<string>();
  const [docs, setDocs] = useState<ContainerSummary[]>([]);
  const [container, setContainer] = useState<string>();
  const [versions, setVersions] = useState<Version[]>([]);
  const [audit, setAudit] = useState<AuditEntry[]>([]);
  const [viewing, setViewing] = useState<Version>();
  const [draft, setDraft] = useState<IssueDraft>();
  const [error, setError] = useState("");
  const fail = (e: unknown) => setError(e instanceof ApiError ? e.message : t("error.generic"));
  const role = project?.my_role;

  useEffect(() => {
    // Đổi dự án (ví dụ mở thông báo của dự án khác): xóa dữ liệu của dự án cũ.
    setProject(undefined); setFolder(undefined); setContainer(undefined); setDocs([]); setVersions([]); setError("");
    api.project(id).then(setProject).catch(fail);
    api.folders(id).then(setFolders).catch(fail);
    api.members(id).then(setMembers).catch(() => {});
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

  /** Mở một hồ sơ (từ tìm kiếm, duyệt, vấn đề): chuyển sang thẻ Thư mục và chọn đúng thư mục. */
  const openDocument = async (containerId: string, folderId?: string) => {
    let f = folderId;
    if (!f) {
      const vs = await api.versions(containerId).catch(() => []);
      if (vs.length === 0) return;
      // tìm thư mục chứa hồ sơ qua tìm kiếm theo tên
      const all = await Promise.all(folders.map(async (fo) => ({ fo, list: await api.containers(fo.id).catch(() => []) })));
      f = all.find((x) => x.list.some((c) => c.id === containerId))?.fo.id;
    }
    if (f) setFolder(f);
    setContainer(containerId);
    go("docs");
  };

  if (!project) return <div className="page">{error && <div className="card field-error">{error}</div>}</div>;
  const docName = docs.find((d) => d.id === container)?.name ?? "";
  const tabBtn = (k: Tab, label: string, show = true) =>
    show && <button key={k} className={tab === k ? "" : "secondary"} onClick={() => go(k)}>{label}</button>;
  return (
    <div className="page">
      <div className="row" style={{ alignItems: "center", marginBottom: 12 }}>
        <h2 style={{ color: "var(--navy)", margin: 0, flex: "0 0 auto" }}>{project.code} · {project.name}</h2>
        <div style={{ flex: 1 }} />
        <SearchBox projectId={id} onPick={(h) => openDocument(h.container_id, h.folder_id)} />
      </div>
      <div className="tabs">
        {tabBtn("dashboard", t("tab.dashboard"))}
        {tabBtn("docs", t("folders.title"))}
        {tabBtn("reviews", t("tab.reviews"))}
        {tabBtn("transmittals", t("tab.transmittals"))}
        {tabBtn("issues", t("tab.issues"))}
        {tabBtn("members", t("members.title"), can.members(role))}
        {tabBtn("audit", t("audit.title"), can.share(role))}
      </div>
      {error && <div className="field-error" style={{ marginBottom: 8 }}>{error}</div>}
      {tab === "dashboard" && <DashboardPanel projectId={id} onGo={(k) => go(k)} />}
      {tab === "reviews" && <ReviewsPanel projectId={id} role={role} onOpenDocument={(c) => openDocument(c)} onChanged={() => { loadVersions(); loadDocs(); }} />}
      {tab === "transmittals" && <TransmittalsPanel projectId={id} role={role} members={members} openId={openId} onOpen={(x) => go("transmittals", x)} />}
      {tab === "issues" && (
        <IssuesPanel projectId={id} role={role} members={members} openId={openId} onOpen={(x) => go("issues", x)}
          draft={draft} onDraftUsed={() => setDraft(undefined)} onOpenDocument={(c) => openDocument(c)} />
      )}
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
          <div className="stack" style={{ gap: 16 }}>
            {folder && can.upload(role) && (
              <UploadForm onUpload={async (name, file, title) => {
                const v = await api.upload(id, folder, name, file, title);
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
                <VersionTable versions={versions} role={role} downloadUrl={api.downloadUrl} members={members}
                  onView={setViewing}
                  onRequestReview={async (vid, to, s, r, m) => { await api.requestReview(vid, to, s, r, m); }}
                  onTransition={async (vid, to, s) => { await api.transition(vid, to, s); loadVersions(); loadDocs(); }} />
                {can.upload(role) && (
                  <button className="secondary" style={{ marginTop: 8 }} onClick={() => {
                    setDraft({ version_id: versions[0].id, label: `${docName} · ${versions[0].revision}` });
                    go("issues");
                  }}>{t("issue.new")}</button>
                )}
              </div>
            )}
          </div>
        </div>
      )}
      {viewing && (
        <Viewer versionId={viewing.id} title={`${docName} · ${viewing.revision}`} onClose={() => setViewing(undefined)}
          onIssue={can.upload(role) ? (p) => {
            setDraft({ version_id: viewing.id, ifc_guid: p.guid, title: `${p.type} ${p.name}`.trim(), label: `${docName} · ${viewing.revision} · ${p.guid}` });
            setViewing(undefined);
            go("issues");
          } : undefined} />
      )}
    </div>
  );
}
