import { HotseatSideView } from "./HotseatSideView";
import { SetupProgress } from "./SetupProgress";
import { TableViewer } from "./TableViewer";

export function GameShell() {
  return (
    <main className="game-shell">
      <header className="topbar">
        <a className="wordmark" href="#main" aria-label="CNA private game shell">
          <span className="wordmark-mark" aria-hidden="true">C</span>
          <span>CNA</span>
        </a>
        <span className="private-label">PRIVATE ENGINEERING BUILD</span>
        <button className="menu-button" type="button" disabled aria-label="Menu unavailable">
          <span aria-hidden="true">☰</span>
        </button>
      </header>

      <section className="workspace" id="main" aria-labelledby="workspace-title">
        <aside className="scenario-panel">
          <p className="eyebrow">Campaign workspace</p>
          <h1 id="workspace-title">A system built for the long game.</h1>
          <p className="intro">
            This private shell supports source-verified opening setup and read-only operational map inspection. Play remains unavailable.
          </p>

          <div className="status-card" aria-label="Current session status">
            <span className="status-dot" aria-hidden="true" />
            <div>
              <strong>Offline by default</strong>
              <span>No network service is running</span>
            </div>
          </div>

          <div className="scenario-summary">
            <span className="eyebrow">Current scenario</span>
            <strong>Not selected</strong>
            <span>Load a compiled local session below.</span>
          </div>

          <button className="primary-button" type="button" disabled>
            Scenario selection · not ready
          </button>
        </aside>

        <HotseatSideView />
        <TableViewer />
        <SetupProgress />
      </section>

      <footer className="footer-bar">
        <span>LOCAL SESSION</span>
        <span className="footer-divider" aria-hidden="true" />
        <span>SOURCE-VERIFIED SETUP · PLAY LOCKED</span>
        <span className="footer-spacer" />
        <span>BUILD 0.1.0</span>
      </footer>
    </main>
  );
}
