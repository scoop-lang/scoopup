# Load after compinit: source <(scoopup completion zsh)
_scoopup_complete() {
    emulate -L zsh
    local -a fields rows values displays
    local i output row value help
    for ((i=2; i<CURRENT; i++)); do
        fields+=("w${(Q)words[i]}")
    done
    output=$(command "${(Q)words[1]}" --_complete v1 "p${(Q)PREFIX}" "s${(Q)SUFFIX}" "${fields[@]}" 2>/dev/null) || return 1
    rows=("${(@f)output}")
    [[ $rows[1] == v1 ]] || return 1
    for row in "${rows[@]:1}"; do
        value=${row%%$'\t'*}
        help=${row#*$'\t'}
        values+=("$value")
        displays+=("$value${help:+  $help}")
    done
    (( $#values )) || return 1
    if (( $#values == 1 )) && [[ $values[1] == */ ]]; then
        compadd -S '' -- "$values[1]"
    else
        compadd -d displays -a values
    fi
}
compdef _scoopup_complete scoopup
