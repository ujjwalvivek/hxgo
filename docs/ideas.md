# hxgo: what comes next

fonecode (oc.proj/fonecode) is the list: the bits that got added panel by panel to a phone editor that people actually used. hxgo takes those bits, but builds them the helide way: Helix editing, helide's git panel, the real agent TUIs. hxgo is not helide ported to a phone, and it is not fonecode with Helix keys.

The filter: a feature has to complement what's there, not bloat it. Not doing: a chat-transcript agent (the TUIs already have every agent feature), extra agent shortcut keys (the TUIs' own keys and the key row are enough), more themes, syncing unsaved edits with helide-web (both editors already refuse to overwrite each other's saves).

## The gap, panel by panel

✓ hxgo has it · ◐ partly · ✗ missing. "Batch" is the order it gets built in.

### Files

| fonecode | hxgo | Batch |
|---|---|---|
| Repo picker, tree with git marks | ✓ | |
| Fuzzy file find | ✓ (quick switcher and Files search) | |
| Search inside files, the matching line under each hit | ✗ | 1 |
| Rename, delete, new folder | ✓ (API and Files panel; deletes go to `.hxgo-trash/`) | |
| Upload from the phone | ✗ | 4 (with image paste) |
| Breadcrumbs, bulk select and delete | ✗, not planned: the tree and the trash cover it | |

### Editor

| fonecode | hxgo | Batch |
|---|---|---|
| Several files open, each with its own dirty state | ✓ (buffers, swipe and switcher) | |
| Find and replace | ◐ (`/`, `n`, Helix select and change; no replace bar) | 5 |
| Go to line | ✓ (`:N`) | |
| Recent files | ◐ (open buffers in the switcher); enough | |
| Markdown preview | ✗ (helide has a preview pane) | 2 |
| Image preview | ✗ | 1 |
| Git gutter | ✓ | |
| Blame for the cursor line | ✗ | 5 |
| Reload when an agent edits the file | ✓ (clean buffers reload; dirty ones warn) | |
| Open at a file from a link (`?file=`) | ✗ | 1 |
| `:unwrapmd` (helide only) | ✗ | 2 |

### Git

| fonecode | hxgo | Batch |
|---|---|---|
| Ahead/behind, fetch, pull, push, commit | ✓ | |
| Stage and unstage files | ✓ | |
| Discard a file's changes | ✗ | 1 |
| Per-hunk staging | ✗ (helide's git panel has it) | 3 |
| Switch and create branches | ✗ (helide has it) | 3 |
| Stash and pop | ✗ (helide has it) | 3 |
| Push with upstream (`-u`) | ✗ | 3 |
| Commit graph, commit details | ◐ (recent commits list) | 5 |
| Abort a merge, ours/theirs on conflicts | ✗ | 5 |
| Clone, init, worktrees | ◐ (new project can `git init`); sourcecode-sync clones repos | |

### Shell

| fonecode | hxgo | Batch |
|---|---|---|
| Persistent sessions as tabs | ✓ (several shells, survive restarts) | |
| Key row with arrows, copy, paste, control keys | ✓ | |
| Command blocks with pass/fail, `file:line` taps | ✓ (hxgo only) | |
| Terminal text size | ✓ | |

### Agent

The TUIs already do what fonecode built by hand: model, agent and variant pickers, slash commands, `@` mentions, question and permission dialogs, sessions (resume, fork, export, compact, revert). The one thing a phone adds is images.

| fonecode | hxgo | Batch |
|---|---|---|
| Native transcript | Real opencode and claude TUIs (decided) | |
| Image and file attachments | ✗: pick or paste on the phone, upload to the server, paste the path into the prompt | 4 |
| Model, agent, session switching | ✓ in the TUIs; no extra keys (decided) | |

## Batches

1. Files and editor: search inside files, `?file=` links, image preview, discard a file's changes.
2. Reading: markdown preview, `:unwrapmd`.
3. Git at helide's level: hunk staging, branches, stash, push with upstream.
4. Agent: paste or pick an image (uploaded to the server, its path pasted into the prompt), and upload in Files.
5. What's left in the table (find and replace bar, blame, commit graph, conflicts), only as use shows they're missed.

Each batch is deployed to datacenter for checking on the phone before the next one starts.
