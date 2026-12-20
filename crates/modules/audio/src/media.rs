//! Çalan medyayı (Spotify, tarayıcı…) Windows'un ortak medya denetiminden duraklatır. Çal/duraklat
//! tuşuna basılmaz: o, duran bir şeyi başlatabilir.

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as Sessions, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};

pub fn pause() -> windows::core::Result<()> {
    winloom_core::win::com();
    let list = Sessions::RequestAsync()?.join()?.GetSessions()?;
    for i in 0..list.Size()? {
        let s = list.GetAt(i)?;
        if s.GetPlaybackInfo()?.PlaybackStatus()? == Status::Playing {
            let _ = s.TryPauseAsync()?.join();
        }
    }
    Ok(())
}
