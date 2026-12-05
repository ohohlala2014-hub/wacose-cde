import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import VersionTable from "./VersionTable";
import type { Version } from "../api";

afterEach(cleanup);

const shared: Version = {
  id: "v2", container_id: "c", revision: "P02.01", state: "shared", suitability: "S2",
  original_filename: "Bản vẽ.pdf", size_bytes: 3, ready_at: "2026-12-05T10:00:00Z",
};
const wip: Version = { ...shared, id: "v1", revision: "P01.01", state: "wip", suitability: "S0" };

describe("VersionTable", () => {
  it("shows revisions with Vietnamese state labels", () => {
    render(<VersionTable versions={[shared, wip]} role="lead" downloadUrl={(id) => `/d/${id}`} onTransition={vi.fn()} />);
    expect(screen.getByText("P01.01")).toBeTruthy();
    expect(screen.getByText("Đang làm")).toBeTruthy();
    expect(screen.getAllByText("Chia sẻ").length).toBeGreaterThan(0);
    expect(screen.getByText("Phát hành")).toBeTruthy();
  });

  it("hides the publish button from a member", () => {
    render(<VersionTable versions={[shared, wip]} role="member" downloadUrl={(id) => `/d/${id}`} onTransition={vi.fn()} />);
    expect(screen.queryByText("Phát hành")).toBeNull();
    expect(screen.queryByText("Lưu trữ")).toBeNull();
  });
});
