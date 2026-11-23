//! Browser capability boundary for desktop plug-in binaries.

use super::*;

pub fn cached() -> Option<Vec<Vst3Descriptor>> {
    Some(Vec::new())
}
pub fn scan() -> Vec<Vst3Descriptor> {
    Vec::new()
}
pub fn rescan() -> Vec<Vst3Descriptor> {
    Vec::new()
}
pub fn set_cache_file(_file: Option<PathBuf>) {}
pub fn scan_in_background() {}
pub fn rescan_in_background(_clear_cache: bool) {}
pub fn scanning() -> bool {
    false
}
pub fn search_dirs() -> (Vec<PathBuf>, Vec<PathBuf>) {
    (Vec::new(), Vec::new())
}
pub fn set_extra_dirs(_dirs: Vec<PathBuf>) {}
pub fn scan_summary() -> Option<ScanSummary> {
    None
}
pub fn problems() -> Vec<(PathBuf, String)> {
    Vec::new()
}
pub fn progress() -> Option<(usize, usize, PathBuf)> {
    None
}
pub fn set_scanner(_program: Option<PathBuf>) {}
pub fn scan_reply(_file: &Path) -> String {
    String::new()
}
pub fn skip_scan() {}
pub fn add_search_dir(_dir: &Path) -> usize {
    0
}
pub fn scan_paths(_dirs: &[PathBuf]) -> Vec<Vst3Descriptor> {
    Vec::new()
}
pub fn load_bundle(_path: &Path) -> Result<Vec<Vst3Descriptor>, Vst3Error> {
    Err(Vst3Error::Unsupported)
}
pub fn instantiate(_id: &str) -> Result<Box<dyn Plugin>, Vst3Error> {
    Err(Vst3Error::Unsupported)
}
pub fn plugin_info(_id: &str) -> Option<&'static PluginInfo> {
    None
}
pub fn cached_info(_id: &str) -> Option<&'static PluginInfo> {
    None
}
pub fn param_curve(_plugin_id: &str, _param_id: &str, _x: f32, _forward: bool) -> Option<f32> {
    None
}
pub fn shutdown() {}
pub fn modules_not_exited() -> usize {
    0
}
pub fn adopt_main_thread() {}
pub fn service_requests() -> Serviced {
    Serviced::default()
}
