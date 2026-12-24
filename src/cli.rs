use std::ffi::OsString;
use std::path::PathBuf;

use anyhow::Result;
use clap::{Args, Parser, Subcommand};

use crate::shell::{Shell, ShellOptions};
use crate::store::{Store, home, host};

#[derive(Parser)]
#[command(version, about = "Install and select Scoop toolchains and targets")]
pub struct Cli {
    #[arg(long, env = "SCOOP_HOME", global = true)]
    home: Option<PathBuf>,
    #[arg(long, env = "SCOOP_INSTALL_HOST", global = true)]
    host: Option<String>,
    #[arg(
        long,
        env = "SCOOP_DIST_SERVER",
        default_value = "https://release.scoop-lang.org",
        global = true
    )]
    dist_server: String,
    #[command(subcommand)]
    command: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Print completion registrations for scoopup.
    Completion {
        shell: Shell,
    },
    #[command(subcommand)]
    Toolchain(Toolchain),
    #[command(subcommand)]
    Target(Target),
    /// List or change components offered by a toolchain release.
    #[command(subcommand)]
    Component(Component),
    Default {
        version: String,
    },
    Run {
        version: String,
        command: String,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<OsString>,
    },
    Show,
    Update {
        #[arg(default_value = "latest")]
        version: String,
        #[arg(long)]
        manifest: Option<String>,
        #[arg(long)]
        skip_docs: bool,
        /// Update the toolchain without checking for a new installer.
        #[arg(long)]
        no_self_update: bool,
        #[command(flatten)]
        shell: ShellOptions,
    },
    Docs {
        #[command(flatten)]
        selection: ToolchainOption,
        #[arg(long, value_delimiter = ',')]
        target: Vec<String>,
    },
}

#[derive(Subcommand)]
enum Toolchain {
    Install {
        #[arg(default_value = "latest")]
        version: String,
        #[arg(long)]
        manifest: Option<String>,
        #[arg(long, value_delimiter = ',')]
        target: Vec<String>,
        #[arg(long, value_delimiter = ',')]
        /// Optional components from this release (comma-separated).
        component: Vec<String>,
        #[arg(long)]
        skip_docs: bool,
        #[command(flatten)]
        shell: ShellOptions,
    },
    List,
    Remove {
        version: String,
    },
}

#[derive(Args)]
struct ToolchainOption {
    #[arg(long)]
    toolchain: Option<String>,
}

#[derive(Args)]
struct TargetChange {
    #[arg(required = true)]
    targets: Vec<String>,
    #[command(flatten)]
    selection: ToolchainOption,
    #[arg(long)]
    skip_docs: bool,
}

#[derive(Subcommand)]
enum Target {
    Add(TargetChange),
    Remove(TargetChange),
    List {
        #[command(flatten)]
        selection: ToolchainOption,
        #[arg(long)]
        installed: bool,
    },
}

#[derive(Args)]
struct ComponentChange {
    name: String,
    #[arg(long)]
    target: Option<String>,
    #[command(flatten)]
    selection: ToolchainOption,
    #[arg(long)]
    skip_docs: bool,
}

#[derive(Subcommand)]
enum Component {
    Add(ComponentChange),
    Remove(ComponentChange),
    List {
        #[command(flatten)]
        selection: ToolchainOption,
        #[arg(long)]
        installed: bool,
    },
}

impl ToolchainOption {
    fn version(&self, store: &Store) -> Result<String> {
        Ok(store
            .select(self.toolchain.as_deref(), &std::env::current_dir()?)?
            .version)
    }
}

impl Cli {
    pub fn execute(self) -> Result<i32> {
        if let Action::Completion { shell } = self.command {
            use std::io::Write;
            std::io::stdout()
                .lock()
                .write_all(shell.script().as_bytes())?;
            return Ok(0);
        }
        let store = Store::new(
            self.home.map(Ok).unwrap_or_else(home)?,
            self.host.map(Ok).unwrap_or_else(host)?,
            self.dist_server,
        )?;
        match self.command {
            Action::Completion { .. } => unreachable!("handled before opening the store"),
            Action::Toolchain(Toolchain::Install {
                version,
                manifest,
                target,
                component,
                skip_docs,
                shell,
            }) => {
                let state = store.install(
                    &version,
                    manifest.as_deref(),
                    &target,
                    &component,
                    skip_docs,
                )?;
                shell.configure(&store, Some(&state.manifest.version));
            }
            Action::Toolchain(Toolchain::List) => {
                let default = store.settings()?.default;
                for state in store.list()? {
                    println!(
                        "{} {}{}",
                        state.manifest.version,
                        state.host,
                        if default.as_ref() == Some(&state.manifest.version) {
                            " (default)"
                        } else {
                            ""
                        }
                    );
                }
            }
            Action::Toolchain(Toolchain::Remove { version }) => store.remove(&version)?,
            Action::Default { version } => {
                let _guard = store.toolchain_lock(&version)?;
                store.set_default(&version, false)?;
            }
            Action::Run {
                version,
                command,
                args,
            } => return store.run(&version, &command, &args),
            Action::Show => {
                let selected = store.select(None, &std::env::current_dir()?)?;
                let state = store.state(&selected.version)?;
                println!(
                    "Toolchain: {}\nHost: {}\nSelected by: {}\nRoot: {}\nTargets: {}\nComponents: {}",
                    selected.version,
                    store.host,
                    selected.reason,
                    store.root(&selected.version)?.display(),
                    state.targets().join(", "),
                    state
                        .components
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ")
                );
            }
            Action::Target(Target::Add(args)) => store.targets_change(
                &args.selection.version(&store)?,
                &args.targets,
                true,
                args.skip_docs,
            )?,
            Action::Target(Target::Remove(args)) => store.targets_change(
                &args.selection.version(&store)?,
                &args.targets,
                false,
                args.skip_docs,
            )?,
            Action::Target(Target::List {
                selection,
                installed,
            }) => {
                let state = store.state(&selection.version(&store)?)?;
                for target in &state.manifest.host(&store.host)?.targets {
                    let present = state
                        .components
                        .contains(&state.manifest.targets[target].base);
                    if !installed || present {
                        println!("{target}{}", if present { " (installed)" } else { "" });
                    }
                }
            }
            Action::Component(Component::Add(args)) => store.component_change(
                &args.selection.version(&store)?,
                &args.name,
                args.target.as_deref(),
                true,
                args.skip_docs,
            )?,
            Action::Component(Component::Remove(args)) => store.component_change(
                &args.selection.version(&store)?,
                &args.name,
                args.target.as_deref(),
                false,
                args.skip_docs,
            )?,
            Action::Component(Component::List {
                selection,
                installed,
            }) => {
                let state = store.state(&selection.version(&store)?)?;
                for item in component_list(&state)? {
                    if !installed || item.installed {
                        let target = item
                            .target
                            .map(|t| format!(" --target {t}"))
                            .unwrap_or_default();
                        let marker = if item.installed { " (installed)" } else { "" };
                        println!("{}{target}{marker}", item.name);
                    }
                }
            }
            Action::Update {
                version,
                manifest,
                skip_docs,
                no_self_update,
                shell,
            } => {
                if !store.resume_self_update()?
                    && !no_self_update
                    && let Some(code) = store.self_update()?
                {
                    return Ok(code);
                }
                store.update(&version, manifest.as_deref(), skip_docs)?;
                shell.configure(&store, None);
            }
            Action::Docs { selection, target } => {
                let version = selection.version(&store)?;
                let _guard = store.toolchain_lock(&version)?;
                store.docs(&store.state(&version)?, &target)?;
            }
        }
        Ok(0)
    }
}

pub(crate) struct ComponentEntry<'a> {
    pub name: &'a str,
    pub target: Option<&'a str>,
    pub installed: bool,
}

pub(crate) fn component_list(state: &crate::model::State) -> Result<Vec<ComponentEntry<'_>>> {
    let selection = &state.selection;
    let host = state.manifest.host(&state.host)?;
    let mut names = Vec::new();
    let mut add = |name, target, installed| {
        names.push(ComponentEntry {
            name,
            target,
            installed,
        })
    };
    if state.manifest.schema == 3 {
        for name in state.manifest.optional_components().keys() {
            add(name, None, selection.extra.contains(*name));
        }
    } else {
        for name in ["tools", "sources"] {
            if state.manifest.shared.contains_key(name) {
                add(name, None, true);
            }
        }
        if state.manifest.has_vendor(host) {
            add("vendor", None, selection.vendor);
        }
    }
    if host.ios.is_some() {
        add("ios", None, selection.ios);
    }
    for name in &host.targets {
        let target = &state.manifest.targets[name];
        let gui = target
            .gui
            .as_ref()
            .is_some_and(|id| state.components.contains(id));
        if target.gui.is_some() {
            add("gui", Some(name), gui);
        }
        if !target.vendor_base.is_empty() {
            add(
                "vendor-base",
                Some(name),
                selection.vendor_base.contains(name)
                    || selection.vendor && state.components.contains(&target.base),
            );
        }
        if !target.vendor_gui.is_empty() {
            add(
                "vendor-gui",
                Some(name),
                selection.vendor_gui.contains(name) || selection.vendor && gui,
            );
        }
    }
    Ok(names)
}
