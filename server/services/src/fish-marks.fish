# hxgo fish integration, sourced with `fish -C` after the user's own config.
# fish 4 already sends the OSC 133 marks (A, B, C with cmdline_url, D with the status) that the
# phone cuts into command blocks; this adds the folder (OSC 7) and a prompt short enough for a phone.
set -g fish_greeting
set -g fish_autosuggestion_enabled 0
function __hxgo_cwd --on-event fish_prompt
    printf '\e]7;file://%s%s\e\\' (hostname) (string escape --style=url -- $PWD)
end
function fish_prompt
    set -l leaf (path basename -- $PWD)
    test "$PWD" = "$HOME"; and set leaf '~'
    printf '%s> ' $leaf
end
function fish_right_prompt
end
function fish_mode_prompt
end
