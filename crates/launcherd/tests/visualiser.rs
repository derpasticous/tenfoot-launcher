//! The visualizer's ear in the run loop, on a made-up sound: nothing of this
//! PC is listened to.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use launcher_core::config::ConfigPaths;
use launcher_core::protocol::{DaemonMessage, UiMessage, VisualiserReply, VisualiserRequest};
use launcherd::ipc::Incoming;
use launcherd::platform::fake::windows::FakeDesktop;
use launcherd::supervisor::{Daemon, NoSession, Options, Services, UiCommand};
use launcherd::visualiser::{CANNOT_HEAR, NoPlayedSound, PlayedSound};
use launcherd::voice::{Capture, Recording};

/// A 100 Hz tone; counts how many captures are open.
#[derive(Default)]
struct Tone {
    open: Arc<AtomicUsize>,
}

struct ToneCapture {
    at: usize,
    open: Arc<AtomicUsize>,
}

impl PlayedSound for Tone {
    fn open(&self) -> Result<Box<dyn Capture>, String> {
        self.open.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(ToneCapture { at: 0, open: self.open.clone() }))
    }
}

impl Capture for ToneCapture {
    fn take(&mut self) -> Recording {
        let from = self.at;
        self.at += 1600;
        let tone = |i: usize| 0.5 * (std::f32::consts::TAU * 100.0 * i as f32 / 48_000.0).sin();
        Recording { rate: 48_000, samples: (from..self.at).map(tone).collect() }
    }
}

impl Drop for ToneCapture {
    fn drop(&mut self) {
        self.open.fetch_sub(1, Ordering::SeqCst);
    }
}

fn daemon(played: Arc<dyn PlayedSound>) -> (Daemon<FakeDesktop>, Receiver<DaemonMessage>, Receiver<Incoming>) {
    let root = std::env::temp_dir().join(format!("tenfoot-visualiser-{}", std::process::id()));
    let opts = Options {
        paths: ConfigPaths::new(&root),
        profiles_root: root.join("profiles"),
        ui: UiCommand { program: "tenfoot.exe".into(), args: vec![] },
        browsers: HashMap::new(),
        too_old: vec![],
        echo_log: false,
    };
    let (tx, out) = channel();
    let (jobs_tx, jobs) = channel();
    let mut d = Daemon::new(FakeDesktop::new(), opts, tx, Box::new(NoSession), 0);
    d.set_services(Services { jobs: Some(jobs_tx), played, ..Services::default() });
    (d, out, jobs)
}

fn listen(d: &mut Daemon<FakeDesktop>, on: bool) {
    d.handle(Incoming::Ui(UiMessage::Visualiser(VisualiserRequest::Listen { on })), 0);
}

fn reply(d: &mut Daemon<FakeDesktop>, out: &Receiver<DaemonMessage>, jobs: &Receiver<Incoming>) -> VisualiserReply {
    let job = jobs.recv_timeout(Duration::from_secs(10)).expect("the ear says something");
    d.handle(job, 0);
    out.try_iter()
        .find_map(|m| if let DaemonMessage::Visualiser { reply } = m { Some(reply) } else { None })
        .expect("a visualizer message")
}

fn closes(open: &AtomicUsize) -> bool {
    let until = Instant::now() + Duration::from_secs(10);
    while open.load(Ordering::SeqCst) > 0 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    open.load(Ordering::SeqCst) == 0
}

#[test]
fn it_listens_only_while_the_picture_is_open() {
    let tone = Tone::default();
    let open = tone.open.clone();
    let (mut d, out, jobs) = daemon(Arc::new(tone));
    assert_eq!(open.load(Ordering::SeqCst), 0, "nothing is open before it is asked");
    listen(&mut d, true);
    let mut last = None;
    for _ in 0..6 {
        last = Some(reply(&mut d, &out, &jobs));
    }
    let Some(VisualiserReply::Levels { levels }) = last else { panic!("{last:?}") };
    assert!(levels.bass > 120 && levels.high < 40, "{levels:?}");
    listen(&mut d, false);
    assert!(closes(&open), "the output is let go");

    // The launcher's screen went away, or stopped without saying so.
    listen(&mut d, true);
    reply(&mut d, &out, &jobs);
    d.handle(Incoming::UiDisconnected, 0);
    assert!(closes(&open));
}

#[test]
fn it_says_so_when_it_cannot_hear() {
    let (mut d, out, jobs) = daemon(Arc::new(NoPlayedSound));
    listen(&mut d, true);
    assert_eq!(reply(&mut d, &out, &jobs), VisualiserReply::Failed { message: CANNOT_HEAR.into() });
}
