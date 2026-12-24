# Load with: source <(scoopup completion bash)
_scoopup_complete() {
    local line=$COMP_LINE left=${COMP_LINE:0:COMP_POINT} word= quote= escaped= started= keep= ch i
    local point=${#left} prefix= suffix= cursor_quote=
    local -a fields=()
    # COMP_WORDS splits --option=value and group:name on newer Bash. Decode
    # the current command without evaluating substitutions or expanding globs.
    COMPREPLY=()
    for ((i=0; i<=${#line}; i++)); do
        if (( i == point )); then
            [[ -z $escaped ]] || return 0
            prefix=$word cursor_quote=$quote word=
        fi
        (( i < ${#line} )) || break
        ch=${line:i:1}
        if [[ $escaped ]]; then
            word+=$ch
            escaped=
        elif [[ $ch == \\ && $quote != "'" ]]; then
            escaped=1
        elif [[ $quote ]]; then
            if [[ $ch == "$quote" ]]; then quote=; else word+=$ch; fi
        elif [[ $ch == '"' || $ch == "'" ]]; then
            quote=$ch
        elif [[ $ch == '|' || $ch == ';' || $ch == '&' ]]; then
            (( i < point )) || break
            fields=()
            started= word= keep=
            continue
        elif [[ $ch == [[:space:]] ]]; then
            (( i < point )) || break
            if [[ $started ]]; then fields+=("w$word"); fi
            started= word= keep=
            continue
        else
            word+=$ch
            # Readline replaces only the part after an unquoted word break.
            if (( i < point )) && [[ $COMP_WORDBREAKS == *"$ch"* ]]; then keep=$word; fi
        fi
        started=1
    done
    suffix=$word quote=$cursor_quote
    local output value quoted
    output=$(command "$1" --_complete v1 "p$prefix" "s$suffix" "${fields[@]:1}" 2>/dev/null) || return 0
    [[ $output == v1$'\n'* ]] || return 0
    while IFS= read -r value; do
        value=${value%%$'\t'*}
        [[ -n $value ]] || continue
        # Readline leaves the text to the right of the cursor in place.
        value=${value%"$suffix"}
        value=${value#"$keep"}
        if [[ $quote == "'" ]]; then
            quoted=${value//\'/\'\\\'\'}
        elif [[ $quote == '"' ]]; then
            quoted=${value//\\/\\\\}
            quoted=${quoted//\"/\\\"}
            quoted=${quoted//\$/\\\$}
            quoted=${quoted//\`/\\\`}
        else
            printf -v quoted '%q' "$value"
        fi
        COMPREPLY+=("$quoted")
    done <<< "${output#*$'\n'}"
    # Bash 3 has no compopt. Keep directories open on every supported version.
    if (( point == ${#line} )) && [[ ${#COMPREPLY[@]} == 1 && ${COMPREPLY[0]} != */ && -z $quote ]]; then
        COMPREPLY[0]+=' '
    fi
    return 0
}
complete -o nospace -F _scoopup_complete scoopup
