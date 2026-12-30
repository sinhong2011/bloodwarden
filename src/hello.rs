//! Windows desktop interop. Verification runs on a dedicated MTA thread, with
//! the actual Blood window as owner. No key, PIN or Hello assertion goes to disk.
use anyhow::{Context, Result, bail, ensure};
use windows::{
    Security::Credentials::UI::{
        UserConsentVerificationResult as Verdict, UserConsentVerifier,
        UserConsentVerifierAvailability as Available,
    },
    Win32::{
        Foundation::HWND,
        Security::Cryptography::{
            CRYPTPROTECTMEMORY_SAME_PROCESS, CryptProtectMemory, CryptUnprotectMemory,
        },
        System::WinRT::{
            IUserConsentVerifierInterop, RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize,
        },
        UI::{
            Input::KeyboardAndMouse::GetActiveWindow, WindowsAndMessaging::GetWindowThreadProcessId,
        },
    },
    core::{HSTRING, factory},
};
use windows_future::IAsyncOperation;
use zeroize::Zeroizing;

pub fn owner() -> usize {
    // Called on the main window thread before dispatching a worker.
    unsafe { GetActiveWindow().0 as usize }
}
struct Apartment;
impl Apartment {
    fn enter() -> Result<Self> {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() }
    }
}

fn available() -> Result<()> {
    match UserConsentVerifier::CheckAvailabilityAsync()?.join()? {
        Available::Available => Ok(()),
        Available::NotConfiguredForUser => {
            bail!("請先在 Windows 設定的登入選項中設定 Windows Hello")
        }
        Available::DisabledByPolicy => bail!("系統原則已停用 Windows Hello"),
        Available::DeviceBusy => bail!("Windows Hello 正忙，請稍後再試"),
        _ => bail!("此裝置目前無法使用 Windows Hello"),
    }
}

pub fn verify(window: usize, prompt: &str) -> Result<()> {
    let _apt = Apartment::enter()?;
    available()?;
    let hwnd = HWND(window as _);
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    ensure!(pid == std::process::id(), "請在 Bloodwarden 視窗中重試");
    let interop = factory::<UserConsentVerifier, IUserConsentVerifierInterop>()?;
    // This HWND belongs to this process, and the OS owns the confirmation prompt.
    let op: IAsyncOperation<Verdict> =
        unsafe { interop.RequestVerificationForWindowAsync(hwnd, &HSTRING::from(prompt))? };
    ensure!(
        op.join()? == Verdict::Verified,
        "Windows Hello 驗證未完成，請重試或使用主密碼"
    );
    Ok(())
}

// Only the OS verification flow can request release of these in-process bytes.
// CryptProtectMemory is process-scoped memory protection, not TPM key storage.
pub struct Protected(Zeroizing<Vec<u8>>);
impl Protected {
    pub fn enroll(window: usize, email: &str, data: Zeroizing<Vec<u8>>) -> Result<Self> {
        verify(
            window,
            &crate::lang::localized!(
                "允許本次執行期間使用 Windows Hello 解鎖 Bloodwarden（{email}）",
                "Allow Windows Hello to unlock Bloodwarden for this session ({email})",
                "允许本次会话使用 Windows Hello 解锁 Bloodwarden（{email}）"
            ),
        )?;
        Self::protect(data)
    }
    fn protect(mut data: Zeroizing<Vec<u8>>) -> Result<Self> {
        let pad = 16 - data.len() % 16;
        let size = data.len() + pad;
        data.resize(size, 0);
        let len = u32::try_from(data.len())?;
        // The owned buffer remains live and its length is a multiple of the OS block size.
        unsafe {
            CryptProtectMemory(
                data.as_mut_ptr().cast(),
                len,
                CRYPTPROTECTMEMORY_SAME_PROCESS,
            )
        }?;
        Ok(Self(data))
    }
    pub fn unlock(&self, window: usize, email: &str) -> Result<Zeroizing<Vec<u8>>> {
        verify(
            window,
            &crate::lang::localized!(
                "解鎖 Bloodwarden（{email}）",
                "Unlock Bloodwarden ({email})",
                "解锁 Bloodwarden（{email}）"
            ),
        )?;
        self.unprotect()
    }
    fn unprotect(&self) -> Result<Zeroizing<Vec<u8>>> {
        let mut data = self.0.clone();
        let len = u32::try_from(data.len())?;
        unsafe {
            CryptUnprotectMemory(
                data.as_mut_ptr().cast(),
                len,
                CRYPTPROTECTMEMORY_SAME_PROCESS,
            )
        }?;
        let end = data
            .iter()
            .position(|&x| x == 0)
            .context("Windows Hello 工作階段無效")?;
        data.truncate(end);
        Ok(data)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_protected_memory() -> Result<()> {
        let input = b"0123456789abcdef";
        let blob = Protected::protect(Zeroizing::new(input.to_vec()))?;
        assert_ne!(&blob.0[..16], input);
        assert_eq!(blob.unprotect()?.as_slice(), input);
        assert_eq!(blob.unprotect()?.as_slice(), input);
        Ok(())
    }
    #[test]
    #[ignore = "Checks OS availability only, never prompts"]
    fn hello_status() -> Result<()> {
        let _apt = Apartment::enter()?;
        let state = UserConsentVerifier::CheckAvailabilityAsync()?.join()?;
        println!("Windows Hello availability = {state:?}");
        Ok(())
    }
}
