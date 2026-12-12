import { Plus, X } from "lucide-react";
import { useMemo, useState } from "react";

type Kind = "text" | "name" | "boolean" | "integer" | "real" | "raw";

type Field = {
  key: string;
  kind: Kind;
  value: string;
};

export type Metadata = { fields: Field[]; xmp: string | null };

const standardFields = [
  ["Title", "Titel"],
  ["Author", "Auteur"],
  ["Subject", "Onderwerp"],
  ["Keywords", "Trefwoorden"],
  ["Creator", "Maker / bronprogramma"],
  ["Producer", "PDF-producent"],
  ["CreationDate", "Aangemaakt op"],
  ["ModDate", "Laatst gewijzigd op"],
] as const;

const standardKeys = new Set<string>(standardFields.map(([key]) => key));

const types: Record<Kind, string> = {
  text: "Tekst",
  name: "PDF-naam",
  boolean: "Waar / onwaar",
  integer: "Geheel getal",
  real: "Decimaal getal",
  raw: "Samengestelde PDF-waarde",
};

const RDF = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const XML = "http://www.w3.org/XML/1998/namespace";
const XMLNS = "http://www.w3.org/2000/xmlns/";
const initialXmp = `<x:xmpmeta xmlns:x="adobe:ns:meta/">
  <rdf:RDF xmlns:rdf="${RDF}">
    <rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/">
    </rdf:Description>
  </rdf:RDF>
</x:xmpmeta>`;

const xmpLabels: Record<string, Record<string, string>> = {
  "http://ns.adobe.com/xap/1.0/": {
    CreateDate: "Aangemaakt op",
    ModifyDate: "Laatst gewijzigd op",
    MetadataDate: "Metadata gewijzigd op",
    CreatorTool: "Maker / bronprogramma",
  },
  "http://ns.adobe.com/pdf/1.3/": {
    Producer: "PDF-producent",
    Keywords: "Trefwoorden",
  },
  "http://purl.org/dc/elements/1.1/": {
    title: "Titel",
    creator: "Auteur",
    description: "Beschrijving",
  },
};

function InfoEditor({ fields, onChange, locked }: {
  fields: Field[];
  onChange: (fields: Field[]) => void;
  locked: boolean;
}) {
  const [newKey, setNewKey] = useState("");
  const names = new Map(fields.map((field) => [field.key, field]));
  const custom = fields.filter((field) => (
    !standardKeys.has(field.key) || field.kind !== "text"
  ));
  const key = newKey.trim();
  const canAdd = key !== "" && !names.has(key) && !standardKeys.has(key);

  function update(field: Field) {
    onChange(fields.map((current) => current.key === field.key ? field : current));
  }

  return (
    <>
      <div className="fields">
        {standardFields.map(([key, label]) => {
          const field = names.get(key);
          if (field && field.kind !== "text") return null;
          const isDate = key === "CreationDate" || key === "ModDate";
          return (
            <label key={key}>
              {label}
              <textarea
                rows={1}
                value={field?.value ?? ""}
                placeholder={isDate ? "D:20261212103000Z" : undefined}
                readOnly={locked}
                onChange={(event) => {
                  const value = event.target.value;
                  if (!value) {
                    onChange(fields.filter((current) => current.key !== key));
                  } else if (field) {
                    update({ ...field, value });
                  } else {
                    onChange([...fields, { key, kind: "text", value }]);
                  }
                }}
              />
            </label>
          );
        })}
      </div>
      {(custom.length > 0 || !locked) && (
        <section className="extra-metadata">
          <h3>Extra PDF-velden</h3>
          {custom.map((field) => (
            <div className="custom-field" key={field.key}>
              <label>
                <span className="technical-name">{field.key}</span>
                {field.kind === "boolean" ? (
                  <select
                    value={field.value}
                    disabled={locked}
                    onChange={(event) => update({ ...field, value: event.target.value })}
                  >
                    <option value="true">Waar</option>
                    <option value="false">Onwaar</option>
                  </select>
                ) : (
                  <textarea
                    rows={1}
                    value={field.value}
                    readOnly={locked || field.kind === "raw"}
                    onChange={(event) => update({ ...field, value: event.target.value })}
                  />
                )}
              </label>
              <select
                aria-label={`Type van ${field.key}`}
                value={field.kind}
                disabled={locked}
                onChange={(event) => {
                  const kind = event.target.value as Kind;
                  const value = kind === "boolean" ? "false"
                    : kind === "integer" || kind === "real" ? "0"
                    : field.value;
                  update({ ...field, kind, value });
                }}
              >
                {Object.entries(types).map(([kind, label]) => (
                  (kind !== "raw" || field.kind === "raw") && <option key={kind} value={kind}>{label}</option>
                ))}
              </select>
              {!locked && (
                <button
                  type="button" className="button secondary icon-button"
                  aria-label={`Verwijder ${field.key}`}
                  onClick={() => onChange(fields.filter((current) => current.key !== field.key))}
                >
                  <X size={15} aria-hidden />
                </button>
              )}
            </div>
          ))}
          {!locked && (
            <div className="add-field">
              <input aria-label="Naam van nieuw PDF-veld" placeholder="Veldnaam" value={newKey}
                onChange={(event) => setNewKey(event.target.value)} />
              <button type="button" className="button secondary" disabled={!canAdd}
                onClick={() => {
                  onChange([...fields, { key, kind: "text", value: "" }]);
                  setNewKey("");
                }}>
                <Plus size={16} aria-hidden /> Voeg veld toe
              </button>
            </div>
          )}
        </section>
      )}
    </>
  );
}

function xmpFields(xml: string) {
  const document = new DOMParser().parseFromString(xml, "application/xml");
  const rdf = document.getElementsByTagNameNS(RDF, "RDF")[0];
  if (!rdf) return [];

  const fields: { label: string; path: string; value: string; write: (value: string) => string }[] = [];
  function add(label: string, path: string, value: string, set: (value: string) => void) {
    fields.push({
      label, path, value,
      write: (next) => {
        set(next);
        return new XMLSerializer().serializeToString(document);
      },
    });
  }

  for (const element of Array.from(rdf.getElementsByTagName("*"))) {
    const ancestry: Element[] = [];
    for (let node: Element | null = element; node && node !== rdf; node = node.parentElement) {
      if (!(node.namespaceURI === RDF && node.localName === "Description")) ancestry.unshift(node);
    }
    const path = ancestry.map((node) => node.tagName).join(" / ");
    for (const attribute of Array.from(element.attributes)) {
      if (attribute.namespaceURI === XMLNS || attribute.namespaceURI === XML ||
          (attribute.namespaceURI === RDF && attribute.localName !== "resource")) continue;

      const label = xmpLabels[attribute.namespaceURI ?? ""]?.[attribute.localName] ?? attribute.name;
      add(label, path ? `${path} / @${attribute.name}` : attribute.name, attribute.value,
        (value) => { attribute.value = value; });
    }

    if (element.children.length > 0 || (element.namespaceURI === RDF && element.localName !== "li") ||
        element.hasAttributeNS(RDF, "resource")) continue;

    const property = ancestry.reverse().find((node) => node.namespaceURI !== RDF) ?? element;
    const label = xmpLabels[property.namespaceURI ?? ""]?.[property.localName] ?? property.tagName;
    const language = element.getAttributeNS(XML, "lang");
    add(label, language ? `${path} (${language})` : path, element.textContent ?? "",
      (value) => { element.textContent = value; });
  }
  return fields;
}

function XmpEditor({ xml, error, onChange, locked }: {
  xml: string | null;
  error: string | null;
  onChange: (xml: string) => void;
  locked: boolean;
}) {
  const [mode, setMode] = useState<"fields" | "xml">("fields");
  const fields = useMemo(() => xml !== null && mode === "fields" ? xmpFields(xml) : [], [xml, mode]);

  if (error) return <p className="error">{error}</p>;
  if (xml === null) {
    return (
      <div className="xmp-empty">
        <p>Deze PDF heeft geen XMP-pakket.</p>
        {!locked && <button type="button" className="button secondary" onClick={() => {
          setMode("xml");
          onChange(initialXmp);
        }}><Plus size={16} aria-hidden /> Voeg XMP toe</button>}
      </div>
    );
  }

  return (
    <>
      <div className="xmp-heading">
        <p>PDF-informatie en XMP worden apart opgeslagen.</p>
        <button type="button" className="button secondary" onClick={() => {
          setMode(mode === "fields" ? "xml" : "fields");
        }}>{mode === "fields" ? "Toon XML" : "Toon velden"}</button>
      </div>
      {mode === "xml" ? (
        <label className="xml-label">
          XMP XML
          <textarea className="xml-source" readOnly={locked} value={xml} wrap="off" spellCheck={false}
            onChange={(event) => onChange(event.target.value)} />
        </label>
      ) : (
        <div className="fields">
          {fields.map((field, index) => (
            <label key={index}>
              {field.label}
              <span className="technical-name">{field.path}</span>
              <textarea rows={1} value={field.value} readOnly={locked}
                onChange={(event) => onChange(field.write(event.target.value))} />
            </label>
          ))}
          {fields.length === 0 && <p className="notice wide">Open de XML om het XMP-pakket te bekijken of te bewerken.</p>}
        </div>
      )}
    </>
  );
}

export function MetadataEditor({ value, onChange, xmpError, locked }: {
  value: Metadata;
  onChange: (metadata: Metadata) => void;
  xmpError: string | null;
  locked: boolean;
}) {
  const [source, setSource] = useState<"info" | "xmp">("info");
  return (
    <>
      <div className="metadata-switch" role="group" aria-label="Metadatabron">
        <button type="button" aria-pressed={source === "info"} onClick={() => setSource("info")}>PDF-informatie</button>
        <button type="button" aria-pressed={source === "xmp"} onClick={() => setSource("xmp")}>XMP</button>
      </div>
      <div className="editor">
        {source === "info" ? (
          <InfoEditor fields={value.fields} locked={locked} onChange={(fields) => onChange({ ...value, fields })} />
        ) : (
          <XmpEditor xml={value.xmp} error={xmpError} locked={locked} onChange={(xmp) => onChange({ ...value, xmp })} />
        )}
      </div>
    </>
  );
}
