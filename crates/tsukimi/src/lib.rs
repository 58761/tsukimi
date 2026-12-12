use std::{
    env,
    sync::LazyLock,
};

mod app;
mod arg;
mod config;
mod gstl;
mod macros;

mod mpris_common;
mod ui;
mod utils;

pub mod client;

pub use arg::Args;
use clap::Parser;
pub use config::*;
use gettextrs::*;
use gtk::prelude::*;

pub use ui::Window;

pub use app::TsukimiApplication as Application;

use crate::client::runtime::runtime;

pub static USER_AGENT: LazyLock<String> =
    LazyLock::new(|| format!("{}/{} - {}", CLIENT_ID, version(), env::consts::OS));

pub const APP_ID: &str = "moe.tsuna.tsukimi";
pub const CLIENT_ID: &str = "Tsukimi";
const APP_RESOURCE_PATH: &str = "/moe/tsuna/tsukimi";
const GRESOURCE_FILE: &str = "tsukimi.gresource";

pub fn run() -> gtk::glib::ExitCode {
    Args::parse().init();

    apply_saved_language();

    // Initialize gettext
    unsafe { setlocale(LocaleCategory::LcAll, String::new()) };
    bind_textdomain_codeset(GETTEXT_PACKAGE, "UTF-8").expect("Failed to set textdomain codeset");
    bindtextdomain(GETTEXT_PACKAGE, LOCALEDIR).expect("Invalid argument passed to bindtextdomain");

    textdomain(GETTEXT_PACKAGE).expect("Invalid string passed to textdomain");

    adw::init().expect("Failed to initialize Adwaita");
    mutsumi::init();

    register_gio_resources();

    ui::init();

    gtk::glib::set_application_name(CLIENT_ID);

    let _tokio_guard = runtime().enter();
    Application::new().run_with_args::<&str>(&[])
}

fn apply_saved_language() {
    let settings = gtk::gio::Settings::new(APP_ID);
    let lang = settings.string("app-language");
    let (language_env, preferred_locale) = match lang.as_str() {
        "zh_CN" => (Some("zh_CN:zh"), Some("zh_CN.UTF-8")),
        "zh_Hant" => (Some("zh_Hant:zh_TW:zh"), Some("zh_TW.UTF-8")),
        "en" => (Some("C"), None),
        "ja" => (Some("ja_JP:ja"), Some("ja_JP.UTF-8")),
        _ => (None, None),
    };

    if let Some(value) = language_env {
        // SAFETY: Called on the main thread during startup before any worker threads are spawned.
        unsafe {
            env::set_var("LANGUAGE", value);
            if preferred_locale.is_some() {
                // GNU gettext ignores LANGUAGE when LC_ALL/LANG is C or POSIX.
                let is_c_locale = |v: &str| {
                    v.is_empty() || v == "C" || v == "POSIX" || v.starts_with("C.")
                };
                if env::var("LC_ALL").is_ok_and(|v| is_c_locale(&v)) {
                    env::remove_var("LC_ALL");
                }
                if env::var("LANG").map(|v| is_c_locale(&v)).unwrap_or(true) {
                    env::set_var("LANG", "en_US.UTF-8");
                }
            }
        }
    }
}

fn register_gio_resources() {
    let path = std::path::Path::new(PKGDATADIR).join(GRESOURCE_FILE);
    let resources = gtk::gio::Resource::load(path).expect("Failed to load resources.");
    gtk::gio::resources_register(&resources);
}
