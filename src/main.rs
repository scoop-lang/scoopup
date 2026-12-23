use std::path::Path;

use anyhow::Result;
use clap::{CommandFactory, Parser};
use scoopup::cli::Cli;
use scoopup::store::{Store, home, host};

fn execute() -> Result<i32> {
    let mut args = std::env::args_os();
    let invoked = args.next().unwrap_or_default();
    let name = Path::new(&invoked)
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("scoopup");
    // Released self-updaters stage the binary as scoop-install and require
    // this exact response before they will replace themselves.
    if name == "scoop-install"
        && args.len() == 1
        && args.next().is_some_and(|arg| arg == "--version")
    {
        print!("{}", Cli::command().name("scoop-install").render_version());
        return Ok(0);
    }
    if matches!(name, "scoop" | "sco" | "scoopc")
        || (name.starts_with("scoop-") && !name.starts_with("scoop-install"))
    {
        let store = Store::local(
            home()?,
            std::env::var("SCOOP_INSTALL_HOST")
                .map(Ok)
                .unwrap_or_else(|_| host())?,
            std::env::var("SCOOP_DIST_SERVER")
                .unwrap_or_else(|_| "https://release.scoop-lang.org".into()),
        )?;
        let mut args: Vec<_> = args.collect();
        if args.first().is_some_and(|arg| arg == "--_complete")
            && args.get(1).is_some_and(|arg| arg == "v1")
        {
            return scoopup::completion::proxy_query(&store, name, args);
        }
        let version = args
            .first()
            .and_then(|arg| arg.to_str())
            .and_then(|arg| arg.strip_prefix('+'))
            .map(str::to_owned);
        if version.is_some() {
            args.remove(0);
        }
        let selected = store.select(version.as_deref(), &std::env::current_dir()?)?;
        return store.run(&selected.version, name, &args);
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--_complete")
    {
        return Ok(scoopup::completion::query(std::env::args_os().skip(2)));
    }
    Cli::parse().execute()
}

fn main() {
    match execute() {
        Ok(code) => std::process::exit(code),
        Err(error) => {
            eprintln!("scoopup: {error:#}");
            std::process::exit(1);
        }
    }
}
