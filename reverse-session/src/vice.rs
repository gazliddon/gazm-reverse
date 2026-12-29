use super::*;
pub use reverse_c64::vice::{
    Access, Action, Control, Image, Joy, Launch, Memory, Monitor, Until, ENDPOINT,
};
use std::{
    process::{Command, Stdio},
    time::Duration,
};
type Res<T> = Result<T, String>;
/// Resolve an absolute path so changing the emulator working directory is safe.
pub(crate) fn emulator() -> Res<Command> {
    let binary = format!("x64sc{}", std::env::consts::EXE_SUFFIX);
    let candidates = if let Some(path) = std::env::var_os("GAZM_VICE") {
        vec![PathBuf::from(path)]
    } else {
        let path = std::env::var_os("PATH").unwrap_or_default();
        std::env::split_paths(&path)
            .chain([PathBuf::from("/opt/homebrew/bin")])
            .map(|dir| dir.join(&binary))
            .collect()
    };
    let path = candidates
        .into_iter()
        .find(|p| p.is_absolute() && p.is_file())
        .ok_or_else(|| format!("Cannot find {binary}. Set GAZM_VICE to its absolute path."))?;
    Ok(Command::new(path))
}
impl reverse_c64::vice::Snapshot for Snapshot {
    fn base(&self) -> u16 {
        self.base
    }
    fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    fn label(&self, pc: u16) -> Option<&str> {
        self.a.names.get(&pc).map(String::as_str)
    }
}
impl Workbench {
    pub fn live<T>(&self, f: impl FnOnce(&mut Monitor, &Snapshot) -> Res<T>) -> Res<T> {
        let snap = self.snapshot()?;
        let mut conn = self.vice.lock().map_err(|_| "Monitor unavailable")?;
        if conn.is_none() {
            *conn = Some(Monitor::connect()?)
        }
        let result = f(conn.as_mut().unwrap(), &snap);
        if result.as_ref().is_err_and(|e| {
            e.starts_with("VICE monitor:") || e.contains("disconnected") || e.contains("timeout")
        }) {
            *conn = None
        }
        result
    }
    pub(super) fn snapshot_command(&self, m: &mut Monitor, s: &Snapshot, save: bool) -> Res<Value> {
        let path = self.folder.join("entry.vsf");
        let file = if save {
            path.with_extension("vsf.tmp")
        } else {
            path.clone()
        };
        let name = file.as_os_str().as_encoded_bytes();
        let mut body = if save { vec![0, 1] } else { vec![] };
        body.push(u8::try_from(name.len()).map_err(|_| "Snapshot path exceeds 255 bytes")?);
        body.extend(name);
        if !save {
            if !file.is_file() {
                return Err("Missing entry.vsf. Launch disk with save_entry=true.".into());
            }
            m.cmd(0x42, &body)?;
            m.hit = None;
        }
        let state = m.state(s)?;
        if state["pc"] != hex(s.base) {
            return Err(format!(
                "Expected entry {}, found {}",
                hex(s.base),
                state["pc"]
            ));
        }
        for (i, chunk) in s.bytes.chunks(16384).enumerate() {
            if m.memory(s.base.wrapping_add((i * 16384) as u16), chunk.len(), true)? != chunk {
                return Err("Entry RAM differs from project. Check disk and game.bin before using this snapshot.".into());
            }
        }
        if save {
            if file.symlink_metadata().is_ok() {
                return Err("Temporary snapshot path occupied".into());
            }
            m.cmd(0x41, &body)?;
            std::fs::rename(file, path).map_err(|e| format!("VICE monitor: {e}"))?;
        }
        Ok(state)
    }
    pub fn restore(&self) -> Res<String> {
        self.live(|m, s| Ok(self.snapshot_command(m, s, false)?.to_string()))
    }
    pub fn launch(&self, image: Image, stop: bool, save: bool) -> Res<String> {
        if save && !matches!(image, Image::Disk) {
            return Err("save_entry requires image=disk".into());
        }
        let restore = matches!(image, Image::Snapshot);
        let snap = self.snapshot()?;
        let mut conn = self.vice.lock().map_err(|_| "Monitor unavailable")?;
        if conn.is_some() || std::net::TcpListener::bind(ENDPOINT).is_err() {
            return Err("Monitor in use. Disconnect and close the existing emulator before launching another.".into());
        }
        let file = self.folder.join(match image {
            Image::Rebuilt => super::c64::rebuilt(&self.folder)?,
            Image::Disk => "original.d64".to_string(),
            Image::Snapshot => "entry.vsf".to_string(),
        });
        if !file.is_file() {
            return Err(format!("Missing {}", file.display()));
        }
        let mut command = emulator()?;
        command.args([
            "-default",
            "-pal",
            "-sound",
            "-sounddev",
            "dummy",
            "-sidenginemodel",
            "256",
            "-attach8ro",
            "-autostart-warp",
            "-binarymonitor",
            "-binarymonitoraddress",
            "ip4://127.0.0.1:6502",
            "-autostartprgmode",
            "1",
        ]);
        if !restore {
            command.arg("-autostart").arg(&file);
        }
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("VICE monitor: {e}"))?;
        let pid = child.id();
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        for _ in 0..60 {
            std::thread::sleep(Duration::from_millis(100));
            if let Ok(mut m) = Monitor::connect() {
                let mut report = json!({"pid":pid,"autostarting":file.file_name().unwrap_or_default().to_string_lossy()});
                if restore {
                    report["entry"] = self.snapshot_command(&mut m, &snap, false)?;
                    report["restored"] = json!(true);
                } else if stop || save {
                    m.cmd(0xaa, &[])?;
                    std::thread::sleep(Duration::from_millis(150));
                    report["entry"] = m.until(snap.as_ref(), snap.base, Access::Execute, 20000)?;
                    if save {
                        self.snapshot_command(&mut m, &snap, true)?;
                        report["saved"] = json!("entry.vsf");
                    }
                } else {
                    m.cmd(0xaa, &[])?;
                    report["running"] = json!(true);
                }
                *conn = Some(m);
                return Ok(report.to_string());
            }
        }
        Err("VICE did not open its monitor within 6 seconds".into())
    }
}
