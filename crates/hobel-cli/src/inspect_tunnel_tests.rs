use super::*;
use crate::args::{self, Command as CliCommand};

fn target(socket: &str) -> Result<String, CliError> {
    let words = ["hobel", "inspect", "--socket", socket].map(str::to_owned);
    let CliCommand::Inspect(args) = args::parse(&words).unwrap() else {
        panic!("expected inspector arguments");
    };
    Target::resolve(&args).map(|target| match target {
        #[cfg(unix)]
        Target::Unix(Some(path)) => path.display().to_string(),
        Target::Tcp(port) => format!("tcp:{port}"),
        other => panic!("unexpected target: {other:?}"),
    })
}

#[test]
fn direct_targets_are_loopback_ports_or_unix_paths() {
    assert_eq!(target("19847").unwrap(), "tcp:19847");
    assert_eq!(target("127.0.0.1:65535").unwrap(), "tcp:65535");
    assert!(target("127.0.0.1:0").is_err());
    assert!(target("65536").is_err());
    #[cfg(unix)]
    assert_eq!(target("relative/123").unwrap(), "relative/123");
}

#[test]
fn mobile_selectors_choose_usb_or_simulator_loopback() {
    assert_eq!(
        Device::identify("emulator-5554"),
        Device::Android(Some("emulator-5554"))
    );
    let udid = "00000000-0123456789ABCDEF";
    assert_eq!(Device::identify(udid), Device::IosUsb(udid));
    assert_eq!(
        Device::explicit("android:00000000-0123456789ABCDEF").unwrap(),
        Some(Device::Android(Some(udid)))
    );
    assert_eq!(
        Device::explicit("ios-simulator").unwrap(),
        Some(Device::Simulator)
    );
    assert!(Device::explicit("ios:").is_err());
    #[cfg(target_os = "macos")]
    assert_eq!(
        Device::identify("00000000-0000-0000-0000-0123456789AB"),
        Device::Simulator
    );
}

#[test]
fn adb_assigned_ports_must_be_nonzero_and_unambiguous() {
    assert_eq!(adb_port(b"32123\r\n").unwrap().get(), 32123);
    for output in [&b""[..], b"0", b"65536", b"23321\n23322"] {
        assert!(adb_port(output).is_err());
    }
}

#[test]
fn ios_proxy_only_listens_on_loopback() {
    let local = NonZeroU16::new(35000).unwrap();
    let udid = "test-udid";
    let expected = [
        (
            IosProxy::Iproxy,
            "iproxy",
            &["--source", "127.0.0.1", "--udid", udid, "35000:19847"][..],
        ),
        (
            IosProxy::Pymobiledevice,
            "pymobiledevice3",
            &[
                "usbmux",
                "forward",
                "--host",
                "127.0.0.1",
                "--serial",
                udid,
                "35000",
                "19847",
            ],
        ),
    ];
    for (proxy, program, args) in expected {
        let cmd = proxy.command(udid, local, DEFAULT_PORT);
        assert_eq!(cmd.get_program(), program);
        assert!(cmd.get_args().eq(args.iter().copied()));
    }
}

#[cfg(unix)]
#[test]
fn adb_forward_is_removed_on_a_session_error() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    let root = std::env::temp_dir().join(format!("hobel-inspect-adb-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0).ok();
        }
    }
    let _cleanup = Cleanup(root.clone());
    let adb = root.join("adb");
    fs::write(&adb, "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$(dirname \"$0\")/commands\"\ncase \"$4\" in tcp:0) printf '32123\\n';; esac\n").unwrap();
    fs::set_permissions(&adb, fs::Permissions::from_mode(0o700)).unwrap();
    let session = || -> Result<(), CliError> {
        let _forward = AdbForward::open(adb, Some("one-device"), DEFAULT_PORT)?;
        Err(CliError::new("session failed"))
    };
    assert_eq!(session().unwrap_err().to_string(), "session failed");
    assert_eq!(
        fs::read_to_string(root.join("commands")).unwrap(),
        "-s one-device forward tcp:0 tcp:19847\n-s one-device forward --remove tcp:32123\n"
    );
}

#[cfg(unix)]
#[test]
fn dropping_ios_tunnel_reaps_the_proxy_process() {
    let child = Command::new("sleep").arg("60").spawn().unwrap();
    let pid = child.id().to_string();
    drop(IosForward {
        child,
        port: DEFAULT_PORT,
    });
    let result = Command::new("ps")
        .args(["-p", &pid, "-o", "pid="])
        .output()
        .unwrap();
    assert!(result.stderr.is_empty());
    assert!(result.stdout.is_empty(), "proxy PID {pid} still exists");
}
