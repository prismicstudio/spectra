//! The app-side Extension seam (ADR 0005): Extensions contribute Tauri commands
//! to the app builder the same way the core's commands are registered.

use std::collections::HashMap;

use tauri::Runtime;
use tauri::ipc::Invoke;

type Handler<R> = Box<dyn Fn(Invoke<R>) -> bool + Send + Sync>;

/// A named set of Tauri commands; build one with [`command_set!`](crate::command_set).
pub struct CommandSet<R: Runtime> {
    names: &'static [&'static str],
    handler: Handler<R>,
}

impl<R: Runtime> CommandSet<R> {
    /// Prefer [`command_set!`](crate::command_set), which keeps `names` and
    /// `handler` in step. `handler` must handle exactly the commands in `names`.
    pub fn new(
        names: &'static [&'static str],
        handler: impl Fn(Invoke<R>) -> bool + Send + Sync + 'static,
    ) -> Self {
        Self {
            names,
            handler: Box::new(handler),
        }
    }
}

/// Builds a [`CommandSet`] from `#[tauri::command]` functions in scope, by
/// name (no paths): `command_set![forecast_dividends, forecast_settings]`.
#[macro_export]
macro_rules! command_set {
    ($($command:ident),* $(,)?) => {
        $crate::CommandSet::new(
            &[$(stringify!($command)),*],
            ::tauri::generate_handler![$($command),*],
        )
    };
}

/// An Extension as the app sees it: its core half (id, migrations) plus the
/// commands it contributes.
pub struct AppExtension<R: Runtime> {
    pub(crate) core: Box<dyn spectra_core::Extension>,
    pub(crate) commands: Option<CommandSet<R>>,
}

impl<R: Runtime> AppExtension<R> {
    pub fn new(core: impl spectra_core::Extension + 'static) -> Self {
        Self {
            core: Box::new(core),
            commands: None,
        }
    }

    /// The Tauri commands this Extension contributes. Their names share one
    /// namespace with the core's, so prefix them with the Extension id.
    pub fn commands(mut self, commands: CommandSet<R>) -> Self {
        self.commands = Some(commands);
        self
    }
}

/// Combines command sets into one invoke handler.
///
/// # Panics
///
/// When two sets register the same command name: the app is composed at
/// compile time, so this is a build mistake, caught on first launch.
pub(crate) fn combine<R: Runtime>(
    sets: Vec<CommandSet<R>>,
) -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    let mut owner = HashMap::new();
    for (index, set) in sets.iter().enumerate() {
        for name in set.names {
            if owner.insert(*name, index).is_some() {
                panic!("the Tauri command \"{name}\" is registered twice");
            }
        }
    }
    let handlers: Vec<Handler<R>> = sets.into_iter().map(|set| set.handler).collect();
    move |invoke| match owner.get(invoke.message.command()) {
        Some(&index) => handlers[index](invoke),
        None => false,
    }
}
