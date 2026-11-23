//! Byte-based project I/O for browser hosts.

use super::StudioApp;
use transit_engine::io;

pub type DeliverExport = Box<dyn Fn(String, Vec<u8>) -> Result<(), String>>;

#[derive(Clone, Copy)]
pub enum WorkspaceFileRequest {
    Open,
    Save,
    SaveAs,
}

impl StudioApp {
    /// Identifies this opened project for the life of the host. Edits and saves keep its identity.
    pub fn workspace_identity(&self) -> String {
        self.workspace_generation.to_string()
    }

    /// Only stateful built-in devices can require a live capture in this browser build.
    pub fn capture_workspace_states(&mut self) -> Result<(), String> {
        let live = self.engine.session().tracks.iter().any(|track| {
            let frozen =
                |insert: &transit_model::Insert, id: &str| insert.plugin == id && insert.params.get("freeze").is_some_and(|value| *value >= 0.5);
            track.mixer.inserts.iter().flatten().any(|insert| frozen(insert, "texture"))
                || track.instrument.as_ref().is_some_and(|insert| frozen(insert, "texture_synth"))
        });
        if live {
            self.capture_plugin_states()?;
        }
        Ok(())
    }

    /// Replace the current session after the host has handled unsaved changes.
    pub fn open_workspace_session(&mut self, name: &str, bytes: &[u8]) -> Result<(), String> {
        if super::finish::refuses(self, "session.open") {
            return Err(self.status.clone());
        }
        if self.recording_active() {
            return Err("Stop recording before opening another session.".into());
        }
        let missing = io::open_session_bytes(&mut self.engine, name, bytes).map_err(|err| err.to_string())?;
        self.reset_session_view();
        self.status = if missing.is_empty() { format!("Opened {name}") } else { format!("Opened {name} ({} missing media)", missing.len()) };
        Ok(())
    }

    /// Import audio or MIDI as one edit at the current arrangement cursor.
    pub fn import_workspace_file(&mut self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let extension = name.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase()).unwrap_or_default();
        let at = self.cursor();
        let target = self.cursor_track();
        let before = self.engine.session_arc();
        let caption = if matches!(extension.as_str(), "mid" | "midi" | "smf") {
            io::import_midi_bytes(&mut self.engine, bytes, at, true).map_err(|err| err.to_string())?;
            "Import MIDI"
        } else {
            io::import_audio_bytes(&mut self.engine, name, bytes, None, target, at).map_err(|err| err.to_string())?;
            "Import Audio"
        };
        self.engine.push_undo(caption, before);
        self.status = format!("Imported {name}");
        Ok(())
    }
}
