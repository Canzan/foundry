#!/usr/bin/env bash
# Runs a test command inside the isolated Lima VM, never Docker on the Mac.
#
#     scripts/test-in-lima.sh cargo test -p foundry-store
#     scripts/test-in-lima.sh bash -c 'source scripts/eip-lanes.sh; exec cargo xtask ci'
#     scripts/test-in-lima.sh --print-vm-dir     # the VM directory this checkout syncs to
#
# Copies what git tracks or would track, so `.env` and everything else ignored
# stays on the Mac, plus the history a few tests read. The VM has no mounts, and
# files deleted on the Mac are deleted there too, so a removed migration cannot
# linger. One command at a time: a second run waits for the first on ~/test.lock,
# which every checkout shares because they share one VM and one Docker daemon.
#
# Sources are copied by checksum and never keep the Mac's times, so cargo reuses
# the VM's own `target/` and rebuilds only what changed.
#
# A GIT WORKTREE gets its OWN VM directory, ~/foundry-wt-<basename>, instead of
# the main checkout's ~/foundry: two lanes can then sync and run without
# overwriting each other's sources (each pays for its own cold `target/`). Its
# history needs its own handling too — a worktree's `.git` is a FILE naming the
# repository's common git dir, and `rsync .git/` on a file syncs nothing usable,
# which is why this script used to be unusable from a worktree. So the common
# git dir goes over as the VM checkout's `.git`, with HEAD set to this
# worktree's own commit, detached: a test that reads history reads the commit
# that was just synced, not the main checkout's branch tip.
#
# --print-vm-dir prints that directory name and exits; scripts/examine-foundry
# asks for it so the probe builds and boots the tree this checkout just synced.
set -euo pipefail

VM="${FOUNDRY_TEST_VM:-local-dev}"
SSH_CONFIG="$HOME/.lima/$VM/ssh.config"

if [ "$#" -eq 0 ]; then
  echo "usage: scripts/test-in-lima.sh <command> [args...]" >&2
  exit 2
fi
top=$(git rev-parse --show-toplevel 2>/dev/null) ||
  { echo "scripts/test-in-lima.sh: run it from inside a foundry git checkout" >&2; exit 2; }
cd "$top"

# Which checkout this is decides where it syncs and how its history travels.
#   main checkout: `.git` is a DIRECTORY -> ~/foundry, `.git` copied as it is
#   worktree:      `.git` is a FILE      -> ~/foundry-wt-<name>, common git dir
WORKTREE=0
REMOTE=foundry
GIT_SOURCE=.git
HEAD_COMMIT=
if [ -f .git ]; then
  WORKTREE=1
  name=$(basename "$PWD")
  # The name becomes a VM directory, so it holds nothing a path or a shell
  # would read as anything but a name.
  case "$name" in
    '' | . | .. | -* | *[!A-Za-z0-9._-]*)
      echo "test-in-lima.sh: the worktree directory name '$name' cannot be a VM directory name;" >&2
      echo "  rename the worktree to letters, digits, . _ - only (it names ~/foundry-wt-<name> in the VM)" >&2
      exit 2
      ;;
  esac
  REMOTE="foundry-wt-$name"
  GIT_SOURCE=$(cd "$(git rev-parse --git-common-dir)" && pwd -P)
  HEAD_COMMIT=$(git rev-parse HEAD) || {
    echo "test-in-lima.sh: this worktree has no commit yet, so the VM has no history to read" >&2
    exit 2
  }
  case "$HEAD_COMMIT" in
    '' | *[!0-9a-f]*)
      echo "test-in-lima.sh: 'git rev-parse HEAD' did not answer with a commit id" >&2
      exit 2
      ;;
  esac
fi

if [ "${1:-}" = --print-vm-dir ]; then
  [ "$#" -eq 1 ] || { echo "usage: scripts/test-in-lima.sh --print-vm-dir" >&2; exit 2; }
  printf '%s\n' "$REMOTE"
  exit 0
fi

files=$(git ls-files -co --exclude-standard | while IFS= read -r path; do
  if [ -e "$path" ]; then printf '%s\n' "$path"; fi
done)

printf '%s\n' "$files" |
  rsync -rlpc --files-from=- -e "ssh -F $SSH_CONFIG" ./ "lima-$VM:$REMOTE/"

# Delete in the VM what this checkout no longer has. The list of wanted files
# is named after the VM directory, so two checkouts syncing at once (the lock
# below covers only the command) cannot read each other's list.
prune="cd ~/$REMOTE && sort >~/$REMOTE-files && \
find . -path ./target -prune -o -path ./.git -prune -o -type f -print |
  sed \"s|^\./||\" | sort | comm -23 - ~/$REMOTE-files | xargs -r -d \"\\n\" rm -f"
printf '%s\n' "$files" | limactl shell --workdir / "$VM" bash -c "$prune"

# config, hooks, index and the lock files stay the VM copy's own.
git_excludes=(--exclude=config --exclude=hooks --exclude=index --exclude='*.lock')
if [ "$WORKTREE" = 1 ]; then
  # Each worktree's own metadata under the common dir names Mac paths that mean
  # nothing in the VM, and HEAD is written below anyway.
  git_excludes+=(--exclude=worktrees)
fi
rsync -a --delete "${git_excludes[@]}" \
  -e "ssh -F $SSH_CONFIG" "$GIT_SOURCE/" "lima-$VM:$REMOTE/.git/"
if [ "$WORKTREE" = 1 ]; then
  # The common dir's HEAD is the MAIN checkout's branch. What was just synced
  # is this worktree's commit, so the VM reads that one, detached.
  limactl shell --workdir / "$VM" bash -c \
    "printf '%s\n' $HEAD_COMMIT >~/$REMOTE/.git/HEAD"
fi

# A full gate fills ~25 GB, and a disk that fills mid-run shows as random
# scenario failures, never as "no space". Stop below FOUNDRY_TEST_MIN_FREE_GB
# (default 15) and warn below 40. Leaked testcontainers volumes are the usual
# cause: `sudo docker volume prune -f` keeps named volumes.
min_free="${FOUNDRY_TEST_MIN_FREE_GB:-15}"
disk_check="free=\$(df -BG --output=avail ~ | tail -1 | tr -dc 0-9); \
if [ \"\$free\" -lt $min_free ]; then \
  echo \"test-in-lima.sh: only \${free} GB free in $VM (need $min_free); run: sudo docker volume prune -f\" >&2; exit 3; \
elif [ \"\$free\" -lt 40 ]; then \
  echo \"test-in-lima.sh: warning: only \${free} GB free in $VM; a full gate needs ~25 GB (sudo docker volume prune -f)\" >&2; fi"

# Eight parallel release links OOM the 24 GiB VM (rustc signal 9 with no
# compiler message), so cargo gets 4 jobs unless the command sets its own.
quoted=$(printf '%q ' "$@")
exec limactl shell --workdir / "$VM" bash -c \
  ". ~/foundry-test-env; $disk_check; export CARGO_BUILD_JOBS=\${CARGO_BUILD_JOBS:-4}; cd ~/$REMOTE; ulimit -n 8192; exec flock ~/test.lock $quoted"
