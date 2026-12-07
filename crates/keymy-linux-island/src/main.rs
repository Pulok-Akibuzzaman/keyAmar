//! Standalone `keymy-island` binary for the Linux X11 Dynamic Island toolbar.

use keymy_core::PrivacyGuard;
use keymy_linux_island::{run_dynamic_island, send_ipc_command};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _token = PrivacyGuard::OFFLINE_TOKEN;

    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version") {
        println!("keymy-island {} (offline-only)", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "keymy-island {} — Pure-Rust Linux Dynamic Island floating toolbar for keyAmar\n\n\
             Usage:\n  \
               keymy-island              Launch Dynamic Island (or show if already running)\n  \
               keymy-island --show       Show Dynamic Island on an active instance\n  \
               keymy-island --hide       Hide Dynamic Island to tray\n  \
               keymy-island --toggle     Toggle Dynamic Island visibility\n  \
               keymy-island --quit       Stop running Dynamic Island instance\n  \
               keymy-island --version    Print version\n",
            env!("CARGO_PKG_VERSION")
        );
        return Ok(());
    }
    if args.iter().any(|a| a == "--show") && send_ipc_command("SHOW") {
        return Ok(());
    }
    if args.iter().any(|a| a == "--hide") {
        let _ = send_ipc_command("HIDE");
        return Ok(());
    }
    if args.iter().any(|a| a == "--toggle") && send_ipc_command("TOGGLE") {
        return Ok(());
    }
    if args.iter().any(|a| a == "--quit") {
        let _ = send_ipc_command("QUIT");
        return Ok(());
    }

    run_dynamic_island()
}
