import { invoke } from "@tauri-apps/api/core";
import type { PDFDocumentLoadingTask, PDFDocumentProxy, RenderTask } from "pdfjs-dist";
import workerUrl from "pdfjs-dist/legacy/build/pdf.worker.min.mjs?url";
import { useEffect, useRef, useState } from "react";

export function usePdfPreview(path: string, revision: string) {
  const [result, setResult] = useState<{
    path: string;
    revision: string;
    document?: PDFDocumentProxy;
    error?: string;
  }>();

  useEffect(() => {
    let disposed = false;
    let loading: PDFDocumentLoadingTask | undefined;
    async function read() {
      const [bytes, renderer] = await Promise.all([
        invoke<ArrayBuffer | number[]>("pdf_preview", { path, revision }),
        import("pdfjs-dist/legacy/build/pdf.mjs"),
      ]);
      if (disposed) return;
      const data = bytes instanceof ArrayBuffer ? new Uint8Array(bytes) : Uint8Array.from(bytes);
      const assets = new URL("pdf-assets/", document.baseURI);
      renderer.GlobalWorkerOptions.workerSrc = workerUrl;
      loading = renderer.getDocument({
        data,
        cMapUrl: new URL("cmaps/", assets).href,
        standardFontDataUrl: new URL("standard_fonts/", assets).href,
        iccUrl: new URL("iccs/", assets).href,
        wasmUrl: new URL("wasm/", assets).href,
        useWorkerFetch: false,
        useWasm: false,
      });
      const pdf = await loading.promise;
      if (!disposed) setResult({ path, revision, document: pdf });
    }
    void read().catch((error: unknown) => {
      if (!disposed) setResult({ path, revision, error: String(error) });
    });
    return () => {
      disposed = true;
      if (loading) void loading.destroy().catch(() => undefined);
    };
  }, [path, revision]);

  return result?.path === path && result.revision === revision ? result : undefined;
}

export function PageCanvas({ pdf, page, thumbnail = false }: {
  pdf?: PDFDocumentProxy;
  page: number;
  thumbnail?: boolean;
}) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [visible, setVisible] = useState(!thumbnail);
  const [finished, setFinished] = useState<{ page: number; pdf: PDFDocumentProxy; failed: boolean }>();

  useEffect(() => {
    if (!thumbnail || !canvasRef.current) return;
    const observer = new IntersectionObserver(([entry]) => setVisible(entry.isIntersecting));
    observer.observe(canvasRef.current);
    return () => observer.disconnect();
  }, [thumbnail]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas || !pdf || !visible) return;
    let cancelled = false;
    let render: RenderTask | undefined;
    const document = pdf;

    async function draw(canvas: HTMLCanvasElement) {
      const source = await document.getPage(page);
      if (cancelled) return;
      const natural = source.getViewport({ scale: 1 });
      const bounds = thumbnail ? [100, 116] : [1060, 1300];
      const viewport = source.getViewport({
        scale: Math.min(bounds[0] / natural.width, bounds[1] / natural.height),
      });
      canvas.width = Math.ceil(viewport.width);
      canvas.height = Math.ceil(viewport.height);
      render = source.render({ canvas, viewport, background: "#ffffff" });
      await render.promise;
      if (!cancelled) setFinished({ page, pdf: document, failed: false });
    }

    void draw(canvas).catch(() => {
      if (!cancelled) setFinished({ page, pdf: document, failed: true });
    });
    return () => {
      cancelled = true;
      render?.cancel();
      if (!thumbnail) {
        canvas.width = 0;
        canvas.height = 0;
      }
    };
  }, [page, pdf, thumbnail, visible]);

  const result = finished?.page === page && finished.pdf === pdf ? finished : undefined;
  return (
    <>
      <canvas
        ref={canvasRef}
        className={result && !result.failed ? "page-canvas" : "page-canvas waiting"}
        aria-hidden={thumbnail}
        aria-label={thumbnail ? undefined : "Voorbeeld van geselecteerde pagina"}
      />
      {!thumbnail && (
        <p className="preview-message" role="status" hidden={result && !result.failed}>
          {result?.failed ? "Deze pagina kan niet worden weergegeven." : "Pagina laden…"}
        </p>
      )}
    </>
  );
}
