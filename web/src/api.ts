export type Role = "admin" | "lead" | "member" | "viewer";
export type DocState = "wip" | "shared" | "published" | "archived";

export interface User { id: string; email: string; display_name: string; is_admin: boolean }
export interface Project { id: string; code: string; name: string; my_role?: Role }
export interface Folder { id: string; parent_id: string | null; name: string }
export interface ContainerSummary { id: string; name: string; revision: string; state: DocState; suitability: string; updated_at: string }
export interface Version {
  id: string; container_id: string; revision: string; state: DocState; suitability: string;
  original_filename: string; size_bytes: number; ready_at: string;
}
export interface AuditEntry { id: number; actor_name: string; action: string; target: Record<string, unknown>; at: string }
export interface Member { user_id: string; email: string; display_name: string; role: Role }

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

  /** Tải lên ba bước: xin đường dẫn, PUT file thẳng lên kho, báo hoàn tất. */
  async upload(pid: string, folder_id: string, document_name: string, file: File): Promise<Version> {
    const b = await req<{ version_id: string; upload_url: string }>("POST", `/api/projects/${pid}/uploads`, {
      folder_id, document_name, original_filename: file.name, size_bytes: file.size,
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
};
