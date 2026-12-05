# Wacose CDE

Môi trường dữ liệu chung (CDE) theo ISO 19650 cho Công ty CP Tư vấn Xây dựng Công trình Thủy (Wacose): quản lý hồ sơ thiết kế, kết cấu và mô hình BIM cho mọi bộ phận.

## Giai đoạn 1a (đã có)

- Đăng nhập; tài khoản đầu tiên là quản trị hệ thống và tạo tài khoản cho người khác.
- Dự án, thành viên với 4 vai trò: Quản trị, Chủ trì, Thành viên, Khách xem.
- Cây thư mục; tải hồ sơ lên thẳng kho S3 qua đường dẫn có chữ ký, file tối đa 2 GB.
- Kiểm tra tên hồ sơ theo ISO 19650-2: `DựÁn-ĐơnVị-Khối-Tầng-Loại-BộMôn-Số`, ví dụ `WCS01-WAC-ZZ-02-DR-S-0101`.
- Bốn trạng thái Đang làm → Chia sẻ → Phát hành → Lưu trữ, mã phiên bản `P01.01` / `C01`, mã mục đích `S0–S4`, `A1–A9`, `B1–B9`.
- Phiên bản đã lưu không bao giờ bị sửa hay xóa (khóa bằng trigger trong PostgreSQL).
- Nhật ký thao tác chỉ ghi thêm.
- Giao diện web tiếng Việt, có tiếng Anh.

## Chạy thử

```bash
cp .env.example .env      # đổi JWT_SECRET
docker compose up --build
```

Mở http://localhost:8000, bấm “Tạo tài khoản quản trị đầu tiên”.

## Phát triển

```bash
docker compose up -d postgres minio
export DATABASE_URL=postgres://cde:cde@localhost:5432/cde
cargo test --workspace                 # kiểm thử Rust (cần PostgreSQL)
CDE_TEST_S3=1 cargo test -p cde-storage  # thêm kiểm thử với MinIO thật
cd web && npm install && npm test && npm run dev
```

## Cấu trúc

| Thư mục | Nội dung |
| --- | --- |
| `crates/cde-domain` | Quy tắc ISO 19650: đặt tên, vòng đời, mã phiên bản, vai trò |
| `crates/cde-db` | Lược đồ PostgreSQL và truy vấn |
| `crates/cde-storage` | Kho file S3 / MinIO |
| `crates/cde-api` | Máy chủ API (Axum) |
| `web/` | Giao diện React + TypeScript |

Các giai đoạn tiếp theo: 1b luồng duyệt và phiếu chuyển giao; 1c xem PDF và mô hình IFC (ifc-lite); 1d tìm kiếm và thông báo.
