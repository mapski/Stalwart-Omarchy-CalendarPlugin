//! Optional desktop integration, invoked explicitly from the user's terminal.
//! Keep the packaged shell untouched and leave unrelated layout entries in place.
use crate::directory;
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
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

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    ensure!(!path.is_symlink(), "Refusing to replace a symbolic link");
    fs::create_dir_all(path.parent().context("Invalid path")?)?;
    let temp = path.with_extension(uuid::Uuid::new_v4().to_string());
    fs::write(&temp, bytes)?;
    fs::set_permissions(
        &temp,
        fs::metadata(path)
            .map(|m| m.permissions())
            .unwrap_or_else(|_| fs::Permissions::from_mode(0o600)),
    )?;
    fs::rename(temp, path)?;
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
