#!/usr/bin/env bash
# scripts/backup_world.sh —— .vibeloom 状态目录备份 / 恢复 / 列表
# 用法:
#   ./scripts/backup_world.sh backup  <world_dir> [backup_root]   # 备份
#   ./scripts/backup_world.sh restore <world_dir> <backup_path>   # 恢复
#   ./scripts/backup_world.sh list    [backup_root]               # 列出备份
set -euo pipefail

ACTION="${1:-}"
W="${2:-.}"
BACKUP_ROOT="${3:-/tmp/vloom_backups}"
STAMP="$(date +%Y%m%d_%H%M%S)"

case "$ACTION" in
  backup)
    [ -d "$W/.vibeloom" ] || { echo "ERROR: 未找到 $W/.vibeloom" >&2; exit 1; }
    mkdir -p "$BACKUP_ROOT"
    DEST="$BACKUP_ROOT/vibeloom-$STAMP"
    cp -a "$W/.vibeloom" "$DEST"
    ( cd "$DEST" && find . -type f -exec sha256sum {} \; | sort ) > "$DEST.sha256"
    echo "BACKUP_OK dest=$DEST"
    echo "CHECKSUM_FILE=$DEST.sha256"
    ;;
  restore)
    SRC="$3"
    [ -d "$SRC" ] || { echo "ERROR: 备份不存在 $SRC" >&2; exit 1; }
    # 回滚前保护现场
    if [ -d "$W/.vibeloom" ]; then
      cp -a "$W/.vibeloom" "${W}/.vibeloom.pre_restore_${STAMP}"
      echo "PRE_RESTORE_SNAPSHOT=${W}/.vibeloom.pre_restore_${STAMP}"
    fi
    rm -rf "$W/.vibeloom"
    cp -a "$SRC" "$W/.vibeloom"
    echo "RESTORE_OK src=$SRC -> $W/.vibeloom"
    ;;
  list)
    if [ -d "$BACKUP_ROOT" ]; then
      dirs=()
      for d in "$BACKUP_ROOT"/vibeloom-*/; do
        [ -d "$d" ] && dirs+=("${d%/}")
      done
      if [ "${#dirs[@]}" -eq 0 ]; then
        echo "(no backups)"
      else
        printf '%s\n' "${dirs[@]}" | sort -r   # 时间戳命名，倒序=最新在前
      fi
    else
      echo "(no backup root)"
    fi
    ;;
  *)
    echo "用法: $0 {backup|restore|list} <world_dir> [backup_path|backup_root]" >&2
    exit 2
    ;;
esac
