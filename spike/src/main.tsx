import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";

function App() {
  const [captureOnly, setCaptureOnly] = useState<boolean>();
  const [status, setStatus] = useState("Ready");
  const [replayStatus, setReplayStatus] = useState("");
  const [replaying, setReplaying] = useState(false);

  async function replayFixture() {
    setReplaying(true);
    let unlisten: (() => void) | undefined;
    try {
      unlisten = await listen<number>("fixture-replay-step", ({ payload }) => {
        if (document.hasFocus()) setReplayStatus(`Applied test step ${payload} of 3`);
      });
      setReplayStatus("Running three test steps. Press F10 to stop.");
      await invoke("run_fixture_replay", { approved: true });
      setReplayStatus("Replay complete");
    } catch (error) {
      setReplayStatus(String(error));
    } finally {
      unlisten?.();
      setReplaying(false);
    }
  }

  async function checkRust() {
    setStatus("Checking…");
    try {
      const response = await invoke<string>("check_rust");
      setStatus(response);
      await invoke("report_ipc_smoke", { response });
    } catch (error) {
      setStatus(`Rust command failed: ${String(error)}`);
    }
  }

  useEffect(() => {
    void invoke<boolean>("capture_fixture").then((enabled) => {
      setCaptureOnly(enabled);
      if (!enabled) void checkRust();
    }).catch((error) => setStatus(String(error)));
  }, []);

  if (captureOnly === undefined) return <p role="status">{status}</p>;

  return (
    <main>
      <section style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gridTemplateRows: "34vh 34vh", textAlign: "center" }}>
        <div style={{ background: "#c9ebff", padding: "16px" }}>
          NW — BLUE
          <div aria-label="Synthetic marker" style={{ background: "#e83cab", width: "64px", height: "24px", margin: "8px 0 0 16px" }} />
        </div>
        <div style={{ background: "#c9f2bd", padding: "16px" }}>NE — GREEN</div>
        <div style={{ background: "#fff1a6", padding: "16px" }}>SW — YELLOW</div>
        <div style={{ background: "#f1d1ff", padding: "16px" }}>SE — PURPLE</div>
      </section>
      {captureOnly ? <p>Synthetic capture fixture</p> : <>
      <h1>ShowHow Feasibility Spike</h1>
      <button type="button" onClick={checkRust}>
        Check Rust connection
      </button>
      <p role="status">{status}</p>
      <label>
        Synthetic recording test text <input autoComplete="off" />
      </label>
      <p>The replay fixture updates this window’s status three times, two seconds apart.</p>
      <button type="button" disabled={replaying} onClick={replayFixture}>
        Approve and run replay fixture
      </button>
      <p role="status">{replayStatus}</p>
      </>}
    </main>
  );
}

const root = document.getElementById("root");
if (!root) throw new Error("Missing application root");
createRoot(root).render(<App />);
