//! Windows OpenSSH agent. Only enumerate public keys and sign SSH userauth or Git SSHSIG.
use super::*;
use anyhow::{Context, Result, ensure};
use signature::Signer;
use ssh_key::{PrivateKey, PublicKey, Signature};
use std::{
    fs::File,
    io::{Read, Write},
    os::windows::io::AsRawHandle,
};
use windows_sys::Win32::{
    Foundation::{ERROR_PIPE_CONNECTED, GetLastError},
    System::Pipes::{ConnectNamedPipe, DisconnectNamedPipe, GetNamedPipeClientProcessId},
};
pub const PIPE: &str = r"\\.\pipe\Bloodwarden.SSH";
pub struct Message {
    pub peer: String,
    pub bytes: Vec<u8>,
    pub reply: mpsc::SyncSender<Vec<u8>>,
    pub started: Instant,
}
pub struct Request {
    pub message: Message,
    pub item: Uuid,
    pub public: Vec<u8>,
    pub data: Vec<u8>,
    pub operation: String,
}
fn put(out: &mut Vec<u8>, s: &[u8]) {
    out.extend((s.len() as u32).to_be_bytes());
    out.extend(s);
}
fn number(data: &mut &[u8]) -> Result<u32> {
    let mut b = [0; 4];
    data.read_exact(&mut b)?;
    Ok(u32::from_be_bytes(b))
}
fn get<'a>(data: &mut &'a [u8]) -> Result<&'a [u8]> {
    let n = number(data)? as usize;
    let (s, tail) = data.split_at_checked(n).context("length")?;
    *data = tail;
    Ok(s)
}
fn public(i: &Item) -> Option<Vec<u8>> {
    if i.kind != 5 || !profile::eligible(i) || i.get("privateKey").is_empty() {
        return None;
    }
    let k = PublicKey::from_openssh(i.get("publicKey")).ok()?;
    matches!(
        k.algorithm(),
        ssh_key::Algorithm::Ed25519 | ssh_key::Algorithm::Rsa { .. }
    )
    .then(|| k.to_bytes().ok())
    .flatten()
}
pub(super) fn key_count(v: &Vault) -> usize {
    v.items.iter().filter_map(public).take(128).count()
}
pub fn identities(v: &Vault) -> Vec<u8> {
    let keys: Vec<_> = v.items.iter().filter_map(public).take(128).collect();
    let mut out = vec![12];
    out.extend((keys.len() as u32).to_be_bytes());
    for k in keys {
        put(&mut out, &k);
        put(&mut out, b"Bloodwarden");
    }
    out
}
fn purpose(mut d: &[u8], key: &[u8], alg: &[u8]) -> Result<String> {
    if let Some(mut git) = d.strip_prefix(b"SSHSIG") {
        ensure!(get(&mut git)? == b"git" && get(&mut git)?.is_empty());
        let hash = get(&mut git)?;
        let digest = get(&mut git)?;
        ensure!(
            git.is_empty() && matches!((hash, digest.len()), (b"sha256", 32) | (b"sha512", 64))
        );
        return Ok("Git SSHSIG".to_string());
    }
    ensure!(matches!(get(&mut d)?.len(), 20 | 32 | 48 | 64));
    d = d.strip_prefix(&[50]).context("userauth")?;
    let user = std::str::from_utf8(get(&mut d)?)?;
    ensure!(!user.is_empty() && user.len() <= 128 && user.bytes().all(|b| b.is_ascii_graphic()));
    ensure!(get(&mut d)? == b"ssh-connection");
    let method = get(&mut d)?;
    ensure!(matches!(
        method,
        b"publickey" | b"publickey-hostbound-v00@openssh.com"
    ));
    d = d.strip_prefix(&[1]).context("signature")?;
    ensure!(get(&mut d)? == alg && get(&mut d)? == key);
    let mut purpose = format!("SSH · {user}");
    if method != b"publickey" {
        let host = PublicKey::from_bytes(get(&mut d)?)?;
        purpose.push_str(&format!(
            " · {}",
            host.fingerprint(ssh_key::HashAlg::Sha256)
        ));
    }
    ensure!(d.is_empty());
    Ok(purpose)
}
impl Request {
    pub fn parse(message: Message, v: &Vault) -> Result<Self> {
        let mut input = message.bytes.strip_prefix(&[13]).context("sign")?;
        let key = get(&mut input)?.to_vec();
        let data = get(&mut input)?.to_vec();
        let flags = number(&mut input)?;
        ensure!(input.is_empty());
        let item = v
            .items
            .iter()
            .find(|i| public(i).as_ref() == Some(&key))
            .context("key")?
            .id;
        let alg: &[u8] = match (get(&mut key.as_slice())?, flags) {
            (b"ssh-ed25519", 0) => b"ssh-ed25519",
            (b"ssh-rsa", 4) => b"rsa-sha2-512",
            _ => anyhow::bail!("algorithm"),
        };
        let operation = purpose(&data, &key, alg)?;
        Ok(Self {
            message,
            item,
            public: key,
            data,
            operation,
        })
    }
    pub fn sign(&self, v: &Vault) -> Result<()> {
        let i = v.get(self.item).context("key")?;
        ensure!(public(i).as_ref() == Some(&self.public));
        let key = PrivateKey::from_openssh(i.get("privateKey"))?;
        ensure!(key.public_key().to_bytes()? == self.public);
        let sig: Signature = key
            .try_sign(&self.data)
            .map_err(|_| anyhow::anyhow!("sign"))?;
        let mut blob = vec![];
        put(&mut blob, sig.algorithm().as_str().as_bytes());
        put(&mut blob, sig.as_bytes());
        let mut result = vec![14];
        put(&mut result, &blob);
        self.message
            .reply
            .try_send(result)
            .map_err(|_| anyhow::anyhow!("closed"))
    }
}
fn serve(file: &mut File, tx: &mpsc::Sender<Message>, wake: &crate::blood::Waker) -> Result<()> {
    let mut pid = 0;
    ensure!(unsafe { GetNamedPipeClientProcessId(file.as_raw_handle(), &mut pid) } != 0);
    let path = bridge::process_path(pid)?;
    ensure!(matches!(
        path.file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
        "ssh.exe" | "ssh-keygen.exe" | "ssh-add.exe"
    ));
    loop {
        let mut size = [0; 4];
        file.read_exact(&mut size)?;
        let n = u32::from_be_bytes(size) as usize;
        ensure!((1..=131072).contains(&n));
        let mut bytes = vec![0; n];
        file.read_exact(&mut bytes)?;
        let (reply, rx) = mpsc::sync_channel(1);
        tx.send(Message {
            peer: format!("{} · PID {pid}", path.display()),
            bytes,
            reply,
            started: Instant::now(),
        })
        .map_err(|_| anyhow::anyhow!("closed"))?;
        wake.wake();
        let result = rx
            .recv_timeout(Duration::from_secs(90))
            .unwrap_or_else(|_| vec![5]);
        let mut frame = vec![];
        put(&mut frame, &result);
        file.write_all(&frame)?;
    }
}
pub fn listen(wake: crate::blood::Waker) -> Result<Receiver<Message>> {
    let mut file = bridge::pipe(PIPE)?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        loop {
            let h = file.as_raw_handle();
            if unsafe { ConnectNamedPipe(h, std::ptr::null_mut()) } == 0
                && unsafe { GetLastError() } != ERROR_PIPE_CONNECTED
            {
                break;
            }
            let _ = serve(&mut file, &tx, &wake);
            unsafe {
                DisconnectNamedPipe(h);
            }
        }
    });
    Ok(rx)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rsa_openssh_roundtrip() -> Result<()> {
        let key = PrivateKey::random(
            &mut ssh_key::rand_core::UnwrapErr(ssh_key::getrandom::SysRng),
            ssh_key::Algorithm::Rsa { hash: None },
        )?;
        let encoded = key.to_openssh(ssh_key::LineEnding::LF)?;
        let restored = PrivateKey::from_openssh(encoded.as_str())?;
        let signature: Signature = restored
            .try_sign(b"Bloodwarden RSA test")
            .map_err(|_| anyhow::anyhow!("signature failed"))?;
        ensure!(signature.algorithm().as_str() == "rsa-sha2-512");
        ensure!(
            signature::Verifier::verify(key.public_key(), b"Bloodwarden RSA test", &signature)
                .is_ok()
        );
        Ok(())
    }
    #[test]
    fn sign_git_and_ssh() -> Result<()> {
        let key = PrivateKey::new(
            ssh_key::private::Ed25519Keypair::from_seed(&[37; 32]).into(),
            "fixture",
        )?;
        let public = key.public_key().to_bytes()?;
        let mut i = Item {
            kind: 5,
            id: Uuid::new_v4(),
            ..Default::default()
        };
        i.data.insert(
            "privateKey",
            key.to_openssh(ssh_key::LineEnding::LF)?.to_string(),
        );
        i.data.insert("publicKey", key.public_key().to_openssh()?);
        let v = Vault {
            items: vec![i],
            ..Default::default()
        };
        ensure!(identities(&v)[4] == 1);
        let mut git = b"SSHSIG".to_vec();
        for part in [&b"git"[..], b"", b"sha256", &[2; 32]] {
            put(&mut git, part);
        }
        let mut ssh = vec![];
        put(&mut ssh, &[3; 32]);
        ssh.push(50);
        put(&mut ssh, b"test");
        put(&mut ssh, b"ssh-connection");
        let mut bound = ssh.clone();
        put(&mut bound, b"publickey-hostbound-v00@openssh.com");
        bound.push(1);
        put(&mut bound, b"ssh-ed25519");
        put(&mut bound, &public);
        ensure!(purpose(&bound, &public, b"ssh-ed25519").is_err());
        put(&mut bound, &public);
        put(&mut ssh, b"publickey");
        ssh.push(1);
        put(&mut ssh, b"ssh-ed25519");
        put(&mut ssh, &public);
        for d in [&git, &ssh, &bound] {
            let mut bytes = vec![13];
            put(&mut bytes, &public);
            put(&mut bytes, d);
            bytes.extend([0; 4]);
            let (reply, rx) = mpsc::sync_channel(1);
            let r = Request::parse(
                Message {
                    bytes,
                    reply,
                    peer: "test".into(),
                    started: Instant::now(),
                },
                &v,
            )?;
            r.sign(&v)?;
            let result = rx.try_recv()?;
            ensure!(result[0] == 14);
            let mut blob = get(&mut &result[1..])?;
            ensure!(get(&mut blob)? == b"ssh-ed25519");
            let sig = Signature::new(ssh_key::Algorithm::Ed25519, get(&mut blob)?.to_vec())?;
            ensure!(signature::Verifier::verify(key.public_key(), d, &sig).is_ok());
        }
        ensure!(purpose(b"arbitrary", &public, b"ssh-ed25519").is_err());
        ssh.push(0);
        ensure!(purpose(&ssh, &public, b"ssh-ed25519").is_err());
        Ok(())
    }
}
