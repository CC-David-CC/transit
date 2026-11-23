//! The seam between port bookkeeping and an actual MIDI API: midir on the system, a fake in tests.

use crate::MidiIoError;
use crate::port::{BackendId, Direction, PortKey, RawPort};
use crate::ring::InputSink;

/// An open input connection. Dropping it closes the port; after the drop returns, the backend
/// calls the sink no more and has dropped it.
pub(crate) trait InputConnection: Send {}

/// An open output connection. Dropping it closes the port.
pub(crate) trait OutputConnection: Send {
    fn send(&mut self, message: &[u8]) -> Result<(), MidiIoError>;
}

/// A MIDI API. Every method is control side and may allocate, lock and block.
pub(crate) trait Backend: Send + Sync {
    fn id(&self) -> BackendId;
    /// Ports in enumeration order, with their stable ids where the backend has them.
    fn ports(&self, direction: Direction) -> Result<Vec<RawPort>, MidiIoError>;
    /// Opens the input `key` names and hands it the sink; the backend calls `sink.push` from its
    /// callback thread until the connection drops. Returns the key completed with the port's id.
    fn open_input(&self, key: &PortKey, sink: InputSink) -> Result<(PortKey, Box<dyn InputConnection>), MidiIoError>;
    /// Opens the output `key` names; returns the key completed with the port's id.
    fn open_output(&self, key: &PortKey) -> Result<(PortKey, Box<dyn OutputConnection>), MidiIoError>;
}

#[cfg(not(target_arch = "wasm32"))]
mod system;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn new(client_name: &str) -> Box<dyn Backend> {
    Box::new(system::Midir { client_name: client_name.to_owned() })
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn new(_client_name: &str) -> Box<dyn Backend> {
    Box::new(Browser)
}

#[cfg(target_arch = "wasm32")]
struct Browser;

#[cfg(target_arch = "wasm32")]
impl Backend for Browser {
    fn id(&self) -> BackendId {
        BackendId::system()
    }

    fn ports(&self, _direction: Direction) -> Result<Vec<RawPort>, MidiIoError> {
        Ok(Vec::new())
    }

    fn open_input(&self, key: &PortKey, _sink: InputSink) -> Result<(PortKey, Box<dyn InputConnection>), MidiIoError> {
        Err(MidiIoError::PortNotFound(key.clone()))
    }

    fn open_output(&self, key: &PortKey) -> Result<(PortKey, Box<dyn OutputConnection>), MidiIoError> {
        Err(MidiIoError::PortNotFound(key.clone()))
    }
}
