use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eMultimedia, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
};

fn with_endpoint<T, F: FnOnce(&IAudioEndpointVolume) -> windows::core::Result<T>>(f: F) -> Option<T> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
        let endpoint: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
        f(&endpoint).ok()
    }
}

pub fn get_volume_and_mute() -> (i32, bool) {
    with_endpoint(|ep| unsafe {
        let level = ep.GetMasterVolumeLevelScalar()?;
        let muted = ep.GetMute()?.as_bool();
        Ok(((level * 100.0).round() as i32, muted))
    })
    .unwrap_or((50, false))
}

pub fn set_volume_percent(pct: f32) {
    let scalar = (pct / 100.0).clamp(0.0, 1.0);
    let _ = with_endpoint(|ep| unsafe {
        ep.SetMasterVolumeLevelScalar(scalar, std::ptr::null())
    });
}

pub fn toggle_mute() -> (i32, bool) {
    let _ = with_endpoint(|ep| unsafe {
        let muted = ep.GetMute()?.as_bool();
        ep.SetMute(!muted, std::ptr::null())
    });
    get_volume_and_mute()
}
