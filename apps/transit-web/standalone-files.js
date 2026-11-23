const integrated = new URLSearchParams(location.search).has("webos");

if (!integrated) {
  const picker = document.createElement("input");
  picker.type = "file";
  picker.accept = ".transit,.transitz,.wav,.wave,.aiff,.aif,.flac,.mp3,.ogg,.m4a,.aac,.mp4,.caf,.mid,.midi,.smf";
  let busy = false;

  window.addEventListener("beforeunload", (event) => {
    if (window.wasmBindings?.project_dirty()) {
      event.preventDefault();
      event.returnValue = "";
    }
  });

  async function openFile(file) {
    const api = window.wasmBindings;
    if (!api?.workspace_ready() || !file) return;
    const session = /\.transitz?$/i.test(file.name);
    try {
      const bytes = new Uint8Array(await file.arrayBuffer());
      if (session) {
        if (session && api.project_dirty() && !confirm("Open this session and discard unsaved changes?")) return;

        api.open_project(file.name, bytes);
      } else {
        api.import_file(file.name, bytes);
      }
    } catch (error) {
      api.workspace_status(String(error));
    }
  }

  picker.addEventListener("change", async () => {
    const [file] = picker.files;
    picker.value = "";
    try {
      await openFile(file);
    } finally {
      busy = false;
    }
  });
  picker.addEventListener("cancel", () => { busy = false; });

  function download({ bytes, name }, type) {
    const url = URL.createObjectURL(new Blob([bytes], { type }));
    const link = document.createElement("a");
    link.href = url;
    link.download = name;
    link.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }

  function handleRequest() {
    requestAnimationFrame(handleRequest);
    const api = window.wasmBindings;
    if (busy || !api?.workspace_ready()) return;
    const request = api.take_file_request();
    try {
      if (request === "open") {
        busy = true;
        picker.click();
      } else if (request === "export") {
        const audio = api.take_audio_export();
        if (audio) {
          download(audio, "audio/wav");
          api.workspace_status("WAV download requested.");
        }
      } else if (request) {
        download(api.project_snapshot(), "application/zip");
        api.workspace_status("Session download requested. Unsaved changes stay marked until a workspace save is confirmed.");
      }
    } catch (error) {
      busy = false;
      api.workspace_status(String(error));
    }
  }

  requestAnimationFrame(handleRequest);
}
