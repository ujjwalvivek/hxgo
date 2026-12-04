// Every UI selector the suite uses. If the web app names something differently, change it here only.
// The data-testid contract is written up in tests/e2e/README.md.
import type { Page } from '@playwright/test'

export const sel = (page: Page) => {
  const t = (id: string) => page.getByTestId(id)
  return {
    editor: t('editor'),
    line: (n: number) => page.locator(`[data-testid="line"][data-n="${n}"]`),
    lines: t('line'),
    cursor: t('cursor'),
    selection: t('sel'),
    gutterDiff: (n: number) => page.locator(`[data-testid="line"][data-n="${n}"] [data-testid="gutter-diff"]`),
    input: t('input'),
    conn: t('conn'),
    status: { mode: t('status-mode'), pos: t('status-pos'), sel: t('status-sel'), msg: t('status-msg') },
    docName: t('doc-name'),
    docModified: t('doc-modified'),
    pad: t('pad'),
    key: (cmd: string) => page.locator(`[data-testid="pad"] [data-cmd="${cmd}"]`),
    keyrow: t('keyrow'),
    rowKey: (k: string) => page.locator(`[data-testid="keyrow"] [data-key=${JSON.stringify(k)}]`),
    cmdline: t('cmdline'),
    pending: t('pending'),
    lsp: t('lsp'), lspDetail: t('lsp-detail'), completion: t('completion'), hover: t('hover'),
    elsewhere: t('elsewhere'), takeOver: t('take-over'), phoneOnly: t('phone-only'),
    switcher: { panel: t('switcher'), q: t('switch-q'), item: (kind?: string) => kind ? page.locator(`[data-testid="switch-item"][data-kind="${kind}"]`) : t('switch-item') },
    searchline: t('searchline'),
    files: {
      panel: t('panel-files'), tabFiles: t('tab-files'), tabGit: t('tab-git'), close: t('panel-close'), scrim: t('scrim'),
      search: t('file-search'),
      item: (p: string) => page.locator(`[data-testid="tree-item"][data-path="${p}"]`),
      result: (p: string) => page.locator(`[data-testid="find-result"][data-path="${p}"]`),
      results: t('find-result'),
      newProject: t('new-project'), newProjectName: t('new-project-name'),
    },
    git: {
      branch: t('git-branch'), ahead: t('git-ahead'), behind: t('git-behind'), fetch: t('git-fetch'),
      file: (p: string) => page.locator(`[data-testid="git-file"][data-path="${p}"]`),
      stage: (p: string) => page.locator(`[data-testid="git-file"][data-path="${p}"] [data-testid="stage-toggle"]`),
      message: t('commit-msg'), commit: t('commit'), push: t('push'), log: t('git-log-item'),
      pull: t('git-pull'), repo: t('git-repo'), repoItem: (name: string) => t('git-repo-item').filter({ hasText: name }),
    },
    term: {
      panel: t('panel-term'), blocks: t('term-block'), input: t('term-input'), run: t('term-run'),
      chips: t('term-chip'), close: t('term-close'),
    },
    agent: { panel: t('panel-agent'), screen: t('agent-screen'), close: t('agent-close'),
      zoomIn: t('agent-zoom-in'), zoomOut: t('agent-zoom-out'), restart: t('agent-restart') },
  }
}

/** Pad keys from CLAUDE.md "UX (decided)", as [label, data-cmd]. */
export const PAD = {
  top: [['Files', 'files'], ['Term', 'term'], ['Agent', 'agent'], [':w', 'save']],
  move: [['b', 'move_prev_word_start'], ['k', 'move_line_up'], ['w', 'move_next_word_start'],
    ['h', 'move_char_left'], ['j', 'move_line_down'], ['l', 'move_char_right'],
    ['⌥i', 'shrink_selection'], ['x', 'extend_line_below'], ['⌥o', 'expand_selection'],
    ['gg', 'goto_file_start'], ['%', 'select_all'], ['ge', 'goto_last_line']],
  act: [['c', 'change_selection'], ['d', 'delete_selection'], ['y', 'yank'],
    ['p', 'paste_after'], ['u', 'undo'], ['U', 'redo'],
    ['/', 'search'], ['n', 'search_next'], [':', 'command'],
    ['space', 'space'], ['gd', 'goto_definition'], ['i', 'insert_mode']],
} as const
