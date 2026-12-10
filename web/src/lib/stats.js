// Number formats for the code stats, as helide's file tree prints them (helix-term/src/ui/code_stats.rs).

/** 4641 → "4,641" */
export const grouped = (n) => Math.round(n).toLocaleString('en-US')
/** 1234 → "1.2k", 87 → "87": the short form for the one-line footer */
export const short = (n) => (n >= 1e6 ? `${(n / 1e6).toFixed(1)}M` : n >= 1e3 ? `${(n / 1e3).toFixed(1)}k` : String(n))
/** $3, $950, $135k, $2.4M */
export const dollars = (n) => (n >= 1e6 ? `$${(n / 1e6).toFixed(1)}M` : n >= 1e3 ? `$${(n / 1e3).toFixed(0)}k` : `$${n.toFixed(0)}`)
export const size = (b) => (b >= 1048576 ? `${(b / 1048576).toFixed(1)} MB` : b >= 1024 ? `${(b / 1024).toFixed(0)} KB` : `${b} B`)
export const duration = (s) => (s >= 3600 ? `${(s / 3600).toFixed(1)} h` : `${Math.max(1, s / 60).toFixed(0)} min`)
