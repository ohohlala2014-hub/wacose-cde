import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import UploadForm from "./UploadForm";
import { ApiError } from "../api";

afterEach(cleanup);

describe("UploadForm", () => {
  it("shows the Vietnamese name error from a 422 next to the name field", async () => {
    const onUpload = vi.fn().mockRejectedValue(
      new ApiError(422, "invalid_name", "Trường `number` không hợp lệ: '12' không khớp mẫu ^[0-9]{4}$", "number"),
    );
    render(<UploadForm onUpload={onUpload} />);
    fireEvent.change(screen.getByLabelText("Tên hồ sơ (ISO 19650)"), { target: { value: "WCS01-WAC-ZZ-02-DR-S-12" } });
    fireEvent.change(screen.getByLabelText("File"), { target: { files: [new File(["x"], "Bản vẽ.pdf")] } });
    fireEvent.submit(screen.getByText("Tải lên").closest("form")!);
    await waitFor(() => expect(screen.getByRole("alert").textContent).toContain("không hợp lệ"));
    expect(onUpload).toHaveBeenCalledWith("WCS01-WAC-ZZ-02-DR-S-12", expect.any(File), "");
  });
});
