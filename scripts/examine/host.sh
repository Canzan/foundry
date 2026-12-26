#!/usr/bin/env bash
# shellcheck shell=bash
# scripts/examine/host.sh — sourced by scripts/examine-foundry, never run alone.
#
# On the Mac (or a Linux host): running this script in the VM, and the
# host side of start, upgrade, the per-request operations, post-file and the
# contributor gate and suite.
#
# It defines functions only; the globals they use are set at the top of
# scripts/examine-foundry.

# Run this script in the VM: its own text goes in on stdin, after the text of
# its parts in scripts/examine/, so the VM always runs the same code as the
# host, whatever was last synced.
in_vm() {
  local limit="$1" lock="$2"
  shift 2
  local inner
  inner=$(printf '%q ' "$@")
  if [ "$lock" = lock ]; then
    inner="flock -o -w 900 ~/test.lock bash -s -- $inner"
  else
    inner="bash -s -- $inner"
  fi
  # limactl's own warnings are dropped; the probe's errors pass through.
  {
    timeout "$limit" limactl shell --workdir / "$VM" bash -c \
      ". ~/foundry-test-env; ulimit -n 8192; $inner" \
      < <(cat "${EXAMINE_PARTS[@]/#/$EXAMINE_DIR/}" "$SELF") 2>&1 1>&3 3>&- |
      { grep -v 'level=warning' >&2 || true; }
  } 3>&1
}

vm_up() {
  command -v limactl >/dev/null || die "limactl is not installed; scripts/test-vm-setup.sh needs it"
  local status
  status=$(timeout 30 limactl list --format '{{.Status}}' "$VM" 2>/dev/null) ||
    die "no Lima VM named $VM; create it with scripts/test-vm-setup.sh"
  if [ "$status" != Running ]; then
    timeout 300 limactl start "$VM" >/dev/null 2>&1 || die "could not start the Lima VM $VM"
  fi
  # Lima can report Running while the VM is dead: ask it something.
  timeout 30 limactl shell --workdir / "$VM" true 2>/dev/null ||
    die "the Lima VM $VM does not answer; restart it with limactl stop $VM && limactl start $VM"
}

host_start() {
  local state="$1" before="$2" replicas="$3" log build tree
  vm_up
  log="$TMPDIR_HOST/examine-foundry-build.log"
  if [ -n "$before" ]; then
    # Synced first, so the VM's history holds the baseline commit.
    build=(bash scripts/examine-foundry __vm build-before "$before" "$VM_TREE")
    tree="$BEFORE_TREE"
  else
    build=(bash -c 'CARGO_BUILD_JOBS=4 cargo build --release -p foundry-app --bin foundry')
    tree="$VM_TREE"
  fi
  if ! (cd "$ROOT" && timeout 3600 scripts/test-in-lima.sh "${build[@]}") >"$log" 2>&1; then
    tail -n 20 "$log" >&2
    die "building the release foundry binary in $VM failed (log: $log)"
  fi
  # The tree is relative to the VM home.
  in_vm 900 lock __vm start "$state" "$tree" "$replicas"
}

# upgrade: build the checkout's release binary, then restart the running
# replicas on it with their database and data directory kept.
host_upgrade() {
  if [ "$(uname -s)" = Linux ]; then
    (
      flock -w 900 9 || die "another test run holds ~/test.lock"
      (cd "$ROOT" && timeout 3600 cargo build --release -p foundry-app --bin foundry) >&2 9>&- ||
        die "building the release foundry binary failed"
      timeout 900 bash "$SELF" __vm upgrade "$ROOT" 9>&-
    ) 9>"$HOME/test.lock"
    return
  fi
  vm_up
  local log="$TMPDIR_HOST/examine-foundry-build.log"
  if ! (cd "$ROOT" && timeout 3600 scripts/test-in-lima.sh \
    bash -c 'CARGO_BUILD_JOBS=4 cargo build --release -p foundry-app --bin foundry') >"$log" 2>&1; then
    tail -n 20 "$log" >&2
    die "building the release foundry binary in $VM failed (log: $log)"
  fi
  in_vm 900 lock __vm upgrade "$VM_TREE"
}

# The commit .nwave/examine-baseline names.
baseline_commit() {
  local file="$ROOT/.nwave/examine-baseline" commit
  [ -f "$file" ] || die "no .nwave/examine-baseline names the commit --before builds"
  commit=$(tr -d ' \t\r\n' <"$file")
  case "$commit" in
    "" | *[!0-9a-f]*) die ".nwave/examine-baseline holds no commit id" ;;
  esac
  printf '%s\n' "$commit"
}

replica_number() {
  case "$1" in
    1 | 2) printf '%s\n' "$1" ;;
    *) die "--replica takes 1 or 2" ;;
  esac
}

run_op() {
  local limit="$1"
  shift
  if [ "$(uname -s)" = Linux ]; then
    timeout "$limit" bash "$SELF" __vm "$@"
  else
    vm_up
    in_vm "$limit" nolock __vm "$@"
  fi
}

# post-file: a multipart upload with a file from the machine the examiner types
# on. Foundry runs in the VM and can reach nothing on the Mac, so each file goes
# in first, under its own name (the name is what the page records and shows), in
# a numbered directory so two fields with the same file name stay apart. The VM
# side then sends them with the viewer's cookies and the CSRF header.
host_post_file() {
  local replica="$1" viewer="$2" path="$3"
  shift 3
  local max_bytes=$((64 * 1024 * 1024))
  local field key source base size files=0
  local placeholders=() locals=() fields=()
  for field in "$@"; do
    case "$field" in
      *=@*)
        key="${field%%=@*}"
        source="${field#*=@}"
        case "$key" in
          '' | *[!A-Za-z0-9_-]* | [!A-Za-z_]*)
            die "a file field is <name>=@<file>, whose name is letters, digits, _ or - and starts with a letter or _, not $key"
            ;;
        esac
        [ -e "$source" ] || die "no file $source"
        [ -f "$source" ] || die "$source is not a file"
        [ -r "$source" ] || die "cannot read $source"
        base=$(basename -- "$source")
        case "$base" in
          '' | . | .. | -* | *[!A-Za-z0-9._-]*)
            die "the file goes over and is sent under its own name, so name it with letters, digits, . _ - only, not $base"
            ;;
        esac
        size=$(wc -c <"$source" | tr -d ' ')
        [ "$size" -le "$max_bytes" ] ||
          die "$source is $size bytes; post-file sends at most $max_bytes (64 MiB), which is already above every upload limit Foundry has"
        files=$((files + 1))
        locals+=("$source")
        placeholders+=("$key=@$files/$base")
        ;;
      *=*) placeholders+=("$field") ;;
      *) die "a field is key=value, or <name>=@<file> for the file, not $field" ;;
    esac
  done
  [ "$files" -ge 1 ] ||
    die "post-file needs one <name>=@<file> field; to send only text fields use post"

  local i=0 f
  if [ "$(uname -s)" = Linux ]; then
    for f in "${placeholders[@]}"; do
      case "$f" in
        *=@*)
          i=$((i + 1))
          fields+=("${f%%=@*}=@${locals[i - 1]}")
          ;;
        *) fields+=("$f") ;;
      esac
    done
    run_op 300 post-file "$replica" "$viewer" "$path" "${fields[@]}"
    return
  fi

  vm_up
  # A per-run staging dir: two concurrent post-file runs never share (and so
  # never rm -rf) each other's files, and every level is owner-only.
  local dir="/tmp/examine-foundry-upload-$$-$RANDOM"
  local make="mkdir -m 700 $dir && mkdir -m 700"
  for ((i = 1; i <= files; i++)); do make="$make $dir/$i"; done
  timeout 60 limactl shell --workdir / "$VM" bash -c "$make" 2>/dev/null ||
    die "could not make $dir in $VM"
  i=0
  for f in "${placeholders[@]}"; do
    case "$f" in
      *=@*)
        i=$((i + 1))
        timeout 300 limactl copy "${locals[i - 1]}" "$VM:$dir/${f#*=@}" 2>/dev/null ||
          die "could not copy ${locals[i - 1]} into $VM"
        fields+=("${f%%=@*}=@$dir/${f#*=@}")
        ;;
      *) fields+=("$f") ;;
    esac
  done
  local status=0
  in_vm 300 nolock __vm post-file "$replica" "$viewer" "$path" "${fields[@]}" || status=$?
  timeout 60 limactl shell --workdir / "$VM" rm -rf "$dir" 2>/dev/null || true
  return "$status"
}

# gate | suite: the examiner's files go to the VM as one tar, and the VM stages
# the candidate with them. Paths are read from the caller's directory.
host_contributor() {
  local op="$1" tag='' limit=900
  shift
  if [ "$op" = suite ]; then
    # A tag is written as in a feature file, with or without its @.
    tag="${1#@}"
    case "$tag" in
      [a-z0-9]*) ;;
      *) die "usage: examine-foundry suite <tag> [--file <repo path> <your file>]... (such as us-cts-04)" ;;
    esac
    case "$tag" in *[!a-z0-9_-]*) die "a tag is lowercase letters, digits, _ or -, not $1" ;; esac
    limit=3600
    shift
  fi
  local files="$TMPDIR_HOST/examine-foundry-files"
  rm -rf "$files"
  mkdir -p "$files/tree"
  while [ "$#" -gt 0 ]; do
    [ "$1" = --file ] && [ "$#" -ge 3 ] || die "each file is --file <repo path> <your file>, not $1"
    local target="$2" source="$3"
    case "$target" in
      crates/foundry-app/templates/base.html | crates/foundry-app/static/?*) ;;
      *) die "a --file replaces crates/foundry-app/templates/base.html or a file under crates/foundry-app/static/, not $target" ;;
    esac
    case "/$target/" in
      */../* | */./* | *//*) die "no empty, . or .. part in $target" ;;
    esac
    case "$target" in *[!A-Za-z0-9._/-]*) die "a repo path is letters, digits, . _ - and /, not $target" ;; esac
    [ -f "$source" ] || die "no file $source"
    mkdir -p "$files/tree/$(dirname "$target")"
    cp "$source" "$files/tree/$target"
    shift 3
  done
  local tar="$TMPDIR_HOST/examine-foundry-files.tar"
  if [ "$(uname -s)" = Darwin ]; then
    # No AppleDouble ._ files or extended attributes in the staged tree.
    COPYFILE_DISABLE=1 tar --no-mac-metadata --no-xattrs -cf "$tar" -C "$files/tree" .
  else
    tar -cf "$tar" -C "$files/tree" .
  fi
  rm -rf "$files"
  if [ "$(uname -s)" = Linux ]; then
    (
      flock -w 900 9 || die "another test run holds ~/test.lock"
      timeout "$limit" bash "$SELF" __vm contributor "$op" "$tag" "$tar" "$ROOT" 9>&-
    ) 9>"$HOME/test.lock"
    return
  fi
  vm_up
  local remote=/tmp/examine-foundry-files.tar
  timeout 60 limactl copy "$tar" "$VM:$remote" 2>/dev/null || die "could not copy the files into $VM"
  rm -f "$tar"
  # test-in-lima.sh syncs the checkout first, so the VM stages this candidate.
  (cd "$ROOT" && timeout "$limit" scripts/test-in-lima.sh \
    bash scripts/examine-foundry __vm contributor "$op" "$tag" "$remote" "$VM_TREE")
}

# On a Linux host: build here, then boot, all under ~/test.lock.
local_start() {
  # A restricted PATH may not reach rustup's cargo.
  if ! command -v cargo >/dev/null && [ -f "$HOME/.cargo/env" ]; then
    # shellcheck disable=SC1091
    . "$HOME/.cargo/env"
  fi
  (
    flock -w 900 9 || die "another test run holds ~/test.lock"
    local tree="$ROOT"
    if [ -n "$2" ]; then
      timeout 3600 bash "$SELF" __vm build-before "$2" "$ROOT" >&2 9>&- ||
        die "building the release foundry binary at $2 failed"
      tree="$HOME/$BEFORE_TREE"
    else
      (cd "$ROOT" && timeout 3600 cargo build --release -p foundry-app --bin foundry) >&2 ||
        die "building the release foundry binary failed"
    fi
    timeout 900 bash "$SELF" __vm start "$1" "$tree" "$3" 9>&-
  ) 9>"$HOME/test.lock"
}
