//! The window: a bar to pick what to review, the lists behind that choice, and the diff.

use rune::{Chrome, ChromeInsets, Color, Cx, El, Icon, ScrollSpec, Span, TextEdit, TextStyle, Tx, col, el, icon, row, text};
use rune::{Key, KeyEvent, Mods};
use rune_kit::diff::{Annotation, DiffMode, DiffView, FoldRow};
use rune_kit::{Badge, Button, CodeEditor, ButtonVariant, Checkbox, ControlSize, Dialog, FileNode, IconButton, IconButtonVariant, Kit, Menu, MenuItem, RadioGroup, RadioItem, SegmentedControl, Spinner, TextArea, TextInput, Toast, ToastRegion, Tree, TreeItem, TreeModel, TreeStyle, root};

use crate::action::{Action, Integration, Stashed};
use crate::browse::{BROWSED, BROWSED_SCROLL, EDITED_SCROLL};
use crate::app::{APPLICATION, BROWSE_FILES, COMMENTS, COMMIT, COPY, Command, DELETE, DRAFT_NOTE, FETCH, FILE_PICKER, FIND, KEYS, Kind, MERGE, OPEN, PALETTE, Pick, SAVE, SWITCH_BRANCH, PULL, PULL_REQUEST, PUSH, PullRequestOffer, State, Target, copy_label, key_label};
use crate::comments::{Comment, Group};
use crate::editing::{Editing, Saving};
use crate::find::{self, Step};
use crate::gh::{PullRequest, Status, Verdict};
use crate::menu::{Row, RowAction};
use crate::open::{Choice, tilde};
use crate::overview::{CommitPlan, Entry, LineCounts, Operation};
use crate::review::Review;
use crate::switcher::BranchChoice;

/// How many times faster than Rune's defaults every animation runs.
const ANIMATION_SPEED: f32 = 4.0;
const BAR_HEIGHT: f32 = 48.0;
const BAR_PADDING: f32 = 16.0;
/// The macOS window buttons, centred in the bar and as far in as its first control.
pub const TRAFFIC_LIGHTS: (f32, f32) = (BAR_PADDING, (BAR_HEIGHT - Chrome::TRAFFIC_LIGHT) / 2.0);
/// The page showing between the sheets, and around them.
const SHEET_GAP: f32 = 8.0;
const PANEL_HEIGHT: f32 = 200.0;
const DRAFT_ROWS: (usize, usize) = (3, 12);
const COMMIT_ROWS: usize = 4;
const CONFIRM_WIDTH: f32 = 400.0;
const UNDONE: &str = "This can't be undone.";
const COMMIT_WIDTH: f32 = 800.0;
const COMMIT_SUMMARY_WIDTH: f32 = 180.0;
const FAILURE_WIDTH: f32 = 640.0;
/// The most height git's output takes in a dialog before it scrolls.
const FAILURE_MAX_HEIGHT: f32 = 320.0;
/// Dialogs whose rows are picked with the keyboard: the palette, the open dialog and the branch
/// switcher.
const PICKER_WIDTH: f32 = 560.0;
const PICKER_ROW_HEIGHT: f32 = 32.0;
const PICKER_MARKER_WIDTH: f32 = 12.0;
/// The most height a dialog's list takes before it scrolls: ten picker rows.
const DIALOG_LIST_MAX_HEIGHT: f32 = 10.0 * (PICKER_ROW_HEIGHT + 2.0);
/// The most width a list entry's detail takes from its title.
const DETAIL_MAX_WIDTH: f32 = 240.0;
/// The most width where a folder is takes from its name.
const PLACE_MAX_WIDTH: f32 = 360.0;
/// The most width the repository's name and its branch each take from the bar.
const HEAD_MAX_WIDTH: f32 = 160.0;
const REMOTE_NAME_WIDTH: f32 = 140.0;
/// The most width a pull request's number and title take from the list's header.
const PULL_REQUEST_MAX_WIDTH: f32 = 200.0;
const KEYS_COLUMN_WIDTH: f32 = 332.0;
const KEYS_COLUMN_GAP: f32 = 24.0;
const KEY_ROW_HEIGHT: f32 = 28.0;
/// The review showing around the file overlay.
const BROWSE_MARGIN: f32 = 24.0;
/// How far into the file overlay its picker sits.
const FILE_PICKER_TOP: f32 = 8.0;
const FILE_PICKER_WIDTH: f32 = 640.0;
const FILE_TREE_WIDTH: f32 = 280.0;
const FIND_WIDTH: f32 = 280.0;
/// Wide enough for "No matches", so the card keeps its width as the count changes.
const FIND_COUNT_WIDTH: f32 = 80.0;
/// The file overlay's toolbar, above the line under it.
const BROWSE_BAR_HEIGHT: f32 = 36.0;
/// Grows far more than a tree row's empty label, so the row's own content sits at its start.
const PUSH_RIGHT: f32 = 10_000.0;
const ROW_MENU_WIDTH: f32 = 260.0;

/// Two points compared, neither leading to the other.
static COMPARED: Icon = Icon {
    name: "hunk-compared",
    view: 16.0,
    body: r#"<path d="M2.5 5H13M10.5 2.5L13 5L10.5 7.5M13.5 11H3M5.5 8.5L3 11L5.5 13.5" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// Committing: a commit's dot on its line.
static COMMIT_ICON: Icon = Icon {
    name: "hunk-commit",
    view: 16.0,
    body: r#"<circle cx="8" cy="8" r="2.75" stroke="currentColor" stroke-width="1.5" fill="none"/><path d="M1.5 8H5.25M10.75 8H14.5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>"#,
};

/// A pull request: a branch's line coming back into another, the arrow pointing at it.
static PULL_REQUEST_ICON: Icon = Icon {
    name: "hunk-pull-request",
    view: 16.0,
    body: r#"<circle cx="4" cy="3.5" r="1.75" stroke="currentColor" stroke-width="1.5" fill="none"/><circle cx="4" cy="12.5" r="1.75" stroke="currentColor" stroke-width="1.5" fill="none"/><circle cx="12" cy="12.5" r="1.75" stroke="currentColor" stroke-width="1.5" fill="none"/><path d="M4 5.25V10.75M12 10.75V5.5C12 4.4 11.1 3.5 10 3.5H7.5M9 2L7.5 3.5L9 5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

/// A draft pull request: the open one's line still dotted, not yet drawn back.
static DRAFT_PULL_REQUEST_ICON: Icon = Icon {
    name: "hunk-pull-request-draft",
    view: 16.0,
    body: r#"<circle cx="4" cy="3.5" r="1.75" stroke="currentColor" stroke-width="1.5" fill="none"/><circle cx="4" cy="12.5" r="1.75" stroke="currentColor" stroke-width="1.5" fill="none"/><circle cx="12" cy="12.5" r="1.75" stroke="currentColor" stroke-width="1.5" fill="none"/><path d="M4 5.25V10.75M12 9.25V8M12 5.75V4.5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" fill="none"/>"#,
};

/// A merged pull request: a branch's line joined into another.
static MERGED_PULL_REQUEST_ICON: Icon = Icon {
    name: "hunk-pull-request-merged",
    view: 16.0,
    body: r#"<circle cx="4" cy="3.5" r="1.75" stroke="currentColor" stroke-width="1.5" fill="none"/><circle cx="4" cy="12.5" r="1.75" stroke="currentColor" stroke-width="1.5" fill="none"/><circle cx="12" cy="9" r="1.75" stroke="currentColor" stroke-width="1.5" fill="none"/><path d="M4 5.25V10.75M4 5.25C4 7.5 6.5 9 10.25 9" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

/// A closed pull request: the open one's arrow crossed out.
static CLOSED_PULL_REQUEST_ICON: Icon = Icon {
    name: "hunk-pull-request-closed",
    view: 16.0,
    body: r#"<circle cx="4" cy="3.5" r="1.75" stroke="currentColor" stroke-width="1.5" fill="none"/><circle cx="4" cy="12.5" r="1.75" stroke="currentColor" stroke-width="1.5" fill="none"/><circle cx="12" cy="12.5" r="1.75" stroke="currentColor" stroke-width="1.5" fill="none"/><path d="M4 5.25V10.75M12 10.75V7.75M10.25 2.25L13.75 5.75M13.75 2.25L10.25 5.75" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" fill="none"/>"#,
};

/// Pulling: down onto a base.
static PULL_ICON: Icon = Icon {
    name: "hunk-pull",
    view: 16.0,
    body: r#"<path d="M8 2V10.5M4.5 7L8 10.5L11.5 7M3 13.75H13" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

/// Pushing: up off a base.
static PUSH_ICON: Icon = Icon {
    name: "hunk-push",
    view: 16.0,
    body: r#"<path d="M8 13.75V5.25M4.5 8.75L8 5.25L11.5 8.75M3 2H13" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

/// Comments: a speech bubble.
static COMMENTS_ICON: Icon = Icon {
    name: "hunk-comments",
    view: 16.0,
    body: r#"<path d="M2.5 3.5C2.5 2.95 2.95 2.5 3.5 2.5H12.5C13.05 2.5 13.5 2.95 13.5 3.5V10C13.5 10.55 13.05 11 12.5 11H7L4.5 13.5V11H3.5C2.95 11 2.5 10.55 2.5 10V3.5Z" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" fill="none"/>"#,
};

/// The keys: a question in a circle.
static KEYS_ICON: Icon = Icon {
    name: "hunk-keys",
    view: 16.0,
    body: r#"<circle cx="8" cy="8" r="6.25" stroke="currentColor" stroke-width="1.5" fill="none"/><path d="M6.25 6.25C6.25 5.25 7 4.5 8 4.5C9 4.5 9.75 5.25 9.75 6.15C9.75 7.5 8 7.6 8 9" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/><circle cx="8" cy="11.5" r="0.9" fill="currentColor"/>"#,
};

/// More actions: three dots.
static MORE_ICON: Icon = Icon {
    name: "hunk-more",
    view: 16.0,
    body: r#"<circle cx="3.5" cy="8" r="1.25" fill="currentColor"/><circle cx="8" cy="8" r="1.25" fill="currentColor"/><circle cx="12.5" cy="8" r="1.25" fill="currentColor"/>"#,
};

/// Resolving: a check in a circle.
static RESOLVE_ICON: Icon = Icon {
    name: "hunk-resolve",
    view: 16.0,
    body: r#"<circle cx="8" cy="8" r="6.25" stroke="currentColor" stroke-width="1.5" fill="none"/><path d="M5.25 8.25L7.25 10.25L10.75 6.25" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

/// Deleting: a bin with its lid.
static DELETE_ICON: Icon = Icon {
    name: "hunk-delete",
    view: 16.0,
    body: r#"<path d="M2.5 4H13.5M6.25 4V2.5H9.75V4M4 4L4.75 13.5H11.25L12 4M6.75 6.75V10.75M9.25 6.75V10.75" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

/// Full screen: the four corners of a frame.
static FULL_SCREEN_ICON: Icon = Icon {
    name: "hunk-full-screen",
    view: 16.0,
    body: r#"<path d="M2.5 6V2.5H6M10 2.5H13.5V6M13.5 10V13.5H10M6 13.5H2.5V10" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

/// Going back: an arrow to the left.
static BACK_ICON: Icon = Icon {
    name: "hunk-back",
    view: 16.0,
    body: r#"<path d="M13 8H3M7 4L3 8L7 12" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

/// Going forward: an arrow to the right.
static FORWARD_ICON: Icon = Icon {
    name: "hunk-forward",
    view: 16.0,
    body: r#"<path d="M3 8H13M9 4L13 8L9 12" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

/// The file tree: a panel on the left of a frame.
static FILE_TREE_ICON: Icon = Icon {
    name: "hunk-file-tree",
    view: 16.0,
    body: r#"<rect x="2" y="2.75" width="12" height="10.5" rx="1.5" stroke="currentColor" stroke-width="1.5" fill="none"/><path d="M6.25 2.75V13.25" stroke="currentColor" stroke-width="1.5"/>"#,
};

/// A file's changes: a plus over a minus.
static CHANGES_ICON: Icon = Icon {
    name: "hunk-changes",
    view: 16.0,
    body: r#"<path d="M8 2.5V8.5M5 5.5H11M5 12H11" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" fill="none"/>"#,
};

/// Where a comment card sits, which decides what it repeats of its surroundings.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CardPlace {
    /// Under its line in a diff.
    Line,
    /// Above a diff that has nowhere to show it, so it quotes its code.
    AboveDiff,
    /// Under its snippet on the comments page, whose header says where it is.
    Snippet,
}

/// Which text a comment field writes to and what its buttons do.
#[derive(Clone, Copy)]
struct Writing {
    text: for<'a> fn(&'a mut State) -> &'a mut TextEdit,
    save_label: &'static str,
    save: fn(&mut State),
    cancel: fn(&mut State),
}

const NEW_COMMENT: Writing = Writing { text: |s| &mut s.draft_text, save_label: "Comment", save: State::submit_draft, cancel: State::cancel_draft };
const EDITED_COMMENT: Writing = Writing { text: |s| &mut s.edit_text, save_label: "Save", save: State::submit_edit, cancel: State::cancel_edit };

/// Text on one line that gives way to what sits beside it, whole in a tooltip when cut.
fn one_line(line: String) -> El {
    text(line.clone()).truncate().shrink().min_w(0.0).help_when_truncated(line)
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    cx.time_scale(ANIMATION_SPEED);
    let k = Kit::neutral(cx.system_dark());
    let insets = cx.chrome_insets();
    let mut overlays = Vec::new();
    // Under everything, as it fills the window.
    browse_overlay(s, &k, insets, &mut overlays);
    // In the overlay, the card is part of it, as its panel is modal.
    overlays.extend(find_card(s, &k).filter(|_| !s.browser.open));
    file_picker(s, &k, insets, &mut overlays);
    // Under the confirm for removing a remote.
    remotes_dialog(s, &k, &mut overlays);
    // Under the confirm for aborting.
    merge_dialog(s, &k, &mut overlays);
    edits_dialog(s, &k, &mut overlays);
    delete_dialog(s, &k, &mut overlays);
    delete_group_dialog(s, &k, &mut overlays);
    action_dialog(s, &k, &mut overlays);
    commit_dialog(s, &k, &mut overlays);
    review_dialog(s, &k, &mut overlays);
    stash_dialog(s, &k, &mut overlays);
    failure_dialog(s, &k, &mut overlays);
    row_menu(s, &k, &mut overlays);
    palette_dialog(s, &k, &mut overlays);
    open_dialog(s, &k, &mut overlays);
    branch_dialog(s, &k, &mut overlays);
    entry_picker(s, &k, &mut overlays);
    keys_dialog(s, &k, &mut overlays);
    outcome_toast(s, &k, &mut overlays);
    if !s.has_repository() {
        // A strip to drag the window by, clear of its buttons.
        let strip = (controls_height(insets) > 0.0).then(|| row().key("drag").w_full().h(BAR_HEIGHT - SHEET_GAP).window_drag());
        return root(col().fill(k.c.page).padding(SHEET_GAP).pt(SHEET_GAP + insets.top).children(strip).child(welcome(s, &k)), overlays);
    }
    let sheets = col().w_full().grow(1.0).min_h(0.0).px(SHEET_GAP).pb(SHEET_GAP).gap(SHEET_GAP);
    let sheets = if s.showing_comments { sheets.child(comment_groups(s, &k)).child(comments_page(s, &k)) } else { sheets.child(panel(s, &k)).child(main(s, &k)) };
    root(col().fill(k.c.page).pt(insets.top).child(bar(s, &k, insets)).child(sheets), overlays)
}

/// The way to a repository, without one on screen, and the way to make the folder opened one.
fn welcome(s: &State, k: &Kit) -> El {
    let open = Button::new("Open a repository").shortcut(key_label(OPEN)).on_press(State::open_opener);
    let content = match &s.not_repository {
        Some(folder) => {
            let buttons = row().gap(8.0).child(Button::new("Initialise repository").on_press(State::init_folder).build(k)).child(open.variant(ButtonVariant::Ghost).build(k));
            let said = text(format!("{} isn't in a Git repository.", tilde(folder))).font(k.ty.ui_medium).color(k.c.text_base).wrap_anywhere();
            col().w_full().items_center().gap(16.0).child(said).child(buttons)
        }
        None => col().items_center().gap(8.0).child(open.build(k)).child(text(key_label(OPEN)).font(k.ty.ui).color(k.c.text_faint)),
    };
    sheet(k, col().key("welcome").w_full().grow(1.0).center().padding(32.0).child(content))
}

/// How far down the window's own buttons reach where they sit over the content, as the macOS
/// traffic lights do: the bar's height, or nothing.
fn controls_height(insets: ChromeInsets) -> f32 {
    if insets.leading > 0.0 || insets.trailing > 0.0 { BAR_HEIGHT } else { 0.0 }
}

/// `content` on a sheet of its own, apart from the page and the other sheets.
fn sheet(k: &Kit, content: El) -> El {
    content.fill(k.c.bg_base).border(1.0, k.c.border_base).radius(k.radius.lg).clip_rounded(k.radius.lg)
}

fn bar(s: &State, k: &Kit, insets: ChromeInsets) -> El {
    let selected = Kind::ALL.iter().position(|kind| *kind == s.kind).filter(|_| !s.showing_comments);
    let kinds = SegmentedControl::new(&Kind::ALL.map(Kind::label), selected).fit().on_pick(|s: &mut State, i, _: &mut Tx| s.select_kind(Kind::ALL[i]));

    let open = s.comments.open().len();
    let comments_help = match open {
        _ if s.showing_comments => format!("Back to {}", s.kind.label()),
        0 => "Comments".to_owned(),
        n => format!("Comments, {n} open"),
    };
    let comments = BarButton::new(&COMMENTS_ICON, comments_help).count((open > 0).then(|| open.to_string())).pressed(s.showing_comments);
    // The key only opens the page.
    let comments = if s.showing_comments { comments } else { comments.shortcut(COMMENTS) };
    let comments = comments.build(k, |s, _| s.toggle_comments());
    let staged = s.overview.staged_files();
    let commit_help = match staged {
        _ if s.overview.operation.is_some() => "Continue or abort the merge or rebase first".to_owned(),
        _ if !s.overview.conflicted().is_empty() => "Settle the conflicts first".to_owned(),
        _ if s.overview.files.is_empty() => "Empty commit".to_owned(),
        0 => "Commit everything".to_owned(),
        n => format!("Commit {}", plural(n, "staged file")),
    };
    let commit = BarButton::new(&COMMIT_ICON, commit_help).count((staged > 0).then(|| staged.to_string())).shortcut(COMMIT).disabled(!s.can_start_commit());
    let commit = commit.build(k, |s, _| s.start_commit());
    let behind = s.overview.upstream.map_or(0, |upstream| upstream.behind);
    let ahead = s.overview.upstream.map_or(0, |upstream| upstream.ahead);
    // Both count or neither, so one count doesn't widen its button alone.
    let counted = |commits: u32| (ahead > 0 || behind > 0).then(|| commits.to_string());
    let moving = |label: &str, commits: u32, way: &str| match commits {
        0 => label.to_owned(),
        n => format!("{label}, {} to {way}", plural(n as usize, "commit")),
    };
    let pull = BarButton::new(&PULL_ICON, moving("Pull", behind, "get")).count(counted(behind)).shortcut(PULL).disabled(s.running.is_some());
    let pull = pull.build(k, |s, _| s.run(Action::Pull));
    let push = BarButton::new(&PUSH_ICON, moving("Push", ahead, "send")).count(counted(ahead)).shortcut(PUSH).disabled(!s.can_push());
    let push = push.build(k, |s, _| s.run(Action::Push));
    let find = BarButton::new(&rune_kit::glyphs::SEARCH, "Find".to_owned()).shortcut(FIND).pressed(s.finding).build(k, |s, _| s.toggle_find());
    let keys = BarButton::new(&KEYS_ICON, "Keyboard shortcuts".to_owned()).shortcut(KEYS).muted(true).build(k, |s, _| s.open_keys());

    let repository = head_button(s.repo_name(), "Open another repository", OPEN).disabled(!s.can_open()).on_press(State::open_opener);
    let branch = head_button(s.overview.head.clone(), "Switch branch", SWITCH_BRANCH).variant(ButtonVariant::GhostMuted).on_press(State::open_switcher);

    row()
        .key("bar")
        .w_full()
        .h(BAR_HEIGHT)
        .pl(BAR_PADDING + insets.leading)
        .pr(BAR_PADDING + insets.trailing)
        .window_drag()
        .gap(12.0)
        .items_center()
        .child(repository.build(k).key("repository").max_w(HEAD_MAX_WIDTH).min_w(0.0))
        .child(branch.build(k).key("branch").max_w(HEAD_MAX_WIDTH).min_w(0.0))
        .child(kinds.build(k))
        .child(row().grow(1.0))
        .children(s.running.map(|action| progress(k, action)))
        .children(s.overview.operation.as_ref().map(|operation| operation_button(s, k, operation)))
        .child(find.key("find"))
        .child(comments.key("comments"))
        .children(s.head_pull_request().map(|found| head_pull_request(k, found)))
        .child(commit.key("commit"))
        .child(pull.key("pull"))
        .child(push.key("push"))
        .child(keys.key("keys"))
}

/// A button of the bar: an icon, with a count beside it when there is something to count.
struct BarButton {
    glyph: &'static Icon,
    /// What it does or what it counts, as its tooltip says.
    help: String,
    count: Option<String>,
    shortcut: Option<&'static str>,
    muted: bool,
    pressed: Option<bool>,
    disabled: bool,
}

impl BarButton {
    fn new(glyph: &'static Icon, help: String) -> BarButton {
        BarButton { glyph, help, count: None, shortcut: None, muted: false, pressed: None, disabled: false }
    }

    fn count(self, count: Option<String>) -> BarButton {
        BarButton { count, ..self }
    }

    fn shortcut(self, shortcut: &'static str) -> BarButton {
        BarButton { shortcut: Some(shortcut), ..self }
    }

    fn muted(self, muted: bool) -> BarButton {
        BarButton { muted, ..self }
    }

    fn pressed(self, pressed: bool) -> BarButton {
        BarButton { pressed: Some(pressed), ..self }
    }

    fn disabled(self, disabled: bool) -> BarButton {
        BarButton { disabled, ..self }
    }

    fn build(self, k: &Kit, press: impl Fn(&mut State, &mut Tx) + 'static) -> El {
        let Some(count) = self.count else {
            let variant = if self.muted { IconButtonVariant::GhostMuted } else { IconButtonVariant::Ghost };
            let button = IconButton::new(self.glyph).variant(variant).label(self.help.clone()).help(self.help).disabled(self.disabled);
            let button = match self.pressed {
                Some(pressed) => button.pressed(pressed),
                None => button,
            };
            let button = match self.shortcut {
                Some(shortcut) => button.shortcut(key_label(shortcut)),
                None => button,
            };
            return button.on_press_tx(press).build(k);
        };
        let variant = if self.muted { ButtonVariant::GhostMuted } else { ButtonVariant::Ghost };
        let button = Button::new(self.help.clone()).icon(self.glyph).variant(variant).help(self.help).disabled(self.disabled);
        let button = match self.pressed {
            Some(pressed) => button.pressed(pressed),
            None => button,
        };
        let button = match self.shortcut {
            Some(shortcut) => button.shortcut(key_label(shortcut)),
            None => button,
        };
        button.label_with(move |font, ink| text(count).font(font).color(ink)).on_press_tx(press).build(k)
    }
}

/// The merge or rebase that stopped, in the warning colour as it holds up committing, opening
/// the merge dialog.
fn operation_button(s: &State, k: &Kit, operation: &Operation) -> El {
    let label = match (operation, s.overview.conflicted().len()) {
        (Operation::Merge { .. }, 0) => "Merging".to_owned(),
        (Operation::Rebase { .. }, 0) => "Rebasing".to_owned(),
        (Operation::Merge { .. }, n) => format!("Merging, {}", plural(n, "conflict")),
        (Operation::Rebase { .. }, n) => format!("Rebasing, {}", plural(n, "conflict")),
    };
    let ink = k.c.warning.fg;
    let button = Button::new(label.clone()).variant(ButtonVariant::Ghost).help(underway(s, operation)).shortcut(key_label(MERGE));
    button.label_with(move |font, _| one_line(label).font(font).color(ink)).on_press(State::open_merger).build(k).key("operation")
}

/// What the merge or rebase that stopped is doing, for people.
fn underway(s: &State, operation: &Operation) -> String {
    match operation {
        Operation::Merge { branch } => format!("Merging {branch} into {}", s.overview.head),
        Operation::Rebase { branch, onto, step, steps } => format!("Rebasing {branch} onto {onto}, commit {step} of {steps}"),
    }
}

/// The current branch's pull request, by its number, its icon saying where it stands. Only an
/// open one asks for attention.
fn head_pull_request(k: &Kit, found: &PullRequest) -> El {
    let glyph = match found.status {
        Status::Open => &PULL_REQUEST_ICON,
        Status::Draft => &DRAFT_PULL_REQUEST_ICON,
        Status::Merged => &MERGED_PULL_REQUEST_ICON,
        Status::Closed => &CLOSED_PULL_REQUEST_ICON,
    };
    let help = format!("Pull request #{} ({}): {}", found.number, found.status.label(), found.title);
    let button = BarButton::new(glyph, help).count(Some(format!("#{}", found.number))).shortcut(PULL_REQUEST).muted(found.status != Status::Open);
    button.build(k, |s, tx| s.open_head_pull_request(tx)).key("head-pull-request")
}

/// `count` of `noun`, which takes an s for more than one.
fn plural(count: usize, noun: &str) -> String {
    match count {
        1 => format!("1 {noun}"),
        n => format!("{n} {noun}s"),
    }
}

/// A button in the bar naming what is on screen, cut to fit.
fn head_button(name: String, help: &str, shortcut: &str) -> Button {
    Button::new(name.clone()).variant(ButtonVariant::Ghost).label_with(move |font, ink| one_line(name).font(font).color(ink)).help(help).shortcut(key_label(shortcut))
}

/// Says that `action` is running.
fn progress(k: &Kit, action: &str) -> El {
    row().gap(8.0).items_center().child(Spinner::new().size(14.0).build(k)).child(text(format!("{action}…")).font(k.ty.ui).color(k.c.text_muted))
}

/// The list to pick from, or what is staged when the kind has no list, beside the files of the
/// review.
fn panel(s: &State, k: &Kit) -> El {
    let panel = sheet(k, row().key("panel").w_full().h(PANEL_HEIGHT));
    panel.child(if s.kind.has_list() { entries(s, k) } else { staged(s, k) }).child(files(s, k))
}

/// What a commit would take, and the way to unstage it.
fn staged(s: &State, k: &Kit) -> El {
    let column = col().key("staged-column").grow(1.0).min_w(0.0).h_full().padding(8.0).gap(4.0);
    let header = list_header(k, format!("Staged ({})", s.overview.staged_files()))
        .child(small_button("Unstage all").disabled(!s.can_unstage_all()).on_press(|s: &mut State| s.run(Action::UnstageAll)).build(k));
    if s.staged.is_empty() {
        return column.child(header).child(muted(k, "Nothing staged"));
    }
    let (kit, idle) = (k.clone(), s.running.is_none());
    let tree = file_tree(k, |s| &s.staged, |s| &mut s.staged, Row::Staged, move |node, item| {
        item.trailing(row_action(&kit, "Unstage", idle, &node.path, |s, path| s.run(Action::Unstage(s.unstageable_in(path)))))
    });
    let tree = tree.name("Staged files").on_select(|s: &mut State, path, tx| s.scroll_to_staged(path, tx));
    column.child(header).child(tree.build(s, k).grow(1.0).min_h(0.0))
}

fn entries(s: &State, k: &Kit) -> El {
    let column = col().key("entries").grow(1.0).min_w(0.0).h_full().padding(8.0).gap(4.0).children(branches_header(s, k));
    if s.list.is_empty() {
        return column.child(text(format!("No {}", s.kind.label().to_lowercase())).font(k.ty.ui).color(k.c.text_muted));
    }
    let (kit, kind) = (k.clone(), s.kind);
    let list = Tree::new(|s: &State| &s.list, |s: &mut State| &mut s.list, |entry: &Entry| entry.title.as_str())
        .name(s.kind.label())
        .row(move |entry, _| {
            // Ours rather than the item's label, which takes all the room the row leaves.
            let title = one_line(entry.title.clone()).font(kit.ty.ui).color(kit.c.text_base);
            let detail = text(entry.detail.clone()).font(kit.ty.ui).color(kit.c.text_faint);
            let more = more_button(&kit, Row::Entry(kind, entry.id.clone()));
            TreeItem::new(String::new()).trailing(title).trailing(detail).trailing(el().grow(PUSH_RIGHT)).trailing(more)
        })
        .on_select(|s: &mut State, _, _| s.show_selected())
        .on_open(|s: &mut State, id, _| s.open_entry(id))
        .on_menu(move |s: &mut State, id, at, _| s.open_row_menu(Row::Entry(kind, id.to_owned()), (at.x, at.y)));
    column.child(list.build(s, k).grow(1.0).min_h(0.0))
}

/// What sits above the list of branches: the current one, and the pull request of the one under
/// review.
fn branches_header(s: &State, k: &Kit) -> Option<El> {
    (s.kind == Kind::Branches).then(|| list_header(k, format!("On {}", s.overview.head)).children(s.pull_request_offer().map(|offer| pull_request(k, offer))))
}

/// The selected branch's pull request, or a way to create one, opening in the browser.
fn pull_request(k: &Kit, offer: PullRequestOffer) -> El {
    let existing = match offer {
        PullRequestOffer::Existing(existing) => existing,
        PullRequestOffer::New { failure, .. } => {
            let help = failure.map_or("Open the forge's form for one, in the browser".to_owned(), |failure| format!("Couldn't look for one: {failure}"));
            return small_button("Create pull request").help(help).on_press_tx(State::open_pull_request).build(k);
        }
    };
    let label = format!("#{} {}", existing.number, existing.title);
    let button = small_button(&label).label_with(move |font, ink| one_line(label).font(font).color(ink)).help(format!("Open pull request #{} in the browser", existing.number));
    let button = button.on_press_tx(State::open_pull_request).build(k).key("pull-request").max_w(PULL_REQUEST_MAX_WIDTH).min_w(0.0);
    row().gap(4.0).items_center().min_w(0.0).child(button).child(Badge::new(existing.status.label()).build(k))
}

/// A row saying `summary`, ready for buttons at its end.
fn list_header(k: &Kit, summary: String) -> El {
    row().w_full().gap(4.0).px(8.0).h(24.0).items_center().child(one_line(summary).font(k.ty.ui).color(k.c.text_muted)).child(row().grow(1.0))
}

/// The files of the review, but for those wholly staged when it is of the worktree.
fn files(s: &State, k: &Kit) -> El {
    let column = col().key("files-column").grow(1.0).min_w(0.0).h_full().padding(8.0).gap(4.0);
    let (kit, worktree, idle) = (k.clone(), !s.kind.has_list(), s.running.is_none());
    let conflicted: Vec<String> = s.overview.conflicted().into_iter().map(str::to_owned).collect();
    let tree = file_tree(k, |s| &s.files, |s| &mut s.files, Row::File, move |node, item| {
        if !worktree {
            return item;
        }
        let item = if conflicted.contains(&node.path) { item.badge("conflict") } else { item };
        item.trailing(row_action(&kit, "Stage", idle, &node.path, |s, path| s.run(Action::Stage(s.stageable_in(path)))))
    });
    let tree = tree.name("Changed files").on_select(|s: &mut State, path, tx| s.scroll_to_path(path, tx));
    let tree = tree.build(s, k).grow(1.0).min_h(0.0);
    if s.kind.has_list() {
        return column.child(tree);
    }
    let header = list_header(k, format!("Unstaged ({})", s.listed_files().count()))
        .child(small_button("Stage all").disabled(!s.can_stage_all()).on_press(|s: &mut State| s.run(Action::StageAll)).build(k));
    column.child(header).child(if s.files.is_empty() { muted(k, "Nothing unstaged") } else { tree })
}

/// A tree of files with their changed lines, `decorate` adding to each row, and each row's menu
/// for the row `row` makes of its path.
fn file_tree(
    k: &Kit,
    get: fn(&State) -> &TreeModel<FileNode<LineCounts>>,
    get_mut: fn(&mut State) -> &mut TreeModel<FileNode<LineCounts>>,
    row: fn(String) -> Row,
    decorate: impl Fn(&FileNode<LineCounts>, TreeItem) -> TreeItem + 'static,
) -> Tree<State, FileNode<LineCounts>> {
    let kit = k.clone();
    let tree = Tree::new(get, get_mut, FileNode::label).row(move |node, tree_row| {
        let item = TreeItem::file(node, tree_row);
        let item = match node.data {
            Some((added, removed)) => item.changes(added, removed),
            None => item,
        };
        decorate(node, item).trailing(more_button(&kit, row(node.path.clone())))
    });
    tree.on_menu(move |s: &mut State, path, at, _| s.open_row_menu(row(path.to_owned()), (at.x, at.y)))
}

/// The button opening `row`'s menu, under itself.
fn more_button(k: &Kit, row: Row) -> El {
    let (Row::Entry(_, id) | Row::File(id) | Row::Staged(id)) = &row;
    let scope = match row {
        Row::Entry(..) => "entry",
        Row::File(_) => "file",
        Row::Staged(_) => "staged",
    };
    // A key path splits at `/`, which branch names and paths hold.
    let key = format!("more-{scope}-{}", id.replace('/', "\\"));
    let anchor = key.clone();
    let button = IconButton::new(&MORE_ICON).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Small).label("More actions").help("More actions");
    let button = button.on_press_tx(move |_: &mut State, tx: &mut Tx| {
        let row = row.clone();
        tx.read_layout(anchor.clone(), move |s: &mut State, rect, _| {
            if let Some([x, y, _, h]) = rect {
                s.open_row_menu(row, (x, y + h));
            }
        });
    });
    button.build(k).key(key)
}

/// The menu of the row it was asked for on.
fn row_menu(s: &State, k: &Kit, overlays: &mut Vec<El>) {
    let Some(open) = &s.row_menu else { return };
    let idle = s.running.is_none();
    let mut menu = Menu::new("row-menu").at(open.at.0, open.at.1).min_width(ROW_MENU_WIDTH).open(true).on_close(State::close_row_menu);
    for action in s.row_actions(&open.row) {
        if action.destroys() {
            menu = menu.separator();
        }
        let item = MenuItem::new(action.label()).danger(action.destroys()).disabled(action.runs_git() && !idle);
        let item = match action {
            RowAction::CheckOut | RowAction::Apply => item.shortcut("Double-click"),
            RowAction::DeleteBranch | RowAction::Drop => item.shortcut(key_label(DELETE)),
            _ => item,
        };
        let row = open.row.clone();
        menu = menu.item(item.on_select_tx(move |s: &mut State, tx: &mut Tx| s.act_on_row(&row, &action, tx)));
    }
    menu.build(k, overlays);
}

/// A button on the file list's row for `path`, a file or a folder, doing `act` to it.
fn row_action(k: &Kit, label: &str, idle: bool, path: &str, act: fn(&mut State, &str)) -> El {
    let path = path.to_owned();
    let button = Button::new(label).variant(ButtonVariant::GhostMuted).control_size(ControlSize::Small).disabled(!idle);
    button.on_press(move |s: &mut State| act(s, &path)).build(k)
}

fn muted(k: &Kit, line: &str) -> El {
    text(line.to_owned()).font(k.ty.ui).color(k.c.text_muted).px(8.0)
}

fn main(s: &State, k: &Kit) -> El {
    let area = sheet(k, col().key("main").w_full().grow(1.0).min_h(0.0));
    if let Some(error) = &s.error {
        return area.center().padding(16.0).child(text(error.clone()).font(k.ty.ui).color(k.c.text_muted).wrap_anywhere());
    }
    let watch_error = s.watch_error.as_ref().map(|error| format!("Changes won't show up by themselves, so run Refresh from the palette ({}). {error}", key_label(PALETTE)));
    let area = area
        .child(diff_status(s, k))
        .children(s.comments.error.as_ref().map(|error| error_line(k, error)))
        .children(watch_error.as_ref().map(|error| error_line(k, error)))
        .children(s.draft_unplaced().then(|| note(k, composer(s, k))))
        .children(s.unplaced_comment().map(|comment| note(k, comment_card(s, k, comment, CardPlace::AboveDiff))));
    if s.diff.files().is_empty() {
        return area.child(col().w_full().grow(1.0).center().child(text("Nothing to review").font(k.ty.ui).color(k.c.text_muted)));
    }
    let (annotation_kit, header_kit) = (k.clone(), k.clone());
    let diff = DiffView::new(|s: &State| &s.diff, |s: &mut State| &mut s.diff)
        .fold_row(FoldRow::LineInfo)
        .on_visible_file(State::follow_visible_file)
        .on_comment(|s: &mut State, lines, _| s.compose_on_lines(lines))
        .annotation(move |s: &State, annotation: &Annotation| annotated(s, &annotation_kit, annotation))
        .header_actions(move |s: &State, file| file_actions(s, &header_kit, file));
    area.child(diff.build(s, k))
}

/// What the diff compares and how much changed, and how it is laid out.
fn diff_status(s: &State, k: &Kit) -> El {
    let (added, removed) = s.diff.files().iter().fold((0, 0), |(a, r), file| (a + file.additions(), r + file.deletions()));
    let count = match s.diff.files().len() {
        1 => "1 file".to_owned(),
        n => format!("{n} files"),
    };
    let status = status_line()
        .children(s.shown_review().map(|review| compared(k, review, k.ty.ui_medium, k.c.text_base)))
        .child(one_line(format!("{count}  +{added} −{removed}")).font(k.ty.ui).color(k.c.text_muted))
        .child(row().grow(1.0))
        .child(layout_control(s, k));
    sheet_header(k, "diff-status", status)
}

/// The row at the top of a sheet, saying what it shows.
fn status_line() -> El {
    row().w_full().gap(12.0).px(12.0).py(6.0).items_center()
}

/// `status` set apart from the rest of its sheet.
fn sheet_header(k: &Kit, key: &str, status: El) -> El {
    col().key(key).w_full().child(status).child(row().w_full().h(1.0).fill(k.c.border_weak))
}

/// Unified or Split, for every diff.
fn layout_control(s: &State, k: &Kit) -> El {
    let split = s.diff.mode() == DiffMode::Split;
    let modes = SegmentedControl::new(&["Unified", "Split"], Some(split as usize)).fit().on_pick(|s: &mut State, i, tx: &mut Tx| {
        tx.motion(rune::tok::motion::SNAPPY);
        s.set_layout(if i == 1 { DiffMode::Split } else { DiffMode::Unified });
    });
    modes.build(k)
}

/// The two points `review` compares, set apart by an icon, in `font` and `color`.
fn compared(k: &Kit, review: &Review, font: TextStyle, color: Color) -> El {
    let name = |name: String| one_line(name).font(font).color(color);
    let (old, new) = review.sides();
    row()
        .label(review.title())
        .gap(6.0)
        .items_center()
        .shrink()
        .min_w(0.0)
        .child(name(old).max_w(DETAIL_MAX_WIDTH))
        .child(icon(&COMPARED, 14.0).color(k.c.text_muted).a11y_hidden())
        .child(name(new))
}

/// How many comments have each status, with what can be done to all of them at once.
fn comment_groups(s: &State, k: &Kit) -> El {
    let (outdated, resolved) = (s.comments.count(Group::Outdated), s.comments.count(Group::Resolved));
    let open = s.comments.count(Group::All) - outdated - resolved;
    let to_copy = s.comments_to_copy().len();
    let (glyph, help) = if s.just_copied(None) { (k.glyph.check, "Copied".to_owned()) } else { (k.glyph.copy, format!("{}, as one prompt for an agent", copy_label(to_copy))) };
    let copy = action_icon(glyph, help, to_copy == 0).shortcut(key_label(COPY)).on_press_tx(State::copy_open_comments).build(k).key("copy-open");
    let resolve = action_icon(&RESOLVE_ICON, "Resolve all comments, outdated ones too".to_owned(), open + outdated == 0);
    let resolve = resolve.on_press(State::resolve_all_comments).build(k).key("resolve-all");
    let review = s.reviewable_pull_request().map(|found| {
        let help = format!("Review pull request #{}, sending the comments you pick", found.number);
        action_icon(&PULL_REQUEST_ICON, help, false).on_press(State::open_pull_review).build(k).key("review-pull-request")
    });
    let delete = |group: Group, count: usize, key: &str| {
        let help = format!("Delete {}", group.name(count));
        action_icon(&DELETE_ICON, help, count == 0).on_press(move |s: &mut State| s.ask_to_delete_group(group)).build(k).key(key)
    };
    let group = |summary: String, actions: Vec<El>| row().gap(4.0).items_center().child(one_line(summary).font(k.ty.ui).color(k.c.text_base).pr(4.0)).children(actions);
    let groups = status_line()
        .key("comment-groups")
        .gap(24.0)
        .child(group(format!("{open} open"), [copy, resolve].into_iter().chain(review).collect()))
        .child(group(format!("{outdated} outdated"), vec![delete(Group::Outdated, outdated, "delete-outdated")]))
        .child(group(format!("{resolved} resolved"), vec![delete(Group::Resolved, resolved, "delete-resolved")]));
    sheet(k, groups)
}

/// A button showing only `glyph`, `help` saying what it does.
fn action_icon(glyph: &'static Icon, help: String, disabled: bool) -> IconButton {
    IconButton::new(glyph).variant(IconButtonVariant::Ghost).label(help.clone()).help(help).disabled(disabled)
}

/// Every comment on one sheet, open first, each under the code it was written on.
fn comments_page(s: &State, k: &Kit) -> El {
    let area = sheet(k, col().key("comments-page").w_full().grow(1.0).min_h(0.0));
    let listed = s.comments.listed();
    let status = status_line().child(row().grow(1.0)).child(layout_control(s, k));
    let area = area
        .child(sheet_header(k, "comments-status", status))
        .children(s.comments.error.as_ref().map(|error| error_line(k, error)))
        .children(s.comments_off_sheet().into_iter().map(|comment| note(k, comment_card(s, k, comment, CardPlace::AboveDiff))));
    if listed.is_empty() {
        return area.child(col().w_full().grow(1.0).center().child(text("No comments yet").font(k.ty.ui).color(k.c.text_muted)));
    }
    let (annotation_kit, header_kit) = (k.clone(), k.clone());
    let entries = DiffView::new(|s: &State| &s.comment_sheet, |s: &mut State| &mut s.comment_sheet)
        .key("comment-sheet")
        .fold_row(FoldRow::LineInfo)
        .annotation(move |s: &State, annotation: &Annotation| match annotation.id.parse().ok().and_then(|id| s.comments.get(id)) {
            Some(comment) => note(&annotation_kit, comment_card(s, &annotation_kit, comment, CardPlace::Snippet)),
            None => col(),
        })
        .header_actions(move |s: &State, file| entry_actions(s, &header_kit, file));
    area.child(entries.build(s, k))
}

/// Where the comment of the comments page's entry `file` is now, the review it was written in
/// and its status, with the ways to copy it and to see it in its review.
fn entry_actions(s: &State, k: &Kit, file: usize) -> El {
    let Some(comment) = s.sheet_comment(file) else { return row() };
    let id = comment.id;
    let lines = match &comment.anchor.lines {
        None => "whole file".to_owned(),
        Some(lines) if lines.start == lines.end => format!("line {}", lines.start),
        Some(lines) => format!("lines {}–{}", lines.start, lines.end),
    };
    let copy = small_button(if s.just_copied(Some(id)) { "Copied" } else { "Copy" }).help("Copy it as a prompt for an agent");
    let show = s.review_place(&comment.review).map(|_| small_button("Show in diff").on_press(move |s: &mut State| s.show_in_diff(id)).build(k));
    row()
        .gap(8.0)
        .items_center()
        .child(text(lines).font(k.ty.text_small).color(k.c.text_muted))
        .child(compared(k, &comment.review, k.ty.text_small, k.c.text_muted).max_w(2.0 * DETAIL_MAX_WIDTH))
        .children(comment.status().map(|status| Badge::new(status).build(k)))
        .child(copy.on_press_tx(move |s: &mut State, tx: &mut Tx| s.copy_comment(id, tx)).build(k))
        .children(show)
}

fn error_line(k: &Kit, error: &str) -> El {
    col().w_full().px(16.0).py(8.0).child(text(error.to_owned()).font(k.ty.ui).color(k.c.danger.fg).wrap_anywhere())
}

/// Comments on a whole file go under its first line, which a file without lines lacks.
fn file_actions(s: &State, k: &Kit, file: usize) -> El {
    let button = |label: &str| Button::new(label).variant(ButtonVariant::GhostMuted).control_size(ControlSize::Small).disabled(s.running.is_some());
    let stage = (!s.stageable(file).is_empty()).then(|| button("Stage").on_press(move |s: &mut State| s.stage_file(file)).build(k));
    let unstage = (!s.unstageable(file).is_empty()).then(|| button("Unstage").on_press(move |s: &mut State| s.unstage_file(file)).build(k));
    let discard = (!s.discardable(file).is_empty()).then(|| button("Discard").on_press(move |s: &mut State| s.ask_to_discard(file)).build(k));
    let comment = (!s.diff.files()[file].hunks.is_empty()).then(|| {
        Button::new("Comment on file").variant(ButtonVariant::GhostMuted).control_size(ControlSize::Small).on_press_tx(move |s: &mut State, tx: &mut Tx| s.compose_on_file(file, tx)).build(k)
    });
    let open = s.worktree_path(file).map(|_| {
        let open = action_icon(&FULL_SCREEN_ICON, "Open the whole file".to_owned(), false).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Small);
        open.on_press_tx(move |s: &mut State, tx: &mut Tx| s.browse_diff_file(file, tx)).build(k)
    });
    row().gap(4.0).items_center().children(stage).children(unstage).children(discard).children(comment).children(open)
}

fn annotated(s: &State, k: &Kit, annotation: &Annotation) -> El {
    if annotation.id == DRAFT_NOTE {
        return note(k, composer(s, k));
    }
    match annotation.id.parse().ok().and_then(|id| s.comments.get(id)) {
        Some(comment) => note(k, comment_card(s, k, comment, CardPlace::Line)),
        None => col(),
    }
}

/// `card` set apart from the code around it.
fn note(k: &Kit, card: El) -> El {
    let card = card.w_full().padding(12.0).gap(8.0).radius(8.0).fill(k.c.layer_01).border(1.0, k.c.border_weak);
    col().w_full().px(12.0).py(8.0).fill(k.c.bg_base).child(card)
}

fn composer(s: &State, k: &Kit) -> El {
    let location = s.draft.as_ref().map_or_else(String::new, |anchor| anchor.location());
    col().child(text(location).font(k.ty.ui_medium).color(k.c.text_base).wrap_anywhere()).child(comment_field(k, &s.draft_text, NEW_COMMENT))
}

/// A field for a comment's text, with its buttons.
fn comment_field(k: &Kit, edit: &TextEdit, writing: Writing) -> El {
    let Writing { text: field_text, save_label, save, cancel } = writing;
    let field = TextArea::new(edit)
        .width(None)
        .auto_grow(DRAFT_ROWS.0, DRAFT_ROWS.1)
        .placeholder("What should change here?")
        .label("Comment")
        .on_edit(field_text)
        .on_key(move |s: &mut State, event: &KeyEvent, _: &mut Tx| {
            if event.key == Key::Escape {
                cancel(s);
                return true;
            }
            multi_line_key(s, event, field_text, save)
        });
    let buttons = row()
        .gap(8.0)
        .items_center()
        .child(Button::new(save_label).disabled(edit.text.trim().is_empty()).on_press(save).build(k))
        .child(Button::new("Cancel").variant(ButtonVariant::Ghost).on_press(cancel).build(k))
        .child(text(format!("{} saves", key_label("Ctrl+Enter"))).font(k.ty.text_small).color(k.c.text_faint));
    col().w_full().gap(8.0).child(field.build(k)).child(buttons)
}

/// Handles the keys every multi-line field shares: Ctrl+Enter runs `save`, Enter starts a new
/// line and word chords work by word. Returns whether `event` was one of them.
fn multi_line_key(s: &mut State, event: &KeyEvent, text: for<'a> fn(&'a mut State) -> &'a mut TextEdit, save: fn(&mut State)) -> bool {
    if event.key != Key::Enter {
        return edit_by_word(text(s), event);
    }
    if event.mods.cmd {
        save(s);
    } else {
        // Without Shift it would go looking for a default button.
        text(s).key(&KeyEvent { key: Key::Enter, mods: Mods { shift: true, ..Mods::default() } }, None);
    }
    true
}

/// Applies `event` to `edit` when it is a word chord; returns whether it was.
fn edit_by_word(edit: &mut TextEdit, event: &KeyEvent) -> bool {
    let word = word_chord(event);
    if let Some(word) = &word {
        edit.key(word, None);
    }
    word.is_some()
}

/// Applies Ctrl+Backspace to `edit` as deleting the path segment before the caret, trailing
/// slashes (either kind) included; returns whether `event` was it. A selection is left to the usual chord.
fn edit_by_segment(edit: &mut TextEdit, event: &KeyEvent) -> bool {
    let Mods { ctrl, cmd, shift, alt, .. } = event.mods;
    let (start, end) = edit.range();
    if event.key != Key::Backspace || !(ctrl && cmd) || shift || alt || start != end {
        return false;
    }
    let before = edit.text[..end].trim_end_matches(['/', '\\']);
    edit.set_selection(before.rfind(['/', '\\']).map_or(0, |slash| slash + 1), end);
    edit.insert("");
    true
}

/// The Alt chord for a Ctrl word chord. Rune reads Ctrl as Cmd off macOS, which takes the whole line.
fn word_chord(event: &KeyEvent) -> Option<KeyEvent> {
    let Mods { ctrl, cmd, shift, .. } = event.mods;
    let by_word = matches!(event.key, Key::Backspace | Key::Left | Key::Right);
    (by_word && ctrl && cmd).then(|| KeyEvent { key: event.key.clone(), mods: Mods { alt: true, shift, ..Mods::default() } })
}

/// A comment, saying where it is unless it sits under its snippet, and quoting its code when it
/// sits above a diff.
fn comment_card(s: &State, k: &Kit, comment: &Comment, place: CardPlace) -> El {
    let id = comment.id;
    let editing = s.editing == Some(id);
    let actions = (!editing).then(|| comment_actions(k, comment, small_button("Edit").on_press(move |s: &mut State| s.start_edit(id))));
    let body = if editing { comment_field(k, &s.edit_text, EDITED_COMMENT) } else { text(comment.body.clone()).font(k.ty.body).color(k.c.text_base).wrap_anywhere() };
    if place == CardPlace::Snippet {
        // Its entry's header says where it is, so the actions sit beside the text.
        return col().child(row().w_full().gap(8.0).items_start().child(body.grow(1.0).shrink().min_w(0.0)).children(actions));
    }
    let heading = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(text(comment.anchor.location()).font(k.ty.ui_medium).color(k.c.text_base).wrap_anywhere().shrink().min_w(0.0))
        .children(comment.status().map(|status| Badge::new(status).build(k)))
        .child(row().grow(1.0))
        .children(actions);
    let quote = comment.anchor.lines.as_ref().filter(|_| place == CardPlace::AboveDiff).map(|lines| text(lines.quoted.join("\n")).font(k.ty.mono).color(k.c.text_muted).wrap_anywhere());
    col().child(heading).children(quote).child(body)
}

fn small_button(label: &str) -> Button {
    Button::new(label).variant(ButtonVariant::Ghost).control_size(ControlSize::Small)
}

/// `edit`, then what else can be done to the comment.
fn comment_actions(k: &Kit, comment: &Comment, edit: Button) -> El {
    let id = comment.id;
    let (label, toggle): (_, fn(&mut State, u64)) = if comment.resolved { ("Reopen", State::reopen_comment) } else { ("Resolve", State::resolve_comment) };
    row()
        .gap(4.0)
        .child(edit.build(k))
        .child(small_button(label).on_press(move |s: &mut State| toggle(s, id)).build(k))
        .child(small_button("Delete").on_press(move |s: &mut State| s.ask_to_delete(id)).build(k))
}

fn delete_dialog(s: &State, k: &Kit, overlays: &mut Vec<El>) {
    let Some(comment) = s.deleting.and_then(|id| s.comments.get(id)) else { return };
    let location = text(comment.anchor.location()).font(k.ty.ui).color(k.c.text_base).wrap_anywhere();
    confirm_dialog(k, overlays, Dialog::new("delete-comment", "Delete comment?").description(UNDONE), location, "Delete", State::confirm_delete, State::cancel_delete);
}

fn delete_group_dialog(s: &State, k: &Kit, overlays: &mut Vec<El>) {
    let Some(group) = s.deleting_group else { return };
    let dialog = Dialog::new("delete-comments", format!("Delete {}?", group.name(s.comments.count(group)))).description(UNDONE);
    confirm_dialog(k, overlays, dialog, col(), "Delete", State::confirm_delete_group, State::cancel_delete_group);
}

/// Asks before an action that can't be taken back.
fn action_dialog(s: &State, k: &Kit, overlays: &mut Vec<El>) {
    let Some(action) = &s.confirming else { return };
    let head = &s.overview.head;
    let discarded = |paths: &[String], kept: &str| {
        let subject = if paths.len() <= 2 { paths.join("\n") } else { plural(paths.len(), "file") };
        let place = if paths.len() == 1 { "this file" } else { "these files" };
        let deleted = match s.deleted_by(action) {
            0 => String::new(),
            1 => ", and 1 new file is deleted".to_owned(),
            n => format!(", and {n} new files are deleted"),
        };
        (subject, format!("Everything not {kept} in {place} is lost{deleted}."))
    };
    // Whether it can be taken back.
    let (title, (subject, consequence), lasting) = match action {
        Action::DiscardChanges(paths) => ("Discard changes?", discarded(paths, "committed"), true),
        Action::DiscardUnstaged(paths) => ("Discard changes?", discarded(paths, "staged"), true),
        Action::DropStash(stash) => ("Drop stash?", (s.stash_title(stash), "The changes it holds are lost.".to_owned()), true),
        // Adding a remote again and fetching brings its branches back.
        Action::RemoveRemote(name) => ("Remove remote?", (name.clone(), "Its branches go from here too, and local branches stop tracking them.".to_owned()), false),
        Action::UndoCommit { message, .. } => {
            let subject = message.lines().next().unwrap_or_default().to_owned();
            ("Undo the last commit?", (subject, "It is pushed already, so sending what you commit instead takes Force push. Its changes stay staged.".to_owned()), false)
        }
        Action::DeleteBranch(branch) => {
            let unmerged = s.overview.unmerged.contains(branch);
            let consequence = if unmerged { format!("Its commits that {head} doesn't have are lost.") } else { format!("{head} has all of its commits.") };
            ("Delete branch?", (branch.clone(), consequence), unmerged)
        }
        Action::Abort(way) => {
            let title = if *way == Integration::Merge { "Abort the merge?" } else { "Abort the rebase?" };
            let subject = s.overview.operation.as_ref().map(|operation| underway(s, operation)).unwrap_or_default();
            (title, (subject, "Everything goes back to how it was before it started, and the conflicts you settled are lost.".to_owned()), true)
        }
        Action::ForcePush => {
            let behind = s.overview.upstream.map_or(0, |upstream| upstream.behind);
            let consequence = format!("The remote's branch becomes yours, losing {} only it has. If it moved since you last fetched, nothing is pushed.", plural(behind as usize, "commit"));
            ("Force push?", (head.clone(), consequence), true)
        }
        _ => return,
    };
    let dialog = Dialog::new("confirm-action", title);
    let dialog = if lasting { dialog.description(UNDONE) } else { dialog };
    let body = col()
        .w_full()
        .gap(8.0)
        .child(text(subject).font(k.ty.ui).color(k.c.text_base).wrap_anywhere())
        .child(text(consequence).font(k.ty.ui).color(k.c.text_muted).wrap_anywhere());
    confirm_dialog(k, overlays, dialog, body, action.label(), State::confirm_action, State::cancel_action);
}

/// Asks what to do with the file overlay's unsaved edits: before leaving them, or before saving
/// over the file that changed on disk.
fn edits_dialog(s: &State, k: &Kit, overlays: &mut Vec<El>) {
    let path = s.browser.editing.as_ref().map(|editing| editing.path.clone()).unwrap_or_default();
    let ghost = |label: &str| Button::new(label).variant(ButtonVariant::Ghost);
    let (title, consequence, buttons, hint) = match &s.saving {
        Some(Saving::Asking(_)) => (
            "Save changes?",
            "Your edits to this file aren't saved.",
            [("discard", ghost("Discard").on_press_tx(State::discard_and_leave)), ("save", Button::new("Save").on_press(State::save_and_leave))],
            Some(format!("{} saves", key_label(COMMIT))),
        ),
        Some(Saving::Changed(_)) => (
            "File changed on disk",
            "Something else changed it since you opened it. Reload it and lose your edits, or overwrite it with them.",
            [("reload", ghost("Reload").on_press_tx(State::reload_file)), ("overwrite", Button::new("Overwrite").variant(ButtonVariant::Danger).on_press(State::overwrite_file))],
            None,
        ),
        _ => return,
    };
    let body = col()
        .w_full()
        .px(16.0)
        .gap(8.0)
        .child(text(path).font(k.ty.ui).color(k.c.text_base).wrap_anywhere())
        .child(text(consequence).font(k.ty.ui).color(k.c.text_muted).wrap_anywhere());
    let hint = hint.map(|hint| one_line(hint).font(k.ty.text_small).color(k.c.text_faint));
    let actions = row()
        .w_full()
        .padding(16.0)
        .gap(8.0)
        .items_center()
        .children(hint)
        .child(row().grow(1.0))
        .child(ghost("Cancel").on_press(State::stay).build(k).key("cancel"))
        .children(buttons.map(|(key, button)| button.build(k).key(key)));
    Dialog::new("edits", title).width(CONFIRM_WIDTH).fit().open(true).on_close(State::stay).child(body).child(actions).build(k, overlays);
}

/// `dialog`, holding `body`, with the buttons to go ahead or back out.
fn confirm_dialog(k: &Kit, overlays: &mut Vec<El>, dialog: Dialog, body: El, label: &str, confirm: fn(&mut State), cancel: fn(&mut State)) {
    let buttons = row()
        .w_full()
        .padding(16.0)
        .gap(8.0)
        .justify_end()
        .child(Button::new("Cancel").variant(ButtonVariant::Ghost).on_press(cancel).build(k))
        .child(Button::new(label).variant(ButtonVariant::Danger).on_press(confirm).build(k));
    dialog.width(CONFIRM_WIDTH).fit().open(true).on_close(cancel).child(col().w_full().px(16.0).child(body)).child(buttons).build(k, overlays);
}

/// The message for what is staged. Closing keeps it, and so does a commit that failed.
fn commit_dialog(s: &State, k: &Kit, overlays: &mut Vec<El>) {
    if !s.committing {
        return;
    }
    let field = TextArea::new(&s.commit_text)
        .width(None)
        .rows(COMMIT_ROWS)
        .placeholder("Commit message")
        .label("Commit message")
        .on_edit(|s: &mut State| &mut s.commit_text)
        .on_key(|s: &mut State, event: &KeyEvent, _: &mut Tx| multi_line_key(s, event, |s| &mut s.commit_text, State::commit));
    let plan = s.overview.commit_plan();
    let label = match (plan.files(), plan.takes_all) {
        (0, _) => "Commit no files".to_owned(),
        (1, _) => "Commit 1 file".to_owned(),
        (files, true) => format!("Commit all {files} files"),
        (files, false) => format!("Commit {files} files"),
    };
    let buttons = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(one_line(format!("{} commits", key_label(COMMIT))).font(k.ty.text_small).color(k.c.text_faint))
        .child(row().grow(1.0))
        .child(Button::new("Cancel").variant(ButtonVariant::Ghost).on_press(State::cancel_commit).build(k))
        .child(Button::new(label).disabled(!s.can_commit()).on_press(State::commit).build(k));
    let on = text(format!("On {}", s.overview.head)).font(k.ty.ui).color(k.c.text_muted).wrap_anywhere();
    let message = col().grow(1.0).min_w(0.0).gap(8.0).child(on).child(field.build(k)).child(buttons);
    Dialog::new("commit", "Commit")
        .width(COMMIT_WIDTH)
        .fit()
        .open(true)
        .on_close(State::cancel_commit)
        .child(row().w_full().px(16.0).pb(16.0).gap(24.0).child(commit_summary(k, plan)).child(message))
        .build(k, overlays);
}

/// What the commit does to files, and what it leaves uncommitted.
fn commit_summary(k: &Kit, plan: CommitPlan) -> El {
    let heading = |title: &str| one_line(title.to_owned()).font(k.ty.ui).color(k.c.text_muted);
    let count = |files: usize, what: &str, color| (files > 0).then(|| one_line(format!("{files} {what}")).font(k.ty.ui).color(color).pl(8.0));
    let summary = col().key("commit-summary").w(COMMIT_SUMMARY_WIDTH).gap(4.0).child(heading("This commit"));
    let summary = summary.children([count(plan.new, "new", k.c.text_base), count(plan.changed, "changed", k.c.text_base), count(plan.deleted, "deleted", k.c.text_base)].into_iter().flatten());
    let summary = if plan.files() == 0 { summary.child(one_line("No changes".to_owned()).font(k.ty.ui).color(k.c.text_base).pl(8.0)) } else { summary };
    if plan.partly + plan.left_out == 0 {
        return summary;
    }
    summary
        .child(heading("Stays uncommitted").pt(12.0))
        .children([count(plan.partly, "partly committed", k.c.warning.fg), count(plan.left_out, "not included", k.c.text_base)].into_iter().flatten())
}

/// The review of the current branch's pull request: the comments to send, a summary, and a
/// button for each verdict.
fn review_dialog(s: &State, k: &Kit, overlays: &mut Vec<El>) {
    let Some(review) = &s.pull_review else { return };
    let open = s.comments.open();
    let list = open.iter().fold(dialog_list("review-comments"), |list, comment| list.child(review_row(s, k, comment, review.ticked.contains(&comment.id))));
    let list = if open.is_empty() { list.child(muted(k, "No open comments").py(8.0)) } else { list };
    let field = TextArea::new(&s.review_text)
        .width(None)
        .rows(COMMIT_ROWS)
        .placeholder("Summary")
        .label("Summary")
        .on_edit(|s: &mut State| &mut s.review_text)
        // Three verdicts leave Ctrl+Enter nothing to send.
        .on_key(|s: &mut State, event: &KeyEvent, _: &mut Tx| multi_line_key(s, event, |s| &mut s.review_text, |_| {}));
    let problem = match (&review.diff, &review.failure) {
        (_, Some(failure)) => Some(format!("GitHub refused the review: {failure}")),
        (Some(Err(error)), _) => Some(format!("Couldn't get the pull request's diff: {error}")),
        _ => None,
    };
    let verdict = |verdict: Verdict, variant: ButtonVariant| {
        let variant = if review.sending == Some(verdict) { ButtonVariant::Loading } else { variant };
        Button::new(verdict.label()).variant(variant).disabled(!s.can_send_review(verdict)).on_press(move |s: &mut State| s.send_review(verdict)).build(k)
    };
    let buttons = row()
        .w_full()
        .gap(8.0)
        .justify_end()
        .child(verdict(Verdict::RequestChanges, ButtonVariant::Danger))
        .child(verdict(Verdict::Comment, ButtonVariant::Neutral))
        .child(verdict(Verdict::Approve, ButtonVariant::Outline));
    let title = text(review.pull_request.title.clone()).font(k.ty.ui).color(k.c.text_muted).wrap_anywhere();
    let content = col()
        .w_full()
        .px(16.0)
        .pb(16.0)
        .gap(12.0)
        .child(title)
        .child(list)
        .child(field.build(k))
        .children(problem.map(|problem| text(problem).font(k.ty.ui).color(k.c.danger.fg).wrap_anywhere()))
        .child(buttons);
    Dialog::new("review-pull-request", format!("Review #{}", review.pull_request.number))
        .width(COMMIT_WIDTH)
        .fit()
        .open(true)
        .on_close(State::close_pull_review)
        .child(content)
        .build(k, overlays);
}

/// A comment of the review dialog: whether it is sent, where it points, how it starts, and
/// where it goes in the review.
fn review_row(s: &State, k: &Kit, comment: &Comment, ticked: bool) -> El {
    let id = comment.id;
    let location = comment.anchor.location();
    let body = comment.body.lines().next().unwrap_or_default().to_owned();
    let place = match s.goes_on_lines(comment) {
        Some(true) => "on its lines",
        Some(false) => "in the summary",
        None => "",
    };
    let status = comment.status().map(|status| Badge::new(status).build(k));
    row()
        .key(format!("review-comment{id}"))
        .role("checkbox")
        .label(location.clone())
        .checked(ticked)
        .w_full()
        .h(PICKER_ROW_HEIGHT)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(k.radius.md)
        .hover(k.c.hover)
        .child(Checkbox::new(ticked).build(k).a11y_hidden())
        .child(one_line(location).truncate_head().max_w(PLACE_MAX_WIDTH).font(k.ty.ui_medium).color(k.c.text_base))
        .children(status)
        .child(one_line(body).grow(1.0).font(k.ty.ui).color(k.c.text_muted))
        .child(text(place).font(k.ty.text_small).color(k.c.text_faint))
        .on_press(move |s: &mut State| s.toggle_review_comment(id))
}

/// What a stash takes and what it is called.
fn stash_dialog(s: &State, k: &Kit, overlays: &mut Vec<El>) {
    let Some(takes) = s.stashing else { return };
    let field = TextInput::new(&s.stash_text)
        .width(None)
        .placeholder("Name, if you want one")
        .label("Stash name")
        .on_edit(|s: &mut State| &mut s.stash_text)
        .on_submit(|s: &mut State, _: &mut Tx| s.stash())
        .on_key(|s: &mut State, event: &KeyEvent, _: &mut Tx| edit_by_word(&mut s.stash_text, event));
    let nothing_staged = s.overview.staged_files() == 0;
    let choices = [
        (Stashed::WithNewFiles, "Changes and new files", false),
        (Stashed::Tracked, "Changes, leaving new files", false),
        (Stashed::Staged, "Only what's staged", nothing_staged),
    ];
    let group = choices.into_iter().fold(RadioGroup::new().label("Takes"), |group, (choice, label, disabled)| {
        group.item(RadioItem::new(label, takes == choice).disabled(disabled).on_select(move |s: &mut State| s.stashing = Some(choice)))
    });
    let buttons = row()
        .w_full()
        .padding(16.0)
        .gap(8.0)
        .justify_end()
        .child(Button::new("Cancel").variant(ButtonVariant::Ghost).on_press(State::cancel_stash).build(k))
        .child(Button::new("Stash").disabled(!s.stash_ready()).on_press(State::stash).build(k));
    Dialog::new("stash", "Stash")
        .width(CONFIRM_WIDTH)
        .fit()
        .open(true)
        .on_close(State::cancel_stash)
        .child(col().w_full().px(16.0).gap(16.0).child(field.build(k)).child(group.build(k)))
        .child(buttons)
        .build(k, overlays);
}

/// What git said when an action failed.
fn failure_dialog(s: &State, k: &Kit, overlays: &mut Vec<El>) {
    let Some(failure) = &s.action_failure else { return };
    let said = text(failure.message.clone()).font(k.ty.mono).color(k.c.text_base).wrap_anywhere();
    let output = col().key("git-output").w_full().max_h(FAILURE_MAX_HEIGHT).px(16.0).scroll(ScrollSpec { stick_bottom: false }).child(said);
    let buttons = row().w_full().padding(16.0).justify_end().child(Button::new("Close").variant(ButtonVariant::Ghost).on_press(State::dismiss_failure).build(k));
    Dialog::new("action-failure", format!("{} failed", failure.action)).width(FAILURE_WIDTH).fit().open(true).on_close(State::dismiss_failure).child(output).child(buttons).build(k, overlays);
}

/// What the last action did.
fn outcome_toast(s: &State, k: &Kit, overlays: &mut Vec<El>) {
    let Some(outcome) = s.outcome() else { return };
    let toast = Toast::new("outcome", outcome).icon(k, k.glyph.check).on_close(State::dismiss_outcome).build(k);
    overlays.push(ToastRegion::new().toast(toast).build(k));
}

fn palette_dialog(s: &State, k: &Kit, overlays: &mut Vec<El>) {
    let Some(active) = s.palette else { return };
    let field = TextInput::new(&s.palette_text)
        .width(None)
        .placeholder("Type to filter")
        .label("Command")
        .on_edit(|s: &mut State| &mut s.palette_text)
        .on_change(|s: &mut State, tx: &mut Tx| {
            s.palette = Some(0);
            reveal_row(tx, "commands", "command", s.palette);
        })
        .on_submit(move |s: &mut State, tx: &mut Tx| s.run_command(s.palette.unwrap_or_default(), tx))
        .on_key(|s: &mut State, event: &KeyEvent, tx: &mut Tx| match event.key {
            Key::Up => {
                s.move_palette(-1);
                reveal_row(tx, "commands", "command", s.palette);
                true
            }
            Key::Down => {
                s.move_palette(1);
                reveal_row(tx, "commands", "command", s.palette);
                true
            }
            _ => edit_by_word(&mut s.palette_text, event),
        });
    let commands = s.palette_commands();
    let rows = commands.iter().enumerate().map(|(index, command)| palette_row(k, command, index == active, index));
    let list = dialog_list("commands").role("listbox").children(rows);
    let list = if commands.is_empty() { list.child(muted(k, "Nothing matches").py(8.0)) } else { list };
    Dialog::new("palette", "Commands").width(PICKER_WIDTH).fit().open(true).on_close(State::close_palette).child(col().w_full().px(16.0).pb(16.0).gap(12.0).child(field.build(k)).child(list)).build(k, overlays);
    pin_to_top(overlays);
}

/// The recent repositories, or the folders completing the path typed.
fn open_dialog(s: &State, k: &Kit, overlays: &mut Vec<El>) {
    let Some(active) = s.shell.opener else { return };
    let field = TextInput::new(&s.shell.open_text)
        .width(None)
        .placeholder("A folder, like ~/dev/project")
        .label("Folder")
        .on_edit(|s: &mut State| &mut s.shell.open_text)
        .on_change(|s: &mut State, _: &mut Tx| s.offer_folders())
        .on_submit(|s: &mut State, _: &mut Tx| s.open_choice(s.shell.opener.unwrap_or_default(), Target::ThisWindow))
        .on_key(|s: &mut State, event: &KeyEvent, tx: &mut Tx| match event.key {
            Key::Enter if event.mods.cmd => {
                s.open_choice(s.shell.opener.unwrap_or_default(), Target::NewWindow);
                true
            }
            Key::Up => {
                s.move_opener(-1);
                reveal_row(tx, "folders", "folder", s.shell.opener);
                true
            }
            Key::Down => {
                s.move_opener(1);
                reveal_row(tx, "folders", "folder", s.shell.opener);
                true
            }
            Key::Tab => {
                s.complete_path();
                true
            }
            _ if edit_by_segment(&mut s.shell.open_text, event) => {
                s.offer_folders();
                true
            }
            _ => edit_by_word(&mut s.shell.open_text, event),
        });
    let offer = &s.shell.offer;
    let rows = offer.choices.iter().enumerate().map(|(index, choice)| choice_row(k, choice, index == active, index));
    let list = dialog_list("folders").role("listbox").children(rows);
    let typed = s.shell.open_text.text.trim();
    let none = match typed {
        "" => "No recent repositories",
        _ if typed.ends_with('/') => "No folders in it, so Enter opens it",
        _ => "No folders match",
    };
    let list = if offer.choices.is_empty() && !s.offer_pending() { list.child(muted(k, none).py(8.0)) } else { list };
    let hint = text(format!("Tab completes the folder, Enter opens it, {} in a new window", key_label("Ctrl+Enter"))).font(k.ty.text_small).color(k.c.text_faint).px(8.0);
    let content = col().w_full().px(16.0).pb(16.0).gap(12.0).child(field.build(k)).child(list).child(hint);
    Dialog::new("open", "Open a repository").width(PICKER_WIDTH).fit().open(true).on_close(State::close_opener).child(content).build(k, overlays);
    pin_to_top(overlays);
}

/// Every key of the palette's commands, by topic, the palette's own first, in two columns so a
/// short window holds them.
fn keys_dialog(s: &State, k: &Kit, overlays: &mut Vec<El>) {
    if !s.showing_keys {
        return;
    }
    let heading = |topic: &str| text(topic.to_owned()).font(k.ty.text_small).color(k.c.text_faint).px(8.0).pb(4.0);
    let mut sections: Vec<(&str, Vec<El>)> = vec![(APPLICATION, vec![heading(APPLICATION), key_row(k, "Command palette", &key_label(PALETTE))])];
    for command in s.keyed_commands() {
        if sections.last().is_none_or(|(topic, _)| *topic != command.topic) {
            sections.push((command.topic, vec![heading(command.topic)]));
        }
        let keys = command.shortcut.into_iter().chain(command.alias).map(key_label).collect::<Vec<_>>().join(" / ");
        if let Some((_, rows)) = sections.last_mut() {
            rows.push(key_row(k, &command.label, &keys));
        }
    }
    // Split between topics, where the taller column is the shortest.
    let rows: usize = sections.iter().map(|(_, rows)| rows.len()).sum();
    let taller = |split: usize| {
        let left: usize = sections[..split].iter().map(|(_, rows)| rows.len()).sum();
        left.max(rows - left)
    };
    let split = (1..=sections.len()).min_by_key(|split| taller(*split)).unwrap_or_default();
    let right = sections.split_off(split);
    let column = |sections: Vec<(&str, Vec<El>)>| col().w(KEYS_COLUMN_WIDTH).gap(12.0).children(sections.into_iter().map(|(_, rows)| col().w_full().children(rows)));
    let columns = row().key("key-list").w_full().px(16.0).pb(16.0).gap(KEYS_COLUMN_GAP).items_start().child(column(sections)).child(column(right));
    let width = 2.0 * KEYS_COLUMN_WIDTH + KEYS_COLUMN_GAP + 32.0;
    Dialog::new("keys", "Keyboard shortcuts").width(width).fit().open(true).on_close(State::close_keys).child(columns).build(k, overlays);
}

/// What `key` does, the key at the end.
fn key_row(k: &Kit, label: &str, key: &str) -> El {
    row()
        .w_full()
        .h(KEY_ROW_HEIGHT)
        .px(8.0)
        .gap(12.0)
        .items_center()
        .child(one_line(label.to_owned()).font(k.ty.ui).color(k.c.text_base))
        .child(row().grow(1.0))
        .child(text(key.to_owned()).font(k.ty.mono).color(k.c.text_muted))
}

/// The branches to switch to, and a new one when the name typed is new.
fn branch_dialog(s: &State, k: &Kit, overlays: &mut Vec<El>) {
    let Some(active) = s.switcher else { return };
    let field = TextInput::new(&s.branch_text)
        .width(None)
        .placeholder("Branch name")
        .label("Branch")
        .on_edit(|s: &mut State| &mut s.branch_text)
        .on_change(|s: &mut State, tx: &mut Tx| {
            s.switcher = Some(0);
            reveal_row(tx, "branches", "branch", s.switcher);
        })
        .on_submit(|s: &mut State, _: &mut Tx| s.pick_branch(s.switcher.unwrap_or_default()))
        .on_key(|s: &mut State, event: &KeyEvent, tx: &mut Tx| match event.key {
            Key::Up => {
                s.move_switcher(-1);
                reveal_row(tx, "branches", "branch", s.switcher);
                true
            }
            Key::Down => {
                s.move_switcher(1);
                reveal_row(tx, "branches", "branch", s.switcher);
                true
            }
            _ => edit_by_word(&mut s.branch_text, event),
        });
    let offer = s.branch_offer();
    let mut list = dialog_list("branches").role("listbox");
    for (index, choice) in offer.choices.iter().enumerate() {
        let before = index.checked_sub(1).map(|before| &offer.choices[before]);
        match choice {
            BranchChoice::Remote(_) if !matches!(before, Some(BranchChoice::Remote(_))) => list = list.child(separator(k, Some("Only on a remote"))),
            BranchChoice::Create(_) if before.is_some() => list = list.child(separator(k, None)),
            _ => {}
        }
        list = list.child(branch_row(s, k, choice, index == active, index));
    }
    let list = if offer.choices.is_empty() { list.child(muted(k, "No branches match").py(8.0)) } else { list };
    let footer = row()
        .w_full()
        .gap(4.0)
        .items_center()
        .child(one_line("Type a new name to create a branch".to_owned()).font(k.ty.text_small).color(k.c.text_faint).px(8.0))
        .child(row().grow(1.0))
        .child(small_button("Fetch").shortcut(key_label(FETCH)).help("Get every remote's branches").disabled(!s.can_fetch()).on_press(|s: &mut State| s.run(Action::Fetch)).build(k))
        .child(small_button("Remotes").on_press(State::open_remotes).build(k));
    let content = col().w_full().px(16.0).pb(16.0).gap(12.0).child(field.build(k)).child(list).child(footer);
    Dialog::new("switch-branch", "Switch branch").width(PICKER_WIDTH).fit().open(true).on_close(State::close_switcher).child(content).build(k, overlays);
    pin_to_top(overlays);
}

/// A row of the branch switcher.
fn branch_row(s: &State, k: &Kit, choice: &BranchChoice, active: bool, index: usize) -> El {
    let (title, detail) = match choice {
        BranchChoice::Local(branch) if branch.id == s.overview.head => (branch.id.clone(), "current".to_owned()),
        BranchChoice::Local(branch) => (branch.id.clone(), branch.detail.clone()),
        BranchChoice::Remote(branch) => (branch.id(), branch.age.clone()),
        BranchChoice::Create(name) => (format!("Create branch {name}"), format!("from {}", s.overview.head)),
    };
    let detail = one_line(detail).truncate_head().max_w(DETAIL_MAX_WIDTH).font(k.ty.text_small).color(k.c.text_faint);
    picker_row(k, format!("branch{index}"), title, Some(detail), active, move |s, _| s.pick_branch(index))
}

/// The stashes or branches to pick from, for what the picker does.
fn entry_picker(s: &State, k: &Kit, overlays: &mut Vec<El>) {
    let Some(pick) = s.picking else { return };
    let (label, none) = if pick == Pick::DeleteBranch { ("Branch", "No other branches match") } else { ("Stash", "No stashes match") };
    let field = TextInput::new(&s.pick_text)
        .width(None)
        .placeholder("Type to filter")
        .label(label)
        .on_edit(|s: &mut State| &mut s.pick_text)
        .on_change(|s: &mut State, tx: &mut Tx| {
            s.picked = 0;
            reveal_row(tx, "entries", "entry", Some(s.picked));
        })
        .on_submit(|s: &mut State, _: &mut Tx| s.pick_entry(s.picked))
        .on_key(|s: &mut State, event: &KeyEvent, tx: &mut Tx| match event.key {
            Key::Up | Key::Down => {
                s.move_picker(if event.key == Key::Up { -1 } else { 1 });
                reveal_row(tx, "entries", "entry", Some(s.picked));
                true
            }
            _ => edit_by_word(&mut s.pick_text, event),
        });
    let offer = s.pick_offer();
    let rows = offer.iter().enumerate().map(|(index, entry)| {
        let detail = one_line(entry.detail.clone()).truncate_head().max_w(DETAIL_MAX_WIDTH).font(k.ty.text_small).color(k.c.text_faint);
        picker_row(k, format!("entry{index}"), entry.title.clone(), Some(detail), index == s.picked, move |s, _| s.pick_entry(index))
    });
    let list = dialog_list("entries").role("listbox").children(rows);
    let list = if offer.is_empty() { list.child(muted(k, none).py(8.0)) } else { list };
    let content = col().w_full().px(16.0).pb(16.0).gap(12.0).child(field.build(k)).child(list);
    Dialog::new("pick-entry", pick.label()).width(PICKER_WIDTH).fit().open(true).on_close(State::close_picker).child(content).build(k, overlays);
    pin_to_top(overlays);
}

/// A line between parts of a list, saying what follows when `label` does.
fn separator(k: &Kit, label: Option<&str>) -> El {
    let line = || row().grow(1.0).h(1.0).fill(k.c.border_weak);
    let label = label.map(|label| [text(label.to_owned()).font(k.ty.text_small).color(k.c.text_faint), line()]);
    row().w_full().gap(8.0).pt(6.0).pb(2.0).items_center().child(line()).children(label.into_iter().flatten())
}

/// The branches to merge or rebase onto, or the merge or rebase that stopped.
fn merge_dialog(s: &State, k: &Kit, overlays: &mut Vec<El>) {
    let Some(active) = s.merger else { return };
    let (title, content) = match &s.overview.operation {
        Some(operation) => (if matches!(operation, Operation::Merge { .. }) { "Merge in progress" } else { "Rebase in progress" }, stopped(s, k, operation)),
        None => ("Merge or rebase", integration(s, k, active)),
    };
    Dialog::new("merge", title).width(PICKER_WIDTH).fit().open(true).on_close(State::close_merger).child(content).build(k, overlays);
    pin_to_top(overlays);
}

/// The branches to bring in, and how.
fn integration(s: &State, k: &Kit, active: usize) -> El {
    let field = TextInput::new(&s.merge_text)
        .width(None)
        .placeholder("Branch name")
        .label("Branch")
        .on_edit(|s: &mut State| &mut s.merge_text)
        .on_change(|s: &mut State, tx: &mut Tx| {
            s.merger = Some(0);
            reveal_row(tx, "merge-branches", "merge", s.merger);
        })
        .on_submit(|s: &mut State, _: &mut Tx| s.integrate(s.merger.unwrap_or_default()))
        .on_key(|s: &mut State, event: &KeyEvent, tx: &mut Tx| match event.key {
            Key::Up => {
                s.move_merger(-1);
                reveal_row(tx, "merge-branches", "merge", s.merger);
                true
            }
            Key::Down => {
                s.move_merger(1);
                reveal_row(tx, "merge-branches", "merge", s.merger);
                true
            }
            _ => edit_by_word(&mut s.merge_text, event),
        });
    let offer = s.merge_offer();
    let mut list = dialog_list("merge-branches").role("listbox");
    for (index, choice) in offer.choices.iter().enumerate() {
        let (title, detail) = match choice {
            BranchChoice::Local(branch) => (branch.id.clone(), branch.detail.clone()),
            BranchChoice::Remote(branch) => (branch.id(), branch.age.clone()),
            BranchChoice::Create(_) => continue,
        };
        if matches!(choice, BranchChoice::Remote(_)) && !matches!(index.checked_sub(1).map(|before| &offer.choices[before]), Some(BranchChoice::Remote(_))) {
            list = list.child(separator(k, Some("Only on a remote")));
        }
        let detail = one_line(detail).truncate_head().max_w(DETAIL_MAX_WIDTH).font(k.ty.text_small).color(k.c.text_faint);
        // Picking only highlights, as the way to bring it in is still to choose.
        list = list.child(picker_row(k, format!("merge{index}"), title, Some(detail), index == active, move |s, _| s.merger = Some(index)));
    }
    let list = if offer.choices.is_empty() { list.child(muted(k, "No other branches match").py(8.0)) } else { list };

    let picked = s.merge_choice(active);
    let (head, branch) = (&s.overview.head, picked.as_deref().unwrap_or("it"));
    let ways = [(Integration::Merge, format!("Merge {branch} into {head}")), (Integration::Rebase, format!("Rebase {head} onto {branch}"))];
    let group = ways.into_iter().fold(RadioGroup::new().label("How"), |group, (way, label)| group.item(RadioItem::new(label, s.integration == way).on_select(move |s: &mut State| s.integration = way)));
    let pushed = (s.integration == Integration::Rebase && s.overview.upstream.is_some())
        .then(|| text(format!("{head} is pushed already. Rebasing makes its commits again, so sending them takes Force push.")).font(k.ty.ui).color(k.c.warning.fg).wrap_anywhere());
    let buttons = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(one_line("Conflicts stop it, to settle in your editor".to_owned()).font(k.ty.text_small).color(k.c.text_faint))
        .child(row().grow(1.0))
        .child(Button::new("Cancel").variant(ButtonVariant::Ghost).on_press(State::close_merger).build(k))
        .child(Button::new(s.integration.label()).disabled(!s.can_integrate() || picked.is_none()).on_press(move |s: &mut State| s.integrate(active)).build(k));
    let on = text(format!("On {head}")).font(k.ty.ui).color(k.c.text_muted).wrap_anywhere();
    col().w_full().px(16.0).pb(16.0).gap(12.0).child(on).child(field.build(k)).child(list).child(group.build(k)).children(pushed).child(buttons)
}

/// Where the merge or rebase that stopped is, what holds it up, and the ways out.
fn stopped(s: &State, k: &Kit, operation: &Operation) -> El {
    let conflicted = s.overview.conflicted();
    let said = match conflicted.len() {
        0 => "No conflicts are left. Continue takes what is staged.".to_owned(),
        n => format!("{} to settle in your editor, then stage.", plural(n, "conflicted file")),
    };
    let files = conflicted.iter().map(|path| one_line((*path).to_owned()).truncate_head().font(k.ty.mono).color(k.c.text_base).px(8.0));
    let buttons = row()
        .w_full()
        .gap(8.0)
        .justify_end()
        .child(Button::new("Abort").variant(ButtonVariant::Ghost).disabled(s.running.is_some()).on_press(State::ask_to_abort).build(k))
        .child(Button::new("Continue").disabled(!s.can_continue()).on_press(State::continue_operation).build(k));
    col()
        .key("stopped")
        .w_full()
        .px(16.0)
        .pb(16.0)
        .gap(8.0)
        .child(text(underway(s, operation)).font(k.ty.ui_medium).color(k.c.text_base).wrap_anywhere())
        .child(text(said).font(k.ty.ui).color(k.c.text_muted).wrap_anywhere())
        .child(dialog_list("conflicts").children(files))
        .child(buttons.pt(8.0))
}

/// The remotes, each with its URL, and a way to add one.
fn remotes_dialog(s: &State, k: &Kit, overlays: &mut Vec<El>) {
    if !s.managing_remotes {
        return;
    }
    let idle = s.running.is_none();
    let rows = s.overview.remotes.iter().map(|remote| {
        let name = remote.name.clone();
        row()
            .key(format!("remote-{}", remote.name))
            .w_full()
            .h(PICKER_ROW_HEIGHT)
            .px(8.0)
            .gap(12.0)
            .items_center()
            // A column as wide as the name field, which the URL can't squeeze.
            .child(row().w(REMOTE_NAME_WIDTH).min_w(REMOTE_NAME_WIDTH).child(one_line(remote.name.clone()).font(k.ty.ui_medium).color(k.c.text_base)))
            .child(one_line(remote.url.clone()).truncate_head().font(k.ty.ui).color(k.c.text_muted))
            .child(row().grow(1.0))
            .child(small_button("Remove").disabled(!idle).on_press(move |s: &mut State| s.ask_to_remove_remote(&name)).build(k))
    });
    let list = col().key("remotes").w_full().gap(2.0).children(rows);
    let list = if s.overview.remotes.is_empty() { list.child(muted(k, "No remotes yet").py(8.0)) } else { list };
    let name = TextInput::new(&s.remote_name_text)
        .width(Some(REMOTE_NAME_WIDTH))
        .placeholder(s.default_remote_name().unwrap_or("Name"))
        .label("Remote name")
        .on_edit(|s: &mut State| &mut s.remote_name_text)
        .on_submit(|s: &mut State, _: &mut Tx| s.add_remote())
        .on_key(|s: &mut State, event: &KeyEvent, _: &mut Tx| edit_by_word(&mut s.remote_name_text, event));
    let url = TextInput::new(&s.remote_url_text)
        .width(None)
        .placeholder("URL, like git@github.com:owner/project.git")
        .label("Remote URL")
        .on_edit(|s: &mut State| &mut s.remote_url_text)
        .on_submit(|s: &mut State, _: &mut Tx| s.add_remote())
        .on_key(|s: &mut State, event: &KeyEvent, _: &mut Tx| edit_by_word(&mut s.remote_url_text, event));
    let add = row()
        .key("add-remote")
        .w_full()
        .gap(8.0)
        .items_center()
        .child(name.build(k))
        .child(col().grow(1.0).min_w(0.0).child(url.build(k)))
        .child(Button::new("Add").disabled(!s.can_add_remote()).on_press(State::add_remote).build(k));
    let content = col().w_full().px(16.0).pb(16.0).gap(12.0).child(list).child(add);
    Dialog::new("remotes", "Remotes").width(PICKER_WIDTH).fit().open(true).on_close(State::close_remotes).child(content).build(k, overlays);
}

/// The file overlay: one worktree file whole, over the review.
fn browse_overlay(s: &State, k: &Kit, insets: ChromeInsets, overlays: &mut Vec<El>) {
    let browser = &s.browser;
    if !browser.open {
        return;
    }
    overlays.push(scrim("browse-scrim", k));
    let content = match &browser.error {
        Some(error) => browse_message(k, error.clone()),
        None if browser.path().is_none() => {
            let how = if browser.tree_open { "Pick a file to open it" } else { "Open a file to see it whole" };
            browse_message(k, how.to_owned())
        }
        None if let Some(editing) = &browser.editing => file_editor(s, k, editing),
        None if browser.diff.files().is_empty() => col().w_full().grow(1.0),
        None => {
            remember_scroll(s);
            DiffView::new(|s: &State| &s.browser.diff, |s: &mut State| &mut s.browser.diff).key(BROWSED).fold_row(FoldRow::LineInfo).build(s, k)
        }
    };
    let panel = col()
        .key("browse-panel")
        .role("dialog")
        .label("File")
        .w_full()
        .h_full()
        .min_h(0.0)
        .radius(8.0)
        .clip_rounded(8.0)
        .fill(k.c.bg_base)
        .border(1.0, k.c.border_base)
        .child(browse_bar(s, k))
        .child(row().w_full().grow(1.0).min_h(0.0).children(file_sidebar(s, k)).child(col().grow(1.0).min_w(0.0).h_full().min_h(0.0).child(content)))
        .children(find_card(s, k))
        .modal(true, State::close_browser);
    overlays.push(el().key("browse-layer").absolute(0.0, 0.0).w_full().h_full().padding(BROWSE_MARGIN).pt(browse_top(insets)).child(panel));
}

/// The overlay's file as text to edit, under a header saying whether it is saved.
fn file_editor(s: &State, k: &Kit, editing: &Editing) -> El {
    remember_edited_scroll(s);
    let status = match (editing.disk_changed, editing.unsaved()) {
        (true, _) => Some(("Changed on disk", k.c.warning.fg)),
        (false, true) => Some(("Unsaved", k.c.text_muted)),
        (false, false) => None,
    };
    let status = status.map(|(label, ink)| one_line(label.to_owned()).font(k.ty.ui).color(ink));
    let save = Button::new("Save").variant(ButtonVariant::GhostMuted).control_size(ControlSize::Small).shortcut(key_label(SAVE)).disabled(!editing.unsaved()).on_press(State::save_file);
    let header = status_line()
        .child(one_line(editing.path.clone()).truncate_head().font(k.ty.ui).color(k.c.text_base))
        .children(status)
        .child(row().grow(1.0))
        .child(save.build(k));
    let editor = CodeEditor::new(&editing.text)
        .language_opt(rune_kit::syntax::lang_for_path(&editing.path).map(str::to_owned))
        .label(editing.path.clone())
        .plain()
        .reveal_caret_on_focus(true)
        .on_edit(|s: &mut State| s.browser.edited_text());
    // The match found, which the editor doesn't draw selected while the find field has focus.
    let (start, end) = editing.text.range();
    let editor = if s.finding && start < end { editor.spans(vec![Span::new(start, end).bg(k.selection(), 0.0)]) } else { editor };
    let viewport = col().key(EDITED_SCROLL).w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).child(col().key("text").w_full().child(editor.build(k)));
    col().w_full().grow(1.0).min_h(0.0).child(sheet_header(k, "edited-header", header)).child(viewport)
}

/// Where the file overlay starts, below the window's buttons.
fn browse_top(insets: ChromeInsets) -> f32 {
    BROWSE_MARGIN.max(controls_height(insets)) + insets.top
}

/// Dims what lies under an overlay.
fn scrim(key: &str, k: &Kit) -> El {
    el().key(key).absolute(0.0, 0.0).w_full().h_full().fill(k.c.scrim).a11y_hidden()
}

/// `message` in place of the overlay's file.
fn browse_message(k: &Kit, message: String) -> El {
    col().w_full().grow(1.0).center().padding(16.0).child(text(message).font(k.ty.ui).color(k.c.text_muted).wrap_anywhere())
}

/// The worktree's files beside the overlay's file, marked when changed, while the tree shows.
fn file_sidebar(s: &State, k: &Kit) -> Option<El> {
    let browser = &s.browser;
    if !browser.tree_open {
        return None;
    }
    let content = if browser.tree.is_empty() {
        muted(k, if browser.walking() { "Looking for files…" } else { "No files" }).py(8.0)
    } else {
        let changed = k.c.text_accent;
        let tree = Tree::new(|s: &State| &s.browser.tree, |s: &mut State| &mut s.browser.tree, FileNode::label).row(move |node, row| {
            let item = TreeItem::file(node, row);
            if node.data == Some(true) { item.dot(changed) } else { item }
        });
        let tree = tree.name("Files").on_select(|s: &mut State, path: &str, tx: &mut Tx| s.browse_tree_file(path, tx));
        tree.build(s, k).grow(1.0).min_h(0.0)
    };
    let sidebar = col().key("browse-files").w(FILE_TREE_WIDTH).h_full().min_h(0.0).padding(8.0).border_sides([0.0, 1.0, 0.0, 0.0], k.c.border_base);
    Some(sidebar.child(content))
}

/// The file overlay's toolbar: the file tree's and changes' toggles, back and forward, then
/// another file and close.
fn browse_bar(s: &State, k: &Kit) -> El {
    let visit = |glyph: &'static Icon, help: &str, forward: bool| {
        action_icon(glyph, help.to_owned(), !s.browser.can_go(forward)).on_press(move |s: &mut State| s.browse_visit(forward)).build(k)
    };
    let pick = Button::new("Open a file").variant(ButtonVariant::GhostMuted).control_size(ControlSize::Small).shortcut(key_label(FILE_PICKER)).on_press(State::open_file_picker);
    let close = action_icon(&rune_kit::glyphs::CLOSE, "Close (Escape)".to_owned(), false).on_press(State::close_browser).build(k);
    let shown = s.browser.tree_open;
    let files = action_icon(&FILE_TREE_ICON, format!("{} files ({})", if shown { "Hide" } else { "Show" }, key_label(BROWSE_FILES)), false).label("Files").pressed(shown);
    let files = files.on_press_tx(move |s: &mut State, tx: &mut Tx| s.set_file_tree(!shown, tx)).build(k);
    let changed = s.browser.changes;
    let changes = action_icon(&CHANGES_ICON, format!("{} changes", if changed { "Hide" } else { "Show" }), false).label("Changes").pressed(changed);
    let changes = changes.on_press(move |s: &mut State| s.set_file_changes(!changed)).build(k);
    let bar = status_line()
        .gap(4.0)
        .child(files)
        .child(changes)
        .child(visit(&BACK_ICON, "Back (Alt+←)", false))
        .child(visit(&FORWARD_ICON, "Forward (Alt+→)", true))
        .child(row().grow(1.0))
        .child(find_button(s, k))
        .child(pick.build(k))
        .child(close);
    sheet_header(k, "browse-bar", bar)
}

/// Shows or hides the find card.
fn find_button(s: &State, k: &Kit) -> El {
    action_icon(&rune_kit::glyphs::SEARCH, format!("Find ({FIND})"), false).pressed(s.finding).on_press(State::toggle_find).build(k)
}

/// The find card, floating in the middle of the window's bar, or of the file overlay's toolbar
/// while the overlay is open.
fn find_card(s: &State, k: &Kit) -> Option<El> {
    if !s.finding {
        return None;
    }
    let overlay = s.browser.open;
    let (current, total, unit) = match s.browser.editing.as_ref().filter(|_| overlay) {
        Some(editing) => {
            let found = find::find_in_text(&editing.text.text, &s.find_text.text);
            let (start, end) = editing.text.range();
            (find::current_in_text(&found, start..end), found.len(), ("match", "matches"))
        }
        None => {
            let diff = s.active_diff();
            let found = find::find(diff.files(), &s.find_text.text);
            (find::current(&found, diff.files(), diff.selection()), found.len(), ("line", "lines"))
        }
    };
    let count = match (current, total) {
        _ if s.find_text.text.is_empty() => String::new(),
        (_, 0) => "No matches".to_owned(),
        (Some(at), n) => format!("{} of {n}", at + 1),
        (None, 1) => format!("1 {}", unit.0),
        (None, n) => format!("{n} {}", unit.1),
    };
    let field = TextInput::new(&s.find_text)
        .width(Some(FIND_WIDTH))
        .leading_icon(&rune_kit::glyphs::SEARCH)
        .placeholder(if overlay { "Find in the file" } else { "Find in the diff" })
        .label("Find")
        .on_edit(|s: &mut State| &mut s.find_text)
        .on_change(|s: &mut State, tx: &mut Tx| s.find(Step::Here, tx))
        .on_submit(|s: &mut State, tx: &mut Tx| s.find(Step::Next, tx))
        .on_key(|s: &mut State, event: &KeyEvent, tx: &mut Tx| match event.key {
            Key::Enter if event.mods.shift => {
                s.find(Step::Previous, tx);
                true
            }
            Key::Escape => {
                s.close_find();
                true
            }
            _ => edit_by_word(&mut s.find_text, event),
        });
    let none = total == 0;
    let step = |glyph: &'static Icon, help: &str, step: Step| action_icon(glyph, help.to_owned(), none).on_press_tx(move |s: &mut State, tx: &mut Tx| s.find(step, tx)).build(k);
    let close = action_icon(&rune_kit::glyphs::CLOSE, "Close (Escape)".to_owned(), false).on_press(State::close_find).build(k);
    let mut card = row()
        .key("find")
        .role("search")
        .label("Find")
        .padding(4.0)
        .gap(4.0)
        .items_center()
        .radius(8.0)
        .fill(k.c.layer_01)
        .border(1.0, k.c.border_base)
        .child(field.build(k))
        .child(one_line(count).w(FIND_COUNT_WIDTH).font(k.ty.ui).color(k.c.text_muted).px(4.0))
        .child(step(&rune_kit::glyphs::CHEVRON_UP, "Previous (Shift+Enter)", Step::Previous))
        .child(step(&rune_kit::glyphs::CHEVRON_DOWN, "Next (Enter)", Step::Next))
        .child(close);
    for shadow in k.shadow_layers(&k.elevation.overlay) {
        card = card.box_shadow(shadow);
    }
    let height = if overlay { BROWSE_BAR_HEIGHT } else { BAR_HEIGHT };
    Some(row().key("find-layer").absolute(0.0, 0.0).w_full().h(height).justify_center().items_center().child(card))
}

/// Keeps where the file overlay's editor is scrolled to, which its viewport forgets on closing.
fn remember_edited_scroll(s: &State) {
    if let (Some(viewport), Some(text)) = (rune::memo::window_layout(EDITED_SCROLL), rune::memo::window_layout(&format!("{EDITED_SCROLL}/text"))) {
        s.browser.scrolled.set([viewport[0] - text[0], viewport[1] - text[1]]);
    }
}

/// Keeps where the file overlay's diff is scrolled to, which its viewport forgets on closing.
fn remember_scroll(s: &State) {
    if let (Some(viewport), Some(rows)) = (rune::memo::window_layout(BROWSED_SCROLL), rune::memo::window_layout(&format!("{BROWSED_SCROLL}/rows"))) {
        s.browser.scrolled.set([viewport[0] - rows[0], viewport[1] - rows[1]]);
    }
}

/// Every file of the working tree on offer, the recent and changed ones first, in a card at
/// the top of the file overlay, over its toolbar.
fn file_picker(s: &State, k: &Kit, insets: ChromeInsets, overlays: &mut Vec<El>) {
    let Some(active) = s.browser.picker else { return };
    let field = TextInput::new(&s.browser.picker_text)
        .width(None)
        .placeholder("Find a file by name or path")
        .label("File")
        .on_edit(|s: &mut State| &mut s.browser.picker_text)
        .on_change(|s: &mut State, tx: &mut Tx| {
            s.rank_files();
            reveal_row(tx, "picked", "file", s.browser.picker);
        })
        .on_submit(|s: &mut State, tx: &mut Tx| s.pick_file(s.browser.picker.unwrap_or_default(), tx))
        .on_key(|s: &mut State, event: &KeyEvent, tx: &mut Tx| match event.key {
            Key::Up | Key::Down => {
                s.browser.move_picker(if event.key == Key::Up { -1 } else { 1 });
                reveal_row(tx, "picked", "file", s.browser.picker);
                true
            }
            _ if edit_by_word(&mut s.browser.picker_text, event) => {
                s.rank_files();
                true
            }
            _ => false,
        });
    let rows = s.browser.offer.iter().enumerate().map(|(index, path)| file_row(s, k, path, index == active, index));
    let list = dialog_list("picked").role("listbox").children(rows);
    let none = if s.browser.walking() { "Looking for files…" } else { "No files match" };
    let list = if s.browser.offer.is_empty() { list.child(muted(k, none).py(8.0)) } else { list };
    let escape = if s.browser.open { "Escape goes back to the file" } else { "Escape closes" };
    let hint = text(format!("Enter opens the file, {escape}")).font(k.ty.text_small).color(k.c.text_faint).px(8.0);
    let mut card = col()
        .key("file-picker")
        .role("dialog")
        .label("Open a file")
        .w_full()
        .max_w(FILE_PICKER_WIDTH)
        .padding(12.0)
        .gap(10.0)
        .radius(8.0)
        .fill(k.c.layer_01)
        .border(1.0, k.c.border_base)
        .child(field.build(k))
        .child(list)
        .child(hint);
    for shadow in k.shadow_layers(&k.elevation.overlay) {
        card = card.box_shadow(shadow);
    }
    let card = card.token_motion(k.motion.overlay).modal(true, State::close_file_picker);
    // Without the overlay, the picker stands alone over the review.
    if !s.browser.open {
        overlays.push(scrim("file-picker-scrim", k));
    }
    overlays.push(el().key("file-picker-layer").absolute(0.0, 0.0).w_full().h_full().padding(BROWSE_MARGIN).pt(browse_top(insets) + FILE_PICKER_TOP).center().items_start().child(card));
}

/// A file in the picker: its name, then its folder, marked when it has changes.
fn file_row(s: &State, k: &Kit, path: &str, active: bool, index: usize) -> El {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let changed = s.overview.files.contains_key(path).then(|| text("•").font(k.ty.ui_medium).color(k.c.text_accent).help("Changed"));
    let folder = (!folder.is_empty()).then(|| one_line(folder.to_owned()).truncate_head().max_w(PLACE_MAX_WIDTH).font(k.ty.text_small).color(k.c.text_faint));
    let trailing = row().gap(8.0).items_center().shrink().min_w(0.0).children(folder).children(changed);
    picker_row(k, format!("file{index}"), name.to_owned(), Some(trailing), active, move |s, tx| s.pick_file(index, tx))
}

/// Pins the dialog just built to the top of the window, so it holds still as its list shrinks.
/// Dialog pushes the layer centring its panel last.
fn pin_to_top(overlays: &mut Vec<El>) {
    if let Some(layer) = overlays.pop() {
        overlays.push(layer.justify_start());
    }
}

/// A command in the palette, its key at the end.
fn palette_row(k: &Kit, command: &Command, active: bool, index: usize) -> El {
    let shortcut = command.shortcut.map(|key| text(key_label(key)).font(k.ty.mono).color(k.c.text_faint));
    picker_row(k, format!("command{index}"), command.title(), shortcut, active, move |s, tx| s.run_command(index, tx))
}

/// A folder in the open dialog, with where it is or whether it is a repository.
fn choice_row(k: &Kit, choice: &Choice, active: bool, index: usize) -> El {
    let detail = (!choice.detail.is_empty()).then(|| one_line(choice.detail.clone()).truncate_head().max_w(PLACE_MAX_WIDTH).font(k.ty.text_small).color(k.c.text_faint));
    picker_row(k, format!("folder{index}"), choice.name.clone(), detail, active, move |s, _| s.open_choice(index, Target::ThisWindow))
}

/// A dialog's list, which scrolls once taller than `DIALOG_LIST_MAX_HEIGHT`.
fn dialog_list(key: &str) -> El {
    col().key(key).w_full().max_h(DIALOG_LIST_MAX_HEIGHT).scroll(ScrollSpec { stick_bottom: false }).gap(2.0)
}

/// Scrolls the dialog list `list` to its row `row`, keyed `prefix` and its index.
fn reveal_row(tx: &mut Tx, list: &str, prefix: &str, row: Option<usize>) {
    if let Some(row) = row {
        tx.scroll_into_view_in(list, format!("{prefix}{row}"));
    }
}

/// A row of a dialog's list, `trailing` at its end. The highlighted one is marked, as Enter
/// picks it.
fn picker_row(k: &Kit, key: String, title: String, trailing: Option<El>, active: bool, pick: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    let marker = row().w(PICKER_MARKER_WIDTH).children(active.then(|| text("›").font(k.ty.ui_medium).color(k.c.text_faint)));
    let item = row()
        .key(key)
        .role("option")
        .label(title.clone())
        .w_full()
        .h(PICKER_ROW_HEIGHT)
        .px(8.0)
        .gap(4.0)
        .items_center()
        .radius(k.radius.md)
        .child(marker)
        .child(one_line(title).font(k.ty.ui_medium).color(k.c.text_base))
        .child(row().grow(1.0))
        .children(trailing)
        .on_press_tx(pick);
    // Highlighted as the file lists mark their selection.
    if active { item.fill(TreeStyle::from_kit(k).selected) } else { item.hover(k.c.hover) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Shell;
    use crate::browse::RecentFiles;
    use crate::comments::Comments;
    use crate::git::testing::Fixture;
    use crate::open::Opened;

    #[test]
    fn in_a_multi_line_field_enter_starts_a_line_and_ctrl_enter_saves() {
        let fixture = Fixture::new();
        let mut state = State::new(Some(Opened::Repository(fixture.repo.clone(), Comments::load(&fixture.repo), RecentFiles::default())), Shell::default());
        state.draft_text = TextEdit::new("one".to_owned());
        let press = |mods| KeyEvent { key: Key::Enter, mods };
        let text: for<'a> fn(&'a mut State) -> &'a mut TextEdit = |s| &mut s.draft_text;
        let save: fn(&mut State) = |s| s.managing_remotes = true;

        assert!(multi_line_key(&mut state, &press(Mods::default()), text, save));
        assert_eq!((state.draft_text.text.as_str(), state.managing_remotes), ("one\n", false));

        assert!(multi_line_key(&mut state, &press(Mods { ctrl: true, cmd: true, ..Mods::default() }), text, save));
        assert_eq!((state.draft_text.text.as_str(), state.managing_remotes), ("one\n", true));
    }

    #[test]
    fn ctrl_backspace_takes_one_path_segment() {
        let press = KeyEvent { key: Key::Backspace, mods: Mods { ctrl: true, cmd: true, ..Mods::default() } };
        let mut edit = TextEdit::new("~/dev/project/".to_owned());
        edit.set_caret(edit.text.len());

        assert!(edit_by_segment(&mut edit, &press));
        assert_eq!(edit.text, "~/dev/");
        assert!(edit_by_segment(&mut edit, &press));
        assert_eq!(edit.text, "~/");

        let mut edit = TextEdit::new("C:\\Users\\me".to_owned());
        edit.set_caret(edit.text.len());
        assert!(edit_by_segment(&mut edit, &press));
        assert_eq!(edit.text, "C:\\Users\\");
    }

    #[test]
    fn ctrl_backspace_takes_one_word_of_the_line() {
        let press = |mods| KeyEvent { key: Key::Backspace, mods };
        let mut edit = TextEdit::default();
        edit.key(&KeyEvent { key: Key::Text("one two".into()), mods: Mods::default() }, None);

        edit.key(&word_chord(&press(Mods { ctrl: true, cmd: true, ..Mods::default() })).unwrap(), None);

        assert_eq!(edit.text, "one ");
        assert!(word_chord(&press(Mods::default())).is_none());
    }
}
