//! Optional desktop integration, invoked explicitly from the user's terminal.
//! Keep the packaged shell untouched and leave unrelated layout entries in place.
use crate::directory;
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

const ID: &str = "io.github.mapski.stalwart-calendar";
const CLOCK: &str = "omarchy.clock";
const PREFIX: &str = "appearance.top-bar.indicators.clock.";
const SHORTCUT: &str = "o.rebind(\"SUPER + CTRL + ALT + D\", \"Calendar\", { panel = \"io.github.mapski.stalwart-calendar\" })";
fn patch_menu(stock: &str) -> Result<String> {
    let mut lines = vec![];
    for line in stock
        .lines()
        .filter(|s| s.trim_start().starts_with(&format!("\"{PREFIX}")))
    {
        let object: Value =
            serde_json::from_str(&format!("{{{}}}", line.trim().trim_end_matches(',')))?;
        let (key, value) = object
            .as_object()
            .and_then(|v| v.iter().next())
            .context("Invalid clock menu")?;
        ensure!(
            value["action"]
                .as_str()
                .is_some_and(|a| a.starts_with("omarchy-bar set omarchy.clock ")),
            "Unknown clock action"
        );
        lines.push(format!(
            "  {}: {},",
            json!(key),
            value.to_string().replace(CLOCK, ID)
        ));
    }
    ensure!(!lines.is_empty(), "No native clock menu entries found");
    Ok(lines.join("\n"))
}

fn edit_block(text: &str, prefix: &str, body: Option<&str>) -> Result<String> {
    let start = format!("{prefix} BEGIN {ID}\n");
    let end = format!("{prefix} END {ID}\n");
    let mut out = text.to_string();
    if let Some(i) = text.find(&start) {
        let j = i
            + text[i..]
                .find(&end)
                .context("Incomplete calendar integration block")?
            + end.len();
        out.replace_range(i..j, "");
    }
    if let Some(body) = body {
        let index = if prefix == "//" {
            ensure!(
                !out.contains(PREFIX) && !out.contains("\"items\":"),
                "Custom clock menu detected. Use manual placement instead."
            );
            let open = out.find('{').context("Expected a JSONC object")? + 1;
            open + usize::from(out[open..].starts_with('\n'))
        } else {
            ensure!(
                !out.contains("SUPER + CTRL + ALT + D"),
                "Custom calendar shortcut detected"
            );
            out.len()
        };
        let lead = if out[..index].ends_with('\n') {
            ""
        } else {
            "\n"
        };
        out.insert_str(index, &format!("{lead}{start}{body}\n{end}"));
    }
    Ok(out)
}

fn swap(layout: &mut Value, install: bool) -> Result<()> {
    let sections = layout["bar"]["layout"]
        .as_object_mut()
        .context("No bar layout")?;
    let (source, target) = if install { (CLOCK, ID) } else { (ID, CLOCK) };
    let count = sections
        .values()
        .filter_map(Value::as_array)
        .flatten()
        .filter(|v| v["id"] == CLOCK || v["id"] == ID)
        .count();
    ensure!(
        count == 1,
        "Expected exactly one built-in or Stalwart clock. Check the bar layout."
    );
    for entry in sections
        .values_mut()
        .filter_map(Value::as_array_mut)
        .flatten()
    {
        if entry["id"] == source {
            entry["id"] = json!(target);
        }
        if !install && entry["id"] == CLOCK {
            for key in ["demoMode", "demoPage", "autoRefresh"] {
                entry.as_object_mut().unwrap().remove(key);
            }
        }
    }
    Ok(())
}

struct PendingFile {
    path: PathBuf,
    file: fs::File,
    committed: bool,
}

impl PendingFile {
    fn create(path: PathBuf) -> io::Result<Self> {
        // Acquire the name exclusively before taking responsibility for cleanup.
        let file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)?;
        Ok(Self {
            path,
            file,
            committed: false,
        })
    }

    fn commit(mut self, target: &Path, permissions: fs::Permissions) -> io::Result<()> {
        self.file.sync_all()?;
        self.file.set_permissions(permissions)?;
        fs::rename(&self.path, target)?;
        self.committed = true;
        Ok(())
    }
}

impl Drop for PendingFile {
    fn drop(&mut self) {
        if !self.committed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let original = path.symlink_metadata()?;
    ensure!(original.is_file(), "Expected a regular configuration file");
    let mut temp = PendingFile::create(path.with_extension(uuid::Uuid::new_v4().to_string()))?;
    temp.file.write_all(bytes)?;
    temp.commit(path, original.permissions())?;
    Ok(())
}

pub fn apply(install: bool) -> Result<()> {
    let base = PathBuf::from(env::var("HOME")?).join(".config");
    let stock = PathBuf::from(env::var("OMARCHY_PATH")?);
    let shell = base.join("omarchy/shell.json");
    let menu = base.join("omarchy/extensions/omarchy-menu.jsonc");
    let bindings = base.join("hypr/bindings.lua");
    let mut layout: Value = serde_json::from_str(&fs::read_to_string(&shell)?)?;
    swap(&mut layout, install)?;
    let stock_menu = if install {
        Some(patch_menu(&fs::read_to_string(
            stock.join("default/omarchy/omarchy-menu.jsonc"),
        )?)?)
    } else {
        None
    };
    let menu_text = edit_block(&fs::read_to_string(&menu)?, "//", stock_menu.as_deref())?;
    let keys = edit_block(
        &fs::read_to_string(&bindings)?,
        "--",
        install.then_some(SHORTCUT),
    )?;
    let backup = directory()?.join(format!("before-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&backup)?;
    for path in [&shell, &menu, &bindings] {
        ensure!(
            !path.is_symlink(),
            "Use manual installation for linked dotfiles"
        );
        fs::copy(path, backup.join(path.file_name().unwrap()))?;
    }
    println!("Backup saved in {}", backup.display());
    write(&menu, menu_text.as_bytes())?;
    write(&bindings, keys.as_bytes())?;
    write(
        &shell,
        format!("{}\n", serde_json::to_string_pretty(&layout)?).as_bytes(),
    )?;
    println!("Run omarchy-shell shell reloadConfig.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt, symlink};

    struct TestDir(PathBuf);

    impl TestDir {
        fn new() -> Self {
            let path = env::temp_dir().join(format!("stalwart-clock-{}", uuid::Uuid::new_v4()));
            fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn partial_write_is_private_and_removed_on_drop() -> Result<()> {
        let dir = TestDir::new();
        let path = dir.0.join("partial");
        {
            let mut temp = PendingFile::create(path.clone())?;
            assert_eq!(path.metadata()?.permissions().mode() & 0o777, 0o600);
            temp.file.write_all(b"partial settings")?;
            assert_eq!(path.metadata()?.permissions().mode() & 0o777, 0o600);
        }
        assert!(!path.try_exists()?);
        Ok(())
    }

    #[test]
    fn failed_rename_removes_staged_copy() -> Result<()> {
        let dir = TestDir::new();
        let path = dir.0.join("pending");
        let mut temp = PendingFile::create(path.clone())?;
        temp.file.write_all(b"settings")?;
        assert!(
            temp.commit(&dir.0, fs::Permissions::from_mode(0o600))
                .is_err()
        );
        assert!(!path.try_exists()?);
        Ok(())
    }

    #[test]
    fn collision_and_symlink_leave_existing_files_alone() -> Result<()> {
        let dir = TestDir::new();
        let path = dir.0.join("settings");
        let link = dir.0.join("link");
        fs::write(&path, b"original")?;
        symlink(&path, &link)?;
        assert!(PendingFile::create(path.clone()).is_err());
        assert!(PendingFile::create(link.clone()).is_err());
        assert!(write(&link, b"changed").is_err());
        assert!(link.is_symlink());
        assert_eq!(fs::read(&path)?, b"original");
        Ok(())
    }

    #[test]
    fn successful_replace_preserves_permissions() -> Result<()> {
        let dir = TestDir::new();
        let path = dir.0.join("settings");
        fs::write(&path, b"original")?;
        for mode in [0o600, 0o640, 0o644] {
            fs::set_permissions(&path, fs::Permissions::from_mode(mode))?;
            write(&path, b"updated")?;
            assert_eq!(fs::read(&path)?, b"updated");
            assert_eq!(path.metadata()?.permissions().mode() & 0o777, mode);
            assert_eq!(dir.0.read_dir()?.count(), 1);
        }
        Ok(())
    }

    #[test]
    fn reversible_layout() {
        let original = json!({"bar":{"layout":{"center":[{"id":CLOCK,"format":"HH:mm"}],"left":[{"id":"another"}]}}});
        let mut layout = original.clone();
        swap(&mut layout, true).unwrap();
        assert_eq!(layout["bar"]["layout"]["center"][0]["id"], ID);
        swap(&mut layout, false).unwrap();
        assert_eq!(original, layout);
    }
    #[test]
    fn menu_is_idempotent() {
        let menu = "{\n  // keep this\n}\n";
        let once = edit_block(menu, "//", Some("  // clock")).unwrap();
        assert_eq!(once, edit_block(&once, "//", Some("  // clock")).unwrap());
        assert_eq!(menu, edit_block(&once, "//", None).unwrap());
    }
    #[test]
    fn reversible_binding() {
        let text = "-- User overrides\n";
        let new = edit_block(text, "--", Some(SHORTCUT)).unwrap();
        assert_eq!(new, edit_block(&new, "--", Some(SHORTCUT)).unwrap());
        assert_eq!(text, edit_block(&new, "--", None).unwrap());
    }
}
