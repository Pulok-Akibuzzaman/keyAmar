//! Pure-Rust IBus component process (`keymy-ibus --ibus`).
//! Connects strictly over the local IBus Unix domain socket. Zero networking.

mod bus;
mod config;
mod engine;
mod factory;
mod ibus_types;

use bus::discover_ibus_address;
use config::{config_file_path, load_settings, save_settings, selections_file_path, IBusSettings};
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
               keymy-ibus --ibus             Run as IBus component daemon\n  \
               keymy-ibus --island           Run the floating Dynamic Island toolbar\n  \
               keymy-ibus --setup            Interactive terminal settings editor\n  \
               keymy-ibus --check            Check local IBus socket & Bengali Unicode fonts\n  \
               keymy-ibus --print-config     Show local XDG paths and active settings\n  \
               keymy-ibus --set KEY=VALUE    Update a setting in ibus.toml\n  \
               keymy-ibus --reset-config     Restore default settings in ibus.toml\n  \
               keymy-ibus --version          Print version\n",
            env!("CARGO_PKG_VERSION")
        );
        return Ok(());
    }
    if args.iter().any(|a| a == "--island") {
        keymy_linux_island::run_dynamic_island()?;
        return Ok(());
    }
    if args.iter().any(|a| a == "--check") {
        run_environment_check();
        return Ok(());
    }
    if args.iter().any(|a| a == "--setup") {
        run_interactive_setup();
        return Ok(());
    }
    if args.iter().any(|a| a == "--reset-config") {
        let defaults = IBusSettings::default();
        save_settings(&defaults);
        println!("Reset configuration at {:?}", config_file_path());
        println!("{}", toml::to_string_pretty(&defaults)?);
        return Ok(());
    }
    if let Some(idx) = args.iter().position(|a| a == "--set") {
        let pair = args
            .get(idx + 1)
            .ok_or("missing KEY=VALUE argument after --set")?;
        let (key, val) = pair
            .split_once('=')
            .ok_or("expected KEY=VALUE format after --set")?;
        let mut settings = load_settings();
        settings.set_field(key, val)?;
        save_settings(&settings);
        println!("{}", toml::to_string_pretty(&settings)?);
        return Ok(());
    }
    if args.iter().any(|a| a == "--print-config") {
        let settings = load_settings();
        println!("config_path: {:?}", config_file_path());
        println!("selections_path: {:?}", selections_file_path());
        println!("bangla_unicode_fonts: {}", detect_bangla_fonts().join(", "));
        println!("{}", toml::to_string_pretty(&settings)?);
        return Ok(());
    }

    // Auto-launch the Linux Dynamic Island overlay when running under an X11 session.
    let settings = load_settings();
    if settings.show_island
        && std::env::var_os("DISPLAY").is_some()
        && !keymy_linux_island::send_ipc_command("PING")
    {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe)
                .arg("--island")
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn();
        }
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

fn run_interactive_setup() {
    use std::io::{self, BufRead, Write};

    let mut settings = load_settings();
    let stdin = io::stdin();
    let mut stdout = io::stdout();

    loop {
        println!("\n=== keyAmar IBus Settings (100% Offline) ===");
        if let Some(path) = config_file_path() {
            println!("Config file: {}", path.display());
        }
        println!("1. Preview Window:               {}", settings.preview_enabled);
        println!("2. Dictionary Suggestions:       {}", settings.suggestions_enabled);
        println!("3. Autocorrect & Emoticons:      {}", settings.autocorrect_enabled);
        println!("4. Suffix Inflection:            {}", settings.suffix_enabled);
        println!("5. ASCII Digits (0-9):           {}", settings.ascii_digits);
        println!(
            "6. Enter Commits Without Newline: {}",
            settings.enter_commits_without_newline
        );
        println!(
            "7. Candidate Orientation:        {}",
            if settings.lookup_orientation == 1 {
                "vertical"
            } else {
                "horizontal"
            }
        );
        println!("8. Candidate Page Size (1-15):   {}", settings.lookup_page_size);
        println!("9. Show Candidate Labels:        {}", settings.show_candidate_labels);
        println!("r. Reset to defaults");
        println!("q. Save and quit");
        print!("\nSelect option: ");
        let _ = stdout.flush();

        let mut line = String::new();
        if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        match line.trim() {
            "1" => {
                let next = (!settings.preview_enabled).to_string();
                let _ = settings.set_field("preview_enabled", &next);
            }
            "2" => {
                let next = (!settings.suggestions_enabled).to_string();
                let _ = settings.set_field("suggestions_enabled", &next);
            }
            "3" => {
                let next = (!settings.autocorrect_enabled).to_string();
                let _ = settings.set_field("autocorrect_enabled", &next);
            }
            "4" => {
                let next = (!settings.suffix_enabled).to_string();
                let _ = settings.set_field("suffix_enabled", &next);
            }
            "5" => {
                let next = (!settings.ascii_digits).to_string();
                let _ = settings.set_field("ascii_digits", &next);
            }
            "6" => {
                let next = (!settings.enter_commits_without_newline).to_string();
                let _ = settings.set_field("enter_commits_without_newline", &next);
            }
            "7" => {
                let next = if settings.lookup_orientation == 1 {
                    "horizontal"
                } else {
                    "vertical"
                };
                let _ = settings.set_field("lookup_orientation", next);
            }
            "8" => {
                print!("Enter page size (1-15): ");
                let _ = stdout.flush();
                let mut size_line = String::new();
                if stdin.lock().read_line(&mut size_line).unwrap_or(0) > 0 {
                    if let Err(err) = settings.set_field("lookup_page_size", &size_line) {
                        println!("{err}");
                    }
                }
            }
            "9" => {
                let next = (!settings.show_candidate_labels).to_string();
                let _ = settings.set_field("show_candidate_labels", &next);
            }
            "r" | "R" => settings = IBusSettings::default(),
            "q" | "Q" => break,
            _ => println!("Unknown option."),
        }
        save_settings(&settings);
    }

    save_settings(&settings);
    println!("Settings saved. Restart IBus (`ibus restart`) if needed.");
}

fn detect_bangla_fonts() -> Vec<String> {
    let Ok(output) = std::process::Command::new("fc-list")
        .args([":lang=bn", "family"])
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let mut families: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .flat_map(|line| line.split(','))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .collect();
    families.sort();
    families.dedup();
    families
}

fn run_environment_check() {
    println!("keymy-ibus {} environment check", env!("CARGO_PKG_VERSION"));
    println!("Bangla output mode: UTF-8 Unicode (U+0980..U+09FF)");

    let fonts = detect_bangla_fonts();
    if fonts.is_empty() {
        println!("Bengali Unicode fonts: NONE DETECTED (you may see boxes [] instead of Bangla!)");
        println!("Install a Bengali Unicode font for your distro:");
        println!("  Arch / Manjaro:        sudo pacman -S noto-fonts");
        println!("  Debian / Ubuntu / Mint: sudo apt install fonts-beng");
        println!("  Fedora / RHEL:         sudo dnf install google-noto-sans-bengali-fonts");
        println!("  openSUSE:              sudo zypper install noto-sans-bengali-fonts");
    } else {
        println!("Bengali Unicode fonts: {}", fonts.join(", "));
    }

    match discover_ibus_address() {
        Ok(addr) => println!("IBus AF_UNIX socket: {addr}"),
        Err(err) => println!("IBus AF_UNIX socket: not detected ({err})"),
    }
}
