# Executed by adb shell with src, dir, moving and overwrite set by Rust.
fail() { printf '%s\n' "$*" >&2; exit 1; }
exists() { [ -L "$1" ] || [ -e "$1" ]; }
kind() {
    if [ -L "$1" ]; then printf link
    elif [ -d "$1" ]; then printf dir
    elif [ -f "$1" ]; then printf file
    else printf other; fi
}

# Resolve only the parent so a final symlink is always handled as a link.
physical_dir() { cd -P -- "$1" && printf '%s/' "${PWD%/}"; }
parent=$(physical_dir "${src%/*}/") || exit 1
dir=$(physical_dir "$dir") || exit 1
if [ "$dir" != / ]; then dir=${dir%/}; fi
src=${parent%/}/${src##*/}
dst=${dir%/}/${src##*/}
exists "$src" || fail "源文件不存在"
[ -d "$dir" ] && [ -x "$dir" ] && [ -w "$dir" ] || fail "目标目录不可写"
case "$dst/" in "$src/"*) fail "不能操作源路径自身或其子目录";; esac
case "$src/" in "$dst/"*) fail "目标目录包含源路径";; esac

# Check every collision before writing anything. Never descend through links.
check() {
    type=$(kind "$1")
    [ "$type" = "$(kind "$2")" ] || fail "目标位置存在同名但类型不同的文件或文件夹"
    [ "$type" = dir ] || return 0
    [ -r "$1" ] && [ -x "$1" ] && [ -x "$2" ] || fail "目录权限不足"
    for child in "$1"/* "$1"/.[!.]* "$1"/..?*; do
        exists "$child" || continue
        exists "$2/${child##*/}" || continue
        check "$child" "$2/${child##*/}"
    done
}

if exists "$dst"; then
    [ "$(stat -c '%d:%i' "$src")" != "$(stat -c '%d:%i' "$dst")" ] || fail "源路径与目标相同"
    check "$src" "$dst"
    if ! "$overwrite"; then echo conflict; exit 0; fi
elif "$moving"; then
    from=$(stat -c %d "$src") || exit 1
    to=$(stat -c %d "$dir") || exit 1
    if [ "$from" = "$to" ]; then
        mv -nT -- "$src" "$dst" || exit 1
        if exists "$src"; then fail "目标已存在"; fi
        echo complete
        exit 0
    fi
fi

if "$overwrite"; then
    cp -RPF -- "$src" "$dir/" || exit 1
else
    cp -RP -- "$src" "$dir/" || exit 1
fi
if "$moving"; then
    rm -r -- "$src" </dev/null || fail "复制成功，但删除源文件失败"
fi
echo complete
