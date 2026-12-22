//! The Windows Share window.
use super::Hwnd;
use windows::ApplicationModel::DataTransfer::{DataRequestedEventArgs, DataTransferManager};
use windows::Foundation::TypedEventHandler;
use windows::Storage::{IStorageItem, StorageFile, StorageFolder};
use windows::Win32::UI::Shell::IDataTransferManagerInterop;
use windows::core::{HSTRING, Interface, Result};
use windows_collections::IIterable;

/// Files prepared for sharing. Getting them is slow, so it happens before the window is asked for.
pub struct Parcel(Vec<Option<IStorageItem>>, String);
unsafe impl Send for Parcel {}

/// Call from a background thread.
pub fn prepare(paths: &[String]) -> Result<Parcel> {
    let mut v = vec![];
    for p in paths {
        let h = HSTRING::from(p);
        let i: IStorageItem = if std::path::Path::new(p).is_dir() {
            StorageFolder::GetFolderFromPathAsync(&h)?.join()?.cast()?
        } else {
            StorageFile::GetFileFromPathAsync(&h)?.join()?.cast()?
        };
        v.push(Some(i));
    }
    let title = match paths {
        [one] => super::super::app::tab::name_of(one).to_string(),
        many => format!("{} items", many.len()),
    };
    Ok(Parcel(v, title))
}

/// Whether the Share window has asked for the files. Tests use this to see that it really opened.
pub static ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Call from the window's own thread.
pub fn show(p: Parcel, window: Hwnd) -> Result<()> {
    unsafe {
        let host: IDataTransferManagerInterop = windows::core::factory::<DataTransferManager, IDataTransferManagerInterop>()?;
        let m: DataTransferManager = host.GetForWindow(window.get())?;
                let token = std::sync::Arc::new(std::sync::Mutex::new(None));
        let t2 = token.clone();
        let t = m.DataRequested(&TypedEventHandler::new(
            move |m: windows::core::Ref<DataTransferManager>, a: windows::core::Ref<DataRequestedEventArgs>| {
                if let Some(a) = a.as_ref() {
                    ASKED.store(true, std::sync::atomic::Ordering::Relaxed);
                    // Naming the whole parcel makes the closure hold it as one piece, which may cross threads.
                    let p = &p;
                    let d = a.Request()?.Data()?;
                    d.Properties()?.SetTitle(&HSTRING::from(&p.1))?;
                    let list: IIterable<IStorageItem> = p.0.clone().into();
                    d.SetStorageItemsReadOnly(&list)?;
                }
                // One use only: the next share brings its own files.
                if let (Some(m), Some(t)) = (m.as_ref(), t2.lock().unwrap().take()) {
                    m.RemoveDataRequested(t)?;
                }
                Ok(())
            },
        ))?;
        *token.lock().unwrap() = Some(t);
        host.ShowShareUIForWindow(window.get())
    }
}
