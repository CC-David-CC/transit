use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use transit_engine::{Engine, io};
use transit_ui_studio::{Services, StudioApp, WorkspaceFileRequest, WorkspaceFiles};
use wasm_bindgen::{JsCast, prelude::*};

#[path = "../../transit/src/fonts.rs"]
mod fonts;

thread_local! {
    static STUDIO: RefCell<Weak<RefCell<StudioApp>>> = RefCell::default();
    static CONTEXT: RefCell<Option<egui::Context>> = const { RefCell::new(None) };
    static READY: Cell<bool> = const { Cell::new(false) };
    static REQUEST: Cell<Option<WorkspaceFileRequest>> = const { Cell::new(None) };
    static AUDIO_EXPORT: RefCell<Option<AudioExport>> = const { RefCell::new(None) };
}

struct AudioExport {
    name: String,
    bytes: Vec<u8>,
}

fn with_studio<T>(edit: impl FnOnce(&mut StudioApp) -> Result<T, String>) -> Result<T, JsValue> {
    let studio = STUDIO.with_borrow(Weak::upgrade).ok_or_else(|| JsValue::from_str("Transit is still loading."))?;
    let mut app = studio.try_borrow_mut().map_err(|_| JsValue::from_str("Transit is processing another action."))?;
    let result = edit(&mut app).map_err(|error| JsValue::from_str(&error))?;
    CONTEXT.with_borrow(|ctx| {
        if let Some(ctx) = ctx {
            ctx.request_repaint();
        }
    });
    Ok(result)
}

#[wasm_bindgen]
pub fn workspace_ready() -> bool {
    READY.get()
}

#[wasm_bindgen]
pub fn project_dirty() -> bool {
    with_studio(|app| Ok(app.engine.is_dirty())).unwrap_or(false)
}

#[wasm_bindgen]
pub fn open_project(name: &str, bytes: &[u8]) -> Result<bool, JsValue> {
    with_studio(|app| {
        app.open_workspace_session(name, bytes)?;
        Ok(true)
    })
}

#[wasm_bindgen]
pub fn import_file(name: &str, bytes: &[u8]) -> Result<(), JsValue> {
    with_studio(|app| app.import_workspace_file(name, bytes))
}

#[wasm_bindgen]
pub fn project_identity() -> Result<String, JsValue> {
    with_studio(|app| Ok(app.workspace_identity()))
}

fn revision(app: &StudioApp) -> String {
    format!("{}:{}", app.engine.revision, app.engine.plugin_notices())
}

#[wasm_bindgen]
pub fn project_snapshot() -> Result<js_sys::Object, JsValue> {
    with_studio(|app| {
        app.capture_workspace_states()?;
        let name = app
            .engine
            .path
            .as_deref()
            .map_or_else(|| format!("{}.{}", io::sanitize_name(&app.engine.session().name), transit_model::BUNDLE_EXTENSION), str::to_owned);
        let (bytes, _) = io::session_bundle(app.engine.session()).map_err(|error| error.to_string())?;
        Ok((name, bytes, app.engine.is_dirty(), revision(app)))
    })
    .and_then(|(name, bytes, dirty, revision)| {
        let snapshot = js_sys::Object::new();
        js_sys::Reflect::set(&snapshot, &"name".into(), &name.into())?;
        js_sys::Reflect::set(&snapshot, &"bytes".into(), &js_sys::Uint8Array::from(bytes.as_slice()))?;
        js_sys::Reflect::set(&snapshot, &"dirty".into(), &dirty.into())?;
        js_sys::Reflect::set(&snapshot, &"revision".into(), &revision.into())?;
        Ok(snapshot)
    })
}

#[wasm_bindgen]
pub fn project_saved(saved_revision: &str, name: &str) -> Result<bool, JsValue> {
    with_studio(|app| {
        if revision(app) != saved_revision {
            return Ok(false);
        }
        app.engine.path = Some(name.to_owned());
        app.engine.mark_clean();
        app.status = format!("Saved {name}");
        Ok(true)
    })
}

#[wasm_bindgen]
pub fn take_file_request() -> Option<String> {
    let regular = REQUEST.take().map(|request| match request {
        WorkspaceFileRequest::Open => "open",
        WorkspaceFileRequest::Save => "save",
        WorkspaceFileRequest::SaveAs => "save-as",
    });
    regular.or_else(|| AUDIO_EXPORT.with_borrow(|export| export.is_some().then_some("export"))).map(str::to_owned)
}

#[wasm_bindgen]
pub fn take_audio_export() -> Result<Option<js_sys::Object>, JsValue> {
    AUDIO_EXPORT
        .take()
        .map(|export| {
            let result = js_sys::Object::new();
            js_sys::Reflect::set(&result, &"name".into(), &export.name.into())?;
            js_sys::Reflect::set(&result, &"bytes".into(), &js_sys::Uint8Array::from(export.bytes.as_slice()))?;
            Ok(result)
        })
        .transpose()
}

fn stage_audio_export(name: String, bytes: Vec<u8>) -> Result<(), String> {
    AUDIO_EXPORT.with_borrow_mut(|pending| {
        if pending.is_some() {
            return Err("Save or cancel the previous audio export first.".into());
        }
        *pending = Some(AudioExport { name, bytes });
        Ok(())
    })
}

#[wasm_bindgen]
pub fn workspace_status(status: &str) -> Result<(), JsValue> {
    with_studio(|app| {
        app.status = status.to_owned();
        Ok(())
    })
}

pub fn start() {
    let _ = eframe::WebLogger::init(log::LevelFilter::Info);
    wasm_bindgen_futures::spawn_local(async {
        let Some(window) = web_sys::window() else { return };
        let Some(document) = window.document() else { return };
        let Some(canvas) = document.get_element_by_id("transit_canvas").and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok()) else {
            log::error!("Transit canvas is missing.");
            return;
        };
        let mut options = eframe::WebOptions::default();
        let search = window.location().search().unwrap_or_default();
        let webos_desktop = web_sys::UrlSearchParams::new_with_str(&search).is_ok_and(|params| params.has("webos"));
        if search.split(['?', '&']).any(|part| part == "webgl")
            && let eframe::egui_wgpu::WgpuSetup::CreateNew(create) = &mut options.wgpu_options.wgpu_setup
        {
            create.instance_descriptor.backends = eframe::wgpu::Backends::GL;
        }
        let result = eframe::WebRunner::new()
            .start(
                canvas,
                options,
                Box::new(move |cc| {
                    let engine = Engine::default();
                    let player = transit_playback::Player::new(engine.session_arc());
                    let services = Services {
                        workspace_file: Some(WorkspaceFiles { request: Box::new(|request| REQUEST.set(Some(request))), webos_desktop }),
                        workspace_export: Some(Box::new(stage_audio_export)),
                        ..Services::default()
                    };
                    let mut app = StudioApp::new(engine, Some(player), services);
                    app.about.app_version = env!("CARGO_PKG_VERSION").to_owned();
                    let studio = Rc::new(RefCell::new(app));
                    STUDIO.with_borrow_mut(|app| *app = Rc::downgrade(&studio));
                    CONTEXT.with_borrow_mut(|ctx| *ctx = Some(cc.egui_ctx.clone()));
                    Ok(Box::new(Shell { studio, fonts_set: false }))
                }),
            )
            .await;
        READY.set(result.is_ok());
        if let Some(loading) = document.get_element_by_id("transit_loading") {
            match result {
                Ok(()) => loading.remove(),
                Err(error) => {
                    loading.set_text_content(Some(&format!("Transit failed to start. A browser with WebGPU or WebGL2 is required. {error:?}")))
                }
            }
        }
    });
}

struct Shell {
    studio: Rc<RefCell<StudioApp>>,
    fonts_set: bool,
}

impl eframe::App for Shell {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.studio.borrow_mut().logic(ctx);
        if !std::mem::replace(&mut self.fonts_set, true) {
            ctx.set_fonts(fonts::definitions());
        }
    }

    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.studio.borrow_mut().raw_input_hook(raw);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.studio.borrow_mut().ui(ui);
    }
}
