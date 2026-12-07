//! Optional `org.kde.StatusNotifierItem` tray integration over the local session
//! AF_UNIX D-Bus socket (supported natively by XFCE Status Tray, KDE, and GNOME AppIndicator).

use std::sync::mpsc::Sender;
use zbus::{interface, Connection};

#[derive(Debug, Clone, Copy)]
pub enum TrayAction {
    ToggleShow,
    ToggleBangla,
    ShowContextMenu(i32, i32),
}

struct KeyMyStatusNotifier {
    tx: Sender<TrayAction>,
    icon_theme_path: String,
}

#[interface(name = "org.kde.StatusNotifierItem")]
impl KeyMyStatusNotifier {
    #[zbus(property)]
    fn category(&self) -> &'static str {
        "ApplicationStatus"
    }

    #[zbus(property)]
    fn id(&self) -> &'static str {
        "keymy-island"
    }

    #[zbus(property)]
    fn title(&self) -> &'static str {
        "keyAmar (Bangla Vasha)"
    }

    #[zbus(property)]
    fn status(&self) -> &'static str {
        "Active"
    }

    #[zbus(property)]
    fn icon_name(&self) -> &'static str {
        "keymy"
    }

    #[zbus(property)]
    fn icon_theme_path(&self) -> &str {
        &self.icon_theme_path
    }

    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }

    fn activate(&self, _x: i32, _y: i32) {
        let _ = self.tx.send(TrayAction::ToggleShow);
    }

    fn secondary_activate(&self, _x: i32, _y: i32) {
        let _ = self.tx.send(TrayAction::ToggleBangla);
    }

    fn context_menu(&self, x: i32, y: i32) {
        let _ = self.tx.send(TrayAction::ShowContextMenu(x, y));
    }

    fn scroll(&self, _delta: i32, _orientation: &str) {}
}

pub fn spawn_tray_listener(tx: Sender<TrayAction>) {
    std::thread::spawn(move || {
        let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            return;
        };
        rt.block_on(async move {
            let Ok(conn) = Connection::session().await else {
                return;
            };
            let service_name = format!("org.kde.StatusNotifierItem-{}-1", std::process::id());
            if conn.request_name(service_name.as_str()).await.is_err() {
                return;
            }
            let icon_theme_path = std::env::var("HOME")
                .map(|h| format!("{h}/.local/share/icons"))
                .unwrap_or_else(|_| "/usr/share/icons".to_string());

            let item = KeyMyStatusNotifier {
                tx,
                icon_theme_path,
            };
            if conn
                .object_server()
                .at("/StatusNotifierItem", item)
                .await
                .is_err()
            {
                return;
            }

            let _ = conn
                .call_method(
                    Some("org.kde.StatusNotifierWatcher"),
                    "/StatusNotifierWatcher",
                    Some("org.kde.StatusNotifierWatcher"),
                    "RegisterStatusNotifierItem",
                    &(service_name.as_str(),),
                )
                .await;

            std::future::pending::<()>().await;
        });
    });
}
