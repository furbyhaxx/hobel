//! A real CLI and Cargo child. The tiny std-only peer records frames, while framework
//! tests separately verify parsing, coalescing and applying them to the UI state.
#![allow(clippy::expect_used)]

use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const SOURCE: &str = r#"
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;

mod hobel {
    macro_rules! dev_literal { ($s:expr, $id:literal, $value:literal) => { $value }; }
    pub(crate) use dev_literal;
}

fn main() {
    let title = hobel::dev_literal!(state, "title", "original");
    let count: u32 = 1;
    let mut out = std::fs::OpenOptions::new().append(true).create(true).open("target/frames").unwrap();
    writeln!(out, "started {title} {count}").unwrap();
    if count == 2 {return;}
    let mut peer = TcpStream::connect(std::env::var("HOBEL_DEV_TOKENS_ADDR").unwrap()).unwrap();
    write!(peer, "{}\nL", std::env::var("HOBEL_DEV_TOKENS_SECRET").unwrap()).unwrap();
    for line in BufReader::new(peer).lines().map_while(Result::ok) {
        writeln!(out, "{line}").unwrap();
    }
}
"#;

struct Run {
    dir: PathBuf,
    child: Child,
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

impl Run {
    fn until(&mut self, pattern: &str) -> String {
        let deadline = Instant::now() + Duration::from_secs(90);
        loop {
            let frames = fs::read_to_string(self.dir.join("target/frames")).unwrap_or_default();
            if frames.contains(pattern) {
                return frames;
            }
            assert!(
                Instant::now() < deadline && self.child.try_wait().expect("child status").is_none(),
                "missing {pattern} in {frames}"
            );
            std::thread::sleep(Duration::from_millis(25));
        }
    }
    fn edit(&self, text: &str) {
        let temp = self.dir.join("src/new.tmp");
        fs::write(&temp, text).expect("save");
        fs::rename(temp, self.dir.join("src/main.rs")).expect("replace");
    }
}

#[test]
fn registered_edits_and_diagnostics_keep_one_app_until_valid_structure_changes() {
    let dir = std::env::temp_dir().join(format!("hobel-desktop-reload-{}", std::process::id()));
    fs::create_dir(&dir).expect("unique test project");
    fs::create_dir(dir.join("src")).expect("source directory");
    fs::write(
        dir.join("Cargo.toml"),
        "[workspace]\n[package]\nname='reload-fixture'\nversion='0.1.0'\nedition='2024'\n",
    )
    .expect("manifest");
    fs::write(dir.join("Hobel.toml"),"[run]\nmode='restart'\nliterals=['src/main.rs']\ntokens='theme.toml'\nreload_assets=['label.txt']\n").expect("config");
    fs::write(dir.join("theme.toml"), "accent='red'").expect("theme");
    fs::write(dir.join("label.txt"), "hello").expect("asset");
    fs::write(dir.join("src/main.rs"), SOURCE).expect("fixture");
    assert!(
        Command::new("cargo")
            .args(["generate-lockfile", "--offline"])
            .current_dir(&dir)
            .status()
            .expect("lock fixture")
            .success()
    );
    let child = Command::new(env!("CARGO_BIN_EXE_hobel"))
        .arg("run")
        .current_dir(&dir)
        .env("CARGO_NET_OFFLINE", "true")
        .env("CARGO_BUILD_JOBS", "1")
        .env("CARGO_TARGET_DIR", dir.join("target"))
        .env_remove("HOBEL_DEV_TARGET_DIR")
        .stdin(Stdio::null())
        .spawn()
        .expect("start CLI");
    let mut run = Run { dir, child };
    run.until("\"accent\":\"red\"");
    fs::write(run.dir.join("theme.toml"), "accent='green'").expect("update theme");
    run.until("\"accent\":\"green\"");
    fs::write(run.dir.join("label.txt"), "world").expect("update asset");
    run.until("776f726c64");
    let renamed = SOURCE.replace("original", "updated");
    run.edit(&renamed);
    run.until("\"title\":\"updated\"");
    run.edit("fn main() {");
    run.until("Rust syntax");
    run.edit(&renamed.replace("u32 = 1", "u32 = false"));
    run.until("E0308");
    run.edit(&SOURCE.replace("original", "recovered"));
    let frames = run.until("\"title\":\"recovered\"");
    assert_eq!(frames.matches("started ").count(), 1);
    run.edit(&SOURCE.replace("u32 = 1", "u32 = 2"));
    let frames = run.until("started original 2");
    assert_eq!(frames.matches("started ").count(), 2);
    assert!(run.child.wait().expect("CLI exit").success());
}
