// Builds the fixture projects the suite runs against, inside a throwaway HXGO_ROOT.
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'

export const MAIN_RS_HEAD = `use std::fs;

fn main() -> anyhow::Result<()> {
    let path = "notes.txt";
    let text = fs::read_to_string(path)
        .map_err(|e| anyhow!("read: {e}"))?;
    for line in text.lines() {
        println!("{line}");
    }
    Ok(())
}
`
// Working copy differs from HEAD: line 3 modified, one line added after line 7 (0-based).
export const MAIN_RS_WORK = MAIN_RS_HEAD
  .replace('let path = "notes.txt";', 'let path = "notes.md";')
  .replace('        println!("{line}");\n', '        println!("{line}");\n        // printed\n')

export const LIB_RS = `pub fn add(a: i32, b: i32) -> i32 {
    a + b
}
`

function write(file: string, text: string) {
  fs.mkdirSync(path.dirname(file), { recursive: true })
  fs.writeFileSync(file, text)
}

export function git(cwd: string, ...args: string[]) {
  return execFileSync('git', args, { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }).trim()
}

function gitInit(dir: string) {
  git(dir, 'init', '-q', '-b', 'main')
  git(dir, 'config', 'user.name', 'hxgo e2e')
  git(dir, 'config', 'user.email', 'e2e@hxgo.invalid')
  git(dir, 'config', 'commit.gpgsign', 'false')
  git(dir, 'config', 'core.autocrlf', 'false')
}

/**
 * root/
 *   alpha/   git repo on main, pushed to a bare remote; src/main.rs modified, notes.txt untracked,
 *            ignored/ + target/ + node_modules/ present but hidden
 *   beta/    plain folder (no git); tests put scratch files in beta/t/
 *   gamma/   git repo, clean, only touched by git tests that need a clean tree
 */
export function makeFixtures(root: string, remotes: string) {
  for (const p of ['alpha', 'beta', 'gamma']) fs.rmSync(path.join(root, p), { recursive: true, force: true })
  fs.rmSync(remotes, { recursive: true, force: true })
  fs.mkdirSync(remotes, { recursive: true })

  // alpha
  const a = path.join(root, 'alpha')
  write(path.join(a, 'Cargo.toml'), '[package]\nname = "alpha"\nversion = "0.1.0"\nedition = "2021"\n')
  write(path.join(a, 'README.md'), '# alpha\n\nfixture project for hxgo e2e\n')
  write(path.join(a, '.gitignore'), 'ignored/\ntarget/\nnode_modules/\n')
  write(path.join(a, 'src', 'main.rs'), MAIN_RS_HEAD)
  write(path.join(a, 'src', 'lib.rs'), LIB_RS)
  gitInit(a)
  git(a, 'add', '-A')
  git(a, 'commit', '-q', '-m', 'init alpha')
  write(path.join(a, 'src', 'lib.rs'), LIB_RS) // unchanged
  git(a, 'commit', '-q', '--allow-empty', '-m', 'second commit')
  const bare = path.join(remotes, 'alpha.git')
  git(remotes, 'init', '-q', '--bare', '-b', 'main', bare)
  git(a, 'remote', 'add', 'origin', bare)
  git(a, 'push', '-q', '-u', 'origin', 'main')
  write(path.join(a, 'src', 'main.rs'), MAIN_RS_WORK)
  write(path.join(a, 'notes.txt'), 'untracked notes\n')
  write(path.join(a, 'ignored', 'secret-mangosteen.txt'), 'should never be listed\n')
  write(path.join(a, 'target', 'debug', 'mangosteen.rlib'), 'x')
  write(path.join(a, 'node_modules', 'pkg', 'mangosteen.js'), 'x')

  // beta
  const b = path.join(root, 'beta')
  write(path.join(b, 'hello.txt'), 'hello from beta\n')
  write(path.join(b, 'deep', 'a', 'b', 'c.txt'), 'deep file\n')
  fs.mkdirSync(path.join(b, 't'), { recursive: true })

  // gamma
  const g = path.join(root, 'gamma')
  write(path.join(g, 'a.txt'), 'one\ntwo\nthree\n')
  gitInit(g)
  git(g, 'add', '-A')
  git(g, 'commit', '-q', '-m', 'init gamma')
  const gbare = path.join(remotes, 'gamma.git')
  git(remotes, 'init', '-q', '--bare', '-b', 'main', gbare)
  git(g, 'remote', 'add', 'origin', gbare)
  git(g, 'push', '-q', '-u', 'origin', 'main')

  // make alpha the most recently modified project, then gamma, then beta
  const now = Date.now() / 1000
  fs.utimesSync(b, now - 300, now - 300)
  fs.utimesSync(g, now - 200, now - 200)
  fs.utimesSync(a, now - 100, now - 100)
}
