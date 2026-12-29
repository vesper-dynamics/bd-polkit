//! Own an isolated daemon; never use an inherited bus address or activation.
use std::{
    fs, io,
    os::unix::net::UnixStream,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
pub(crate) struct PrivateBus {
    child: Child,
    _directory: tempfile::TempDir,
    address: String,
}
impl PrivateBus {
    pub(crate) fn start() -> io::Result<Self> {
        let directory = tempfile::tempdir_in("/tmp")?;
        let socket = directory.path().join("bus");
        let address = format!("unix:path={}", socket.display());
        let conf = directory.path().join("bus.conf");
        fs::write(
            &conf,
            format!(
                "<busconfig><type>session</type><listen>{address}</listen><auth>EXTERNAL</auth>             <limit name=\"max_message_size\">65536</limit>             <policy context=\"default\"><allow send_destination=\"*\"/><allow receive_sender=\"*\"/><allow own=\"*\"/></policy></busconfig>"
            ),
        )?;
        let child = Command::new("/usr/bin/dbus-daemon")
            .arg("--nofork")
            .arg("--nopidfile")
            .arg(format!("--config-file={}", conf.display()))
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let mut bus = Self {
            child,
            _directory: directory,
            address,
        };
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if bus.child.try_wait()?.is_some() {
                return Err(io::Error::other("Private D-Bus daemon stopped"));
            }
            if UnixStream::connect(&socket).is_ok() {
                return Ok(bus);
            }
            thread::sleep(Duration::from_millis(10));
        }
        Err(io::Error::other("Private D-Bus daemon timed out"))
    }
    pub(crate) fn address(&self) -> &str {
        &self.address
    }
}
impl Drop for PrivateBus {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
