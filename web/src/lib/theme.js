// Themes: paper (default, helide-web's) and rose (hxgo's first colours). The CSS side lives in
// app.css under :root and :root[data-theme=rose]; this file holds what CSS can't reach: the
// xterm palettes and the browser's theme-color.

export const THEMES = ['paper', 'rose']

const BG = { paper: '#f8f1e3', rose: '#2A0E1A' }

// paper's ANSI colours come from helide-web/src/themes.json, so the shell looks the same in
// both; the background is the terminal sheet's (--hx-night) instead of the page's.
export const TERM = {
  paper: {
    background: '#ece5d7', foreground: '#2b2620', cursor: '#9a3b26', cursorAccent: '#ece5d7', selectionBackground: '#dcbaaa',
    black: '#d3ccc0', red: '#b3261e', green: '#3f7a2a', yellow: '#8a6200', blue: '#2f5f8a', magenta: '#9a3b26', cyan: '#4f7a3a', white: '#5e5951',
    brightBlack: '#9c9183', brightRed: '#c4594f', brightGreen: '#6d9858', brightYellow: '#a68639', brightBlue: '#6184a0', brightMagenta: '#b26855', brightCyan: '#799864', brightWhite: '#2b2620',
  },
  rose: {
    background: '#1D0912', foreground: '#F1D1D9', cursor: '#D392A7', cursorAccent: '#1D0912', selectionBackground: '#72314A',
    black: '#2A0E1A', red: '#F2879F', green: '#9CC4A8', yellow: '#E6B47A', blue: '#B99AD6', magenta: '#D392A7', cyan: '#8FC9C4', white: '#F1D1D9',
    brightBlack: '#8F6172', brightRed: '#F7A3B6', brightGreen: '#B5D8BF', brightYellow: '#F0CB9A', brightBlue: '#CDB5E6', brightMagenta: '#E8B4C6', brightCyan: '#AEDCD7', brightWhite: '#FFF3F6',
  },
}

export const valid = (t) => (THEMES.includes(t) ? t : 'paper')

/** the theme on the page now */
export const current = () => valid(document.documentElement.dataset.theme)

/** put a theme on the page: CSS variables, the status bar colour */
export function setTheme(t) {
  t = valid(t)
  document.documentElement.dataset.theme = t
  document.querySelector('meta[name=theme-color]')?.setAttribute('content', BG[t])
  return t
}
