//! A fake system on-screen keyboard for tests: records every call and never
//! shows anything (slint-rebuild, owner's request). Tests never open the real
//! Windows keyboard.

use std::sync::Mutex;

use crate::platform::SystemKeyboard;

#[derive(Default)]
pub struct FakeSystemKeyboard {
    /// `true` for each `show`, `false` for each `hide`, in order.
    calls: Mutex<Vec<bool>>,
    /// `show` fails with this sentence.
    pub fail_with: Option<String>,
}

impl FakeSystemKeyboard {
    pub fn calls(&self) -> Vec<bool> {
        self.calls.lock().map(|c| c.clone()).unwrap_or_default()
    }

    fn record(&self, show: bool) {
        if let Ok(mut c) = self.calls.lock() {
            c.push(show);
        }
    }
}

impl SystemKeyboard for FakeSystemKeyboard {
    fn show(&self) -> Result<(), String> {
        self.record(true);
        match &self.fail_with {
            Some(message) => Err(message.clone()),
            None => Ok(()),
        }
    }

    fn hide(&self) -> Result<(), String> {
        self.record(false);
        Ok(())
    }
}
