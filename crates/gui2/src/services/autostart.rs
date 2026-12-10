//! Autostart: XDG-Autostart-Eintrag `~/.config/autostart/jammeeter.desktop`.
//!
//! Als AppImage läuft das Programm aus einem Einhängepunkt
//! (`/tmp/.mount_JAMMeeXXXX/usr/bin/jammeeter`), der nach dem Beenden
//! verschwindet und bei jedem Start anders heißt. In den Eintrag gehört dann
//! die AppImage-Datei selbst; ihre Laufzeit setzt dafür `APPIMAGE`.

use std::path::{Path, PathBuf};

pub fn path() -> PathBuf {
    lm_engine::persist::config_home().join("autostart").join("jammeeter.desktop")
}

pub fn enabled() -> bool {
    path().exists()
}

/// Das Programm, das der Eintrag starten soll: die AppImage-Datei, wenn
/// `appimage` (Umgebung `APPIMAGE`) eine vorhandene Datei nennt, sonst das
/// laufende Programm.
fn program(appimage: Option<&str>, exe: Option<PathBuf>) -> Option<PathBuf> {
    appimage
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && p.is_file())
        .or(exe)
}

fn current_program() -> Option<PathBuf> {
    program(std::env::var("APPIMAGE").ok().as_deref(), std::env::current_exe().ok())
}

/// Ein Argument für `Exec=` (Desktop Entry Specification): in Anführungszeichen,
/// sobald es Leer- oder Sonderzeichen enthält; `%` wird verdoppelt.
fn exec_arg(arg: &str) -> String {
    let plain = !arg.is_empty()
        && arg.chars().all(|c| c.is_alphanumeric() || "/._-+,:@=".contains(c));
    let arg = arg.replace('%', "%%");
    if plain {
        return arg;
    }
    let mut out = String::from("\"");
    for c in arg.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

fn entry(program: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=JAMMeeter\nExec={} --minimized\nX-GNOME-Autostart-enabled=true\n",
        exec_arg(&program.display().to_string())
    )
}

pub fn set(enabled: bool) {
    let path = path();
    if !enabled {
        std::fs::remove_file(&path).ok();
        return;
    }
    let Some(program) = current_program() else { return };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).ok();
    }
    if let Err(e) = std::fs::write(&path, entry(&program)) {
        tracing::warn!("autostart entry {}: {e}", path.display());
    }
}

/// Das Programm aus der `Exec=`-Zeile (erstes Wort, Anführungszeichen und
/// Escapes aufgelöst).
fn exec_program(content: &str) -> Option<String> {
    let line = content.lines().find_map(|l| l.strip_prefix("Exec="))?.trim();
    let mut out = String::new();
    let mut chars = line.chars();
    if line.starts_with('"') {
        chars.next();
        while let Some(c) = chars.next() {
            match c {
                '"' => break,
                '\\' => out.extend(chars.next()),
                c => out.push(c),
            }
        }
    } else {
        out = line.split_whitespace().next()?.to_string();
    }
    Some(out.replace("%%", "%"))
}

/// Ein Eintrag braucht einen neuen Pfad, wenn sein Programm fehlt (AppImage
/// verschoben, Einhängepunkt eines früheren Laufs) oder in einem
/// AppImage-Einhängepunkt liegt.
fn stale(program: &str) -> bool {
    let p = Path::new(program);
    !p.is_file() || p.components().any(|c| c.as_os_str().to_string_lossy().starts_with(".mount_"))
}

/// Beim Start: einen eingeschalteten Eintrag reparieren, der auf ein
/// verschwundenes Programm oder in einen AppImage-Einhängepunkt zeigt
/// (geschrieben von Versionen bis 0.13.0).
pub fn repair() {
    let path = path();
    let Ok(content) = std::fs::read_to_string(&path) else { return };
    let Some(old) = exec_program(&content) else { return };
    if !stale(&old) {
        return;
    }
    let Some(program) = current_program() else { return };
    if program.display().to_string() == old {
        return;
    }
    tracing::info!("autostart entry pointed to {old}; now {}", program.display());
    set(true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_appimage_starts_itself_not_its_mount() {
        let dir = std::env::temp_dir().join(format!("lm-autostart-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let image = dir.join("JAMMeeter-0.13.0-x86_64.AppImage");
        std::fs::write(&image, b"").unwrap();
        let mount = PathBuf::from("/tmp/.mount_JAMMeeAbC123/usr/bin/jammeeter");
        assert_eq!(program(image.to_str(), Some(mount.clone())), Some(image.clone()));
        assert_eq!(program(None, Some(mount.clone())), Some(mount.clone()), "no AppImage");
        assert_eq!(program(Some(""), Some(mount.clone())), Some(mount.clone()));
        assert_eq!(program(Some("/nonexistent/x.AppImage"), Some(mount.clone())), Some(mount.clone()));
        assert_eq!(program(Some("relative.AppImage"), Some(mount.clone())), Some(mount));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn exec_lines_quote_and_read_back() {
        assert_eq!(exec_arg("/usr/bin/jammeeter"), "/usr/bin/jammeeter");
        let odd = "/home/a b/Apps/JAM \"x\" $1 100%.AppImage";
        let line = entry(Path::new(odd));
        assert!(line.contains(r#"Exec="/home/a b/Apps/JAM \"x\" \$1 100%%.AppImage" --minimized"#), "{line}");
        assert_eq!(exec_program(&line).as_deref(), Some(odd));
        assert_eq!(exec_program(&entry(Path::new("/usr/bin/jammeeter"))).as_deref(), Some("/usr/bin/jammeeter"));
    }

    #[test]
    fn mount_points_and_missing_programs_are_stale() {
        assert!(stale("/tmp/.mount_JAMMeeAbC123/usr/bin/jammeeter"));
        assert!(stale("/nonexistent/jammeeter"));
        let exe = std::env::current_exe().unwrap();
        assert!(!stale(exe.to_str().unwrap()));
    }
}
