use winreg::{enums::HKEY_CURRENT_USER, RegKey};

const KEY: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";

fn on_battery_pc() -> bool {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    unsafe { GetSystemPowerStatus(&mut s) != 0 && has_battery(s.BatteryFlag) }
}

fn has_battery(flag: u8) -> bool {
    flag != 255 && flag & 128 == 0
}

fn wanted(old: Option<&str>, battery: bool) -> Option<String> {
    let old = old.unwrap_or_default();
    (battery && !old.contains("GpuPreference=")).then(|| format!("{old}GpuPreference=1;"))
}

fn choose() -> Option<()> {
    let exe = std::env::current_exe().ok()?.to_string_lossy().to_string();
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(KEY).ok()?;
    let read = || key.get_value::<String, _>(&exe).ok();
    let new = wanted(read().as_deref(), on_battery_pc())?;
    key.set_value(&exe, &new).ok()?;
    (read()? == new).then_some(())
}

pub fn restarted() -> bool {
    if crate::offscreen() || std::env::var("KAIRO_READONLY").is_ok() || choose().is_none() {
        return false;
    }
    std::env::current_exe().is_ok_and(|exe| std::process::Command::new(exe).args(std::env::args_os().skip(1)).spawn().is_ok())
}

pub fn warm() {
    std::thread::spawn(|| unsafe { hold() });
}

unsafe fn hold() -> bool {
    use windows_sys::Win32::Graphics::Gdi::GetDC;
    use windows_sys::Win32::Graphics::OpenGL::{wglCreateContext, ChoosePixelFormat, SetPixelFormat, PFD_DOUBLEBUFFER, PFD_DRAW_TO_WINDOW, PFD_SUPPORT_OPENGL, PIXELFORMATDESCRIPTOR};
    use windows_sys::Win32::UI::WindowsAndMessaging::CreateWindowExW;
    let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
    let none = std::ptr::null_mut();
    let window = CreateWindowExW(0, class.as_ptr(), std::ptr::null(), 0, 0, 0, 8, 8, none, none, none, std::ptr::null());
    if window.is_null() {
        return false;
    }
    let dc = GetDC(window);
    let mut want: PIXELFORMATDESCRIPTOR = std::mem::zeroed();
    want.nSize = std::mem::size_of::<PIXELFORMATDESCRIPTOR>() as u16;
    want.nVersion = 1;
    want.dwFlags = PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER;
    want.cColorBits = 32;
    let format = ChoosePixelFormat(dc, &want);
    format != 0 && SetPixelFormat(dc, format, &want) != 0 && !wglCreateContext(dc).is_null()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_laptops_without_a_choice_change() {
        assert_eq!((has_battery(1), has_battery(128), has_battery(255)), (true, false, false));
        assert_eq!(wanted(None, true).as_deref(), Some("GpuPreference=1;"));
        assert_eq!(wanted(Some("AutoHDREnable=1;"), true).as_deref(), Some("AutoHDREnable=1;GpuPreference=1;"));
        assert_eq!((wanted(Some("GpuPreference=2;"), true), wanted(None, false)), (None, None));
    }
}
