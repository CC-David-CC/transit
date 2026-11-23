const loader = document.querySelector("script[data-transit-module][data-transit-wasm]");
const AudioContext = window.AudioContext || window.webkitAudioContext;
if (AudioContext) {
  const contexts = new Set();
  const browserAudioContext = class extends AudioContext {
    constructor(options) {
      super(options);
      contexts.add(this);
      this.addEventListener("statechange", () => {
        if (this.state === "closed") contexts.delete(this);
      });
    }
  };
  window.AudioContext = browserAudioContext;
  if (window.webkitAudioContext) window.webkitAudioContext = browserAudioContext;
  const resume = () => {
    for (const context of contexts) {
      if (context.state === "suspended") context.resume().catch(console.warn);
    }
  };
  for (const event of ["pointerdown", "touchstart", "keydown"]) {
    window.addEventListener(event, resume, { capture: true });
  }
}

try {
  const bindings = await import(loader.dataset.transitModule);
  await bindings.default({ module_or_path: loader.dataset.transitWasm });
  window.wasmBindings = bindings;
} catch (error) {
  const loading = document.getElementById("transit_loading");
  if (loading) loading.textContent = "Transit could not load. Reload to retry.";
  console.error(error);
}
