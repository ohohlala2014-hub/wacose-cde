CREATE TABLE users (
    id            UUID PRIMARY KEY,
    email         TEXT NOT NULL,
    display_name  TEXT NOT NULL,
    password_hash TEXT NOT NULL,
    is_admin      BOOLEAN NOT NULL DEFAULT false,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX users_email_lower ON users (lower(email));

CREATE TABLE projects (
    id         UUID PRIMARY KEY,
    code       TEXT NOT NULL UNIQUE,
    name       TEXT NOT NULL,
    naming     JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE project_members (
    project_id UUID NOT NULL REFERENCES projects(id),
    user_id    UUID NOT NULL REFERENCES users(id),
    role       TEXT NOT NULL CHECK (role IN ('admin', 'lead', 'member', 'viewer')),
    PRIMARY KEY (project_id, user_id)
);

CREATE TABLE folders (
    id         UUID PRIMARY KEY,
    project_id UUID NOT NULL REFERENCES projects(id),
    parent_id  UUID REFERENCES folders(id),
    name       TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE NULLS NOT DISTINCT (project_id, parent_id, name)
);

CREATE TABLE containers (
    id         UUID PRIMARY KEY,
    project_id UUID NOT NULL REFERENCES projects(id),
    folder_id  UUID NOT NULL REFERENCES folders(id),
    name       TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (project_id, name)
);

-- Một phiên bản không bao giờ bị sửa sau khi ở trạng thái 'ready'.
-- Phiên bản 'pending' (đang tải lên) chưa có mã phiên bản; mã được cấp khi hoàn tất.
CREATE TABLE versions (
    id                UUID PRIMARY KEY,
    container_id      UUID NOT NULL REFERENCES containers(id),
    seq               INTEGER,
    revision          TEXT,
    state             TEXT NOT NULL CHECK (state IN ('wip', 'shared', 'published', 'archived')),
    suitability       TEXT NOT NULL,
    status            TEXT NOT NULL CHECK (status IN ('pending', 'ready')),
    object_key        TEXT NOT NULL,
    original_filename TEXT NOT NULL,
    sha256            TEXT,
    size_bytes        BIGINT,
    created_by        UUID NOT NULL REFERENCES users(id),
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    ready_at          TIMESTAMPTZ,
    UNIQUE (container_id, seq),
    CHECK ((status = 'pending') = (seq IS NULL)),
    CHECK ((status = 'pending') = (revision IS NULL))
);
CREATE INDEX versions_container ON versions (container_id, seq DESC);

CREATE OR REPLACE FUNCTION versions_freeze_ready() RETURNS trigger AS $$
BEGIN
    IF TG_OP = 'DELETE' AND OLD.status = 'ready' THEN
        RAISE EXCEPTION 'ready versions cannot be deleted';
    END IF;
    IF TG_OP = 'UPDATE' AND OLD.status = 'ready' THEN
        RAISE EXCEPTION 'ready versions are immutable';
    END IF;
    RETURN COALESCE(NEW, OLD);
END $$ LANGUAGE plpgsql;
CREATE TRIGGER versions_freeze BEFORE UPDATE OR DELETE ON versions
    FOR EACH ROW EXECUTE FUNCTION versions_freeze_ready();

CREATE TABLE audit_log (
    id         BIGSERIAL PRIMARY KEY,
    project_id UUID REFERENCES projects(id),
    actor      UUID NOT NULL REFERENCES users(id),
    action     TEXT NOT NULL,
    target     JSONB NOT NULL,
    at         TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX audit_log_project ON audit_log (project_id, id DESC);

CREATE OR REPLACE FUNCTION audit_log_append_only() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'audit_log is append-only';
END $$ LANGUAGE plpgsql;
CREATE TRIGGER audit_log_no_change BEFORE UPDATE OR DELETE ON audit_log
    FOR EACH ROW EXECUTE FUNCTION audit_log_append_only();
CREATE TRIGGER audit_log_no_truncate BEFORE TRUNCATE ON audit_log
    FOR EACH STATEMENT EXECUTE FUNCTION audit_log_append_only();
