# hxgo keymap

Everything is a tap. There are no gestures and no long-presses. Keys use Helix names and behave like Helix. The command each key sends is shown in `code`.

## Normal mode: the two-thumb pad

```
┌──────────┬──────────┬──────────┬──────────┐
│  Files   │   Term   │  Agent   │  :w save │   top row: panels and save
└──────────┴──────────┴──────────┴──────────┘
  LEFT THUMB: move              RIGHT THUMB: act
┌──────┬──────┬──────┐       ┌──────┬──────┬──────┐
│  b   │  k   │  w   │       │  c   │  d   │  y   │
│word◀ │  up  │word▶ │       │change│delete│ yank │
├──────┼──────┼──────┤       ├──────┼──────┼──────┤
│  h   │  j   │  l   │       │  p   │  u   │  U   │
│ left │ down │right │       │paste │ undo │ redo │
├──────┼──────┼──────┤       ├──────┼──────┼──────┤
│  ⌥i  │  x   │  ⌥o  │       │  /   │  n   │  :   │
│shrink│ line │ grow │       │search│ next │ cmd  │
├──────┼──────┼──────┤       ├──────┼──────┼──────┤
│  gg  │  %   │  ge  │       │  ␣   │  gd  │  i   │
│ top  │ all  │ end  │       │ menu │ def  │insert│
└──────┴──────┴──────┘       └──────┴──────┴──────┘
```

Tapping the pad never focuses an input, so the keyboard stays down until you enter insert mode.

### Top row

| Key | Does |
|---|---|
| **Files** | Opens the left panel (Files and Git tabs) |
| **Term** | Opens the terminal, sliding up from the bottom |
| **Agent** | Opens the opencode agent, sliding in from the right |
| **:w save** | Saves the current file (`:w`) |

### Left thumb: move and select

| Key | Command | Does |
|---|---|---|
| `b` | `move_prev_word_start` | Back one word |
| `k` | `move_line_up` | Up a line |
| `w` | `move_next_word_start` | Forward one word |
| `h` | `move_char_left` | Left a character |
| `j` | `move_line_down` | Down a line |
| `l` | `move_char_right` | Right a character |
| `⌥i` | `shrink_selection` | Shrink the selection to the child syntax node |
| `x` | `extend_line_below` | Select the line. Tap again to add the next line. |
| `⌥o` | `expand_selection` | Grow the selection to the parent syntax node |
| `gg` | `goto_file_start` | Top of the file |
| `%` | `select_all` | Select the whole file |
| `ge` | `goto_last_line` | Last line |

Like Helix, a movement in normal mode drops the old selection and selects what you moved over.

**Grow and shrink** are the heart of hxgo. Put the cursor inside something and tap `⌥o` repeatedly to climb the syntax tree: string → macro call → closure → statement → block. The status line names what's selected (`sel: closure`). Tap `⌥i` to step back down.

### Right thumb: act

| Key | Command | Does |
|---|---|---|
| `c` | `change_selection` | Delete the selection and enter insert mode |
| `d` | `delete_selection` | Delete the selection |
| `y` | `yank` | Copy the selection |
| `p` | `paste_after` | Paste after the selection |
| `u` | `undo` | Undo |
| `U` | `redo` | Redo |
| `/` | search | Opens a search box. Regex, searches forward from the cursor. |
| `n` | `search_next` | Next match |
| `:` | command | Opens the `:` command line (see below) |
| `␣` | space menu | *(planned)* |
| `gd` | `goto_definition` | Go to definition. Needs LSP, which is planned, so for now it shows a notice. |
| `i` | `insert_mode` | Enter insert mode before the selection |

Yank, delete and change share one register on the PC. They don't touch the phone's clipboard.

### Tapping the code

Tap anywhere in the code to put a single cursor there. This works in both modes.

## Insert mode: the key row

In insert mode the pad is replaced by the iOS keyboard, with one row of keys above it:

```
┌─────┬─────┬───┬───┬───┬───┬───┬───┬───┬───┐
│ Esc │ Tab │ ◀ │ ▶ │ ( │ ) │ { │ } │ ; │ " │
└─────┴─────┴───┴───┴───┴───┴───┴───┴───┴───┘
           [ native iOS keyboard ]
```

| Key | Does |
|---|---|
| **Esc** | Back to normal mode. The keyboard goes down. |
| **Tab** | Inserts a tab |
| **◀ ▶** | Move the cursor left and right |
| **( ) { } ; "** | Insert that character |

Characters you type appear at once and sync to the PC in the background. If you have several cursors, text goes in at every one. Backspace, Enter and the arrows on the iOS keyboard work as you'd expect.

## `:` commands

| Command | Does |
|---|---|
| `:w` / `:write` | Save |
| `:w!` | Save, overwriting changes on disk |
| `:wq` / `:x` | Save and close the buffer |
| `:q` / `:close` | Close the buffer |
| `:q!` | Close and discard changes |
| `:e <path>` / `:open <path>` | Open a file, as `project/path/to/file` |
| `:<number>` | Go to that line |
| `:reload` | Reload from disk, discarding your changes |
| `:new` | New scratch buffer |
| `:buffers` / `:ls` | List open buffers |

If a file changes on disk (for example the agent edited it) and you haven't touched it, hxgo reloads it for you. If you have unsaved changes, it warns you instead, and `:reload` takes the version on disk.

## Terminal keys

The terminal has its own prompt box above the iOS keyboard and a row of keys:

```
┌─────┬──────┬─────┬───┬───┬───┬───┬───┬───┐
│ Esc │ Ctrl │ Tab │ ↑ │ ↓ │ | │ ~ │ - │ / │
└─────┴──────┴─────┴───┴───┴───┴───┴───┴───┘
```

| Key | Does |
|---|---|
| **Esc** | Sends Escape |
| **Ctrl** | Sticky. Tap it, then a letter, e.g. **Ctrl** then `c` to interrupt a command. |
| **Tab** | Tab completion |
| **↑ ↓** | Command history |
| **\| ~ - /** | Types the character |
| **↵** | Runs the command in the prompt box |

Each finished command collapses into a block with ✓ or ✗. Long output stays folded until you tap it. Tapping a line with a file and line number in an error opens that spot in the editor. *(Command blocks are planned for phase 3.)*

## Panels

- **Files / Git** (left, 88% wide): close with ✕ or by tapping the dimmed editor.
- **Terminal** and **Agent** (full screen): close with **‹ Editor** / **Editor ›** in the header.
