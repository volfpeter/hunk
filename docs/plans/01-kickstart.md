# 0001: Approach

Status: step 9 done, waiting for Peter's UI review, as is step 6. Steps 4h and 4j wait for Peter's UI review, step 4i for him to try the install on Linux and a macOS user's turn, and step 4g's `s` / `u` is still open. See [Tasks](#tasks).

## Intent

A simple desktop app for reviewing code, mostly written by agents, with the git features that review needs. Not a lazygit replacement: lazygit is a bucket of features, most of which we won't want.

Start simple and iterate. Product scope stays small and uncommon cases wait until they hurt, but the code should be great.

## The model

A **Review** is a comparison between two points. There are five:

| Review             | Compares                                         |
| ------------------ | ------------------------------------------------ |
| Changes            | `HEAD` vs worktree, with untracked files         |
| Staging            | index vs worktree, with untracked files          |
| Commit             | first parent vs commit                           |
| Branch             | merge-base with its parent vs branch tip         |
| Stash              | its parent vs the stash                          |

A pull request is not a review of its own: comments written in any review go to it (step 9).

## UI direction

Side-by-side diffs need the width, so nothing sits beside the diff. A bar picks the kind of review, a panel below it holds the list and the changed files, and the diff takes the rest.

```
┌───────────────────────────────────────────────────────────┐
│ repo main  [Changes|Staging|Commits|…]  ⟳ ↓ ↑   │
├─────────────────────────────┬─────────────────────────────┤
│ commit message, or a list   │ changed files          Split │
├─────────────────────────────┴─────────────────────────────┤
│ diff, full width                                           │
└───────────────────────────────────────────────────────────┘
```

## Decisions

The best answers so far, not rules: revisit one when the project outgrows it or a better tool fits.

- **Rune's own components throughout**, including `rune_kit::diff` and its syntax highlighting. Pierre is DOM-only and Rune has no webview.
- **Shell out to `git`.** User config, hooks and credentials come for free. Blocking `std::process` on workers, no async runtime.
- **One crate** until something forces a split.
- **File-level operations only** for now.
- **`notify` for watching.** Polling git would be dependency-free but spawns processes forever and still needs file stats to see further edits to a changed file.
- **One file order, by path.** The file list's, folders first, and the diff follows it.
- **`dirs` for app folders.** Small, and knows each platform's places.
- **Patches carry each file whole, and Rune folds them.** So every fold opens without reading files, and git still makes the diff. Parsing whole files costs the UI thread, felt only on huge ones.
- **A branch is compared with its parent**, the other local branch it has the fewest commits beyond, or the default branch, which also wins ties. The default branch is the local one named after `origin`'s, so `origin/` shows only when there is no such local branch: it read like a branch prefix. A local default branch that is behind `origin` can pull its missing commits into the diff, which pulling fixes. Every diff's title sets its two points apart with an icon of two opposite arrows, older first, as an arrow from a base to its branch read like a hierarchy. Git doesn't record which branch another grew from, and guessing beats bookkeeping that misses branches made outside the app. Comparing with the default branch mixed a stacked branch's parent into it. The diff's title names the base, so a wrong guess shows.
- **Comments go to agents, and to GitHub pull requests** (step 9). Each stores path, side, line range and quoted code, which is enough to find it in a pull request's diff. No destination abstraction: there are two, and they share nothing but the comments.

## Tasks

Work top to bottom. Tasks say what to achieve, not how to build it.

### DONE - Step 1: Review anything

Done. The five reviews, file list, unified and split diff, manual refresh, all read-only.

- [x] Show all five reviews from real repository data
- [x] Unified and split diff, split by default
- [x] Changed files list that jumps to a file in the diff
- [x] Work in a repository without commits

### DONE - Step 2: Comments for agents

Peter reviews agent-written code, comments on what's wrong, hands the comments to an agent, then reviews the follow-up. A typical round: stage what's fine, comment on the rest, and use Staging to see only what the agent changed next. That is one example, not the focus: comments work in every review.

diffle is the behaviour reference.

Tasks:

- [x] Write a comment on a line or a selected range
- [x] Write a comment on a whole file
- [x] Keep comments across restarts
- [x] Keep comments attached as the code around them changes
- [x] List comments whose code is gone as outdated, rather than losing them
- [x] Show open comments from any review, so comments made before staging stay reachable
- [x] Copy all open comments as one prompt for an agent
- [x] Resolve a comment
- [x] Edit a comment
- [x] Delete a comment
- [x] Reopen a resolved comment
- [x] Edit, delete, resolve and reopen from the Comments tab

### DONE - Step 3: Git operations

File-level only: no hunk or line staging for now. Only what normal review work needs. Actions are visible buttons, and the palette is a shortcut to them. Confirm anything destructive.

Keep in mind:

- Agents edit while Peter reads, so a refresh must not yank the view.
- Refreshing also finds comments' code again, reading their files, so a watcher should debounce.
- Stashes go by hash, because `stash@{n}` shifts as stashes come and go.
- Git runs with no stdin, so credential prompts fail. Show git's error rather than handling auth.
- An ssh passphrase prompt may be the exception: launched from a terminal, ssh reads the tty rather than stdin, so the action could hang. Not tried or handled yet.
- Discard means what the review shows: back to `HEAD` in Changes, back to the staged version in Staging.
- The view holds through a refresh, except when a file above the reader joins or leaves the diff: they stay in their file but land on its header (see `docs/rune-quirks.md`).

Tasks:

- [x] Refresh by itself when the repository changes
- [x] Stage and unstage a file
- [x] Commit, with a message
- [x] Discard a file's changes
- [x] Check out a branch and create one
- [x] Stash, and apply, pop or drop a stash
- [x] Pull and push
- [x] Command palette over the same actions

### DONE - Step 4a: Palette and navigation

The palette from step 3 lists what is possible right now. Extend it, but don't overdo it. A file in the diff collapses only from its chevron, which Rune builds: Peter accepts that, so no Rune issue.

The palette draws its own rows, since Rune's `List` has no slot for a key and its highlight is barely visible (see `docs/rune-quirks.md`). Commands carry a topic, shown as a prefix and ordered by it: `List`'s group headers repeated the prefix and cost too much height.

Tasks:

- [x] Open the palette with Ctrl+Shift+P too, keeping Ctrl+K
- [x] Navigation in the palette, showing the keys the diff already has: next and previous file and hunk
- [x] Switch the review kind from the palette
- [x] Stage and unstage everything from the palette

### DONE - Step 4b: Commit and stash

Staging is the review Peter finds most useful, since staging takes what he has reviewed out of the way. But it hides what is staged, so he can't see what a commit would take. The message box above the diff, with Commit and Stash below it, goes: both become dialogs.

That frees the panel's left half in Changes and Staging, and the panel holds two file trees there: staged on the left, unstaged on the right, lined up with the split diff's sides. The right one is today's tree, now without the staged files. A partly staged file is in both. The other reviews keep their list on the left and their files on the right.

Keep in mind:

- The staged tree is for seeing and unstaging, and must look it: in Staging its files are often not in the diff. If clicking through turns out to be missed, the likely answer is showing what is staged (`HEAD` vs index) in the diff.
- In Changes every file is in the diff, so both trees can jump to it.
- A failed commit keeps its message today. The dialog must too, and a message shouldn't be lost by closing it.
- Stash takes new files too today. The choices map to `git stash push`'s `--include-untracked` and `--staged` (git 2.35 and later), and the name to `-m`.

Built: each tree's header holds the action matching its rows, Unstage all over the staged tree and Stage all over the unstaged one. Commit and Stash were there first, but didn't match the trees below them: they live in the palette now, and get keys in step 4g. Every row has Unstage or Stage, and a folder's acts on everything under it. The diff's order still comes from a tree of all its files, since the unstaged tree no longer holds them all in Changes. The staged tree marks nothing outside Changes, so it never looks like it moved the diff. Not handled: stashing tracked changes when only new files changed does nothing, silently, as git does.

Tasks:

- [x] Show staged and unstaged files apart, in Changes and Staging
- [x] Commit from a dialog, replacing the message box and its buttons
- [x] Stash from a dialog: name the stash and pick what goes: tracked changes, those and new files, or only what's staged

### DONE - Step 4c: Open a repository

Switching repositories is the hard part: comments, the watcher, the loads and all the state belong to one repository. Refactor for it first, before more features build on the one-repository shape.

- **One dialog** for recents and the file system, on Ctrl+O and on the repository name in the bar. Empty, it lists recent repositories, newest first, dropping those that no longer exist. Typing a path like `~/dev/p/hunk` completes folders and marks which are repositories. Typing a name lists the recent repositories it matches first. Listing folders is IO, so it stays off the UI thread.
- **Start as Zed does, never in the dialog.** Only a folder passed as an argument counts (`hunk .`), never the current one, so a launcher and a terminal behave alike. A folder inside a repository opens that repository. A folder that isn't in one shows a placeholder: initialise it with one click, or open a project. With no folder, the last repository opens if it still exists. Otherwise an empty window offers "Open a repository" and its hotkey, without init, since nobody picked a folder. When this lands, `cargo run` needs `-- .` to review the current folder: update the commands in `AGENTS.md`.
- **The repository name** reads `<user-or-org>/<project>`, from `origin`'s URL, else the first remote's, else the folder's name.
- **Recents are app state**, in `dirs`' state folder, or its data folder where there is none (macOS). The only state outside `<git-dir>/hunk/`: add it to the invariants when it lands.

Built: `State` is the open repository's state, all of it but its `Shell`, which holds what outlives a switch. Opening rebuilds `State` around the carried `Shell` (keeping the diff's layout), so nothing of the old repository survives: dropping its loads drops their answers, and dropping the watcher stops its thread. Opening finds the repository on a worker, comments included. It is refused while an action runs, whose outcome would go unseen. The start reads its folder and recents on the main thread before the window opens, as before. A path typed without `/` or `~` starts at the home folder. The name is the last two parts of a remote URL with a host, so a local remote gives the folder's name. Step 4f can grow that parser into host, owner and project.

Tasks:

- [x] Let the app switch repositories
- [x] Open dialog with recents and path completion
- [x] Remember recent repositories, forgetting those that are gone
- [x] Start as Zed does: the folder passed, else the last repository, else an empty window
- [x] Name the repository `<user-or-org>/<project>`

### DONE - Step 4d: Branches and remotes

The remote side of everyday work, without a terminal: switching to a colleague's or an agent's branch, fetching, and wiring up a new repository's `origin`.

Keep in mind:

- **One branch switcher**, a dialog, from the branch name in the bar and from the palette. Local branches come first, newest first. After a separator come remote branches that have no local branch. Typing filters both. It creates branches too, as Zed's does: a name that no branch has offers to create it. The New branch dialog goes.
- **A remote-only branch checks out as a local branch tracking it.** `git switch <name>` guesses this only when exactly one remote has the branch. Otherwise pass `--track <remote>/<name>`.
- **Fetch gets every remote and prunes**, so the switcher stops offering branches that were deleted on the remote. It fails on credentials the way pull does.
- **The remotes dialog** lists each remote with its URL. It adds a remote from a name and a URL, with the name defaulting to `origin` when there is none. It removes a remote only after a confirm, because git drops that remote's branches with it. Push already sends a new branch to `origin`.

Built: the branch name in the bar opens the switcher, and the Branches review lost its New branch button. A remote-only branch always checks out with `--track` and the full ref, so there is no guessing and no clash with a local branch named `<remote>/<branch>`. The switcher lists every match, scrolling past ten rows as every dialog list does, highlights the first match rather than the new branch, and offers no new branch for a name with spaces. The current branch is listed, and picking it only closes the switcher. Fetch and Remotes sit in the switcher's footer, since the bar already overflows (step 5). Fetch is offered only with a remote. The Branches review selects the current branch when it opens, and moves to the branch switched to, from the app or a terminal. An empty name field means `origin` unless a remote has that name. Adding doesn't fetch. Not handled: a remote named with a leading `-` can be added, and then breaks fetching every remote.

Tasks:

- [x] Switch or create a branch from one dialog: local branches, then those only on a remote, on Ctrl+B and Ctrl+Shift+B
- [x] Check out a branch that only exists on a remote, tracking it
- [x] Fetch, on Ctrl+Shift+F
- [x] Add and remove remotes from a dialog

### DONE - Step 4e: Bar and Comments page

The bar mixed reviews with something that isn't one, and named its actions badly. The Comments tab showed one comment at a time, inside a review's diff, beside a file tree that meant nothing there.

Bar:

- **Reviews in the order of their reach**: Staging, Changes, Branches, Commits, Stashes. Staging is part of Changes, which is part of the branch. Commits splits the branch into pieces, and stashes sit off to the side. Staging is the default, on start and on switching repositories.
- **Comments leaves the segmented control**, since it compares nothing. It becomes a button on the right with the open count. While the page is open no segment is selected; a segment, or the button again, goes back to a review. The control also gets much narrower, as every segment is as wide as the widest label, which was "Comments (n)".
- **Icons on the right, with tooltips and shortcuts**: Commit, Pull and Push. Pull and Push keep their counts beside the icon, the only thing on them worth reading. Commit, the main action of the Staging workflow and so far only in the palette, gets a label too, so it reads as the main action. Our own SVG icons, as Rune has none for git. Reversed in step 4f: the right of the bar is icons and counts only.
- **Refresh leaves the bar.** The watcher refreshes by itself, and the palette keeps Refresh. The watcher's error message must point there.

Comments page:

- **One sheet in place of the panel and the diff**: a `DiffView` with an entry per comment, open first, then outdated, then resolved. Rows are keyed by position, so entries can share a path, and the real path keeps syntax highlighting.
- **Each entry shows the code it was written on**: a snippet of the diff with context above and below, and the comment card under its last line, the same card as in the diff. The header has the location, review and badges, with Copy and Show in diff. Show in diff opens its review at the comment.
- **Snippets are saved with the comment**, when it is written. They need no git and no file reads, and outdated comments still show what they were about. A snippet is what was commented on, so its line numbers can differ from the header's location once the code moves, as on GitHub. Comments written before this have no snippet and show only their lines.
- **Resolved comments start collapsed**, through `DiffView`'s chevron. Rebuilding the entries resets that, so keep what the reader opened or closed.
- **Copy all skips outdated comments**, and its label counts what it copies: "Copy 3 open comments". A single comment, outdated or not, copies from its own header. "Copy prompt" goes everywhere, palette included.
- To check: a whole-file comment has no lines; it needs a sensible entry.

Unified or Split becomes one setting for every diff, kept across restarts. That is app state beside the recent repositories: update the invariant when it lands.

Built: Comments is a page, not a review: the kind under it stays, so the button goes back to it. Copy all left the bar, for the page's header and the palette, as the bar overflows (step 5) and the page shows what gets copied. Each entry's header holds its lines now, the review it was written in, its status, Copy and Show in diff, so the card under it drops its location and badge and keeps its actions beside its text. Show in diff is offered only while the review is on offer: a commit beyond the list, a dropped stash or a deleted branch has none. A snippet is three rows above and below the lines, a removed line counting as one, within one hunk unless the diff holds the whole text. A whole-file comment keeps the first seven lines of its first hunk, and its card goes under the last. A comment with neither a snippet nor lines, a whole-file one from before this, gets no entry and shows above the entries. Rune opens a snippet that doesn't start at line 1 with a gap row counting the lines before it (see `docs/rune-quirks.md`). The page rebuilds only when a comment comes, goes or changes status, and an entry keeps what the reader opened or closed while it stays resolved or open.

Tasks:

- [x] Reorder the reviews, Staging first and the default
- [x] Comments as a button on the right of the bar, and icons for Commit, Pull and Push; Refresh only in the palette
- [x] Unified or Split as one setting for every diff, kept across restarts
- [x] Save a snippet of the diff with each new comment
- [x] Comments page: every comment with its snippet, open, outdated, then resolved, resolved collapsed
- [x] Copy one comment, and copy every open comment that isn't outdated

### DONE - Step 4f: Pull requests

Match a branch to its pull request, and open one, on GitHub and on Forgejo or Gitea. Reviewing a pull request in the app comes later.

Keep in mind:

- **The forge comes from the remote's URL**, the same URL that step 4c parses for the repository's name. github.com means GitHub. Any other host is taken to be Forgejo or Gitea.
- **Opening a pull request goes to the forge's own form, in the browser**: `<host>/<owner>/<repo>/compare/<base>...<branch>` on all three. The base is the branch's parent, as the Branches review finds it, so a stacked branch's pull request shows only its own commits. It needs no auth, and templates, reviewers and labels work out of the box. An in-app dialog waits until it hurts.
- **On GitHub, `gh` finds a branch's pull request**, with `--json` output and its own auth. That makes it a second spawned program, so it gets its own module, as git has.
- **Forgejo and Gitea have no CLI with machine-readable output.** `fj` prints only for people and can't search by branch. Their HTTP API can (`/api/v1/repos/<owner>/<repo>/pulls`), but private repositories need a token. Decided: on Forgejo and Gitea the app only opens pull requests for now. Showing a branch's pull request there waits for an HTTP client and a token setting.

Built: the pull request sits in the Branches review's header, beside Check out, for the selected branch: its number, title and status, or Create pull request. The repository is the one the bar names, `origin`'s first, as Push publishes there too. Branches go by their local names, and a base that is only on a remote loses its remote's prefix. A base of `HEAD` leaves the forge to pick its default branch. `gh` gets the repository explicitly (`--repo host/owner/repo`), so it never guesses or prompts, and the open pull request wins over newer closed ones; other repositories' branches of the same name don't count. The bar shows the current branch's pull request too, left of Commit: an icon and its number, the rest in the tooltip, and nothing when there is none, as the bar overflows (step 5). The icon's shape says where the pull request stands, as GitHub's do: open, draft (its line dashed), merged, closed (its arrow crossed out). Shape rather than colour, since green and red mean added and removed lines here, and colour alone fails colour-blind readers. Only an open one is in full ink; a draft, merged or closed one is muted, as it asks for no attention.

That made the right of the bar uniform: every button is an icon, with a count when there is something to count, and its tooltip says what the count is. Comments and Commit lost their labels, reversing step 4e's decision to label Commit so it reads as the main action: its count now does that job, showing up exactly when something is ready to commit. Commit counts staged files only, not what a commit with nothing staged would take: that count would drop as files get staged, which looks broken while staging. With nothing staged it shows no count but still commits everything, and its dialog says so first. The bar now fits a window 900 points wide. Answers are kept by branch, and `gh` runs only for a branch not asked about yet, not on the watcher's refreshes, since agents' edits would call the API all day. The window regaining focus, Refresh from the palette and Fetch ask again for the current and the selected branch, keeping the old answers on screen meanwhile. Until `gh` answers, nothing shows on GitHub. When it can't look, Create pull request shows, its tooltip saying why. Not handled: a branch whose name differs on its remote, an ssh host alias (`git@github-work:`), which reads as Forgejo, and GitHub Enterprise.

Tasks:

- [x] Open a pull request for a branch, in the browser
- [x] Show a branch's pull request on GitHub, and open it in the browser

### Done - Step 4g: Hotkeys

Hotkeys go in before the layout is reworked, so the keys are assigned once and the rework can place their hints. Give the frequent actions a key. Step 4h adds an overlay listing them.

Decided, so a new key can be guessed from its kind:

- **Ctrl+key opens a picker or switcher**, changing nothing until you pick: K the palette, O a repository, B the branches (step 4d), H the keys (step 4h), later P a file in the diff. Ctrl+digit goes to a page: 1 to 5 the reviews in the bar's order, 0 the comments page.
- **Ctrl+Shift+key runs a git operation**: S stash, ↓ pull, ↑ push, B branches as an alias of Ctrl+B, F fetch (step 4d), R the current branch's pull request. Ctrl+Shift+P stays free: it was the palette's alias, and a VS Code habit shouldn't land on a git operation. C copies the open comments, the one exception: Commit lost it as an alias in step 4h, since Ctrl+Enter is its key.
- **Ctrl+\\ switches the diff between unified and split**, VS Code's key for splitting an editor.
- **Ctrl+Enter confirms a dialog**, and with none open starts a commit.
- **Bare keys act on what has focus**: moving through the diff, and `s` / `u` to stage and unstage.

Built: a key runs the palette command showing it, so it works exactly when the palette offers it. Git keys do nothing while a dialog or the palette is open. A text field keeps the keys it uses, so Ctrl+Shift+↑ in a comment selects text rather than pushing.

Committing with nothing staged commits everything, as most apps do, new files that aren't ignored included. That made a commit key that did nothing when nothing was staged look broken. The commit dialog shows what will happen, so nothing goes in unseen:

- **Split side by side**: a summary on the left, the message and Commit on the right. The dialog widens so a message still shows about 72 columns.
- **The summary describes the commit, not the index**, so "staged" never appears: "This commit" counts new, changed and deleted files, hiding empty rows. Status runs with `--no-renames`, so a rename counts as one deleted and one new. "New" catches a stray file nobody meant to commit.
- **"Stays uncommitted" shows only when something is staged.** Its "partly committed" row, in the warning colour, counts files the commit takes only part of, as that often means something was forgotten. A partly committed file counts in "This commit" too, as its staged part goes in. "Not included" counts the rest.
- **One Commit button**: with nothing staged it reads "Commit all N files", stages everything, then commits. Git has no single command for that with new files, so a commit that fails, say on a hook, leaves everything staged.
- Later, each row may open into its files.

Tasks:

- [x] Keys for commit, stash, pull and push
- [x] Commit everything when nothing is staged, with the dialog summarising what the commit takes
- [x] `s` / `u` stage and unstage the focused item: a row in either file tree, else the diff's file. They act on focus rather than the diff's top file, so they aren't the palette's Stage and Unstage, and the key overlay (step 4h) doesn't pick them up: give them rows there by hand.

### Done - Step 4h: Hotkey overlay

Lists every key, grouped as the palette groups its commands, so keys can be found without remembering them.

- **Ctrl+/ opens it**, a picker-kind key by the rules above. The icon sits at the far right of the bar, with a tooltip showing the key.
- **Same topics, same order as the palette**, with Ctrl+K (open the palette) as the first line above them. Built from the palette's commands, so a command that gains a key, or a new command from step 4j, shows up without touching the overlay. Commands without a key are left out.
- It lists keys, it doesn't run anything. Keys Rune provides itself (text fields, lists and the like) are left out. Our own bare keys that the palette doesn't hold, like `s` / `u`, need a place in the same list.

Built: the palette's commands carry whether they can run now, rather than leaving out those that can't, so the overlay lists every key, Push's included when there is nothing to push, while the palette and the keys still offer only what can run. The overlay is a dialog, so git keys do nothing under it, and Ctrl+/ closes it again, or swaps the palette for it. A command can carry a second key, shown after its own, which only Switch branch has. The overlay is "Keyboard shortcuts", in two columns split between topics so the taller is shortest, as a window 600 points tall must hold it all: `Dialog` doesn't scroll content taller than the window.

Peter rethought the topics, for the palette too, around what a command acts on: Application (Command palette, in the overlay only, Open repository, Keyboard shortcuts, Copy open comments), Git, View (the five views, Comments and the diff's layout), File, then Navigation. Topics of one command felt off. The palette opens on Open repository. The bar's pages are **views** to the user, as reviewing is what the app is for, not what a page is called: the user guide, features list and palette say view. The model keeps `Review`, a comparison of two points, and the code its names. `s` / `u` don't exist yet, so nothing of theirs is listed.

Tasks:

- [x] Overlay listing every key, on Ctrl+/ and from a question-mark icon at the right of the bar

### DONE - Step 4i: Install from a local clone

Run the app from the launcher instead of `cargo run`. Linux and macOS only.

Decided:

- **The installer is a script in the repository, run from a clone.** It builds the clone (`cargo build --release`) and copies the binary out to a stable place, so `cargo clean`, `CARGO_TARGET_DIR` or a half-done rebase in the clone can't break the installed app. Updating is `git pull` and running the script again. A `curl | sh` that clones for you, and prebuilt release binaries, wait until there is something to release; the script is the part they would reuse.
- **A desktop entry and a `hunk` command on `PATH`**, as step 4c's start is built around `hunk .`. Linux: a `.desktop` file in `~/.local/share/applications`, the SVG icon in `hicolor/scalable/apps` of the user's icon folder, and the binary itself in `~/.local/bin`. macOS: a minimal `.app` in `~/Applications`, built locally so Gatekeeper has nothing to object to. The script branches on `uname`.
- **The app id is `io.github.volfpeter.hunk`**, reverse-DNS from the repository's home (`io.github`, as `com.github` would claim github.com). The window reports it (`rune::set_app_id`), and the desktop entry and icon are named after it, so Wayland compositors match the window to its entry and icon. Wayland only: no X11 `StartupWMClass`.
- **The script uninstalls too**, removing everything it installed.
- **The launcher must not keep a process attached.** A desktop entry detaches by nature, so nothing extra is needed. Detaching a terminal `hunk`, as `zed` does, is not part of this step.
- **The icon**: a pull-request glyph (two nodes, a curve, an arrow), in mid green on a rounded tile. Mid green, as dark green vanishes on dark launchers, and green is an open pull request's colour. It should read at 16 to 32 points, so it stays plain. Drawn as an SVG. The macOS `.icns` is rendered from it once and committed, so the script needs only `cargo`.
- **macOS is left to a macOS user**, who can't be Peter. Build the `.app` as best we can, untested. A known trap for them: an app started from Finder or Spotlight gets launchd's bare `PATH`, without `/opt/homebrew/bin`, so a Homebrew `gh` isn't found and pull requests quietly show as "can't look" (`git` survives as `/usr/bin/git`). Zed reads the login shell's environment at start; a launcher in the `.app` running the binary through the login shell is the cheap fix. Rendering the `.icns` is theirs too.

Built: `install.sh` at the root, with `--uninstall`. It honours `XDG_DATA_HOME` and finds the binary through `cargo metadata`, so `CARGO_TARGET_DIR` works. Files are replaced by renaming, so a running `hunk` doesn't block an update. On macOS, `hunk` in `~/.local/bin` links into the bundle, the bundle is signed ad hoc, and the `.icns` is used once `assets/icon.icns` exists. The app id is written in `src/main.rs` and the script, both. Nothing runs `update-desktop-database`: the entry declares no file types, and it would leave a cache behind.

Tasks:

- [x] Install and uninstall script: build the clone, copy the binary out, add the launcher entry, icon and `hunk` command on Linux, and the `.app` on macOS (untested); report the app id from the window; add a short install section to `docs/how-to-use.md`
- [x] Icon: the pull-request glyph as an SVG
- [ ] macOS, for a macOS user: try the `.app`, fix `PATH` for `gh`, render and commit the `.icns`

### DONE - Step 4j: More git operations

Common operations still missing, found by asking what a reviewer does after the review: fold in another branch, undo a commit, throw work away. Same rules as step 3: file-level, visible controls where they have a place, the palette as shortcut, confirm anything destructive, and show git's error. Keys follow step 4g's rules, and the overlay picks them up from the palette.

Keep in mind:

- **Merge and rebase take a branch, the current one onto or with another.** A right-click menu on a branch in the Branches review is the natural home, beside Check out: "Merge into current", "Rebase current onto this". The palette offers them through the branch picker. Conflicts are not resolved in the app: stop and say so, and offer Abort (`merge --abort`, `rebase --abort`). The app must show a merge or rebase in progress, and a refresh must not hide it.
- **Rebase rewrites history.** Confirm it, and say when the branch is already pushed.
- **Discard everything** from the palette, meaning what the review shows (step 3): back to `HEAD` in Changes, to the staged version in Staging. New files are included only after the confirm says how many go. It is the most destructive command in the app, so no key.
- **Undo the last commit, keeping its changes staged** (`reset --soft HEAD~1`). Offered only when the commit has no merge parent and, if it was pushed, with a warning. The commit message should come back into the next commit dialog, as it is half the work.
- Candidates, to be cut or confirmed with Peter before building: amend the last commit, cherry-pick or revert a commit (from the Commits review's context menu), delete a branch (local, and the remote's), rename a branch, reset a branch to a commit, set an upstream. Skip the ones that don't hurt yet.

Decided with Peter: no right-click menu, as Rune's `Tree` can't tell which row was clicked, and no header buttons, which wouldn't say what happens. **One dialog, Merge or rebase, on Ctrl+Shift+M** and in the palette, holding the extra complexity: it lists the other branches (local, then only on a remote) to filter and pick, and a choice whose labels say which branch goes where. Picking a row only highlights it, so the dialog is the confirm; rebasing a branch with an upstream warns there that sending it takes Force push. While a merge or rebase is in progress, the same key opens the same dialog on it, with **Abort and Continue**: without Continue a stopped rebase couldn't be finished in the app. Of the candidates, **delete a branch** (local only) and **force push** are built; force push wasn't on the list, but rebasing or undoing a pushed commit needs it, and Pull would merge the old commits back in. Amend (Undo commit and Commit do it, message included), cherry-pick, revert, rename, reset to a commit and set upstream (Push sets it) are cut.

Built: the merge or rebase in progress comes from the git dir (`MERGE_HEAD`, `rebase-merge/`), so a refresh shows it rather than hiding it. Rebases of the older apply backend (`rebase-apply/`) aren't recognised. The bar shows it in the warning colour, Merging or Rebasing with the conflict count, opening the dialog. A conflict reaches the user as git's failure message first. Conflicted files count as unstaged only, marked in the unstaged list, and Stage settles them. Staging shows a conflicted file against `HEAD`, with its markers, as git's combined diff would otherwise reach a parser that doesn't know it. Commit waits while an operation is in progress, or any file is conflicted (a stash can leave one), since committing everything would stage the markers; Continue takes what is staged, with git's message. Git runs with `GIT_EDITOR=true`, so `--continue` never waits for an editor. Undo commit (`reset --soft`, only for a commit with one parent) carries the commit's hash and refuses if another commit came meanwhile; it confirms only when the upstream has the commit, and its message goes into the commit dialog unless one was written since. Discard everything takes the files the overview lists, as explicit paths, so nothing an agent creates after the confirm goes. Delete branch acts on the branch selected in Branches, with `-D` after a confirm saying whether `HEAD` lacks its commits. Force push uses `--force-with-lease`, offered once the branch is both ahead of and behind its upstream. None of these got a key but Merge or rebase.

Tasks:

- [x] Merge a branch into the current one, and abort a merge
- [x] Rebase the current branch onto another, and abort a rebase
- [x] Show a merge or rebase in progress, with its conflicted files
- [x] Discard everything, from the palette, after a confirm
- [x] Undo the last commit, leaving its changes staged
- [x] Decide which of the candidates are worth building
- [x] Delete a branch, after a confirm
- [x] Force push, with a lease, after a confirm

### DONE - Step 4k: Several windows

Several repositories side by side, one per window, as Zed does: Enter in the open dialog opens in this window, Ctrl+Enter in a new one, and a repository another window shows comes to the front instead of opening twice. One repository never has two windows, so its review state under `<git-dir>/hunk/` keeps a single writer. Worktrees are separate repositories here, each with its own root and git dir. Starting `hunk <folder>` while the app runs still starts a second process: one instance needs talking between processes, skipped until it hurts.

Built: each window is its own `State`, from `rune::open_window`. The recents, the settings and which window shows which repository are shared on the UI thread, in an `Rc<RefCell<…>>`, so every window saves the same settings. A window notes its repository when it is built and when it opens another, and leaves the list as it closes. Coming to the front uses the window's `AppHandle::focus`, which on Wayland only requests attention: whether the window rises is the compositor's call. Headless runs open no second window, so check those by hand.

Tasks:

- [x] Open a repository in a new window with Ctrl+Enter in the open dialog
- [x] Bring the window showing a repository to the front instead of opening it twice
- [x] Title each window after its folder, as Zed does: not the remote's name, which worktrees of one repository share and the bar already shows

### Step 5: UI refinements

Peter dislikes the always-visible top panel. A left sidebar is doubtful too, because side-by-side diffs need the width, so moving the panel to the side is unlikely to be the fix. lazygit's layout is not a reference.

The panel's trouble was a lack of purpose, filled with whatever needed a place, and weak separation from the diff. Step 4b gives it a purpose in Changes and Staging, the staged and unstaged trees, so the fix may be its design rather than its removal.

A first step is done: the panel and the diff are sheets on a darker page, and the diff has a status row of its own, with the summary and Unified/Split. Still open: collapsing the panel, to one line saying what is under review rather than to nothing, with a key.

The comments page has a thin sheet of its own above the diff: each status's count with icon buttons acting on all its comments, so a delete needs no qualifier. Resolve all takes outdated comments too, since an agent's fix usually rewrites the commented lines, leaving them outdated; resolving only the open ones would resolve what the agent didn't touch. Delete outdated spares resolved comments, whose code isn't looked for. Delete all is palette-only, being rare and destructive. Every delete confirms with a count.

The current branch's pull request has a command and a key (Ctrl+Shift+R) in every view, not only in Branches with the branch selected: open it if one is known, else open the forge's form. Creating pushes first whenever the branch has no upstream or commits it lacks, as the form shows only what the forge has; a failed push stops there. The base is the branch's parent, found as the Branches review finds it, on a worker. On GitHub, before `gh` has answered, it offers to create; GitHub's form then points to the existing one. In Branches with the current branch selected, the palette offers only this command, as it does more than the selected branch's.

The palette never acts on the list's selection, which may be in a view not on screen: Apply, Pop and Drop stash and Delete branch each open a picker, the newest stash highlighted, even when there is only one. Check out left the palette, as Switch branch does it. Stashes show by their title, never their hash. The Delete key still acts on the selected row, so its command is key-only: the shortcuts list shows it, the palette doesn't.

Tasks:

- [ ] Rework the top panel: a clear purpose in every review, and clear separation from the diff (the bar also overflows narrow windows, which hides Pull and Push; step 4f's icons and counts made it fit 900 points)
- [ ] Stop new files wasting half of the split view (may need a Rune issue)
- [ ] Decide what picking the default branch should show (it's empty today)
- [x] Act on many comments at once: resolve all, delete outdated, delete resolved, delete all
- [x] Open or create the current branch's pull request from any view, with a key, pushing first

### Step 6: File overlay

Something in the diff raises a question: where does this come from, where else is it used, how does the rest of the code do it. Answering means reading code outside the diff, then getting back to the review. Exploring is the goal. Small edits would be a bonus, later.

Keep in mind:

- **An overlay, not a view.** Nearly full screen, opened when needed. The bar holds comparisons, and this compares nothing (the Comments page lesson). The diff under it doesn't move, so closing the overlay is the way back. The overlay keeps its state between openings: the file and the scroll. Closing unmounts its scroll viewport, which forgets its offset, so the overlay keeps the offset itself and puts it back on opening (see `docs/rune-quirks.md`). `Dialog` has only a fixed height or its content's, so the overlay is a layer of our own, modal as `Dialog`'s, which brings Escape.
- **The working tree only**, whatever the review compares. It never passes for a branch's, a commit's or a stash's version.
- **A file shows as a diff, whole and unified.** Peter's call, over the spike's own code view: `DiffView` already highlights, selects, copies and holds annotations, and it shows what changed. The changes are against `HEAD`, staged and unstaged together, as Changes shows them, but unfolded. An unchanged file shows whole with nothing marked, and a new file as all added. Unified always, as this is for reading code, not comparing it.
- **Ctrl+P is the main way around**: it opens a file picker, and the overlay with the picked file. In the overlay it picks another file, and Escape goes back to the file shown. With the overlay closed, the picker stands alone: the last file only shows again once picked, as it is rarely the one wanted. With nothing typed, the picker offers the files opened last, then the changed ones. Typing searches every file, the changed ones first among equal matches. A picker key by step 4g's rules.
- **Recent files**: the last 20 opened, newest first, kept per repository in `<git-dir>/hunk/` beside the comments.
- **Ignored files stay out**, but `.ignore` can bring some back: ripgrep's `ignore` crate walks the working tree, reading `.gitignore`, `.ignore`, `.git/info/exclude` and the global excludes file together. Peter often wants some ignored files, such as generated code or `.env`. Git doesn't know `.ignore`, so the walk is the reason for the dependency. Hidden files are on offer, `.git` isn't.
- **Fuzzy matching everywhere a list filters by typing**: the palette, the branch switcher, the open dialog and the file picker, best match first, ignoring case. `nucleo-matcher` (Helix's) does it, with no dependencies of its own worth mentioning; the words-anywhere match it replaces was weak for paths.
- **Opening from the diff** opens the diff's top file, at the selected lines if any. Lines match only where the diff's right side is the working tree (Changes, Staging). Elsewhere it opens at the top, rather than at a line that may hold other code.
- **Agents edit while Peter reads**: the open file reloads when it changes on disk, and the view holds its place.
- **Back and forward** over the places visited is something to try. Peter can't tell whether he wants it until he uses it. A place is a file and where it was scrolled to; moving within a file isn't one. Alt+← and Alt+→, as browsers have them, and arrows in the overlay's toolbar. Picking a file drops the places ahead, as a browser does.
- **A file tree on the overlay's left**, for looking around rather than finding a file by name. The overlay only, never the review: a unified file doesn't need the width a split diff does. Shown by default, and showing or hiding it holds across restarts. Ctrl+E opens the overlay on the tree, without the picker, and toggles the tree while the overlay is open; Ctrl+P still starts with the picker. A click opens a file, Peter's call over a double-click. Rune's `Tree` reports a click and a key moving the cursor alike, so the arrow keys open files too, each a visit for back and forward.
- **The overlay's controls sit in a toolbar of its own**, across the tree and the file: the tree's toggle, back and forward on the left, another file and close on the right. They lived in the file's header, `DiffView`'s, which looked wrong once a tree stood beside it with no header to match. The file's header stays, under the toolbar: Rune can't hide it.
- **The picker is a card docked at the top of the overlay**, over its toolbar: a field, the files, a line of help. A `Dialog` on the overlay stacked a second scrim, a title and a close button on a panel that already had them. With the overlay closed, the card stands alone over the review, as the palette does.

Built: the overlay is `DiffView` over a patch of the whole file, made by `git diff` against `HEAD` with full context and never folded, so one hunk holds every line. An unchanged file gets the same shape from a patch the app writes, as Rune's `Line` can't be built outside it. The walk runs each time the picker opens, so nothing has to keep it fresh; the picker lists at most 100 files. The overlay counts as a dialog: git keys and the palette wait until it closes, and `j` / `k` move through its changes. The file reloads with every refresh, so a file only `.ignore` brings back doesn't reload by itself, as the watcher skips ignored paths. A file Git tracks but `.gitignore` matches isn't offered, unlike in git. An unchanged file still shows both line-number columns.

The file tree is Rune's `Tree` over the picker's walk, every file, built on the UI thread when the walk lands and when the overview does, for the changed marks. The walk runs again when the overlay opens and with each refresh while the tree shows. Refilling keeps the open folders and the selection; the file opened is revealed in it. Folders don't say they hold changed files.

Without its changes, the file is the patch an unchanged file gets, made from the working tree's text, so everything else about the overlay works the same. Peter's calls: the file as it is now is the default, and the toggle gets no key, as no app has a common one. The palette can't run over the overlay, so its command opens the overlay, as Browse files does.

Tasks:

- [x] Spike the code view in `research/` (it settled on rows of our own, then Peter chose the diff)
- [x] Fuzzy matching with `nucleo-matcher` wherever a list filters by typing
- [x] Ctrl+P picks any working-tree file, recent and changed ones first, and shows it whole in the overlay with its changes; Ctrl+P there switches files
- [x] Remember the last 20 files opened, per repository
- [x] Reload the open file when it changes on disk, keeping the view's place
- [x] Open the diff's file in the overlay, at the selected lines in Changes and Staging
- [x] Go back and forward through the places visited
- [x] A file tree beside the file, shown or hidden with Ctrl+E, which also opens the overlay on it
- [x] Show the file with its changes, or without, from a toggle beside the tree's and the palette; without is the default, and the choice holds across restarts

### DONE - Step 7: Row menus

Acting on a branch or stash meant selecting it, which also showed it, then pressing a button above the list. Rune's `Tree::on_menu` now says which row a right-click was on, which step 4j's decision against a right-click menu was waiting for.

Decided with Peter:

- **Every list row has a menu**, from a `⋯` at its end, a right-click, or the Menu key and Shift+F10. It acts on its row without selecting it, so the diff doesn't move. Branches, stashes, commits and files alike, so a right-click works wherever one is tried.
- **Double-click (and Enter) does the common thing**: checks out a branch, applies a stash (not pop). The menu repeats it, marked Double-click, as nothing else would tell.
- **No text buttons on the rows** of branches and stashes: there's no good icon for check out or apply, and words would crowd the row. The age moved from the row's end to right after the name, muted and short (`18h ago`), so the `⋯` is all that's at the end. The branch dialogs show the short age too.
- **The `⋯` always shows**: a `Tree` can't show something on one row's hover (`docs/rune-quirks.md`).
- **Update a branch** means fetching what it tracks into it without checking it out, fast-forward only (`git fetch <remote> <branch>:<branch>`), offered for branches that track a remote one. The current branch gets Pull and Push instead.
- **Merge or rebase** from a branch's menu opens the step 4j dialog filtered to it, so its confirm and its force-push warning stay in one place.
- **Destructive items confirm** as before, and sit last, after a separator.
- **The Delete key** deletes the selected branch or drops the selected stash, from the window, not the focused list: a confirm dialog takes focus, and a key scoped to the list would stop working after the first one. A deleted row's place goes to the row below it, so presses chain. Files get none for now: only branches and stashes needed it.
- **The pull request stays above the branch list**, beside "On main", for the branch under review. Its state is known only for that branch: other rows would take a `gh` call each, and creating one needs the parent branch, found on a worker. The header's Check out and the stash header's Apply, Pop and Drop are gone.

Built: `src/menu.rs` holds what each row offers and does, as data, so it is tested without the view. The menu is one `Menu` at the window level, opened at the right-click's point or under the `⋯`, read with `Tx::read_layout`. Commits offer Copy hash, and Undo commit on the last one; files offer Stage or Unstage, Open file (the overlay, only for a file the working tree has), Copy path and Discard where the diff's header offers it.

Tasks:

- [x] A menu on every list row, from `⋯`, a right-click or the keyboard
- [x] Double-click or Enter checks out a branch and applies a stash
- [x] Update a branch from what it tracks, without checking it out
- [x] Short ages right after the name in the lists and branch dialogs
- [x] Drop the list headers' action buttons

### Step 8: Find in the diff

Finding text in what is on screen: the review's diff, the comments page, or the file in the overlay. They are all `DiffView`s, so one find field serves them.

Decided with Peter:

- **The review finds in its hunks, not in folded lines**, so opened folds aren't searched either: opening a fold doesn't grow the hunks, and how far a fold is open is private to Rune. The overlay's file is one hunk, so there it finds in the whole file. To find in a whole file from the review, open it.
- **A match is shown by selecting its line**, as `DiffView` can't mark text within a line. Words within lines need a Rune issue, for a highlight layer like `Markdown::highlights`. The selection is a real one, so opening the file from the diff lands on the match in Changes and Staging, and "+" comments on it.
- **The selection is the cursor**: Enter finds the next match after the selected line, or from the top of the file on screen when no line is selected. Nothing else is kept, so a reload under the reader can't leave a stale match. Typing finds from the selection on, so the line found stays while it still matches.
- **A card floating in the middle of the top bar**, over whatever is there, Peter's call: search fields usually float, and it costs the diff no height. In the overlay it floats over the overlay's toolbar. Opened by Ctrl+F or a magnifier in the bar (in the overlay, in its toolbar), never always there. A bar of its own under the diff's top row was the first try. It finds as you type, counts the lines (`2 of 5`), and Enter / Shift+Enter or its arrows go through them, wrapping round. Escape closes it and keeps the line found selected.

Built: the card is a layer of the window over the review, but part of the overlay's panel while it is open, as the panel is modal (`docs/rune-quirks.md`). Matching is `rune_kit::search::Fold`, ignoring case and accents left out, as browsers find. It runs on the UI thread on every build while the bar shows; fine for hunks and single files, to revisit if a huge diff stutters.

Tasks:

- [x] Find in the review's diff, the comments page and the overlay's file, with Ctrl+F or the magnifier
- [ ] Rune issue: highlight ranges within a diff's lines, for the matches

### Step 9: Send comments to a pull request

Send open comments to the current branch's pull request on GitHub as one review, with a verdict. No pull request review of its own: comments are written in any review, as before.

Decided with Peter:

- **A review dialog, no new view.** It lists the open comments to tick, those not outdated ticked, has a summary field, and ends in three buttons, right-aligned: Request changes (danger), Comment, Approve. One click sends. With three equal actions, Ctrl+Enter sends nothing. Opened from the comments page and the palette.
- **Each comment goes where GitHub takes it.** GitHub takes a review comment only on a line of the pull request's diff, and refuses the whole review over one that isn't. So the app fetches that diff (`gh pr diff`) and looks for each comment's quoted text in its hunks, as comments are found in any review. Found, it goes on its lines; not found (whole-file comments, unfolded lines, code GitHub doesn't have), it goes into the summary as its location, quoted code and comment. Each row says which. A horizontal rule separates what the reviewer typed and each comment in the summary, as a comment can hold any Markdown, headings included; none at either end.
- **Sent comments are resolved**, so they stay on the comments page and aren't offered again. No "sent" state.
- **Only send, only GitHub.** Not shown: comments already on GitHub, replies, resolving threads there. Conversation comments outside a review, Forgejo and Gitea wait until they hurt.
- **GitHub's refusals show as they are**: Approve or Request changes on your own pull request, a summary GitHub wants. The pull request's head moving between fetching its diff and sending leaves the comments outdated there, which is harmless.

Built: `gh pr diff` gives the pull request's diff, parsed with Rune's patch parser on the UI thread when it lands, and `Anchor::position` finds each comment in its hunks, the parse holding no whole texts. The review goes out through `gh api` with the JSON on stdin, one request, so GitHub takes all of it or none. A refusal's reasons are in the body `gh api` prints to stdout; its stderr only gives the HTTP status. Tried on a real pull request: ranges, single lines, a review of only inline comments with no summary, and approving your own (refused). A review with nothing at all is refused with no reason, so Comment and Request changes wait for a ticked comment or a summary. The dialog opens only for the current branch's open or draft pull request, as only the current branch's is known everywhere.

Tasks:

- [x] Send ticked comments, and a summary, as one review of the current branch's pull request, with a verdict

### Step 10: Edit in the file overlay

Small edits while reading: a typo, a rename the agent missed, a line to delete. Not an IDE: no LSP, no tabs, one file at a time.

Decided with Peter:

- **The file as it is now becomes an editor**, Rune's `CodeEditor`. The overlay's changes view stays the read-only diff, so the toggle now switches between reading the changes and editing the file. Comments in the overlay, when they come, belong to the changes view: the editor has no annotations.
- **Leaving unsaved edits asks first**: switching to the changes, opening another file (picker, tree, back and forward) or closing the overlay (Escape, ×). The dialog offers Cancel (Escape), Discard (a click only) and Save (Ctrl+Enter). Closing the window or the app loses them, Peter's call.
- **Ctrl+S saves.** A file with unsaved edits says so in the overlay.
- **An agent's edit reloads a file with no unsaved edits**, keeping the caret and the place, as the overlay does today. With unsaved edits, the overlay marks the file changed on disk as soon as the watcher sees it, and Save then asks: Overwrite, or Reload, which drops the edits. Our own save isn't an agent's edit: what's on disk is compared with what was last loaded or saved, not taken from the watcher's event.
- **Find works in the editor** as it does in the diff, with the same card and keys, but a match selects its text, not its line.
- **Opening at selected lines** puts the caret on the first one and scrolls to it. Back and forward keep the editor's scroll as a place.
- **Some files stay read-only**, shown as today: binary files, text that isn't UTF-8, and files too big to edit smoothly. `CodeEditor` lays out its whole text on the UI thread on every change (`docs/rune-quirks.md`), so the limit comes from measuring. Line endings and the final newline stay as the file had them.
- **Bare keys wait while the editor has focus**, so `j` and `k` type.
- **Saving runs on a worker**, as all file IO does.

Built: `src/editing.rs` holds the text being edited, the file as last read or written, and the leave and save flow as one `Saving` state. Without changes the overlay reads the file's bytes on a worker and edits them when they are UTF-8, unmixed in line endings and at most 128 KiB; else it shows today's read-only diff. The limit is measured: typing in a release build costs a p95 frame of 6 ms at 43 KB, 20 ms at 108 KB, 35 ms at 217 KB, and highlighting stops at 128 KiB anyway. A `\r\n` file is edited with `\n` and written back with `\r\n`. A read always compares with the text and the file last read or written, so the watcher's reload after our own save changes nothing, and a save asks for a fresh read so one started before the write can't land the old text. The save refuses when the file no longer holds what was last read; Overwrite writes regardless. The Changed on disk dialog has no Ctrl+Enter, as both of its choices lose something. Ctrl+S does nothing with nothing unsaved. Find paints the match itself, as the editor draws its selection only while focused. The editor keeps its own scroll for back and forward and reopening. Closing the window drops unsaved edits, Peter's call. Not handled: switching between the editor and the changes starts the other at the top, as nothing public says which diff row is on top.

Tasks:

- [x] The file as it is now shows in `CodeEditor`, editable; changes view and read-only files as today
- [x] Save with Ctrl+S, on a worker, keeping line endings and the final newline; mark unsaved edits
- [x] Ask Cancel, Discard or Save before leaving unsaved edits
- [x] Reload a file with no unsaved edits when it changes on disk; with them, mark it, and ask Overwrite or Reload on save
- [x] Find in the editor, selecting the match
- [x] Open at the selected lines, and keep the editor's scroll for back and forward

### Later

Order open, plan each when it comes up: reviewing pull requests on GitHub and Forgejo/Gitea, worktrees (below), the file overlay's follow-ups (below), commit graph, hunk staging (below).

### Later: Hunk staging

Stage or unstage a whole hunk, never single lines, from a right-click menu on the diff's lines or an icon beside the "+" in the gutter. Rune has neither: `DiffView` gives no line under a right-click and no gutter control but the comment's. A hunk-header button doesn't fit, as a hunk starting at line 1 has no header row. Waits on a Rune issue. The git side is plain: a one-hunk patch to `git apply --cached` (`-R` to unstage), on stdin, which the git module doesn't take yet. Unstaging needs a diff showing what is staged, which no review has.

### Later: File overlay

Each builds on step 6.

- **Search the working tree**, with results as file:line rows that open in the overlay. ripgrep's `grep` crate searches what the overlay offers, `.ignore` overrides included, which `git grep` wouldn't.
- **Comments in the overlay**, only where the code still matches: the overlay shows what Changes shows of a file, so a comment there could belong to Changes, and step 2's re-anchoring finds a comment's code again. `DiffView` holds annotations, so the cards come as in the review.
- **LSP** for go to definition and find references (diffle's `lsp/` is the reference, about 3,700 lines on tokio). Correct only on the working tree, which is all the overlay shows. A provider that turns a word into file:line rows would let a grep-based guess come first, with LSP behind the same rows later.

### Later: Worktrees

Not urgent. A feature of its own, with its own dialog: list the worktrees with their branch and path, open one, create one, delete one.

Keep in mind:

- **Opening a worktree is opening a repository**, so this builds on step 4c.
- **Creating takes a path and a branch**, new or existing. A branch can be checked out in only one worktree at a time, and git says so.
- **Deleting is destructive.** A worktree with changes or new files needs `--force`, and the confirm must say what gets lost. The main worktree and the one that is open can't be deleted.
- **A worktree has its own git dir** (`.git/worktrees/<name>`), and review state lives there. Deleting a worktree takes its comments with it, so the confirm says that too.
- **The watcher watches only the open worktree's git dir.** Branches and stashes live in the common dir (`git rev-parse --git-common-dir`). It is likely already blind to changes there when a worktree is open.

Tasks:

- [ ] List worktrees and open one
- [ ] Create a worktree on a new or an existing branch
- [ ] Delete a worktree, after a confirm
