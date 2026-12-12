import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { ask, open } from "@tauri-apps/plugin-dialog";
import {
  ArrowUpFromLine, FileText, FolderOpen, Info, Save, Tags,
} from "lucide-react";
import { useEffect, useEffectEvent, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { MetadataEditor, type Metadata } from "./metadata";
import "./style.css";

type PdfFile = {
  path: string;
  name: string;
  revision: string;
  pageCount: number;
  metadata: Metadata;
  xmpError: string | null;
  signed: boolean;
};

function App() {
  const [file, setFile] = useState<PdfFile>();
  const [draft, setDraft] = useState<Metadata>();
  const [busy, setBusy] = useState(false);
  const [dragging, setDragging] = useState(false);
  const [error, setError] = useState("");
  const [saved, setSaved] = useState(false);
  const [session, setSession] = useState(0);
  const working = useRef(false);

  const changed = Boolean(file && draft && (
    draft.xmp !== file.metadata.xmp ||
    JSON.stringify(draft.fields) !== JSON.stringify(file.metadata.fields)
  ));

  async function run(action: () => Promise<void>) {
    if (working.current) return;
    working.current = true;
    setBusy(true);
    setError("");
    try {
      await action();
    } catch (reason) {
      setError(String(reason));
    } finally {
      working.current = false;
      setBusy(false);
    }
  }

  async function loadFile(path: string) {
    if (changed && !(await ask("Wil je je wijzigingen verwerpen en een PDF openen?", {
      title: "Niet-opgeslagen wijzigingen",
      kind: "warning",
    }))) return;

    const opened = await invoke<PdfFile>("open_pdf", { path });
    setFile(opened);
    setDraft(opened.metadata);
    setSession((count) => count + 1);
    setSaved(false);
  }

  function browse() {
    void run(async () => {
      const path = await open({
        title: "Open PDF",
        multiple: false,
        filters: [{ name: "PDF", extensions: ["pdf"] }],
      });
      if (path) await loadFile(path);
    });
  }

  function save() {
    if (!file || !draft || !changed || file.signed) return;
    void run(async () => {
      const updated = await invoke<PdfFile>("save_metadata", {
        path: file.path,
        revision: file.revision,
        metadata: draft,
      });
      setFile(updated);
      setDraft(updated.metadata);
      setSaved(true);
    });
  }

  const dropFiles = useEffectEvent((paths: string[]) => {
    void run(async () => {
      if (paths.length !== 1) throw new Error("Sleep één PDF-bestand tegelijk naar de app.");
      await loadFile(paths[0]);
    });
  });

  const keyboardShortcut = useEffectEvent((event: KeyboardEvent) => {
    if (!(event.metaKey || event.ctrlKey) || event.altKey || event.shiftKey) return;
    switch (event.key.toLowerCase()) {
      case "o":
        event.preventDefault();
        browse();
        break;
      case "s":
        event.preventDefault();
        save();
        break;
    }
  });

  useEffect(() => {
    const stop = getCurrentWebview().onDragDropEvent(({ payload }) => {
      setDragging(payload.type === "enter" || payload.type === "over");
      if (payload.type === "drop") dropFiles(payload.paths);
    });
    const onKey = (event: KeyboardEvent) => keyboardShortcut(event);
    void stop.catch((reason) => setError(String(reason)));
    window.addEventListener("keydown", onKey);
    return () => {
      void stop.then((unlisten) => unlisten()).catch(() => undefined);
      window.removeEventListener("keydown", onKey);
    };
  }, []);

  return (
    <div className="shell">
      <header className="topbar">
        <div className="brand">
          <span className="brand-mark"><FileText size={20} aria-hidden /></span>
          <span>PDF Toolbox</span>
        </div>
        {file && (
          <button type="button" className="button secondary" onClick={browse} disabled={busy}>
            <FolderOpen size={17} aria-hidden /> Open PDF
          </button>
        )}
      </header>

      <main>
        <div className="heading">
          <span className="section-icon"><Tags size={22} aria-hidden /></span>
          <div>
            <h1>Metadata</h1>
            <p>Bekijk en wijzig de documentgegevens van een PDF.</p>
          </div>
        </div>

        {error && <p className="error" role="alert">{error}</p>}

        {(!file || !draft) ? (
          <section className={dragging ? "drop-zone is-dragging" : "drop-zone"} aria-label="PDF importeren">
            <span className="upload-icon"><ArrowUpFromLine size={26} aria-hidden /></span>
            <h2>Sleep een PDF hierheen</h2>
            <p>of kies een bestand op je computer</p>
            <button type="button" className="button primary" onClick={browse} disabled={busy}>
              <FolderOpen size={17} aria-hidden /> Open PDF
            </button>
            {busy && <span className="load-status" role="status">PDF openen…</span>}
          </section>
        ) : (
          <form className="document" onSubmit={(event) => {
            event.preventDefault();
            save();
          }}>
            <div className="file-row">
              <span className="file-icon"><FileText size={21} aria-hidden /></span>
              <div className="file-details">
                <h2 title={file.path}>{file.name}</h2>
                <p>{file.pageCount} {file.pageCount === 1 ? "pagina" : "pagina’s"}</p>
              </div>
            </div>

            {file.signed && (
              <p className="notice signed-notice">
                <Info size={16} aria-hidden /> Deze PDF is digitaal ondertekend. Je kunt de metadata bekijken.
              </p>
            )}
            <MetadataEditor
              key={session}
              value={draft}
              xmpError={file.xmpError}
              locked={busy || file.signed}
              onChange={(metadata) => {
                setDraft(metadata);
                setSaved(false);
              }}
            />

            <div className="form-footer">
              <span className="save-status" role="status">
                {busy ? "Bezig…" : saved ? "Opgeslagen in dit bestand" : changed ? "Niet-opgeslagen wijzigingen" : ""}
              </span>
              <button type="submit" className="button primary" disabled={!changed || busy || file.signed}>
                <Save size={16} aria-hidden /> Opslaan
              </button>
            </div>
          </form>
        )}
      </main>

      {file && dragging && (
        <div className="drop-overlay" aria-hidden>
          <div><ArrowUpFromLine size={28} /> Laat los om een PDF te openen</div>
        </div>
      )}
    </div>
  );
}

createRoot(document.getElementById("root")!).render(<App />);
