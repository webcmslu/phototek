//! The Windows Share window for files (see share.rs). Windows asks the app
//! for what to share once the window is open, through the window's
//! `DataTransferManager`.

use std::cell::RefCell;
use std::path::PathBuf;

use windows::core::{factory, AgileReference, Interface, Result, HSTRING};
use windows::ApplicationModel::DataTransfer::{DataRequestedEventArgs, DataTransferManager};
use windows::Foundation::TypedEventHandler;
use windows::Storage::{IStorageItem, StorageFile};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::IDataTransferManagerInterop;
use windows_collections::IIterable;

/// The files to share, opened as Windows wants them; reachable from any
/// thread.
pub struct Items(AgileReference<IIterable<IStorageItem>>);

/// Opens `files` for sharing; this waits on Windows, so not on the main thread.
pub fn storage_items(files: &[PathBuf]) -> Result<Items> {
    files
        .iter()
        .map(|file| {
            StorageFile::GetFileFromPathAsync(&HSTRING::from(file.as_os_str()))?
                .get()?
                .cast::<IStorageItem>()
        })
        .map(|item| item.map(Some))
        .collect::<Result<Vec<_>>>()
        .and_then(|list| {
            let iterable: IIterable<IStorageItem> = list.into();
            AgileReference::new(&iterable)
        })
        .map(Items)
}

thread_local! {
    /// The handler of the last share, removed before the next one.
    static CURRENT: RefCell<Option<(DataTransferManager, i64)>> = const { RefCell::new(None) };
}

/// Opens the Share window over the window `hwnd` with `items`. On the main thread.
pub fn show(hwnd: isize, items: Items) -> Result<()> {
    let hwnd = HWND(hwnd as *mut core::ffi::c_void);
    let interop = factory::<DataTransferManager, IDataTransferManagerInterop>()?;
    // SAFETY: `hwnd` is the app's window, alive while it runs.
    let manager: DataTransferManager = unsafe { interop.GetForWindow(hwnd)? };
    CURRENT.with(|current| {
        if let Some((manager, token)) = current.borrow_mut().take() {
            let _ = manager.RemoveDataRequested(token);
        }
    });
    let items = items.0;
    let handler =
        TypedEventHandler::<DataTransferManager, DataRequestedEventArgs>::new(move |_, args| {
            let data = args.ok()?.Request()?.Data()?;
            data.Properties()?.SetTitle(&HSTRING::from("Phototek"))?;
            data.SetStorageItemsReadOnly(&items.resolve()?)?;
            Ok(())
        });
    let token = manager.DataRequested(&handler)?;
    CURRENT.with(|current| *current.borrow_mut() = Some((manager, token)));
    // SAFETY: as above.
    unsafe { interop.ShowShareUIForWindow(hwnd) }
}
