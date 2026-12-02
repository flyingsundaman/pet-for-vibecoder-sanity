import { useEffect, useState } from "react";
import { HubApp } from "./hub/HubApp";
import { OverlayApp } from "./overlay/OverlayApp";
import { ToyOverlay } from "./overlay/ToyOverlay";

export function App() {
  const [hash, setHash] = useState(() => window.location.hash || "#/hub");

  useEffect(() => {
    const onHash = () => setHash(window.location.hash || "#/hub");
    window.addEventListener("hashchange", onHash);
    return () => window.removeEventListener("hashchange", onHash);
  }, []);

  if (hash.startsWith("#/toy")) {
    return <ToyOverlay />;
  }

  if (hash.startsWith("#/overlay")) {
    return <OverlayApp />;
  }

  return <HubApp />;
}

export default App;
