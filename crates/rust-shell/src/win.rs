use windows::core::Error;
use windows::Win32::Foundation::{HINSTANCE, HMODULE};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;

pub fn module_instance() -> windows::core::Result<HINSTANCE> {
    let module: HMODULE = unsafe { GetModuleHandleW(None)? };
    Ok(module.into())
}

pub fn last_error() -> Error {
    Error::from_thread()
}
