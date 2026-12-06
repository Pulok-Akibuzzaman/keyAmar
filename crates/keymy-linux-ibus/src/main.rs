//! Pure-Rust IBus component process (`keymy-ibus --ibus`).
//! Connects strictly over the local IBus Unix domain socket. Zero networking.

mod bus;
mod config;
mod engine;
mod factory;
mod ibus_types;

use bus::discover_ibus_address;
use config::{config_file_path, load_settings, selections_file_path};
use factory::KeyMyFactory;
use keymy_core::PrivacyGuard;
use zbus::connection::Builder;

const IBUS_BUS_NAME: &str = "org.freedesktop.IBus.KeyMy";
const IBUS_FACTORY_PATH: &str = "/org/freedesktop/IBus/Factory";

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _token = PrivacyGuard::OFFLINE_TOKEN;

    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") {
        println!("keymy-ibus {} (offline-only)", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "keymy-ibus {} — 100% offline pure-Rust Bangla IBus engine\n\n\
             Usage:\n  \
               keymy-ibus --ibus          Run as IBus component daemon\n  \
               keymy-ibus --print-config  Show local XDG paths and active settings\n  \
               keymy-ibus --version       Print version\n",
            env!("CARGO_PKG_VERSION")
        );
        return Ok(());
    }
    if args.iter().any(|a| a == "--print-config") {
        let settings = load_settings();
        println!("config_path: {:?}", config_file_path());
        println!("selections_path: {:?}", selections_file_path());
        println!("{}", toml::to_string_pretty(&settings)?);
        return Ok(());
    }

    let address = discover_ibus_address()?;
    let connection = Builder::address(address.as_str())
        .name(IBUS_BUS_NAME)
        .build()
        .await?;

    let factory = KeyMyFactory::new(connection.clone());
    connection
        .object_server()
        .at(IBUS_FACTORY_PATH, factory)
        .await?;

    // Wait indefinitely for IBus D-Bus events on the local socket.
    std::future::pending::<()>().await;
    Ok(())
}
