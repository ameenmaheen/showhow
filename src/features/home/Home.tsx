import type { CapabilityStatus, PlatformCapabilities, SessionSnapshot } from '../../types/foundation';
import { useFoundation } from './useFoundation';

const labels: Record<keyof PlatformCapabilities, string> = {
  recording: 'Recording',
  replay: 'Replay (controlled receiver)',
  screenshotCapture: 'Screenshot capture',
  redaction: 'Redaction',
  pdfExport: 'PDF export',
  workflowImport: 'Workflow import',
};

const statuses: Record<CapabilityStatus, string> = {
  available: 'Available',
  notImplemented: 'Not implemented',
  unsupported: 'Unsupported',
  unavailable: 'Unavailable',
};

const capabilityKeys = Object.keys(labels) as (keyof PlatformCapabilities)[];

export function Home({ session, connectionError }: { session?: SessionSnapshot; connectionError: boolean }) {
  const { view, retry } = useFoundation();

  return (
    <main id="home">
      <header>
        <h1>Home</h1>
        <p>Turn desktop tasks into screenshot guides and reusable workflows.</p>
      </header>

      {view.status === 'loading' && <p role="status">Loading application information…</p>}
      {view.status === 'error' && (
        <section className="panel">
          <p role="alert">ShowHow could not load application information.</p>
          <button type="button" onClick={retry}>Retry</button>
        </section>
      )}
      {view.status === 'ready' && (
        <>
          <section className="panel" aria-labelledby="app-heading">
            <h2 id="app-heading">Application</h2>
            <dl className="details">
              <div><dt>Version</dt><dd>{view.app.name} {view.app.version}</dd></div>
              <div><dt>Platform</dt><dd>{view.app.platform === 'windows' ? 'Windows' : view.app.platform}</dd></div>
              <div><dt>CPU architecture</dt><dd>{view.app.architecture}</dd></div>
              <div><dt>Recording session</dt><dd className="session">{connectionError ? 'Status unavailable' : session ? `${session.state} · revision ${session.revision}` : 'Loading'}</dd></div>
            </dl>
          </section>
          <section className="panel" aria-labelledby="capabilities-heading">
            <h2 id="capabilities-heading">Capabilities</h2>
            <dl className="capabilities">
              {capabilityKeys.map((key) => (
                <div key={key}>
                  <dt>{labels[key]}</dt>
                  <dd>{statuses[view.capabilities[key]]}</dd>
                </div>
              ))}
            </dl>
          </section>
        </>
      )}
    </main>
  );
}
