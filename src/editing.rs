//! Editing a worktree file: the text being edited, the text on disk, and writing it back.

use std::fs;
use std::path::Path;

use rune::{TextEdit, Tx};
use rune_kit::diff::LineRange;

use crate::app::{ActionFailure, State};

/// The most bytes a file can hold to be edited: the editor lays out its whole text on every change.
const EDITABLE_BYTES: usize = 128 * 1024;

/// A file's text as it is edited, its lines broken by `\n`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    text: String,
    /// Whether the file breaks its lines with `\r\n`.
    crlf: bool,
}

impl Text {
    /// `bytes` as text to edit, unless they are binary, not UTF-8, too many, or mix `\n` and
    /// `\r\n` line breaks.
    pub fn from_bytes(bytes: Vec<u8>) -> Option<Text> {
        if bytes.len() > EDITABLE_BYTES || bytes.contains(&0) {
            return None;
        }
        let text = String::from_utf8(bytes).ok()?;
        match text.matches("\r\n").count() {
            0 => Some(Text { text, crlf: false }),
            crlf if crlf == text.matches('\n').count() => Some(Text { text: text.replace("\r\n", "\n"), crlf: true }),
            _ => None,
        }
    }

    /// `text` with this file's line breaks.
    fn on_disk(&self, text: &str) -> String {
        if self.crlf { text.replace('\n', "\r\n") } else { text.to_owned() }
    }
}

/// A worktree file being edited.
pub struct Editing {
    pub path: String,
    pub text: TextEdit,
    /// The file as last read or written.
    saved: Text,
    /// Whether the file changed on disk while the edits were unsaved.
    pub disk_changed: bool,
}

impl Editing {
    pub fn new(path: String, read: Text) -> Editing {
        let mut text = TextEdit::new(read.text.clone());
        text.set_caret(0);
        Editing { path, text, saved: read, disk_changed: false }
    }

    pub fn unsaved(&self) -> bool {
        self.text.text != self.saved.text
    }

    /// Takes the file as just read from disk: the text follows it when nothing is unsaved,
    /// keeping the caret; otherwise the change is noted.
    pub fn reread(&mut self, read: Text) {
        if read.text == self.text.text || read.text == self.saved.text {
            self.disk_changed = false;
        } else if self.unsaved() {
            self.disk_changed = true;
            return;
        } else {
            let (anchor, focus) = (self.text.anchor, self.text.focus);
            self.text.replace_text(read.text.clone());
            self.text.set_selection(anchor, focus);
        }
        self.saved = read;
    }

    /// Drops the unsaved edits.
    pub fn discard(&mut self) {
        self.text.replace_text(self.saved.text.clone());
        self.text.set_caret(0);
        self.disk_changed = false;
    }

    /// What saving writes; with `overwrite`, whatever the file holds now.
    pub fn save(&self, overwrite: bool) -> Save {
        let text = self.text.text.clone();
        let contents = self.saved.on_disk(&text);
        let expected = (!overwrite).then(|| self.saved.on_disk(&self.saved.text));
        Save { text, contents, expected }
    }

    /// Notes that `text` was written.
    pub fn saved(&mut self, text: String) {
        self.saved.text = text;
        self.disk_changed = false;
    }
}

/// A file's edited text, on its way to disk.
pub struct Save {
    pub text: String,
    contents: String,
    /// What the file must still hold to be written over.
    expected: Option<String>,
}

/// Why a file wasn't saved.
#[derive(Debug, PartialEq, Eq)]
pub enum Unsaved {
    /// It changed on disk since it was read.
    Changed,
    Failed(String),
}

impl Save {
    /// Writes the file at `file` in place, keeping its permissions.
    pub fn write(&self, file: &Path) -> Result<(), Unsaved> {
        if let Some(expected) = &self.expected
            && fs::read(file).ok().as_deref() != Some(expected.as_bytes())
        {
            return Err(Unsaved::Changed);
        }
        fs::write(file, &self.contents).map_err(|error| Unsaved::Failed(format!("{} can't be saved: {error}", file.display())))
    }
}

/// Where the reader goes from the file being edited.
#[derive(Clone, Debug, PartialEq)]
pub enum Leave {
    /// Closes the file overlay.
    Close,
    /// Shows the file's changes.
    Changes,
    /// Shows another file, at those lines.
    Show(String, Option<LineRange>),
    /// Goes to the visit after the one on screen, or before it.
    Visit(bool),
}

/// Where saving the file being edited stands.
#[derive(Clone, Debug, PartialEq)]
pub enum Saving {
    /// Asking whether to save the edits, drop them, or stay, before leaving.
    Asking(Leave),
    /// Writing the file, then leaving, if asked to.
    Writing(Option<Leave>),
    /// Asking whether to write over the file, which changed on disk, or take what it holds.
    Changed(Option<Leave>),
}

impl State {
    /// Asks what to do with the unsaved edits before `leave`; returns whether it does.
    pub fn ask_before(&mut self, leave: Leave) -> bool {
        let asking = self.browser.open && self.browser.unsaved();
        if asking {
            self.saving = Some(Saving::Asking(leave));
        }
        asking
    }

    /// Whether a dialog asks about the unsaved edits.
    pub fn asking_about_edits(&self) -> bool {
        matches!(self.saving, Some(Saving::Asking(_) | Saving::Changed(_)))
    }

    /// Saves the file being edited, if it has unsaved edits.
    pub fn save_file(&mut self) {
        if !self.browser.unsaved() {
            return;
        }
        let then = match self.saving.take() {
            Some(Saving::Writing(then)) => then,
            _ => None,
        };
        self.write_file(false, then);
    }

    /// Saves the file being edited, then leaves as asked.
    pub fn save_and_leave(&mut self) {
        if let Some(Saving::Asking(leave)) = self.saving.take() {
            self.write_file(false, Some(leave));
        }
    }

    /// Drops the unsaved edits, then leaves as asked.
    pub fn discard_and_leave(&mut self, tx: &mut Tx) {
        if let Some(Saving::Asking(leave)) = self.saving.take() {
            self.discard_edits();
            self.leave(leave, tx);
        }
    }

    /// Writes the edits over the file that changed on disk, then leaves if asked to.
    pub fn overwrite_file(&mut self) {
        if let Some(Saving::Changed(then)) = self.saving.take() {
            self.write_file(true, then);
        }
    }

    /// Drops the edits for what the file holds on disk, then leaves if asked to.
    pub fn reload_file(&mut self, tx: &mut Tx) {
        if let Some(Saving::Changed(then)) = self.saving.take() {
            self.discard_edits();
            if let Some(leave) = then {
                self.leave(leave, tx);
            }
        }
    }

    /// Stays on the file being edited, selecting it in the file tree again.
    pub fn stay(&mut self) {
        self.saving = None;
        if let Some(path) = self.browser.path().map(str::to_owned) {
            self.browser.tree.select(&path);
        }
    }

    /// Takes how a save ended.
    pub fn saved(&mut self, written: Result<(), Unsaved>, tx: &mut Tx) {
        let then = match self.saving.take() {
            Some(Saving::Writing(then)) => then,
            other => {
                self.saving = other;
                None
            }
        };
        match written {
            Ok(()) => {
                if let Some(leave) = then {
                    self.leave(leave, tx);
                }
            }
            Err(Unsaved::Changed) => self.saving = Some(Saving::Changed(then)),
            Err(Unsaved::Failed(message)) => self.action_failure = Some(ActionFailure { action: "Save", message }),
        }
    }

    fn write_file(&mut self, overwrite: bool, then: Option<Leave>) {
        let Some(repo) = &self.repo else { return };
        self.browser.save(repo, overwrite);
        self.saving = Some(Saving::Writing(then));
    }

    fn discard_edits(&mut self) {
        if let Some(repo) = &self.repo {
            self.browser.discard(repo);
        }
    }

    fn leave(&mut self, leave: Leave, tx: &mut Tx) {
        match leave {
            Leave::Close => self.close_browser(),
            Leave::Changes => self.set_file_changes(true),
            Leave::Show(path, reveal) => self.browse(path, reveal, tx),
            Leave::Visit(forward) => self.browse_visit(forward),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use rune_kit::diff::{LineRef, Side};

    use super::*;
    use crate::app::tests::state;

    fn editing(text: &str) -> Editing {
        Editing::new("a.txt".to_owned(), Text::from_bytes(text.as_bytes().to_vec()).unwrap())
    }

    fn read(text: &str) -> Text {
        Text::from_bytes(text.as_bytes().to_vec()).unwrap()
    }

    #[test]
    fn edits_text_files_only() {
        assert_eq!(Text::from_bytes(b"a\r\nb\r\n".to_vec()), Some(Text { text: "a\nb\n".to_owned(), crlf: true }));
        assert_eq!(Text::from_bytes(b"a\r\nb\n".to_vec()), None);
        assert_eq!(Text::from_bytes(b"a\0b".to_vec()), None);
        assert_eq!(Text::from_bytes(vec![0xff, b'a']), None);
        assert_eq!(Text::from_bytes(vec![b'a'; EDITABLE_BYTES + 1]), None);
    }

    #[test]
    fn saves_with_the_file_s_line_breaks_and_final_newline() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        for original in ["one\r\ntwo", "one\ntwo\n"] {
            fs::write(&file, original).unwrap();
            let mut editing = Editing::new("a.txt".to_owned(), Text::from_bytes(fs::read(&file).unwrap()).unwrap());
            editing.text.replace_text(editing.text.text.replace("two", "2"));
            editing.save(false).write(&file).unwrap();
            assert_eq!(fs::read_to_string(&file).unwrap(), original.replace("two", "2"));
        }
    }

    #[test]
    fn refuses_to_save_over_a_file_changed_on_disk_unless_told_to() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        fs::write(&file, "one\n").unwrap();
        let mut editing = editing("one\n");
        editing.text.replace_text("mine\n");
        fs::write(&file, "theirs\n").unwrap();

        assert_eq!(editing.save(false).write(&file), Err(Unsaved::Changed));
        editing.save(true).write(&file).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "mine\n");
    }

    #[test]
    fn follows_the_disk_without_unsaved_edits_and_flags_it_with_them() {
        let mut editing = editing("one\ntwo\n");
        editing.text.set_caret(4);
        editing.reread(read("one\nTWO\n"));
        assert_eq!((editing.text.text.as_str(), editing.text.focus), ("one\nTWO\n", 4));

        editing.text.replace_text("mine\n");
        editing.reread(read("theirs\n"));
        assert!(editing.disk_changed && editing.unsaved());
        assert_eq!(editing.text.text, "mine\n");

        editing.reread(read("one\nTWO\n"));
        assert!(!editing.disk_changed);
    }

    /// Polls `state` until `done` holds of it, or gives up.
    fn settle(state: &mut State, done: impl Fn(&State) -> bool) {
        let latest = Instant::now() + Duration::from_secs(10);
        while !done(state) {
            assert!(Instant::now() < latest, "never settled");
            state.poll(0.0, &mut Tx::default());
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn saving_over_a_file_an_agent_changed_asks_then_overwrites_and_leaves() {
        let (fixture, mut state) = state();
        fixture.commit("a.txt", "one\n", "first");
        state.browse("a.txt".to_owned(), None, &mut Tx::default());
        settle(&mut state, |s| s.browser.editing.is_some());

        state.browser.edited_text().replace_text("mine\n");
        fixture.write("a.txt", "theirs\n");
        state.browser.reload(&fixture.repo);
        settle(&mut state, |s| s.browser.editing.as_ref().is_some_and(|editing| editing.disk_changed));
        assert_eq!(state.browser.edited_text().text, "mine\n");

        state.close_browser();
        state.save_and_leave();
        settle(&mut state, |s| s.saving == Some(Saving::Changed(Some(Leave::Close))));
        state.overwrite_file();
        settle(&mut state, |s| !s.browser.open);
        assert_eq!(fs::read_to_string(fixture.repo.root().join("a.txt")).unwrap(), "mine\n");
    }

    #[test]
    fn opens_with_the_caret_on_the_selected_line() {
        let (fixture, mut state) = state();
        fixture.commit("a.txt", "one\ntwo\nthree\n", "first");
        let lines = LineRange::line(0, LineRef::new(Side::New, 3));
        state.browse("a.txt".to_owned(), Some(lines), &mut Tx::default());
        settle(&mut state, |s| s.browser.editing.is_some());
        assert_eq!(state.browser.edited_text().focus, "one\ntwo\n".len());
    }

    #[test]
    fn its_own_save_read_back_is_no_change() {
        let mut editing = editing("one\n");
        editing.text.replace_text("two\n");
        let save = editing.save(false);
        editing.saved(save.text);
        editing.reread(read("two\n"));
        assert!(!editing.unsaved() && !editing.disk_changed);
    }
}
