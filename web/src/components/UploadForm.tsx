import { useState, type FormEvent } from "react";
import { ApiError, type Version } from "../api";
import { useT } from "../i18n";

type Props = { onUpload: (documentName: string, file: File, title: string) => Promise<Version> };

export default function UploadForm({ onUpload }: Props) {
  const { t } = useT();
  const [name, setName] = useState("");
  const [title, setTitle] = useState("");
  const [file, setFile] = useState<File | null>(null);
  const [busy, setBusy] = useState(false);
  const [nameError, setNameError] = useState("");
  const [error, setError] = useState("");
  const [done, setDone] = useState("");
  const [inputKey, setInputKey] = useState(0);

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (!file) return;
    setBusy(true); setNameError(""); setError(""); setDone("");
    try {
      const v = await onUpload(name.trim(), file, title.trim());
      setDone(t("upload.done", { rev: v.revision }));
      setFile(null);
      setInputKey((k) => k + 1);
    } catch (err) {
      if (err instanceof ApiError && err.code === "invalid_name") setNameError(err.message);
      else setError(err instanceof ApiError ? err.message : t("error.generic"));
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="card" onSubmit={submit} style={{ display: "grid", gap: 8 }}>
      <h4 style={{ margin: 0 }}>{t("upload.title")}</h4>
      <div className="row">
        <label style={{ flex: 1 }}>
          {t("upload.name")}
          <input aria-label={t("upload.name")} value={name} onChange={(e) => setName(e.target.value.toUpperCase())}
            placeholder="WCS01-WAC-ZZ-02-DR-S-0101" required />
          {nameError && <span className="field-error" role="alert">{nameError}</span>}
        </label>
        <label style={{ flex: 1 }}>
          {t("upload.docTitle")}
          <input aria-label={t("upload.docTitle")} value={title} onChange={(e) => setTitle(e.target.value)} maxLength={300} />
        </label>
        <label>
          {t("upload.file")}
          <input key={inputKey} aria-label={t("upload.file")} type="file" onChange={(e) => setFile(e.target.files?.[0] ?? null)} required />
        </label>
        <button type="submit" disabled={busy || !file}>{busy ? t("upload.progress") : t("upload.submit")}</button>
      </div>
      {error && <div className="field-error">{error}</div>}
      {done && <div style={{ color: "green" }}>{done}</div>}
    </form>
  );
}
