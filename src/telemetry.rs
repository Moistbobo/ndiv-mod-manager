//! Crash reports and usage statistics, sent to Sentry only after the player says yes. This is the
//! only file that sends anything, and the README lists what it sends.
//!
//! Names, paths and typed text never go in. Counters take `&'static str`, and a panic's message is
//! sent only when it is a fixed string, as any other may quote a file.

use std::net::Ipv4Addr;
use std::panic::PanicHookInfo;
#[cfg(test)]
use std::sync::Arc;

use ndiv_mod_manager::config::Sharing;
use ndiv_mod_manager::guarded::is_guarded;
use sentry::integrations::backtrace::ProcessStacktraceIntegration;
use sentry::integrations::contexts::ContextIntegration;
use sentry::integrations::debug_images::DebugImagesIntegration;
use sentry::integrations::panic::PanicIntegration;
use sentry::protocol::{DebugImage, Event, IpAddress, User};
use sentry::types::Dsn;
use sentry::{ClientInitGuard, ClientOptions, metrics};

use crate::ui::Action;
use crate::{FolderDialog, FolderKind, ProfileDialog, Tab};

/// What there is to say about an install once per start.
pub struct Setup<'a> {
    pub game_version: Option<&'a str>,
    pub language: &'static str,
    pub mod_editor: bool,
    pub mods: usize,
    pub pilots: usize,
    pub user_files: usize,
}

struct Running {
    id: String,
    /// Dropping it sends what is left and closes the connection.
    _client: ClientInitGuard,
}

#[derive(Default)]
pub struct Telemetry {
    /// Only a release build has one. Without it nothing is asked and nothing is sent.
    dsn: Option<Dsn>,
    running: Option<Running>,
    setup_sent: bool,
    #[cfg(test)]
    transport: Option<Arc<sentry::test::TestTransport>>,
}

impl Telemetry {
    /// For the address this build was given. Tests are given none.
    pub fn of_build() -> Self {
        let dsn = option_env!("SENTRY_DSN").filter(|_| !cfg!(test));
        Self {
            dsn: dsn.and_then(|dsn| dsn.parse().ok()),
            ..Self::default()
        }
    }

    /// Hands to `transport` what would be sent.
    #[cfg(test)]
    pub fn captured(transport: Arc<sentry::test::TestTransport>) -> Self {
        Self {
            dsn: "https://public@sentry.invalid/1".parse().ok(),
            transport: Some(transport),
            ..Self::default()
        }
    }

    /// Whether this build can send anything, so that there is something to ask.
    pub fn available(&self) -> bool {
        self.dsn.is_some()
    }

    /// Starts or stops, to match the player's answer.
    pub fn apply(&mut self, answer: Option<&Sharing>) {
        let Some(Sharing::On { id }) = answer else {
            return self.stop();
        };
        if self.running.as_ref().is_some_and(|r| r.id == *id) {
            return;
        }
        self.stop();
        let Some(dsn) = self.dsn.clone() else { return };
        #[cfg_attr(not(test), expect(unused_mut))]
        let mut options = options(dsn);
        #[cfg(test)]
        if let Some(transport) = &self.transport {
            options = options.transport(transport.clone());
        }
        let client = sentry::init(options);
        // Before the session, which takes the id when it starts.
        sentry::configure_scope(|scope| {
            scope.set_user(Some(User {
                id: Some(id.clone()),
                // Else Sentry works out the city from the address the report came from.
                ip_address: Some(IpAddress::Exact(Ipv4Addr::UNSPECIFIED.into())),
                ..Default::default()
            }));
        });
        sentry::start_session();
        self.running = Some(Running {
            id: id.clone(),
            _client: client,
        });
    }

    pub fn stop(&mut self) {
        if self.running.take().is_some() {
            sentry::configure_scope(|scope| scope.set_user(None));
        }
        self.setup_sent = false;
    }

    /// Counts one use of a feature.
    pub fn used(&self, feature: &'static str) {
        if let Some(running) = &self.running {
            metrics::counter("feature.used", 1)
                .attribute("feature", feature)
                .attribute("user.id", running.id.clone())
                .capture();
        }
    }

    /// Counts what `action` uses, if it is one of the features counted.
    pub fn count(&self, action: &Action) {
        if let Some(feature) = feature(action) {
            self.used(feature);
        }
    }

    /// Describes the install, once per start.
    pub fn setup(&mut self, setup: &Setup) {
        let Some(running) = &self.running else { return };
        if std::mem::replace(&mut self.setup_sent, true) {
            return;
        }
        metrics::counter("app.setup", 1)
            .attribute("user.id", running.id.clone())
            .attribute(
                "game_version",
                setup.game_version.unwrap_or("unknown").to_owned(),
            )
            .attribute("language", setup.language)
            .attribute("mod_editor", setup.mod_editor)
            .capture();
        for (name, count) in [
            ("library.mods", setup.mods),
            ("library.pilots", setup.pilots),
            ("library.user_files", setup.user_files),
        ] {
            metrics::distribution(name, count as f64)
                .attribute("user.id", running.id.clone())
                .capture();
        }
    }
}

fn options(dsn: Dsn) -> ClientOptions {
    ClientOptions::new()
        .dsn(&dsn.to_string())
        .release(concat!("ndiv_mod_manager@", env!("CARGO_PKG_VERSION")))
        // Else it is the name of the PC, on every event and metric.
        .server_name("player")
        .auto_session_tracking(false)
        .max_breadcrumbs(0)
        // Named one by one, as the default panic integration would send every panic's message.
        .default_integrations(false)
        .add_integration(DebugImagesIntegration::default())
        .add_integration(ContextIntegration::default())
        .add_integration(PanicIntegration::default().add_extractor(panic_event))
        .add_integration(ProcessStacktraceIntegration)
        .before_send(|event| (!is_guarded()).then(|| without_folders(event)))
}

/// A panic without its message, unless that is a fixed string.
fn panic_event(info: &PanicHookInfo<'_>) -> Option<Event<'static>> {
    if is_guarded() {
        // `before_send` drops it. It has no exception, so the session does not count as crashed.
        return Some(Event::default());
    }
    let mut event = PanicIntegration::default().event_from_panic_info(info);
    if info.payload().downcast_ref::<&'static str>().is_none() {
        let place = info.location().map_or_else(String::new, |at| {
            format!(" at {}:{}", short_name(at.file()), at.line())
        });
        for exception in &mut event.exception.values {
            exception.value = Some(format!("panic{place}"));
        }
    }
    Some(event)
}

/// Cuts the program's and libraries' paths to the file name: the folder often names the player.
fn without_folders(mut event: Event<'static>) -> Event<'static> {
    for image in &mut event.debug_meta.to_mut().images {
        if let DebugImage::Symbolic(image) = image {
            image.name = short_name(&image.name).to_owned();
            if let Some(file) = &mut image.debug_file {
                *file = short_name(file).to_owned();
            }
        }
    }
    event
}

fn short_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// The features that are counted. Opening a dialog and answering it is one use.
fn feature(action: &Action) -> Option<&'static str> {
    Some(match action {
        Action::ShowTab(tab) => match tab {
            Tab::Mods => "tab_mods",
            Tab::Pilots => "tab_pilots",
            Tab::Editor => "tab_editor",
            Tab::UserFiles => "tab_user_files",
            Tab::Multiplayer => "tab_multiplayer",
        },
        Action::Launch => "launch",
        Action::SetMods(..) | Action::SetSelected(..) => "switch_mods",
        Action::SetPilots(..) => "switch_pilots",
        Action::SetFiles(..) => "switch_user_files",
        Action::ToggleCodeMod(..) => "switch_code_mod",
        Action::ConfirmCodeAdd { .. } => "add_code_mod",
        Action::UseVersion(..) | Action::UseCodeVersion(..) => "use_version",
        Action::SelectProfile(..) => "select_profile",
        Action::AskProfile(ProfileDialog::New(..)) => "new_profile",
        Action::AskFolder(_, FolderDialog::New { .. }) => "new_folder",
        Action::AskSort => "auto_categorize",
        Action::MoveToFolder(FolderKind::Mods, ..) => "file_mods",
        Action::MoveToFolder(FolderKind::Pilots, ..) => "file_pilots",
        Action::SavePilot => "save_pilot",
        Action::SaveItem => "editor_save",
        Action::ConfirmNewMod => "editor_new_mod",
        Action::AddPatch(..) => "editor_patch",
        Action::AddResearch(..) => "editor_research",
        Action::PickReplacement => "editor_replace",
        Action::ShowModel(true) => "model_preview",
        Action::ContactSheet(..) | Action::ItemContactSheet(..) => "contact_sheet",
        Action::CopyText(..) => "multiplayer_copy",
        Action::OpenConflicts => "conflicts",
        Action::AskExport => "export",
        Action::StartImport => "import",
        _ => return None,
    })
}
