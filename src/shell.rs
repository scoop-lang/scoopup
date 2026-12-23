//! Install generated registrations separately from the user's shell startup files.
use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::store::{Store, lock};
use anyhow::{Context, Result, ensure};
use clap::{Args, ValueEnum};

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum Shell {
    Bash,
    Zsh,
    Fish,
    #[value(alias = "pwsh")]
    Powershell,
}

#[derive(Args)]
pub(crate) struct ShellOptions {
    /// Configure completion for this shell instead of detecting the login shell.
    #[arg(long, conflicts_with = "no_modify_shell")]
    shell: Option<Shell>,
    /// Leave shell startup files unchanged.
    #[arg(long)]
    no_modify_shell: bool,
}

fn directory(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

impl ShellOptions {
    pub fn configure(self, store: &Store, installed: Option<&str>) {
        if self.no_modify_shell
            || std::env::var_os("SCOOP_NO_MODIFY_PATH").as_deref() == Some(OsStr::new("1"))
        {
            return;
        }
        let Some(shell) = self.shell.or_else(Shell::detect) else {
            return;
        };
        if let Err(error) = shell.install(store, installed) {
            eprintln!(
                "Toolchain installed; could not set up completion: {error:#}\nFor manual setup, run: scoopup completion {}",
                shell.name()
            );
        }
    }
}

impl Shell {
    fn detect() -> Option<Self> {
        if cfg!(windows) {
            return Some(Self::Powershell);
        }
        let path = directory("SHELL")?;
        Self::from_str(path.file_stem()?.to_str()?, true).ok()
    }

    fn name(self) -> &'static str {
        match self {
            Self::Bash => "bash",
            Self::Zsh => "zsh",
            Self::Fish => "fish",
            Self::Powershell => "powershell",
        }
    }

    pub fn script(self) -> &'static str {
        match self {
            Self::Bash => include_str!("shell/scoopup.bash"),
            Self::Zsh => include_str!("shell/scoopup.zsh"),
            Self::Fish => include_str!("shell/scoopup.fish"),
            Self::Powershell => include_str!("shell/scoopup.ps1"),
        }
    }

    fn profiles(self) -> Result<Vec<PathBuf>> {
        let home = directory(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .filter(|path| path.is_absolute())
            .context("Cannot locate user home")?;
        let config = directory("XDG_CONFIG_HOME")
            .filter(|path| path.is_absolute())
            .unwrap_or_else(|| home.join(".config"));
        Ok(match self {
            Self::Bash => {
                // Match the login file selected by the website's install.sh.
                let login = [".bash_profile", ".bash_login"]
                    .into_iter()
                    .map(|name| home.join(name))
                    .find(|path| path.is_file())
                    .unwrap_or_else(|| home.join(".profile"));
                vec![home.join(".bashrc"), login]
            }
            Self::Zsh => vec![
                directory("ZDOTDIR")
                    .filter(|path| path.is_absolute())
                    .unwrap_or(home)
                    .join(".zshrc"),
            ],
            Self::Fish => vec![config.join("fish/config.fish")],
            Self::Powershell if cfg!(windows) => vec![
                home.join("Documents/PowerShell/profile.ps1"),
                home.join("Documents/WindowsPowerShell/profile.ps1"),
            ],
            Self::Powershell => vec![config.join("powershell/profile.ps1")],
        })
    }

    fn source_line(self, path: &Path) -> Result<String> {
        let text = path.to_str().context("Completion path is not UTF-8")?;
        ensure!(
            !text.chars().any(char::is_control),
            "Invalid shell completion path"
        );
        let path = match self {
            Self::Bash | Self::Zsh => text.replace('\'', "'\\''"),
            Self::Fish => text.replace('\\', "\\\\").replace('\'', "\\'"),
            Self::Powershell => text.replace('\'', "''"),
        };
        Ok(match self {
            Self::Bash => {
                format!("if [ -n \"${{BASH_VERSION:-}}\" ] && [ -r '{path}' ]; then . '{path}'; fi")
            }
            Self::Zsh => format!("if [[ -r '{path}' ]]; then source '{path}'; fi"),
            Self::Fish => {
                format!("if status is-interactive; and test -r '{path}'; source '{path}'; end")
            }
            Self::Powershell => {
                format!("if (Test-Path -LiteralPath '{path}' -PathType Leaf) {{ . '{path}' }}")
            }
        })
    }

    fn install(self, store: &Store, installed: Option<&str>) -> Result<()> {
        let profiles = self.profiles()?;
        let _guard = lock(&store.home.join("locks/completion.lock"))?;
        let dir = store.home.join("share/scoopup/completions");
        let ext = if matches!(self, Self::Powershell) {
            "ps1"
        } else {
            self.name()
        };
        let path = dir.join(format!("scoopup.{ext}"));
        let line = self.source_line(&path)?;
        fs::create_dir_all(&dir)?;
        let mut script = tempfile::NamedTempFile::new_in(&dir)?;
        if matches!(self, Self::Zsh) {
            writeln!(
                script,
                "if ! (( $+functions[compdef] )); then autoload -Uz compinit && compinit -i || return; fi"
            )?;
        }
        writeln!(script, "{}", self.script())?;
        // A new toolchain may have been installed without becoming the default.
        let default = store.settings()?.default;
        let versions = default
            .as_deref()
            .into_iter()
            .chain(installed.filter(|v| Some(*v) != default.as_deref()));
        if let Some(registration) = versions
            .filter_map(|version| self.driver_script(store, version))
            .next()
        {
            script.write_all(&registration)?;
        }
        script.persist(&path).map_err(|e| e.error)?;
        for profile in profiles {
            if append_source(&profile, &line, matches!(self, Self::Powershell))
                .with_context(|| format!("Configure {}", profile.display()))?
            {
                eprintln!("Enabled shell completion in {}", profile.display());
            }
        }
        Ok(())
    }

    fn driver_script(self, store: &Store, version: &str) -> Option<Vec<u8>> {
        let root = store.root(version).ok()?;
        let driver = root
            .join("bin")
            .join(if cfg!(windows) { "sco.exe" } else { "scoop" });
        let run = |args: &[&str]| {
            let result = Command::new(&driver)
                .args(args)
                .current_dir(&root)
                .env("SCOOP_HOME", &store.home)
                .env("SCOOP_TOOLCHAIN", version)
                .env_remove(crate::self_update::RESUMED_EXE)
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .ok()?;
            result.status.success().then_some(result.stdout)
        };
        // An older driver could dispatch "completion" to an external command.
        // Only ask for the script if the built-in v1 query advertises it.
        let probe = run(&["--_complete", "v1", "pcompletion", "s"])?;
        let mut lines = std::str::from_utf8(&probe).ok()?.lines();
        if lines.next() != Some("v1") || !lines.any(|s| s.split('\t').next() == Some("completion"))
        {
            return None;
        }
        run(&["completion", self.name()])
    }
}

// Append in place so symlinks, permissions, line endings and user content survive.
fn append_source(profile: &Path, line: &str, powershell: bool) -> Result<bool> {
    fs::create_dir_all(profile.parent().context("Profile has no parent")?)?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .read(true)
        .open(profile)?;
    ensure!(
        file.metadata()?.is_file(),
        "Shell profile is not a regular file"
    );
    file.lock()?;
    let mut old = Vec::new();
    file.read_to_end(&mut old)?;
    let text = std::str::from_utf8(&old).context("Shell profile is not UTF-8")?;
    if text
        .trim_start_matches('\u{feff}')
        .lines()
        .any(|existing| existing == line)
    {
        return Ok(false);
    }
    let newline = if text.contains("\r\n") || (text.is_empty() && cfg!(windows)) {
        "\r\n"
    } else {
        "\n"
    };
    let start = if text.is_empty() && powershell && cfg!(windows) {
        "\u{feff}"
    } else if !text.is_empty() && !text.ends_with('\n') {
        newline
    } else {
        ""
    };
    file.write_all(format!("{start}{line}{newline}").as_bytes())?;
    Ok(true)
}
