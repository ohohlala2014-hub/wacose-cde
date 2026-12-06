-- Giai đoạn 1b–2: luồng duyệt, phiếu chuyển giao, vấn đề/RFI, thông báo.

ALTER TABLE containers ADD COLUMN title TEXT NOT NULL DEFAULT '';
-- Tiêu đề đề xuất lúc bắt đầu tải lên; chỉ áp vào hồ sơ khi tải lên hoàn tất.
ALTER TABLE versions ADD COLUMN title TEXT NOT NULL DEFAULT '';

CREATE TABLE reviews (
    id                 UUID PRIMARY KEY,
    project_id         UUID NOT NULL REFERENCES projects(id),
    version_id         UUID NOT NULL REFERENCES versions(id),
    target_state       TEXT NOT NULL CHECK (target_state IN ('shared', 'published', 'archived')),
    target_suitability TEXT NOT NULL,
    message            TEXT NOT NULL DEFAULT '',
    requested_by       UUID NOT NULL REFERENCES users(id),
    reviewer_id        UUID NOT NULL REFERENCES users(id),
    status             TEXT NOT NULL CHECK (status IN ('pending', 'approved', 'rejected', 'superseded')) DEFAULT 'pending',
    comment            TEXT NOT NULL DEFAULT '',
    result_version_id  UUID REFERENCES versions(id),
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    decided_at         TIMESTAMPTZ
);
-- Mỗi phiên bản chỉ có một yêu cầu duyệt đang chờ.
CREATE UNIQUE INDEX reviews_one_pending ON reviews (version_id) WHERE status = 'pending';
CREATE INDEX reviews_project ON reviews (project_id, created_at DESC);

CREATE TABLE transmittals (
    id         UUID PRIMARY KEY,
    project_id UUID NOT NULL REFERENCES projects(id),
    number     INTEGER NOT NULL,
    subject    TEXT NOT NULL,
    message    TEXT NOT NULL DEFAULT '',
    sender_id  UUID NOT NULL REFERENCES users(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (project_id, number)
);
CREATE TABLE transmittal_items (
    transmittal_id UUID NOT NULL REFERENCES transmittals(id),
    version_id     UUID NOT NULL REFERENCES versions(id),
    PRIMARY KEY (transmittal_id, version_id)
);
CREATE TABLE transmittal_recipients (
    transmittal_id  UUID NOT NULL REFERENCES transmittals(id),
    user_id         UUID NOT NULL REFERENCES users(id),
    acknowledged_at TIMESTAMPTZ,
    PRIMARY KEY (transmittal_id, user_id)
);

CREATE TABLE issues (
    id           UUID PRIMARY KEY,
    project_id   UUID NOT NULL REFERENCES projects(id),
    number       INTEGER NOT NULL,
    kind         TEXT NOT NULL CHECK (kind IN ('issue', 'rfi')) DEFAULT 'issue',
    title        TEXT NOT NULL,
    description  TEXT NOT NULL DEFAULT '',
    status       TEXT NOT NULL CHECK (status IN ('open', 'in_progress', 'resolved', 'closed')) DEFAULT 'open',
    priority     TEXT NOT NULL CHECK (priority IN ('low', 'normal', 'high', 'critical')) DEFAULT 'normal',
    assignee_id  UUID REFERENCES users(id),
    due_date     DATE,
    container_id UUID REFERENCES containers(id),
    version_id   UUID REFERENCES versions(id),
    ifc_guid     TEXT,
    created_by   UUID NOT NULL REFERENCES users(id),
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (project_id, number)
);
CREATE TABLE issue_comments (
    id         UUID PRIMARY KEY,
    issue_id   UUID NOT NULL REFERENCES issues(id),
    author_id  UUID NOT NULL REFERENCES users(id),
    body       TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE notifications (
    id         UUID PRIMARY KEY,
    user_id    UUID NOT NULL REFERENCES users(id),
    project_id UUID REFERENCES projects(id),
    kind       TEXT NOT NULL,
    title      TEXT NOT NULL,
    link       TEXT NOT NULL DEFAULT '',
    read_at    TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX notifications_user ON notifications (user_id, created_at DESC);
