use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};

/// Keeps App Nap away while a phone is connected. The Mac may still sleep.
pub struct KeepAwake(Retained<ProtocolObject<dyn NSObjectProtocol>>);

impl KeepAwake {
    pub fn new() -> Self {
        Self(
            NSProcessInfo::processInfo().beginActivityWithOptions_reason(
                NSActivityOptions::UserInitiatedAllowingIdleSystemSleep
                    | NSActivityOptions::LatencyCritical,
                &NSString::from_str("Phone connected"),
            ),
        )
    }
}

impl Drop for KeepAwake {
    fn drop(&mut self) {
        unsafe { NSProcessInfo::processInfo().endActivity(&self.0) };
    }
}
