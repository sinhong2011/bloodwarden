//! Local, same-executable control channel. Only allow commands with non-secret replies.
use super::*;
use crate::desktop::{Command, Event};
use std::sync::mpsc::Sender;
pub(super) fn endpoint() -> Result<String> {
    // Isolate side-by-side installations. check_peer also verifies both process images.
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    // Windows may preserve the spelling used by a launcher, e.g. bloodwarden.exe vs Bloodwarden.exe.
    std::env::current_exe()?.canonicalize()?.hash(&mut h);
    Ok(format!(r"\\.\pipe\Bloodwarden.Control.{:x}", h.finish()))
}
pub fn client(cmd: &str) -> Result<String> {
    let mut p = File::options()
        .read(true)
        .write(true)
        .custom_flags(SECURITY_SQOS_PRESENT)
        .open(endpoint()?)
        .context("Start the matching Bloodwarden.exe first")?;
    check_peer(&p, false)?;
    send(&mut p, cmd.as_bytes())?;
    let result = String::from_utf8(frame(&mut p, 1024)?.to_vec())?;
    ensure!(!result.starts_with("error"), "{result}");
    Ok(result)
}
pub fn listen(tx: Sender<Event>, wake: crate::blood::Waker) -> Result<()> {
    let mut file = pipe(&endpoint()?)?;
    std::thread::spawn(move || {
        loop {
            let h = file.as_raw_handle();
            if unsafe { ConnectNamedPipe(h, std::ptr::null_mut()) } == 0
                && unsafe { GetLastError() } != ERROR_PIPE_CONNECTED
            {
                break;
            }
            let mut request = || -> Result<String> {
                check_peer(&file, true)?;
                let message = frame(&mut file, 4096)?;
                let cmd = match message.as_slice() {
                    bytes if bytes.starts_with(b"run ") => {
                        let name = std::str::from_utf8(&bytes[4..])?;
                        ensure!(crate::developer::profile::shortcut(name), "invalid profile");
                        Command::Run(name.into())
                    }
                    bytes if bytes.starts_with(b"open ") => {
                        let path = PathBuf::from(std::str::from_utf8(&bytes[5..])?);
                        ensure!(
                            path.is_absolute()
                                && path
                                    .extension()
                                    .is_some_and(|x| x.eq_ignore_ascii_case("kdbx")),
                            "invalid file"
                        );
                        Command::Open(path)
                    }
                    b"status" => Command::Status,
                    b"lock" => Command::Lock,
                    b"sync" => Command::Sync,
                    b"show" => Command::Show,
                    b"hide" => Command::Hide,
                    b"palette" => Command::Palette,
                    _ => bail!("unknown command"),
                };
                let (reply, rx) = mpsc::sync_channel(1);
                tx.send(Event(cmd, Some(reply)))
                    .map_err(|_| anyhow::anyhow!("closed"))?;
                wake.wake();
                Ok(rx.recv_timeout(Duration::from_secs(4))?)
            };
            if let Ok(reply) = request()
                && send(&mut file, reply.as_bytes()).is_ok()
            {
                unsafe { FlushFileBuffers(h) };
            }
            unsafe { DisconnectNamedPipe(h) };
        }
    });
    Ok(())
}
