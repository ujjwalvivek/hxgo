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

The Agent panel runs the real opencode or claude TUI on the server, from the code folder. Tap the agent's name in the header to switch between them; each keeps its own session. Tap the screen to type, and swipe up or down to scroll it.

```
esc  ctrl  tab  ↑  ↓  ←  →  ↵  nl  /  @  !  C-x  C-p  C-c  pgup  pgdn
```

| Key | Does |
|---|---|
| **↵** | Send |
| **nl** | New line in the prompt, without sending |
| **/**, **@**, **!** | opencode's commands, file mentions and shell |
| **C-x** | opencode's leader key |
| **C-p** | Command palette |
| **C-c** | Interrupt |
| **pgup**, **pgdn** | Scroll the conversation |

The header has **A-** and **A+** for text size, a restart button, and **editor** to go back.

## Panels

- **Files and Git** (from the left): close with **✕** or by tapping the dimmed editor. In Git, pick the repo at the top, tap a changed file to see its diff, and tap its toggle to stage it.
- **Terminal** and **Agent** (full screen): go back with **editor** in the header.
