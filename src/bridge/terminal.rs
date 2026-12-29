//! One interactive request at a time. Keep the lock/control pipe responsive during Hello.
use super::*;
const MAX: usize = 8 * 1024 * 1024;
pub struct Request {
    pub args: Vec<String>,
    pub peer: String,
    pub started: Instant,
    reply: SyncSender<Reply>,
}
impl Request {
    #[cfg(test)]
    pub(crate) fn fixture(args: &[&str]) -> (Self, Receiver<Reply>) {
        let (reply, rx) = mpsc::sync_channel(1);
        (
            Self {
                args: args.iter().map(|s| s.to_string()).collect(),
                peer: "fixture".into(),
                started: Instant::now(),
                reply,
            },
            rx,
        )
    }
    pub fn finish(self, data: &str) -> Result<()> {
        ensure!(data.len() < MAX);
        let mut buf = Zeroizing::new(Vec::with_capacity(data.len() + 1));
        buf.push(0);
        buf.extend_from_slice(data.as_bytes());
        self.reply
            .try_send(buf)
            .map_err(|_| anyhow::anyhow!("closed"))
    }
}
fn endpoint() -> Result<String> {
    Ok(format!("{}.Read", control::endpoint()?))
}
pub fn client(args: &str) -> Result<()> {
    ensure!(!args.is_empty() && args.len() <= 4096, "Invalid arguments");
    let mut file = File::options()
        .read(true)
        .write(true)
        .custom_flags(SECURITY_SQOS_PRESENT)
        .open(endpoint()?)
        .context("Start Bloodwarden and enable CLI reads in Developer settings")?;
    check_peer(&file, false)?;
    send(&mut file, args.as_bytes())?;
    let response = frame(&mut file, MAX)?;
    ensure!(
        response[0] == 0,
        "CLI request denied, expired, unavailable or ambiguous. Unlock and use a unique item ID."
    );
    io::stdout().lock().write_all(&response[1..])?;
    Ok(())
}
fn receive(file: &mut File, tx: &SyncSender<Request>, wake: &crate::blood::Waker) -> Result<Reply> {
    check_peer(file, true)?;
    let mut pid = 0;
    ensure!(unsafe { GetNamedPipeClientProcessId(file.as_raw_handle(), &mut pid) } != 0);
    let tree = process_tree()?;
    let cw = *tree.get(&pid).context("launcher")?;
    ensure!(
        process_path(cw)?.canonicalize()?
            == std::env::current_exe()?
                .with_file_name("cw.exe")
                .canonicalize()?
    );
    let caller = *tree.get(&cw).context("caller")?;
    let peer = format!("{} · PID {}", process_path(caller)?.display(), caller);
    let args = serde_json::from_slice(&frame(file, 4096)?)?;
    let (reply, rx) = mpsc::sync_channel(1);
    tx.try_send(Request {
        args,
        peer,
        started: Instant::now(),
        reply,
    })
    .map_err(|_| anyhow::anyhow!("busy"))?;
    wake.wake();
    Ok(rx.recv_timeout(Duration::from_secs(90))?)
}
pub fn listen(wake: crate::blood::Waker) -> Result<Receiver<Request>> {
    let mut file = pipe(&endpoint()?)?;
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        loop {
            let h = file.as_raw_handle();
            if unsafe { ConnectNamedPipe(h, std::ptr::null_mut()) } == 0
                && unsafe { GetLastError() } != ERROR_PIPE_CONNECTED
            {
                break;
            }
            let reply = receive(&mut file, &tx, &wake);
            if send(
                &mut file,
                reply.as_deref().map_or(&[1][..], |r| r.as_slice()),
            )
            .is_ok()
            {
                unsafe { FlushFileBuffers(h) };
            }
            unsafe { DisconnectNamedPipe(h) };
        }
    });
    Ok(rx)
}
