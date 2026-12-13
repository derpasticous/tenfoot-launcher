//! A fake app scanner for tests (the app library, slint-rebuild): a scripted
//! list of installed apps and program files. Counts the slow scans, so a test
//! can check that nothing scans on the run loop by surprise. Tests never read
//! the real Start menu.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use launcher_core::protocol::{InstalledApp, InstalledKind};

use crate::platform::AppScan;

#[derive(Default)]
pub struct FakeAppScan {
    pub apps: Vec<InstalledApp>,
    /// Program files that "exist", as the catalog writes them (with `%VARIABLES%`).
    pub programs: Vec<String>,
    /// `installed` also says this.
    pub message: Option<String>,
    /// Apps that appear from the second `installed` on (an app installed in
    /// between, for the Windows app store's installs).
    pub later: Vec<InstalledApp>,
    scans: AtomicUsize,
    scanned: Mutex<bool>,
}

impl FakeAppScan {
    pub fn new(apps: Vec<InstalledApp>, programs: Vec<String>) -> FakeAppScan {
        FakeAppScan { apps, programs, ..FakeAppScan::default() }
    }

    /// These apps appear from the second `installed` on.
    pub fn with_later(mut self, later: Vec<InstalledApp>) -> FakeAppScan {
        self.later = later;
        self
    }

    /// How many times `installed` ran.
    pub fn scans(&self) -> usize {
        self.scans.load(Ordering::SeqCst)
    }
}

impl AppScan for FakeAppScan {
    fn installed(&self) -> (Vec<InstalledApp>, Option<String>) {
        let earlier = self.scans.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut s) = self.scanned.lock() {
            *s = true;
        }
        let mut apps = self.apps.clone();
        if earlier > 0 {
            apps.extend(self.later.iter().cloned());
        }
        (apps, self.message.clone())
    }

    fn find_program(&self, paths: &[String]) -> Option<String> {
        paths.iter().find(|p| self.programs.contains(p)).map(|p| p.replace('%', ""))
    }

    fn known_store_app(&self, app_user_model_id: &str) -> Option<bool> {
        let scanned = self.scanned.lock().map(|s| *s).unwrap_or(false);
        scanned.then(|| self.apps.iter().any(|a| a.kind == InstalledKind::StoreApp && a.target == app_user_model_id))
    }
}
