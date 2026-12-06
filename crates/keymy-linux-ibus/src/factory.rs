//! `org.freedesktop.IBus.Factory` implementation creating per-context engine objects.

use crate::engine::KeyMyIBusEngine;
use std::sync::atomic::{AtomicU64, Ordering};
use zbus::{fdo, interface, zvariant::OwnedObjectPath, Connection};

pub struct KeyMyFactory {
    conn: Connection,
    counter: AtomicU64,
}

impl KeyMyFactory {
    pub fn new(conn: Connection) -> Self {
        Self {
            conn,
            counter: AtomicU64::new(1),
        }
    }
}

#[interface(name = "org.freedesktop.IBus.Factory")]
impl KeyMyFactory {
    async fn create_engine(&self, engine_name: String) -> fdo::Result<OwnedObjectPath> {
        let id = self.counter.fetch_add(1, Ordering::Relaxed);
        let path_str = format!("/org/freedesktop/IBus/Engine/KeyMy/{id}");
        let path = OwnedObjectPath::try_from(path_str.as_str())
            .map_err(|err| fdo::Error::Failed(format!("invalid object path: {err}")))?;

        let engine = KeyMyIBusEngine::new(&engine_name);
        self.conn
            .object_server()
            .at(path.clone(), engine)
            .await
            .map_err(|err| fdo::Error::Failed(format!("failed to export engine: {err}")))?;

        Ok(path)
    }
}
