# hxgo keymap

Everything is a tap, with two exceptions: swiping sideways across the code switches buffers, and in the Agent panel swiping scrolls. Keys use Helix names and behave like Helix. The command each key sends is shown in `code`. Every key gives a light haptic tick, which you can turn off with **toggle haptics** in the switcher.

<p align="center"><img src="media/editor.png" alt="The pad" width="300"></p>

## Normal mode: the two-thumb pad

```
┌──────────┬──────────┬──────────┬──────┐
│1 files   │2 term    │3 agent   │  :w  │   top bar: panels and save
└──────────┴──────────┴──────────┴──────┘
  LEFT THUMB: move              RIGHT THUMB: act
┌──────┬──────┬──────┐       ┌──────┬──────┬──────┐
│ b    │ k    │ w    │       │ c    │ d    │ y    │
│ prev │   up │ next │       │change│delete│ yank │
├──────┼──────┼──────┤       ├──────┼──────┼──────┤
│ h    │ j    │ l    │       │ p    │ u    │ U    │
│ left │ down │right │       │paste │ undo │ redo │
├──────┼──────┼──────┤       ├──────┼──────┼──────┤
│ A-i  │ x    │ A-o  │       │ /    │ n    │ :    │
│shrink│ line │ grow │       │search│ next │ cmd  │
├──────┼──────┼──────┤       ├──────┼──────┼──────┤
│ gg   │ %    │ ge   │       │ spc  │ gd   │ i    │
│ top  │ all  │ end  │       │ menu │ def  │insert│
└──────┴──────┴──────┘       └──────┴──────┴──────┘
```

Tapping the pad never focuses an input, so the keyboard stays down. The keys that enter insert mode (`c`, `i`) open the keyboard in the same tap.

### Top bar

| Key | Does |
|---|---|
| **1 files** | Opens the left panel, with its Files and Git tabs |
| **2 term** | Opens the terminal. The number turns amber while a command is running. |
| **3 agent** | Opens the opencode agent. The number turns green while it's running. |
| **:w** | Saves the file. It fills with the accent colour while the file has unsaved changes. |

### Left thumb: move and select

| Key | Command | Does |
|---|---|---|
| `b` | `move_prev_word_start` | Back one word, selecting it |
| `k` | `move_line_up` | Up a line |
| `w` | `move_next_word_start` | Forward one word, selecting it |
| `h` | `move_char_left` | Left a character |
| `j` | `move_line_down` | Down a line |
| `l` | `move_char_right` | Right a character |
| `A-i` | `shrink_selection` | Shrink the selection to the child syntax node |
| `x` | `extend_line_below` | Select the line. Tap again to add the next one. |
| `A-o` | `expand_selection` | Grow the selection to the parent syntax node |
| `gg` | `goto_file_start` | Top of the file |
| `%` | `select_all` | The whole file |
| `ge` | `goto_last_line` | Last line |

**Grow and shrink** are the heart of hxgo. Put the cursor inside something and tap `A-o` repeatedly to climb the syntax tree: string, then macro call, then closure, then statement. The status line names what's selected (`sel: closure`). Tap `A-i` to step back down.

### Right thumb: act

| Key | Command | Does |
|---|---|---|
| `c` | `change_selection` | Delete the selection and start typing |
| `d` | `delete_selection` | Delete the selection |
| `y` | `yank` | Copy the selection |
| `p` | `paste_after` | Paste after the selection |
| `u` | `undo` | Undo |
| `U` | `redo` | Redo |
| `/` | search | Opens the search line. It takes a regex and searches forward. |
| `n` | `search_next` | Next match |
| `:` | command | Opens the `:` command line |
| `spc` | quick switcher | See below |
| `gd` | `goto_definition` | Go to the definition, through the language server |
| `i` | `insert_mode` | Start typing before the selection |

Yank, delete and change share one register on the server. They don't touch the phone's clipboard.

### Touch

| Gesture | Does |
|---|---|
| Tap in the code | Puts a single cursor there, in either mode |
| Swipe left on the code | Next buffer |
| Swipe right on the code | Previous buffer |

## `spc`: the quick switcher

<p align="center"><img src="media/switcher.png" alt="Quick switcher" width="300"></p>

`spc` opens one search box over everything. With nothing typed, it lists your open buffers, then your git repos, then the main commands. Start typing to fuzzy-search open buffers, every file in every project, repos and commands, ranked on the server. Tap a result, or press Return on the keyboard to take the highlighted one.

| Kind | Tap to |
|---|---|
| **open** | Switch to that buffer |
| **file** | Open the file |
| **repo** | Open that project in the Files panel |
| **cmd** | Run the command |

The commands, with the Helix key they stand for:

| Command | Key | Command | Key |
|---|---|---|---|
| save | `:w` | goto line start | `0` |
| files | `1` | goto first char | `^` |
| git | | goto line end | `$` |
| terminal | `2` | page up | `C-b` |
| agent | `3` | page down | `C-f` |
| key grid | `spc g` | half page up | `C-u` |
| append | `a` | half page down | `C-d` |
| insert at line end | `A` | next buffer | swipe left |
| insert at line start | `I` | previous buffer | swipe right |
| open line below | `o` | toggle haptics | |
| open line above | `O` | hover docs | |
| paste before | `P` | goto definition | `gd` |
| indent | `>` | reload file | `:reload` |
| unindent | `<` | close buffer | `:bc` |
| toggle comment | `C-c` | collapse selection | `;` |
| search selection | `*` | keep primary selection | `,` |
| previous match | `N` | flip selection | `A-;` |
| match bracket | `mm` | next sibling | `A-n` |
| | | previous sibling | `A-p` |

## The key grid

<p align="center"><img src="media/key-grid.png" alt="Key grid" width="300"></p>

**key grid** in the switcher opens the space menu: every command that isn't on the pad, as a grid of keys.

```
a  append        A  line end      I  line start    o  open below
O  open above    P  paste before  >  indent        <  unindent
C-c comment      *  search sel    N  prev          ;  collapse
,  primary       A-; flip         mm bracket       e  word end
mi inside…       ma around…       A-n next sibling A-p prev sibling
0  line start    ^  first char    $  line end      C-b page up
C-u half up      C-d half down    C-f page down    b  buffers
```

**mi** (inside) and **ma** (around) then ask for a text object:

| Key | Object | Key | Object |
|---|---|---|---|
| `w` | word | `"` | double quotes |
| `W` | WORD | `'` | single quotes |
| `p` | paragraph | `` ` `` | backticks |
| `(` | parentheses | `f` | function |
| `[` | brackets | `t` | type |
| `{` | braces | `a` | argument |
| `<` | angle brackets | `c` | comment |

## Insert mode: the key row

<p align="center"><img src="media/insert.png" alt="Insert mode" width="300"></p>

In insert mode the pad gives way to the iOS keyboard, with one row of keys above it. **esc** is pinned on the left. The rest scroll sideways:

```
esc │ tab ← → ( ) { } [ ] ; " ' : = < > & | ! _ - ` # $ \ ↑ ↓ home end
```

| Key | Does |
|---|---|
| **esc** | Back to normal mode. The keyboard goes down. |
| **tab** | Inserts a tab |
| **← → ↑ ↓**, **home**, **end** | Move the cursor |
| Symbols | Insert that character. A single bracket or quote is auto-paired. |

What you type appears at once and syncs to the server in the background. With several cursors, text goes in at every one. The keyboard's own Backspace and Return work as you'd expect.

**Completion.** When a language server is running, suggestions appear above the key row as you type. Tap one to insert it, and keep typing to narrow the list.

## `:` commands

| Command | Does |
|---|---|
| `:w`, `:write` | Save |
| `:w <path>` | Save as a new file, such as from a scratch buffer |
| `:w!` | Save, overwriting changes on disk |
| `:wq`, `:x` | Save and close the buffer |
| `:q`, `:close` | Close the buffer |
| `:q!` | Close and discard changes |
| `:e <path>`, `:open <path>` | Open a file, as `project/path/to/file` |
| `:<number>` | Go to that line |
| `:bn`, `:bp` | Next or previous buffer |
| `:reload` | Reload from disk, discarding your changes |
| `:new` | New scratch buffer |
| `:buffers`, `:ls` | List open buffers |
| (status bar) | With a plain cursor, the status bar shows who last changed the line, when, and the commit's subject (blame). Once something is selected it names the selection instead. |
| `:log-open` | The server's log (its last 400 lines) in a scratch buffer: search and copy it like text. Also "server log" in the quick switcher. |
| `:unwrapmd`, `:unwrap-md` | helide's: join hard-wrapped Markdown prose into one line per paragraph, in the selection, or the whole file when it is Markdown. `u` undoes it. |

If a file changes on disk, for example because the agent edited it, and you haven't touched it, hxgo reloads it for you. If you have unsaved changes, it warns you instead, and `:reload` takes the version on disk.

## Terminal

<p align="center"><img src="media/terminal.png" alt="Terminal" width="300"></p>

Tap the prompt to bring up the keyboard. **↵** runs the line. Above the prompt are chips of recent commands. Tap one to run it again.

```
esc  ctrl  tab  ↑  ↓  ←  →  C-c  |  ~  -  /  $
```

| Key | Does |
|---|---|
| **esc** | Escape |
| **ctrl** | Sticky. Tap it, then a letter. |
| **tab** | Completion |
| **↑ ↓** | Command history |
| **← →** | Move in the line |
| **C-c** | Interrupt the running command |
| **\| ~ - / $** | Types the character |

Each command folds into a block with its exit status and time. A failed block shows its error lines, and a passing one shows its last lines. Tap a block to unfold it. A `file:line` in the output gets an **open** button that jumps there in the editor. **raw** in the header switches to the plain terminal, for full-screen programs. Tap the title for the list of shells.

## Agent

<p align="center"><img src="media/agent.png" alt="Agent" width="300"></p>

The Agent panel runs the real opencode or claude TUI on the server, from the code folder. The **CLAUDE** and **OPENCODE** tags in the header switch between the two agents, back to the session of each you looked at last. Tap the session's name for the list of running sessions, each tagged CLAUDE or OPENCODE and named by the session itself (claude's conversation summary, opencode's session title). Tap one to switch to it; **+ claude** and **+ opencode** start another beside them, and **close this** ends the one you're in. `/new` inside a session still starts a fresh conversation in place. Tap the screen to type, and swipe up or down to scroll it.

```
esc  ctrl  tab  ↑  ↓  ←  →  ↵  clr  home  end  sel  copy  paste  img  nl  /  @  !  C-x  C-p  C-c  pgup  pgdn
```

| Key | Does |
|---|---|
| **↵** | Send |
| **clr**, **home**, **end** | Clear the prompt line, move to its start or end |
| **sel**, **copy** | Turn swipes into a selection, then copy it to the phone |
| **paste** | Paste the phone's clipboard. An image on the clipboard goes in as an image. |
| **img** | The upload sheet: photos, camera, images or the clipboard. They are uploaded to the server and attached to the prompt, the same as dragging an image onto the agent on a desktop. |
| **nl** | New line in the prompt, without sending |
| **/**, **@**, **!** | The agent's commands, file mentions and shell |
| **C-x** | opencode's leader key |
| **C-p** | Command palette |
| **C-c** | Interrupt |
| **pgup**, **pgdn** | Scroll the conversation |

The header has **A-** and **A+** for text size, a restart button, and **editor** to go back.

## Panels

- **Open files:** tap the file name in the top bar for the list of open files. Tap one to switch, **✕** to close it (a file with unsaved changes asks "discard?" first), **browse files** for the Files panel.
- **Files and Git** (from the left): close with **✕** or by tapping the dimmed editor.
  - Files: on an open folder, **+** names a new file there and the upload button opens the upload sheet (photos, camera, files or the clipboard) for that folder; an existing name gets `-1`, `-2`… instead of being overwritten.
- **Pasting images:** with an image on the clipboard, long-press Paste in the agent or the terminal pastes its uploaded path at the prompt; in the editor it's saved next to the open file and its name typed in (`![](name)` in Markdown).
  - At the bottom, one line of code stats for the folder you last opened (or the open file's): the top languages, the file count and what a team would cost. Tap it for the full block, as helide's file tree shows it: lines per language, the team estimate (COCOMO) and the model estimate (LOCOMO), from `scc`.
  - The search box finds file **names** (fuzzy), or **text** inside files: matching lines grouped by file, in the current repo or (tap the repo name) all of them, regex with smart case like helide's `space /`. Tap a line to open the file there.
  - Images (png, jpg, gif, webp, svg…) open in a viewer instead of as text: pinch to zoom, drag to pan, double-tap to zoom in or back, swipe down to close.
  - Git: tap a commit in the history for its author, message and changed files; tap a file for its diff in that commit. The latest commit has **undo** while it isn't pushed: it goes, its changes stay staged.
  - **amend last** by the commit message folds the staged changes into the last commit, and the message too if you typed one.
  - Git: pick the repo at the top, tap a changed file to see its changes as hunks, and **stage** or **unstage** each hunk on its own (the toggle on the row stages the whole file). Under them, **discard changes** takes two taps; a copy of the file goes to `.hxgo-trash/` first.
  - Tap the branch name for the branch list: tap one to switch to it (a remote one becomes a local branch), or type a name to make a new branch from here. A first push sets the branch's upstream.
  - **stash** next to the changes puts every change away, untracked files included; the stashed row above them has **pop** to bring it back.
- **Markdown preview:** on a Markdown file, **preview** in the top bar (or "markdown preview" in the quick switcher) shows it rendered, unsaved edits included, and follows edits while open. Links into the project open the file there (`#L12` goes to line 12); other links open in Safari.
- **Links:** `https://…:8446/?file=project/path:line:col` (or `http://hxgo.home/?file=…`) opens hxgo at a file. On an iPhone a link opens in Safari, not the home-screen app, and Safari counts as another device.
- **Terminal** and **Agent** (full screen): go back with **editor** in the header.
