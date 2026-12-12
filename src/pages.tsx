import {
  closestCenter, DndContext, KeyboardSensor, PointerSensor, useSensor, useSensors,
  type DragEndEvent,
} from "@dnd-kit/core";
import {
  SortableContext, sortableKeyboardCoordinates, useSortable, verticalListSortingStrategy,
} from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import { ChevronDown, ChevronUp, FileText, GripVertical } from "lucide-react";
import type { PDFDocumentProxy } from "pdfjs-dist";
import { movePage } from "./page-order";
import { PageCanvas, usePdfPreview } from "./pdf-preview";

function PageItem({ pdf, page, position, selected, locked, onSelect }: {
  pdf?: PDFDocumentProxy;
  page: number;
  position: number;
  selected: boolean;
  locked: boolean;
  onSelect: () => void;
}) {
  const sortable = useSortable({ id: page, disabled: locked });
  return (
    <li
      ref={sortable.setNodeRef}
      className={`page-item${selected ? " selected" : ""}${sortable.isDragging ? " dragging" : ""}`}
      style={{ transform: CSS.Transform.toString(sortable.transform), transition: sortable.transition }}
    >
      <button type="button" className="page-select" aria-pressed={selected} onClick={onSelect}>
        <span className="page-thumbnail">
          <FileText size={17} aria-hidden />
          <PageCanvas pdf={pdf} page={page} thumbnail />
        </span>
        <span>Pagina {position}</span>
      </button>
      {!locked && (
        <button
          type="button" className="page-grip" ref={sortable.setActivatorNodeRef}
          {...sortable.attributes} {...sortable.listeners}
          aria-label={`Verplaats pagina ${position}`} title="Sleep om te verplaatsen"
        >
          <GripVertical size={17} aria-hidden />
        </button>
      )}
    </li>
  );
}

export function PagesEditor({ path, revision, order, selected, onSelect, onChange, locked }: {
  path: string;
  revision: string;
  order: number[];
  selected: number;
  onSelect: (page: number) => void;
  onChange: (order: number[]) => void;
  locked: boolean;
}) {
  const preview = usePdfPreview(path, revision);
  const position = order.indexOf(selected);
  const canMove = !locked && order.length > 1;
  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 5 } }),
    useSensor(KeyboardSensor, { coordinateGetter: sortableKeyboardCoordinates }),
  );

  function move(page: number, destination: number) {
    if (!canMove) return;
    const next = movePage(order, page, destination);
    if (next !== order) onChange(next);
  }

  function onDragEnd({ active, over }: DragEndEvent) {
    if (typeof active.id === "number" && typeof over?.id === "number") {
      move(active.id, over.id);
    }
  }

  return (
    <div className="pages-workspace">
      <aside className="page-sidebar" aria-label="Paginavolgorde">
        <div className="page-sidebar-header">
          <h3>Pagina’s</h3>
          <div className="page-arrows">
            <button type="button" className="button secondary icon-button"
              aria-label="Geselecteerde pagina omhoog" title="Pagina omhoog"
              disabled={!canMove || position <= 0}
              onClick={() => move(selected, order[position - 1])}
            ><ChevronUp size={16} aria-hidden /></button>
            <button type="button" className="button secondary icon-button"
              aria-label="Geselecteerde pagina omlaag" title="Pagina omlaag"
              disabled={!canMove || position < 0 || position >= order.length - 1}
              onClick={() => move(selected, order[position + 1])}
            ><ChevronDown size={16} aria-hidden /></button>
          </div>
        </div>
        <DndContext
          sensors={sensors}
          collisionDetection={closestCenter}
          onDragStart={({ active }) => {
            if (typeof active.id === "number") onSelect(active.id);
          }}
          onDragEnd={onDragEnd}
          accessibility={{
            screenReaderInstructions: {
              draggable: "Druk op spatie om te verplaatsen. Gebruik de pijltjestoetsen en bevestig met spatie of annuleer met Escape.",
            },
            announcements: {
              onDragStart: ({ active }) => `Pagina ${order.indexOf(Number(active.id)) + 1} opgepakt.`,
              onDragOver: ({ over }) => over ? `Positie ${order.indexOf(Number(over.id)) + 1}.` : undefined,
              onDragEnd: ({ over }) => over ? `Verplaatst naar positie ${order.indexOf(Number(over.id)) + 1}.` : "Verplaatsen geannuleerd.",
              onDragCancel: () => "Verplaatsen geannuleerd.",
            },
          }}
        >
          <ol className="page-list">
            <SortableContext items={order} strategy={verticalListSortingStrategy}>
              {order.map((page, index) => (
                <PageItem
                  key={page}
                  pdf={preview?.document}
                  page={page}
                  position={index + 1}
                  selected={page === selected}
                  locked={!canMove}
                  onSelect={() => onSelect(page)}
                />
              ))}
            </SortableContext>
          </ol>
        </DndContext>
        {canMove && <p className="page-hint">Sleep met het handvat om de volgorde te wijzigen.</p>}
      </aside>

      <section className="page-stage" aria-label="Paginavoorbeeld">
        {position >= 0 && <div className="page-stage-header">Pagina {position + 1} van {order.length}</div>}
        <div className="page-stage-body">
          {position < 0 ? <p className="preview-message">Deze PDF heeft geen pagina’s.</p>
            : preview?.error ? <p className="preview-message">Voorbeeld niet beschikbaar. {preview.error}</p>
            : <PageCanvas key={`${revision}:${selected}`} pdf={preview?.document} page={selected} />}
        </div>
      </section>
    </div>
  );
}
