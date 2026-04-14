import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./App.css";

interface BflResult {
  back: string[];
  current: string;
}

function App() {
  const [inputUrl, setInputUrl] = useState("");
  const [bfl, setBfl] = useState<BflResult | null>(null);

  useEffect(() => {
    const unlistenUrl = listen<string>("content-url-changed", (e) => {
      setInputUrl(e.payload);
    });
    const unlistenBfl = listen<BflResult>("bfl-result", (e) => {
      setBfl(e.payload);
    });
    return () => {
      unlistenUrl.then((f) => f());
      unlistenBfl.then((f) => f());
    };
  }, []);

  const navigate = () => {
    const url = inputUrl.trim();
    if (!url) return;
    invoke("navigate_to", { url });
  };

  return (
    <div className="toolbar" data-tauri-drag-region>
      <div className="traffic-lights-space" data-tauri-drag-region />
      <button onClick={() => invoke("go_back")} className="nav-btn" title="Back">
        ◀
      </button>
      <button onClick={() => invoke("go_forward")} className="nav-btn" title="Forward">
        ▶
      </button>
      <input
        className="url-input"
        value={inputUrl}
        onChange={(e) => setInputUrl(e.target.value)}
        onKeyDown={(e) => e.key === "Enter" && navigate()}
        placeholder="Enter URL..."
      />
      <button onClick={navigate} className="go-btn">
        Go
      </button>
      <button
        onClick={() => invoke("read_bfl")}
        className="bfl-btn"
        title="Read WKBackForwardList"
      >
        BFL
      </button>
      {bfl && (
        <div className="bfl-panel">
          <button className="bfl-close" onClick={() => setBfl(null)}>
            ×
          </button>
          <div className="bfl-current">▶ {bfl.current}</div>
          {bfl.back.length === 0 ? (
            <div className="bfl-empty">(no back entries)</div>
          ) : (
            bfl.back.map((u, i) => (
              <div key={i} className="bfl-entry">
                [{i}] {u}
              </div>
            ))
          )}
        </div>
      )}
    </div>
  );
}

export default App;
