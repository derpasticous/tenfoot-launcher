//! The app and row files: the daemon's writes to `apps/` and `rows.json` (also used by
//! `launcherctl apps`). Every change reads `rows.json` first, so a file that does not read stops it
//! before anything is written, instead of leaving an app with no tile or a tile with no app.

use launcher_core::apps::{AppEntry, RowsFile};
use launcher_core::config::{ConfigPaths, read_json, write_json};

/// Puts `id` at the end of `row_id` (the first row when absent or unknown); with no rows at all it
/// becomes the only row. An app already in a row keeps its place.
pub fn place_in_row(rows: &mut RowsFile, id: &str, row_id: Option<&str>) {
    if rows.rows.iter().any(|r| r.apps.iter().any(|a| a == id)) {
        return;
    }
    let at = row_id.and_then(|r| rows.rows.iter().position(|row| row.id == r)).unwrap_or(0);
    match rows.rows.get_mut(at) {
        Some(row) => row.apps.push(id.to_string()),
        None => *rows = RowsFile::single_row(vec![id.to_string()]),
    }
}

/// `rows.json`, or `None` when there is none (every app shows then).
fn read_rows(paths: &ConfigPaths) -> Result<Option<RowsFile>, String> {
    read_json::<RowsFile>(&paths.rows_file()).map_err(|e| format!("rows.json could not be read: {e}"))
}

/// Writes an app's file. A new app also gets a place at the end of the first
/// row of `rows.json`, so its tile shows (an app in no row has no tile). An
/// app that already had a file keeps its place, or its absence from the rows.
/// Without a `rows.json` every app is shown already, so none is written.
pub fn save_app_files(paths: &ConfigPaths, app: &AppEntry) -> Result<(), String> {
    let is_new = !paths.app_file(&app.id).exists();
    let rows =
        if is_new { read_rows(paths).map_err(|e| format!("its tile could not be put in a row ({e})"))? } else { None };
    paths.save_app(app)?;
    let Some(mut rows) = rows else { return Ok(()) };
    if rows.rows.iter().any(|r| r.apps.contains(&app.id)) {
        return Ok(());
    }
    place_in_row(&mut rows, &app.id, None);
    save_rows(paths, &rows)
}

/// Removes an app's file and its place in `rows.json`. A `rows.json` that does not read stops it
/// before the file is removed, so no tile is left pointing at nothing.
pub fn remove_app_files(paths: &ConfigPaths, id: &str) -> Result<(), String> {
    let file = paths.app_file(id);
    if !file.exists() {
        return Err(format!("there is no app called {id}"));
    }
    let rows = read_rows(paths)?;
    std::fs::remove_file(&file).map_err(|e| e.to_string())?;
    if let Some(mut rows) = rows {
        for row in &mut rows.rows {
            row.apps.retain(|a| a != id);
        }
        save_rows(paths, &rows)?;
    }
    Ok(())
}

/// The tile menu's Rename: the app file with a new name (trimmed).
pub fn rename_app(paths: &ConfigPaths, id: &str, name: &str) -> Result<(), String> {
    let (apps, _) = paths.load_apps().map_err(|e| e.to_string())?;
    let mut app = apps.into_iter().find(|a| a.id == id).ok_or_else(|| format!("there is no app called {id}"))?;
    app.name = name.trim().to_string();
    paths.save_app(&app)
}

/// The tile menu's Rename this row: rows.json with a new title (trimmed).
pub fn rename_row(paths: &ConfigPaths, id: &str, title: &str) -> Result<(), String> {
    edit_rows(paths, |rows| {
        let row = rows.rows.iter_mut().find(|r| r.id == id).ok_or_else(|| format!("there is no row called {id}"))?;
        row.title = title.trim().to_string();
        Ok(())
    })
}

/// Reads rows.json (or the default one row), applies `change` and saves it.
pub fn edit_rows(paths: &ConfigPaths, change: impl FnOnce(&mut RowsFile) -> Result<(), String>) -> Result<(), String> {
    edit_rows_shown(paths, |rows, _| change(rows))
}

/// `edit_rows`, and the change is told which app IDs home shows (those
/// whose app file loads): moves step over the rest.
pub fn edit_rows_shown(
    paths: &ConfigPaths,
    change: impl FnOnce(&mut RowsFile, &dyn Fn(&str) -> bool) -> Result<(), String>,
) -> Result<(), String> {
    let (apps, _) = paths.load_apps().map_err(|e| e.to_string())?;
    let mut rows = paths.load_rows(&apps).map_err(|e| e.to_string())?;
    change(&mut rows, &|id: &str| apps.iter().any(|a| a.id == id))?;
    save_rows(paths, &rows)
}

pub fn save_rows(paths: &ConfigPaths, rows: &RowsFile) -> Result<(), String> {
    rows.validate().map_err(|p| p.join("; "))?;
    write_json(&paths.rows_file(), rows).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use launcher_core::apps::Launch;

    fn paths(name: &str) -> (std::path::PathBuf, ConfigPaths) {
        let dir = std::env::temp_dir().join(format!("tvl-registry-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let paths = ConfigPaths::new(&dir);
        (dir, paths)
    }

    fn app(id: &str) -> AppEntry {
        AppEntry {
            schema: 1,
            id: id.into(),
            name: id.into(),
            launch: Launch::Program { command: format!("{id}.exe"), args: vec![], working_dir: None },
            icon: Default::default(),
            tile: Default::default(),
            fullscreen: Default::default(),
            keep_open: false,
            start_hidden: false,
        }
    }

    #[test]
    fn a_new_app_is_not_written_when_rows_json_does_not_read() {
        let (dir, paths) = paths("save");
        std::fs::write(paths.rows_file(), "{ broken").unwrap();
        let error = save_app_files(&paths, &app("kodi")).unwrap_err();
        assert!(error.contains("rows.json could not be read"), "{error}");
        assert!(!paths.app_file("kodi").exists(), "no app file without a tile");
        assert_eq!(std::fs::read_to_string(paths.rows_file()).unwrap(), "{ broken", "rows.json left alone");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn removing_an_app_is_refused_when_rows_json_does_not_read() {
        let (dir, paths) = paths("remove");
        paths.save_app(&app("kodi")).unwrap();
        std::fs::write(paths.rows_file(), "{ broken").unwrap();
        let error = remove_app_files(&paths, "kodi").unwrap_err();
        assert!(error.contains("rows.json could not be read"), "{error}");
        assert!(paths.app_file("kodi").exists(), "the app stays until its tile can go too");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn removing_an_app_takes_its_tile_out_of_every_row() {
        let (dir, paths) = paths("remove-ok");
        paths.save_app(&app("kodi")).unwrap();
        save_rows(&paths, &RowsFile::single_row(vec!["kodi".into()])).unwrap();
        remove_app_files(&paths, "kodi").unwrap();
        assert!(!paths.app_file("kodi").exists());
        let rows: RowsFile = read_json(&paths.rows_file()).unwrap().unwrap();
        assert!(rows.rows.iter().all(|r| r.apps.is_empty()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_place_in_a_row_is_given_once() {
        let mut rows = RowsFile::single_row(vec!["a".into()]);
        place_in_row(&mut rows, "b", None);
        place_in_row(&mut rows, "b", None);
        assert_eq!(rows.rows[0].apps, ["a", "b"]);
        place_in_row(&mut rows, "c", Some("no-such-row"));
        assert_eq!(rows.rows[0].apps, ["a", "b", "c"], "an unknown row means the first");
        let mut empty = RowsFile { rows: vec![], ..rows.clone() };
        place_in_row(&mut empty, "d", None);
        assert_eq!(empty.rows.len(), 1);
        assert_eq!(empty.rows[0].apps, ["d"]);
    }
}
