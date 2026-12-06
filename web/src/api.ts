export type Role = "admin" | "lead" | "member" | "viewer";
export type DocState = "wip" | "shared" | "published" | "archived";

export interface User { id: string; email: string; display_name: string; is_admin: boolean }
export interface Project { id: string; code: string; name: string; my_role?: Role }
export interface Folder { id: string; parent_id: string | null; name: string }
export interface ContainerSummary { id: string; name: string; title: string; revision: string; state: DocState; suitability: string; updated_at: string }
export interface Version {
  id: string; container_id: string; revision: string; state: DocState; suitability: string;
  original_filename: string; size_bytes: number; ready_at: string;
}
export interface AuditEntry { id: number; actor_name: string; action: string; target: Record<string, unknown>; at: string }
export interface Member { user_id: string; email: string; display_name: string; role: Role }

export type ReviewStatus = "pending" | "approved" | "rejected" | "superseded";
export interface Review {
  id: string; version_id: string; container_id: string; document_name: string; revision: string | null;
  from_state: DocState; target_state: DocState; target_suitability: string; message: string;
  requested_by: string; requester_name: string; reviewer_id: string; reviewer_name: string;
  status: ReviewStatus; comment: string; created_at: string; decided_at: string | null;
}
export interface Transmittal {
  id: string; number: number; subject: string; message: string; sender_id: string; sender_name: string;
  created_at: string; item_count: number; recipient_count: number; acknowledged_count: number;
}
export interface TransmittalDetail extends Transmittal {
  items: { version_id: string; container_id: string; document_name: string; revision: string | null; state: DocState; suitability: string; original_filename: string }[];
  recipients: { user_id: string; display_name: string; email: string; acknowledged_at: string | null }[];
}
export type IssueStatus = "open" | "in_progress" | "resolved" | "closed";
export type Priority = "low" | "normal" | "high" | "critical";
export interface Issue {
  id: string; number: number; kind: "issue" | "rfi"; title: string; description: string; status: IssueStatus;
  priority: Priority; assignee_id: string | null; assignee_name: string | null; due_date: string | null;
  container_id: string | null; document_name: string | null; version_id: string | null; ifc_guid: string | null;
  created_by: string; creator_name: string; created_at: string; updated_at: string; comment_count: number;
}
export interface IssueDetail extends Issue { comments: { id: string; author_name: string; body: string; created_at: string }[] }
export interface NewIssue {
  kind: "issue" | "rfi"; title: string; description?: string; priority?: Priority; assignee_id?: string | null;
  due_date?: string | null; version_id?: string | null; container_id?: string | null; ifc_guid?: string | null;
}
export interface Notification { id: string; project_id: string | null; kind: string; title: string; link: string; read_at: string | null; created_at: string }
export interface SearchHit {
  container_id: string; folder_id: string; folder_name: string; name: string; title: string;
  revision: string | null; state: DocState; original_filename: string; updated_at: string | null;
}
export interface Dashboard {
  documents_by_state: Partial<Record<DocState, number>>; pending_reviews: number; my_pending_reviews: number;
  open_issues: number; overdue_issues: number; my_open_issues: number; transmittals: number;
  unacknowledged_for_me: number; recent_activity: AuditEntry[];
}
export interface ViewInfo { url: string; kind: "pdf" | "ifc" | "image" | "text" | "other"; filename: string }

export class ApiError extends Error {
  constructor(public status: number, public code: string, message: string, public field?: string) {
    super(message);
  }
}

async function req<T>(method: string, path: string, body?: unknown): Promise<T> {
  const res = await fetch(path, {
    method,
    credentials: "include",
    headers: body === undefined ? {} : { "Content-Type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  if (!res.ok) {
    // Phiên đăng nhập hết hạn: quay về trang đăng nhập.
    if (res.status === 401 && path !== "/api/me" && path !== "/api/auth/login") window.location.assign("/");
    const e = await res.json().catch(() => ({}));
    throw new ApiError(res.status, e.code ?? "error", e.message ?? res.statusText, e.field);
  }
  return res.status === 204 ? (undefined as T) : res.json();
}

export const api = {
  me: () => req<User>("GET", "/api/me"),
  login: (email: string, password: string) => req<User>("POST", "/api/auth/login", { email, password }),
  register: (email: string, display_name: string, password: string) =>
    req<User>("POST", "/api/auth/register", { email, display_name, password }),
  logout: () => req<void>("POST", "/api/auth/logout"),
  users: () => req<User[]>("GET", "/api/users"),
  projects: () => req<Project[]>("GET", "/api/projects"),
  project: (id: string) => req<Project>("GET", `/api/projects/${id}`),
  createProject: (code: string, name: string) => req<Project>("POST", "/api/projects", { code, name }),
  members: (pid: string) => req<Member[]>("GET", `/api/projects/${pid}/members`),
  setMember: (pid: string, uid: string, role: Role | null) => req<void>("PUT", `/api/projects/${pid}/members/${uid}`, { role }),
  folders: (pid: string) => req<Folder[]>("GET", `/api/projects/${pid}/folders`),
  createFolder: (pid: string, name: string, parent_id: string | null) =>
    req<Folder>("POST", `/api/projects/${pid}/folders`, { name, parent_id }),
  containers: (fid: string) => req<ContainerSummary[]>("GET", `/api/folders/${fid}/containers`),
  versions: (cid: string) => req<Version[]>("GET", `/api/containers/${cid}/versions`),
  transition: (vid: string, to: DocState, suitability: string) =>
    req<Version>("POST", `/api/versions/${vid}/transition`, { to, suitability }),
  audit: (pid: string) => req<AuditEntry[]>("GET", `/api/projects/${pid}/audit?limit=200`),
  downloadUrl: (vid: string) => `/api/versions/${vid}/download`,
  view: (vid: string) => req<ViewInfo>("GET", `/api/versions/${vid}/view`),
  requestReview: (vid: string, to: DocState, suitability: string, reviewer_id: string, message: string) =>
    req<Review>("POST", `/api/versions/${vid}/reviews`, { to, suitability, reviewer_id, message }),
  reviews: (pid: string, status?: ReviewStatus) =>
    req<Review[]>("GET", `/api/projects/${pid}/reviews${status ? `?status=${status}` : ""}`),
  decide: (rid: string, approve: boolean, comment: string) => req<Review>("POST", `/api/reviews/${rid}/decide`, { approve, comment }),
  transmittals: (pid: string) => req<Transmittal[]>("GET", `/api/projects/${pid}/transmittals`),
  transmittal: (tid: string) => req<TransmittalDetail>("GET", `/api/transmittals/${tid}`),
  createTransmittal: (pid: string, subject: string, message: string, version_ids: string[], recipient_ids: string[]) =>
    req<TransmittalDetail>("POST", `/api/projects/${pid}/transmittals`, { subject, message, version_ids, recipient_ids }),
  acknowledge: (tid: string) => req<TransmittalDetail>("POST", `/api/transmittals/${tid}/acknowledge`),
  issues: (pid: string, status?: IssueStatus) => req<Issue[]>("GET", `/api/projects/${pid}/issues${status ? `?status=${status}` : ""}`),
  issue: (iid: string) => req<IssueDetail>("GET", `/api/issues/${iid}`),
  createIssue: (pid: string, body: NewIssue) => req<Issue>("POST", `/api/projects/${pid}/issues`, body),
  updateIssue: (iid: string, patch: Partial<Pick<Issue, "title" | "description" | "status" | "priority" | "assignee_id" | "due_date">>) =>
    req<Issue>("PATCH", `/api/issues/${iid}`, patch),
  comment: (iid: string, body: string) => req<IssueDetail>("POST", `/api/issues/${iid}/comments`, { body }),
  notifications: () => req<{ unread: number; items: Notification[] }>("GET", "/api/notifications"),
  readNotification: (id: string) => req<void>("POST", `/api/notifications/${id}/read`),
  readAllNotifications: () => req<void>("POST", "/api/notifications/read-all"),
  search: (pid: string, q: string) => req<SearchHit[]>("GET", `/api/projects/${pid}/search?q=${encodeURIComponent(q)}`),
  dashboard: (pid: string) => req<Dashboard>("GET", `/api/projects/${pid}/dashboard`),

  /** Tải lên ba bước: xin đường dẫn, PUT file thẳng lên kho, báo hoàn tất. */
  async upload(pid: string, folder_id: string, document_name: string, file: File, document_title = ""): Promise<Version> {
    const b = await req<{ version_id: string; upload_url: string }>("POST", `/api/projects/${pid}/uploads`, {
      folder_id, document_name, document_title, original_filename: file.name, size_bytes: file.size,
    });
    const put = await fetch(b.upload_url, { method: "PUT", body: file });
    if (!put.ok) throw new ApiError(put.status, "storage", "Không tải được file lên kho");
    return req<Version>("POST", `/api/versions/${b.version_id}/complete`);
  },
};

export type Api = typeof api;

export const can = {
  upload: (r?: Role) => r === "admin" || r === "lead" || r === "member",
  share: (r?: Role) => r === "admin" || r === "lead",
  publish: (r?: Role) => r === "admin" || r === "lead",
  members: (r?: Role) => r === "admin",
  transmit: (r?: Role) => r === "admin" || r === "lead",
};

/** Quyền cần có để chuyển sang trạng thái đích (người duyệt phải có quyền này). */
export const canApproveTo = (r: Role | undefined, to: DocState) => (to === "shared" ? can.share(r) : can.publish(r));
