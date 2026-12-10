# hxgo: what comes next

fonecode (oc.proj/fonecode) is the list: the bits that got added panel by panel to a phone editor that people actually used. hxgo takes those bits, but builds them the helide way: Helix editing, helide's git panel, the real agent TUIs. hxgo is not helide ported to a phone, and it is not fonecode with Helix keys.

hxgo and helide-web: helide-web is helide in a browser terminal, hxgo is an app. helide decides how things behave; each front end adds only the glue its device needs, with no feature-parity goal. Images: viewing is for the touch front ends only (hxgo has it; on a desktop images open in their own apps); helide-web gets image paste and no viewer (decided 2026-12-11): an image pasted on the iPad is uploaded and its path pasted at the cursor, wherever that is (an agent pane, the shell, helide itself).

The filter: a feature has to complement what's there, not bloat it. Not doing: a chat-transcript agent (the TUIs already have every agent feature), extra agent shortcut keys (the TUIs' own keys and the key row are enough), more themes, syncing unsaved edits with helide-web (both editors already refuse to overwrite each other's saves).

## The gap, panel by panel

✓ hxgo has it · ◐ partly · ✗ missing. "Batch" is the order it gets built in.

### Files

| fonecode | hxgo | Batch |
|---|---|---|
| Repo picker, tree with git marks | ✓ | |
| Fuzzy file find | ✓ (quick switcher and Files search) | |
| Search inside files, the matching line under each hit | ✓ (0.5) | |
| Rename, delete, new folder | ✓ (API and Files panel; deletes go to `.hxgo-trash/`) | |
| Upload from the phone | ✓ (0.5) | |
| Breadcrumbs, bulk select and delete | ✗, not planned: the tree and the trash cover it | |
| File sizes, a menu per file | ✗, not planned (decided): instead helide's scc stats as a one-line footer | ✓ stats (0.5) |

### Editor

| fonecode | hxgo | Batch |
|---|---|---|
| Several files open, each with its own dirty state | ✓ (buffers, swipe and switcher) | |
| Find and replace | ✓ (the find bar: quick switcher → "find and replace", with replace and replace all) | |
| Go to line | ✓ (`:N`) | |
| Recent files | ◐ (open buffers in the switcher); enough | |
| Markdown preview | ✓ (0.5) | |
| Image preview | ✓ (0.5) | |
| Git gutter | ✓ | |
| Blame for the cursor line | ✓ (0.5.3): in the status bar for a plain cursor | |
| Reload when an agent edits the file | ✓ (clean buffers reload; dirty ones warn) | |
| Open at a file from a link (`?file=`) | ✓ (0.5) | |
| `:unwrapmd` (helide only) | ✓ (0.5) | |

### Git

| fonecode | hxgo | Batch |
|---|---|---|
| Ahead/behind, fetch, pull, push, commit | ✓ | |
| Stage and unstage files | ✓ | |
| Discard a file's changes | ✓ (0.5) | |
| Per-hunk staging | ✓ (0.5) | |
| Switch and create branches | ✓ (0.5) | |
| Stash and pop | ✓ (0.5) | |
| Push with upstream (`-u`) | ✓ (already: a first push sets it) | |
| Commit graph, commit details | ✓ commit details (0.5); no graph | |
| Abort a merge, ours/theirs on conflicts | ✗, not planned (decided): the terminal is right there | |
| Clone, init, worktrees | ◐ (new project can `git init`); sourcecode-sync clones repos | |

### Shell

| fonecode | hxgo | Batch |
|---|---|---|
| Persistent sessions as tabs | ✓ (several shells, survive restarts; a list, not a tab strip) | |
| Key row with arrows, copy, paste, control keys | ✓ | |
| Command blocks with pass/fail, `file:line` taps | ✓ (hxgo only) | |
| Terminal text size | ✓ | |

### Agent

The TUIs already do what fonecode built by hand: model, agent and variant pickers, slash commands, `@` mentions, question and permission dialogs, sessions (resume, fork, export, compact, revert). The one thing a phone adds is images.

| fonecode | hxgo | Batch |
|---|---|---|
| Native transcript | Real opencode and claude TUIs (decided) | |
| Image attachments | ✓ (0.5): pick or paste on the phone, uploaded, the path pasted in; both TUIs attach it | |
| Model, agent, session switching | ✓ in the TUIs; no extra keys (decided) | |
| Several agent sessions | ✓ (0.5): a session list like the shells', named by the sessions, tagged claude/opencode | |
| Server log | ✓ (0.5): `:log-open` in the editor | |

## Batches

1. ✓ Files and editor: search inside files, `?file=` links, image preview, discard a file's changes.
2. ✓ Reading: markdown preview, `:unwrapmd`.
3. ✓ Git at helide's level: hunk staging, branches, stash, push with upstream.
4. ✓ Agent: paste or pick an image (uploaded to the server, its path pasted into the prompt), and upload in Files.
5. ✓ Find and replace (already there), blame in the status bar; conflict tools skipped. The table is done; new rows only as real use asks for them.

Each batch is deployed to datacenter for checking on the phone before the next one starts.
