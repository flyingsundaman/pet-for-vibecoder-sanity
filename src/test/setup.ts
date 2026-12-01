import "@testing-library/jest-dom/vitest";

// jsdom does not implement 2D canvas; return null cleanly so SpriteCanvas tests stay warning-free.
Object.defineProperty(HTMLCanvasElement.prototype, "getContext", {
  value: () => null,
});
