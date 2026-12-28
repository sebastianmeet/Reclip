use std::{sync::mpsc, time::Duration};
use windows::{
    core::{implement, Error, Interface, Result, HRESULT, PROPVARIANT},
    Win32::{Foundation::E_FAIL, Media::Audio::*, System::Variant::VT_BLOB},
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Ready(mpsc::Sender<()>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Ready_Impl {
    fn ActivateCompleted(&self, _: Option<&IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}

// Borrow a VT_BLOB for the activation call. A normal owning PROPVARIANT
// would try to free the stack-backed activation parameters on drop.
#[repr(C)]
struct BorrowedBlob {
    kind: u16,
    reserved: [u16; 3],
    size: u32,
    data: *const AUDIOCLIENT_ACTIVATION_PARAMS,
}
const _: () = assert!(size_of::<BorrowedBlob>() == size_of::<PROPVARIANT>());

pub fn exclude(pid: u32) -> Result<IAudioClient> {
    let params = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: pid,
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE,
            },
        },
    };
    let blob = BorrowedBlob {
        kind: VT_BLOB.0,
        reserved: [0; 3],
        size: size_of_val(&params) as u32,
        data: &params,
    };
    let (tx, rx) = mpsc::channel();
    let ready: IActivateAudioInterfaceCompletionHandler = Ready(tx).into();
    unsafe {
        let op = ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(std::ptr::from_ref(&blob).cast()),
            &ready,
        )?;
        rx.recv_timeout(Duration::from_secs(4))
            .map_err(|_| Error::new(E_FAIL, "Audio activation timed out"))?;
        let mut hr = HRESULT(0);
        let mut obj = None;
        op.GetActivateResult(&mut hr, &mut obj)?;
        hr.ok()?;
        obj.ok_or_else(|| Error::from(E_FAIL))?.cast()
    }
}

pub fn discord() -> Result<Option<u32>> {
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_NO_MORE_FILES, INVALID_HANDLE_VALUE,
    };
    let mut matches = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return Err(Error::from_win32());
        }
        let mut p: PROCESSENTRY32W = std::mem::zeroed();
        p.dwSize = size_of_val(&p) as u32;
        let mut ok = Process32FirstW(snap, &mut p);
        while ok != 0 {
            if matches!(p.szExeFile[0], 68 | 100) {
                let end = p
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(p.szExeFile.len());
                let name = String::from_utf16_lossy(&p.szExeFile[..end]);
                if [
                    "Discord.exe",
                    "DiscordCanary.exe",
                    "DiscordPTB.exe",
                    "DiscordDevelopment.exe",
                ]
                .iter()
                .any(|v| name.eq_ignore_ascii_case(v))
                {
                    matches.push((p.th32ProcessID, p.th32ParentProcessID));
                }
            }
            ok = Process32NextW(snap, &mut p);
        }
        let err = GetLastError();
        CloseHandle(snap);
        if err != ERROR_NO_MORE_FILES {
            return Err(Error::new(E_FAIL, "Process enumeration failed"));
        }
    }
    let mut roots = matches
        .iter()
        .filter(|(_, parent)| !matches.iter().any(|(id, _)| id == parent));
    let root = roots.next().map(|&(id, _)| id);
    if roots.next().is_some() || (root.is_none() && !matches.is_empty()) {
        return Err(Error::new(E_FAIL, "Multiple Discord process trees"));
    }
    Ok(root)
}
