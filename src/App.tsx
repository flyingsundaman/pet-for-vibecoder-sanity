import { Component, useEffect, useState, type ReactNode } from "react";
import { HubApp } from "./hub/HubApp";
import { OverlayApp } from "./overlay/OverlayApp";
import { ToyOverlay } from "./overlay/ToyOverlay";

class RootErrorBoundary extends Component<
  { children: ReactNode },
  { error: Error | null }
> {
  state: { error: Error | null } = { error: null };

  static getDerivedStateFromError(error: Error) {
    return { error };
  }

  render() {
    if (this.state.error) {
      return (
        <div className="flex h-full w-full items-center justify-center p-3 text-center font-mono text-xs text-[#f46b7d]">
          <div className="rounded-xl border border-[#f46b7d]/40 bg-[#151822]/95 px-3 py-2 shadow-xl">
            <p>UI recovered from an error.</p>
            <button
              type="button"
              onClick={() => this.setState({ error: null })}
              className="mt-1.5 rounded bg-[#4fd180] px-2.5 py-1 text-[11px] font-semibold text-[#0e1017]"
            >
              Reload View
            </button>
          </div>
        </div>
      );
    }
    return this.props.children;
  }
}

export function App() {
  const [hash, setHash] = useState(() => window.location.hash || "#/hub");

  useEffect(() => {
    const onHash = () => setHash(window.location.hash || "#/hub");
    window.addEventListener("hashchange", onHash);
    return () => window.removeEventListener("hashchange", onHash);
  }, []);

  if (hash.startsWith("#/toy")) {
    return (
      <RootErrorBoundary>
        <ToyOverlay />
      </RootErrorBoundary>
    );
  }

  if (hash.startsWith("#/overlay")) {
    return (
      <RootErrorBoundary>
        <OverlayApp />
      </RootErrorBoundary>
    );
  }

  return (
    <RootErrorBoundary>
      <HubApp />
    </RootErrorBoundary>
  );
}

export default App;
