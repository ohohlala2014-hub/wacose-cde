import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import ReviewRequest from "./ReviewRequest";
import type { Member, Version } from "../api";

afterEach(cleanup);

const v: Version = {
  id: "v1", container_id: "c", revision: "P01.01", state: "wip", suitability: "S0",
  original_filename: "a.pdf", size_bytes: 3, ready_at: "2026-12-05T10:00:00Z",
};
const members: Member[] = [
  { user_id: "u1", email: "a@x", display_name: "Kỹ sư Bình", role: "member" },
  { user_id: "u2", email: "b@x", display_name: "Chủ trì Lan", role: "lead" },
];

describe("ReviewRequest", () => {
  it("offers only people who may approve, and sends to shared with S1 by default", async () => {
    const onSubmit = vi.fn().mockResolvedValue(undefined);
    render(<ReviewRequest version={v} members={members} onSubmit={onSubmit} />);
    expect(screen.queryByText("Kỹ sư Bình")).toBeNull();
    expect(screen.getByText("Chủ trì Lan")).toBeTruthy();
    fireEvent.submit(screen.getByText("Gửi duyệt").closest("form")!);
    await waitFor(() => expect(onSubmit).toHaveBeenCalledWith("shared", "S1", "u2", ""));
    expect(await screen.findByText("Đã gửi yêu cầu duyệt")).toBeTruthy();
  });

  it("explains when nobody can approve publishing", () => {
    render(<ReviewRequest version={{ ...v, state: "shared" }} members={[members[0]]} onSubmit={vi.fn()} />);
    expect(screen.getByText("Dự án chưa có ai đủ quyền duyệt")).toBeTruthy();
  });
});
