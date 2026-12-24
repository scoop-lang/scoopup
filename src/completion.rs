//! The same word-based v1 query used by the Scoop command proxies.
use std::collections::HashSet;
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use clap::{ArgMatches, Command, CommandFactory, ValueHint, parser::ValueSource};
use clap_complete::engine::{self, ArgValueCandidates, CompletionCandidate};

use crate::cli::{Cli, component_list};
use crate::model::State;
use crate::selection::is_proxy;
use crate::store::{Store, home, host};

struct Request {
    prefix: String,
    suffix: String,
    words: Vec<String>,
}

impl Request {
    fn parse(mut args: impl Iterator<Item = OsString>) -> Option<Self> {
        if args.next()? != "v1" {
            return None;
        }
        let field = |arg: OsString, tag| Some(arg.to_str()?.strip_prefix(tag)?.to_owned());
        Some(Self {
            prefix: field(args.next()?, 'p')?,
            suffix: field(args.next()?, 's')?,
            words: args.map(|arg| field(arg, 'w')).collect::<Option<_>>()?,
        })
    }

    fn complete(&self) -> Vec<CompletionCandidate> {
        if self.words.iter().any(|w| w == "--") {
            return Vec::new();
        }
        let mut words = vec![OsString::from("scoopup")];
        words.extend(self.words.iter().map(OsString::from));
        let mut cmd = Cli::command();
        let Ok(matches) = cmd.clone().ignore_errors(true).try_get_matches_from(&words) else {
            return Vec::new();
        };
        if let Some(("run", args)) = matches.subcommand()
            && args.contains_id("command")
        {
            // Arguments after the executable belong to the selected tool.
            return Vec::new();
        }
        let context = Context::new(&matches);
        cmd = with_hints(cmd, &matches, &Arc::new(context));
        let cursor = words.len();
        words.push(self.prefix.clone().into());
        engine::complete(
            &mut cmd,
            words,
            cursor,
            std::env::current_dir().ok().as_deref(),
        )
        .unwrap_or_default()
    }

    fn write(&self, items: impl IntoIterator<Item = CompletionCandidate>) -> io::Result<()> {
        let mut out = io::stdout().lock();
        writeln!(out, "v1")?;
        let mut seen = HashSet::new();
        for item in items {
            let Some(value) = item.get_value().to_str() else {
                continue;
            };
            if item.is_hide_set()
                || value.is_empty()
                || value.chars().any(char::is_control)
                || !value
                    .strip_prefix(&self.prefix)
                    .is_some_and(|rest| rest.ends_with(&self.suffix))
                || !seen.insert(value.to_owned())
            {
                continue;
            }
            let help = item.get_help().map(ToString::to_string).unwrap_or_default();
            writeln!(out, "{value}\t{}", help.replace(char::is_control, " "))?;
        }
        out.flush()
    }
}

pub fn query(args: impl Iterator<Item = OsString>) -> i32 {
    let Some(request) = Request::parse(args) else {
        return 2;
    };
    i32::from(request.write(request.complete()).is_err())
}

/// The leading +version belongs to the proxy, even inside a v1 request.
pub fn proxy_query(store: &Store, name: &str, mut args: Vec<OsString>) -> Result<i32> {
    let Some(request) = Request::parse(args.iter().skip(1).cloned()) else {
        return Ok(2);
    };
    if request.words.is_empty() && request.prefix.starts_with('+') {
        let versions = store
            .list()
            .unwrap_or_default()
            .into_iter()
            .map(|state| CompletionCandidate::new(format!("+{}", state.manifest.version)));
        request.write(versions)?;
        return Ok(0);
    }
    let version = request
        .words
        .first()
        .and_then(|word| word.strip_prefix('+'));
    if version.is_some() {
        // Skip the encoded first word after --_complete, v1, prefix and suffix.
        args.remove(4);
    }
    let selected = store.select(version, &std::env::current_dir()?)?;
    store.run(&selected.version, name, &args)
}

fn with_hints(cmd: Command, args: &ArgMatches, context: &Arc<Context>) -> Command {
    let cmd = cmd.mut_args(|arg| {
        let id = arg.get_id().as_str();
        let conflicts = match id {
            "shell" => args.try_get_one::<bool>("no_modify_shell").ok().flatten() == Some(&true),
            "no_modify_shell" => args.contains_id("shell"),
            _ => false,
        };
        if conflicts
            || matches!(
                arg.get_action(),
                clap::ArgAction::Set | clap::ArgAction::SetTrue
            ) && arg.get_long().is_some()
                && args.value_source(id) == Some(ValueSource::CommandLine)
                && args
                    .get_raw(id)
                    .is_some_and(|mut values| values.next().is_some())
        {
            return arg.hide(true);
        }
        match id {
            "home" => arg.value_hint(ValueHint::DirPath),
            "manifest" => arg.value_hint(ValueHint::FilePath),
            "version" | "toolchain" | "target" | "targets" | "component" | "name" | "command" => {
                let id = id.to_owned();
                let context = context.clone();
                arg.add(ArgValueCandidates::new(move || {
                    context
                        .values(&id)
                        .into_iter()
                        .map(CompletionCandidate::new)
                        .collect::<Vec<_>>()
                }))
            }
            _ => arg,
        }
    });
    if let Some((name, sub)) = args.subcommand()
        && cmd.find_subcommand(name).is_some()
    {
        cmd.mut_subcommand(name, |child| with_hints(child, sub, context))
    } else {
        cmd
    }
}

// Values come from the installed manifests only, including on a cold cache.
struct Context {
    store: Option<Store>,
    command: String,
    action: String,
    version: Option<String>,
    component: Option<String>,
    selected: Vec<String>,
}

impl Context {
    fn new(matches: &ArgMatches) -> Self {
        let store = (|| {
            let path = matches
                .get_one::<PathBuf>("home")
                .cloned()
                .or_else(|| home().ok())?;
            let host = matches
                .get_one::<String>("host")
                .cloned()
                .or_else(|| host().ok())?;
            Store::local(path, host, String::new()).ok()
        })();
        let (command, args) = matches.subcommand().unwrap_or(("", matches));
        let (action, args) = args.subcommand().unwrap_or(("", args));
        let version = ["toolchain", "version"]
            .into_iter()
            .find_map(|id| args.try_get_one::<String>(id).ok()?.cloned());
        let selected = ["targets", "target", "component"]
            .into_iter()
            .flat_map(|id| {
                args.try_get_many::<String>(id)
                    .ok()
                    .flatten()
                    .into_iter()
                    .flatten()
                    .cloned()
            })
            .collect();
        Self {
            store,
            command: command.into(),
            action: action.into(),
            version,
            component: args.try_get_one::<String>("name").ok().flatten().cloned(),
            selected,
        }
    }

    fn state(&self, store: &Store) -> Option<State> {
        let version = match self.version.as_deref() {
            Some(v) if v != "latest" => v.to_owned(),
            _ => {
                store
                    .select(None, &std::env::current_dir().ok()?)
                    .ok()?
                    .version
            }
        };
        store.state(&version).ok()
    }

    fn values(&self, id: &str) -> Vec<String> {
        if matches!(id, "version" | "toolchain") {
            let mut values = Vec::new();
            if id == "version" && (self.action == "install" || self.command == "update") {
                values.push("latest".to_owned());
            }
            if let Some(store) = &self.store
                && let Ok(installed) = store.list()
            {
                values.extend(installed.into_iter().map(|s| s.manifest.version));
            }
            return values;
        }
        let Some(store) = &self.store else {
            return Vec::new();
        };
        let Some(state) = self.state(store) else {
            return Vec::new();
        };
        if id == "command" {
            let Some(bin) = store
                .root(&state.manifest.version)
                .ok()
                .map(|root| root.join("bin"))
            else {
                return Vec::new();
            };
            let mut names: Vec<_> = std::fs::read_dir(bin)
                .into_iter()
                .flatten()
                .flatten()
                .filter(|entry| is_proxy(&entry.file_name()) && entry.path().is_file())
                .filter_map(|entry| entry.file_name().into_string().ok())
                .map(|name| {
                    name.strip_suffix(std::env::consts::EXE_SUFFIX)
                        .unwrap_or(&name)
                        .to_string()
                })
                .collect();
            names.sort();
            return names;
        }
        if self.command == "component" || id == "component" {
            return component_list(&state)
                .unwrap_or_default()
                .into_iter()
                .filter(|item| {
                    !matches!(item.name, "sources" | "tools") || state.manifest.schema == 3
                })
                .filter(|item| {
                    self.action == "install" || item.installed == (self.action == "remove")
                })
                .filter_map(|item| match id {
                    "target" if self.component.as_deref().is_none_or(|c| c == item.name) => {
                        item.target
                    }
                    "name"
                        if self.selected.is_empty()
                            || item
                                .target
                                .is_some_and(|t| self.selected.iter().any(|s| s == t)) =>
                    {
                        Some(item.name)
                    }
                    "component" => Some(item.name),
                    _ => None,
                })
                .filter(|value| !self.selected.iter().any(|s| s == value))
                .map(str::to_owned)
                .collect();
        }
        let Ok(host) = state.manifest.host(&store.host) else {
            return Vec::new();
        };
        let installed = state.targets();
        host.targets
            .iter()
            .filter(|target| {
                !self.selected.contains(target)
                    && match (self.command.as_str(), self.action.as_str()) {
                        ("target", "add") => !installed.contains(target),
                        ("target", "remove") | ("docs", _) => installed.contains(target),
                        _ => true,
                    }
            })
            .cloned()
            .collect()
    }
}
