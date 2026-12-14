//! Inspector configuration from the debuggable Android launch entry point.

use crate::runtime::inspector::TcpConfig;

pub(super) fn config(debuggable: bool, port: i32, token: Option<String>) -> Option<TcpConfig> {
    if !debuggable {
        return None;
    }
    TcpConfig::new(u16::try_from(port).ok()?, token)
}

#[cfg(test)]
#[path = "inspect_tests.rs"]
mod tests;
