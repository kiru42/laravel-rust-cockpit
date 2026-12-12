//! A writable brain for tests: a fresh git copy of the fixture brain in a temporary folder.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use laravel::Application;
use laravel::time::Timestamp;

/// The test application on a fresh git copy of the fixture brain, on Monday 2026-12-07 at 10:00 in Paris.
pub fn writable() -> Application {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "cockpit-rust-feature-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    drop(fs::remove_dir_all(&dir));
    copy_dir(
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/brain")),
        &dir,
    );
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["add", "-A"]);
    git(
        &dir,
        &[
            "-c",
            "user.name=Agent",
            "-c",
            "user.email=agent@example.com",
            "commit",
            "-q",
            "-m",
            "fixture",
        ],
    );
    let app = app::testing::configure()
        .with_env("BRAIN_PATH", dir.to_string_lossy().into_owned())
        .create();
    let nine: Timestamp = "2026-12-07T09:00:00Z".parse().unwrap();
    app.travel_to(nine);
    app
}

/// The brain copy of the running test, removed when dropped.
pub struct Copy {
    pub dir: PathBuf,
}

impl Copy {
    pub fn current() -> Self {
        let path = laravel::config().section::<app::config::brain::Brain>().path.clone();
        Self { dir: path.into() }
    }

    pub fn git(&self, args: &[&str]) -> String {
        git(&self.dir, args)
    }

    pub fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.dir.join(rel)).unwrap()
    }

    pub fn write(&self, rel: &str, text: &str) {
        fs::write(self.dir.join(rel), text).unwrap();
    }

    pub fn commits(&self) -> String {
        self.git(&["rev-list", "--count", "HEAD"])
    }

    pub fn subject(&self) -> String {
        self.git(&["log", "-1", "--format=%s"])
    }

    pub fn brain(&self) -> app::brain::Brain {
        app::brain::Brain::new(&self.dir, false)
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.dir));
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let kind = entry.file_type().unwrap();
        let dest = to.join(entry.file_name());
        if kind.is_symlink() {
            std::os::unix::fs::symlink(fs::read_link(entry.path()).unwrap(), dest).unwrap();
        } else if kind.is_dir() {
            copy_dir(&entry.path(), &dest);
        } else {
            fs::copy(entry.path(), dest).unwrap();
        }
    }
}
