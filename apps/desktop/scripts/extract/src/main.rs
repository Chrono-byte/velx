use std::{
    error::Error,
    fs,
    path::{Component, Path, PathBuf},
};
fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 2 {
        return Err("usage: extract-epic-pen INSTALLER OUTPUT".into());
    }
    let mut installer = inno::Inno::open(&args[0])?;
    let output = Path::new(&args[1]);
    for entry in installer.files() {
        let (entry, bytes) = entry?;
        let Some(name) = entry.file().destination() else {
            continue;
        };
        let name = name.replace('\\', "/");
        let path = PathBuf::from(&name);
        if path
            .components()
            .any(|p| !matches!(p, Component::Normal(_)))
        {
            return Err(format!("unsafe archive path: {name}").into());
        }
        let destination = output.join(path);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&destination, bytes)?;
        println!("{}", destination.display());
    }
    Ok(())
}
