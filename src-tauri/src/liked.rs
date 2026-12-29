//! Liked Music under a name and a description of the user's own.
//!
//! YouTube owns that playlist and lets nobody rename it, so both are kept on this machine and laid
//! over what it answers. The cover goes the way of every playlist's (`commands::set_playlist_cover`),
//! minus the upload.

use crate::db::Db;

const NAME: &str = "liked_name";
const DESCRIPTION: &str = "liked_description";

/// Store what changed. An empty name puts YouTube's own name and description back; an empty
/// description is a choice, and shows none.
pub fn edit(db: &Db, name: Option<&str>, description: Option<&str>) {
    match name.map(str::trim) {
        Some("") => {
            db.delete_setting(NAME);
            db.delete_setting(DESCRIPTION);
            return;
        }
        Some(name) => db.set_setting(NAME, name),
        None => {}
    }
    if let Some(description) = description {
        db.set_setting(DESCRIPTION, description.trim());
    }
}

pub fn rename(db: &Db, title: &mut String) {
    if let Some(name) = db.get_setting(NAME) {
        *title = name;
    }
}

pub fn dress(db: &Db, title: &mut Option<String>, description: &mut Option<String>) {
    if let Some(name) = db.get_setting(NAME) {
        *title = Some(name);
    }
    if let Some(ours) = db.get_setting(DESCRIPTION) {
        *description = (!ours.is_empty()).then_some(ours);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ours_over_youtubes_until_reset() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(&dir.path().join("t.sqlite")).unwrap();
        let shown = || {
            let mut title = Some("Liked Music".to_owned());
            let mut about = Some("Your likes".to_owned());
            dress(&db, &mut title, &mut about);
            (title.unwrap(), about)
        };
        assert_eq!(shown(), ("Liked Music".into(), Some("Your likes".into())));

        edit(&db, Some(" Coups de coeur "), None);
        assert_eq!(shown(), ("Coups de coeur".into(), Some("Your likes".into())));
        let mut row = "Liked Music".to_owned();
        rename(&db, &mut row);
        assert_eq!(row, "Coups de coeur");

        edit(&db, None, Some(""));
        assert_eq!(shown(), ("Coups de coeur".into(), None));

        edit(&db, Some(""), None);
        assert_eq!(shown(), ("Liked Music".into(), Some("Your likes".into())));
    }
}
