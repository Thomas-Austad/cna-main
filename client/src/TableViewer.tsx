import { useState } from "react";
import effectiveTables from "./data/effective-tables.json";

interface EffectiveTable {
  id: string;
  base_sha256: string;
  effective_sha256: string;
  errata_ids: string[];
  sources: string[];
  summaries: string[];
  document: Record<string, unknown>;
}

interface EffectiveTablesArtifact {
  artifact_version: number;
  source_pin: { commit: string; git_tree: string };
  tables: EffectiveTable[];
}

export function TableViewer() {
  const artifact = effectiveTables as EffectiveTablesArtifact;
  const [selectedId, setSelectedId] = useState(artifact.tables[0]?.id ?? "");

  const selected = artifact?.tables.find((table) => table.id === selectedId);

  return (
    <section className="table-viewer" aria-labelledby="table-viewer-title">
      <div className="table-viewer-heading">
        <div>
          <p className="eyebrow">Pinned source · effective values</p>
          <h2 id="table-viewer-title">Errata table preview</h2>
        </div>
        <span className="table-count">{artifact.tables.length} validated tables</span>
      </div>

      <label className="table-select-label" htmlFor="effective-table-select">
        Table
      </label>
      <select
        id="effective-table-select"
        className="table-select"
        value={selected?.id ?? ""}
        onChange={(event) => setSelectedId(event.target.value)}
      >
        {artifact.tables.map((table) => (
          <option key={table.id} value={table.id}>
            {table.id} · {table.errata_ids.join(", ")}
          </option>
        ))}
      </select>
      {selected && (
        <>
          <p className="table-summary">{selected.summaries.join(" ")}</p>
          <pre className="table-json" aria-label={`${selected.id} effective JSON`}>
            {JSON.stringify(selected.document, null, 2)}
          </pre>
          <dl className="table-provenance">
            <div><dt>Source revision</dt><dd>{artifact.source_pin.commit}</dd></div>
            <div><dt>Base SHA-256</dt><dd>{selected.base_sha256}</dd></div>
            <div><dt>Effective SHA-256</dt><dd>{selected.effective_sha256}</dd></div>
          </dl>
        </>
      )}
    </section>
  );
}
