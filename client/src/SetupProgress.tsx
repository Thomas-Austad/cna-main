import { useRef, useState, type ChangeEvent } from "react";
import {
  MAX_SETUP_PROGRESS_BYTES,
  parseSetupProgressProjection,
  setupProgressBlockerLabel,
  type SetupProgressProjection,
} from "./setupProgressProjection.js";

export function SetupProgress() {
  const [progress, setProgress] = useState<SetupProgressProjection | null>(null);
  const [error, setError] = useState<string | null>(null);
  const readGeneration = useRef(0);

  async function loadFile(event: ChangeEvent<HTMLInputElement>) {
    const input = event.currentTarget;
    const generation = ++readGeneration.current;
    const file = input.files?.[0];
    setProgress(null);
    setError(null);
    input.value = "";
    if (!file) return;
    if (file.size > MAX_SETUP_PROGRESS_BYTES) {
      setError("This file is too large to be a setup-progress export.");
      return;
    }
    try {
      const projection = parseSetupProgressProjection(JSON.parse(await file.text()) as unknown);
      if (generation === readGeneration.current) setProgress(projection);
    } catch (cause) {
      if (generation === readGeneration.current) {
        setError(cause instanceof Error ? cause.message : "This setup-progress export could not be read.");
      }
    }
  }

  return (
    <section className="setup-progress" aria-labelledby="setup-progress-title" aria-live="polite">
      <div className="setup-progress-heading">
        <div>
          <p className="eyebrow">Local file</p>
          <h2 id="setup-progress-title">Setup progress</h2>
        </div>
        {progress && <span className={`progress-status progress-status-${progress.status}`}>{progress.status}</span>}
      </div>
      <p className="progress-help">
        Select a versioned progress export. Only this small summary is read in the current tab.
      </p>
      <label className="progress-file-label" htmlFor="setup-progress-file">Load local progress JSON</label>
      <input
        id="setup-progress-file"
        className="progress-file-input"
        type="file"
        accept="application/json,.json"
        onChange={loadFile}
      />
      {error && <p className="progress-error" role="alert">{error} No progress is shown.</p>}
      {progress && (
        <div className="progress-result">
          <dl className="progress-metrics">
            <div><dt>Fixed groups verified</dt><dd>{progress.fixed_groups.verified} / {progress.fixed_groups.total}</dd></div>
            <div><dt>Recorded choices</dt><dd>{progress.recorded_choice_count}</dd></div>
          </dl>
          <div className="progress-blockers">
            <h3>Current blockers</h3>
            {progress.blockers.length > 0 ? (
              <ul>{progress.blockers.map((blocker) => <li key={blocker}>{setupProgressBlockerLabel(blocker)}</li>)}</ul>
            ) : (
              <p>No blockers are recorded.</p>
            )}
          </div>
        </div>
      )}
    </section>
  );
}
