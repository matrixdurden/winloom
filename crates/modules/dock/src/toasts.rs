//! Windows bildirimleri: bir uygulama bildirim (toast) gönderince dock'taki simgesi zıplasın ve sayacı artsın.
//! Claude gibi uygulamalar pencereyi yanıp söndürmez, yalnızca bildirim gönderir. Windows'un
//! bildirim dinleyicisi (UserNotificationListener) yeni bildirimi olay olarak haber verir;
//! yalnızca gönderen uygulamanın kimliği (AppUserModelID) okunur, bildirimin içeriğine
//! bakılmaz. Olay desteklenmezse (paketsiz uygulama) Windows'un bildirim veritabanı değişince listeye bakılır.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Foundation::TypedEventHandler;
use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
use windows::UI::Notifications::{NotificationKinds, UserNotification, UserNotificationChangedEventArgs, UserNotificationChangedKind};

use crate::shell;

static RUNNING: AtomicBool = AtomicBool::new(false);

fn post(aumid: String) {
    let b = Box::into_raw(Box::new(aumid));
    if !shell::post(shell::TOAST, 0, b as isize) {
        drop(unsafe { Box::from_raw(b) });
    }
}

/// Duran bildirimler. Göndereni sormak pahalı; yalnızca yeni gelen için sorulur.
fn list(l: &UserNotificationListener) -> Option<Vec<(u32, UserNotification)>> {
    let list = l.GetNotificationsAsync(NotificationKinds::Toast).ok()?.join().ok()?;
    Some((0..list.Size().ok()?).filter_map(|i| list.GetAt(i).ok()).filter_map(|n| Some((n.Id().ok()?, n))).collect())
}

fn sender(n: &UserNotification) -> windows::core::Result<String> {
    Ok(n.AppInfo()?.AppUserModelId()?.to_string())
}

/// Bildirim veritabanının dosyalarının boyu ve son değişimi.
fn stamp() -> Vec<Option<(u64, std::time::SystemTime)>> {
    let dir = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join(r"Microsoft\Windows\Notifications");
    ["wpndatabase.db", "wpndatabase.db-wal"].map(|f| std::fs::metadata(dir.join(f)).and_then(|m| Ok((m.len(), m.modified()?))).ok()).into()
}

/// Dinlemeye başlar (kendi iş parçacığında). İzin yoksa sessizce vazgeçer.
pub fn start() {
    if RUNNING.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        winloom_core::win::com();
        let Ok(l) = UserNotificationListener::Current() else {
            RUNNING.store(false, Ordering::Relaxed);
            return;
        };
        let access = l.RequestAccessAsync().ok().and_then(|a| a.join().ok());
        if access != Some(UserNotificationListenerAccessStatus::Allowed) {
            winloom_core::log!("dock: bildirimlere erişim yok ({access:?})");
            RUNNING.store(false, Ordering::Relaxed);
            return;
        }
        let handler = TypedEventHandler::<UserNotificationListener, UserNotificationChangedEventArgs>::new(move |from, args| {
            if let (Some(l), Some(a)) = (from.as_ref(), args.as_ref())
                && a.ChangeKind()? == UserNotificationChangedKind::Added
                && let Ok(n) = l.GetNotification(a.UserNotificationId()?)
            {
                post(sender(&n)?);
            }
            Ok(())
        });
        match l.NotificationChanged(&handler) {
            Ok(token) => {
                // Olay iş parçacığı havuzundan gelir; bu iş parçacığı yalnızca kaydı tutar.
                while RUNNING.load(Ordering::Relaxed) {
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
                let _ = l.RemoveNotificationChanged(token);
            }
            Err(e) => {
                // Paketli olmayan uygulamaya olay verilmeyebilir: yeni bildirim var mı diye bakılır.
                winloom_core::log!("dock: bildirim olayı yok ({e}), aralıklı bakılacak");
                let mut seen: HashSet<u32> = list(&l).unwrap_or_default().into_iter().map(|(id, _)| id).collect();
                let mut last = stamp();
                while RUNNING.load(Ordering::Relaxed) {
                    std::thread::sleep(std::time::Duration::from_secs(1));
                    // Listeyi istemek pahalı: önce Windows'un bildirim veritabanı değişti mi diye bakılır.
                    let now = stamp();
                    if now == last {
                        continue;
                    }
                    last = now;
                    let Some(now) = list(&l) else { continue };
                    for (_, n) in now.iter().filter(|(id, _)| !seen.contains(id)) {
                        if let Ok(id) = sender(n) {
                            post(id);
                        }
                    }
                    seen = now.into_iter().map(|(id, _)| id).collect();
                }
            }
        }
    });
}

pub fn stop() {
    RUNNING.store(false, Ordering::Relaxed);
}
