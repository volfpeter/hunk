# Rune quirks

Traps in Rune that reading our code won't show. Read before UI work.

## Long text

Paths, branch names, commit subjects, comments and errors can all be long, and a bare `text()` overflows its container.

- Use `.wrap_anywhere()` for text people read in full. `.wrap()` only breaks at spaces, so paths and URLs overflow.
- Inside a row, wrapped or truncated text also needs `.shrink().min_w(0.0)`.
- Truncating isn't enough when two texts share a row: one can be squeezed to a lone "…". Cap the less important one with `.max_w()`.
- Cut paths from the start, so the file name survives.
- `Dialog` descriptions never wrap. Variable text goes in the body.
- `TreeItem` truncates its label, not its `.trailing`.
- `rich()` wraps, and `.single_line()` does nothing outside a text field. For coloured text on one line, use `text(..).spans(..)`.
- Syntax highlighting colours only a source's first 128 KiB and 32,768 ranges. Highlight long text in chunks of lines.

Check with a long string without spaces, in a narrow window.

## Text fields

- `TextArea` has a fixed width until `.width(None)`.
- `TextEdit::focused` is ours to manage: the field taking focus must clear the other's.
- Ctrl reads as Cmd off macOS, so Ctrl+Backspace takes the whole line unless remapped.
- A multi-line field without `on_submit` drops plain Enter, looking for a default button. Only Shift+Enter makes a newline, so a field where Enter should do that has to remap it.
- `text_input` has no read-only mode. Putting the text back in `on_input_change` keeps it read-only, with the caret and selection still working.
- A field lays out all of its text on the UI thread whenever it changes, and highlight spans double that. Fine for a message, a hitch for a whole source file: long text goes in virtual rows.

## Code editor

- `CodeEditor` lays out and highlights its whole text on every change. In a release build, typing costs about 6 ms a frame at 43 KB, 20 ms at 108 KB and 35 ms at 217 KB (p95).
- Without a height it has no viewport of its own: wrap it in a scroll viewport, keyed, to scroll it and read the offset.
- It draws its selection only while focused, so a match selected from the find field doesn't show. Paint it with a `Span::bg`.
- Setting the caret or selection in code scrolls nothing while the editor isn't focused. Scroll its viewport by lines yourself: its lines are the mono font's line height apart.

## Dialogs

- A dialog opens focused on its close button, so Enter dismisses it. A focused button takes plain Enter only: Ctrl+Enter goes on to the window's `on_key`.
- Short dialogs need `.fit()`, or they stay at the standard height.
- A fitted dialog taller than the window runs off both ends, title and close button included. Keep it short, or scroll its body. A view doesn't know the window's height, so a list that can grow takes a fixed `max_h` and scrolls.
- `Dialog::on_close` gets no `Tx`.
- `Dialog` always centres its panel. To place it elsewhere, re-align the layer it pushes last, as the palette does. That layer is a column, so its vertical axis is `justify_*`; `items_*` moves the panel sideways.
- `Dialog` is either 368 points tall or as tall as its content. A panel filling the window is a layer of our own, with `El::modal` as `Dialog` uses.
- A text field in a layer above a modal one takes focus and shows it, but gets no typing. A field floating over a modal panel goes inside the panel.

## Scrolling

- A scroll viewport that unmounts forgets its offset. `on_scroll_offset` reports it but can't change state, so keep it in a `Cell` and put it back with `Tx::scroll_to_instant` when the viewport returns.
- A component's own viewport, like `DiffView`'s, takes no `on_scroll_offset`. Read the offset in the view instead, as the viewport's `memo::window_layout` minus its content's. `memo::layout` won't do: it ignores scrolling.

## The diff

- `scroll_to_line` moves the line even when it's on screen, so don't call it for something done in place.
- Rows holding annotations rebuild every commit. Only adding or removing an annotation needs `set_annotations`.
- `set_files` collapses folds and clears the selection.
- Folds open only for a diff holding both whole texts. A parsed patch holds them only when git made it with full context and it went through `FileDiff::fold`.
- Opening a fold only shows lines: hunks don't grow, so anything that looks for a line in the hunks misses the revealed ones.
- `scroll_to_line` on a folded line opens its fold but lands short, leaving the line under the sticky file header. Once the fold is open, it lands right.
- A hunk that doesn't start at line 1 gets a gap row above it counting the lines before, even in a diff without the file's text, where it can't open. A snippet of a file shows one.
- Swapping a file's diff for one with other changes keeps the top row by its old-side line, so the reader drifts by the lines added and removed above. The overlay's changes toggle does this.
- Rows are keyed by file position and line number, and scrolling holds on to a key. So files changing position move the reader to another file, and nothing public says which row is on top. The best we can do is put them back at the start of their file, with `visible_file` and `scroll_to_file`. Peter doesn't want a Rune issue for this while trying the library.

## Window

- The default `Chrome` puts the content under a transparent macOS titlebar, traffic lights included, and nothing keeps the view clear of them. Pad by `Cx::chrome_insets`, and keep anything filling the window, like an overlay, below them.
- With `drag_regions` on, only `.window_drag()` elements move the window. Buttons inside one still take their presses.
- Headless `--chrome` draws the traffic lights and reports elements under them.

## Components

- `SegmentedControl` makes every segment as wide as the widest, so one long label costs six times over.
- `List` cuts long labels at the end, so give it the file name rather than a path.
- `ListItem` has no slot for a shortcut, unlike `MenuItem`, so a key can only go in the label.
- `List`'s highlighted row is a faint fill, hard to see. A list that's driven by the keyboard needs its own rows.
- `TreeItem`'s label takes all the room its row leaves, so nothing can sit right after it. A row that needs that leaves the label empty and draws its own, behind a spacer that grows far more. The row then has no accessible name of its own.
- A `Tree` is one hover group, not each row, so nothing in a row can show only while that row is hovered.
- A kit `.shortcut("Ctrl+O")` parses as an accelerator and shows ⌃O on macOS, though Rune reads Ctrl there as Cmd. Pass it through `key_label` first: the kit can't parse ⌘O and shows it as given.
- A key holding `/` reads as a key path to `Tx::read_layout` and scripts, so it matches nothing. Keys made from branch names or paths need it replaced.

## Headless scripts

- A `key` matches the end of an element's path, and `--tree` shows paths. Elements without a key go by position: `#0`, `#1`.
- Key names are capitalised: `Enter`, `Escape`. Arrows are `Up`, `Down`, `Left` and `Right`.
- A key step is `{"type": "key", "name": "/", "cmd": true}`. A `physical` chord doesn't reach `on_key` as `Key::Command`.
- Ctrl+letter is `"cmd": true`, as Ctrl reads as Cmd off macOS. With `"ctrl": true`, `is_command` doesn't match.
- The diff's "+" only takes a press once its row is hovered, so `move` there in an earlier step.
- `scroll` needs an `x` and `y` over the view, and a negative `dy` scrolls down.
- The script's clock runs about twice as fast as real time, which matters when changing files from outside during a run.
- `type` enters its text over several frames. A key sent soon after lands mid-text, so leave a gap before Enter.
- A release build has no headless flags. To measure in release, build with `--features rune/tooling` into a scratch `--target-dir`.

## Upgrading

Rune builds against patched copies of some crates, and a dependency's `[patch]` doesn't reach us. On a bump, mirror its root `[patch.crates-io]` in ours at the same rev, or the build fails resolving features that only the patched copies have.
