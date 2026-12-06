//! Pure-Rust IBus component process (`banglakey-ibus --ibus`).
//! Connects strictly over the local IBus Unix domain socket. Zero networking.

mod bus;
mod engine;
mod factory;
mod ibus_types;

use banglakey_core::PrivacyGuard;
use bus::discover_ibus_address;
use factory::BanglaKeyFactory;
use zbus::connection::Builder;

const IBUS_BUS_NAME: &str = "org.freedesktop.IBus.BanglaKey";
const IBUS_FACTORY_PATH: &str = "/org/freedesktop/IBus/Factory";

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _token = PrivacyGuard::OFFLINE_TOKEN;

    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") {
        println!("banglakey-ibus {} (offline-only)", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    let address = discover_ibus_address()?;
    let connection = Builder::address(address.as_str())?
        .name(IBUS_BUS_NAME)?
        .build()
        .await?;

    let factory = BanglaKeyFactory::new(connection.clone());
    connection
        .object_server()
        .at(IBUS_FACTORY_PATH, factory)
        .await?;

    // Wait indefinitely for IBus D-Bus events on the local socket.
    std::future::pending::<()>().await;
    Ok(())
}
