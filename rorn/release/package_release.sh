#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${ROOT_DIR}"

VERSION="${RORN_VERSION:-0.1.0}"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --version)
      shift
      if [[ $# -eq 0 ]]; then
        echo "ERROR: --version requires a value (e.g., 0.1.0)" >&2
        exit 1
      fi
      VERSION="$1"
      shift
      ;;
    -h|--help)
      echo "Usage: ./release/package_release.sh [--version <X.Y.Z>]"
      exit 0
      ;;
    *)
      echo "ERROR: unknown argument '$1'" >&2
      exit 1
      ;;
  esac
done

case "${VERSION}" in
  *[!A-Za-z0-9._-]*|"")
    echo "ERROR: invalid version string '${VERSION}'" >&2
    exit 1
    ;;
esac

REQUIRED_DIRS=("spec" "schemas" "stdlib" "examples" "scripts")
for dir in "${REQUIRED_DIRS[@]}"; do
  if [[ ! -d "${dir}" ]]; then
    echo "ERROR: Missing required directory for release archive: ${dir}" >&2
    exit 1
  fi
done

DIST_DIR="dist"
mkdir -p "${DIST_DIR}"

STAGE_DIR="$(mktemp -d "${TMPDIR:-/tmp}/rorn_release_stage.XXXXXX")"
trap 'rm -rf "${STAGE_DIR:-}"' EXIT

PKG_NAME="rorn-${VERSION}"
PKG_ROOT="${STAGE_DIR}/${PKG_NAME}"
mkdir -p "${PKG_ROOT}"

for dir in "${REQUIRED_DIRS[@]}"; do
  cp -R "${dir}" "${PKG_ROOT}/${dir}"
done

ARCHIVE_TAR="${DIST_DIR}/${PKG_NAME}.tar"
ARCHIVE_GZ="${DIST_DIR}/${PKG_NAME}.tar.gz"
CHECKSUM_FILE="${ARCHIVE_GZ}.sha256"

rm -f "${ARCHIVE_TAR}" "${ARCHIVE_GZ}" "${CHECKSUM_FILE}"

echo "==> Packaging ${PKG_NAME} from ${REQUIRED_DIRS[*]}"
if tar --version 2>/dev/null | grep -qi "GNU tar"; then
  tar \
    --sort=name \
    --mtime="UTC 1970-01-01" \
    --owner=0 \
    --group=0 \
    --numeric-owner \
    -C "${STAGE_DIR}" \
    -cf "${ARCHIVE_TAR}" \
    "${PKG_NAME}"
  echo "    OK: created reproducible GNU tar archive."
else
  # POSIX fallback: deterministic sorted file list without GNU-only flags.
  FILE_LIST="${STAGE_DIR}/files.txt"
  (cd "${STAGE_DIR}" && LC_ALL=C find "${PKG_NAME}" -type f | LC_ALL=C sort) > "${FILE_LIST}"
  tar -C "${STAGE_DIR}" -cf "${ARCHIVE_TAR}" -T "${FILE_LIST}"
  echo "    OK: created POSIX sorted tar archive (non-GNU tar; mtime/uid may differ across hosts)."
fi

gzip -n -9 -f "${ARCHIVE_TAR}"

if command -v sha256sum >/dev/null 2>&1; then
  (cd "${DIST_DIR}" && sha256sum "${PKG_NAME}.tar.gz" > "${PKG_NAME}.tar.gz.sha256")
elif command -v shasum >/dev/null 2>&1; then
  (cd "${DIST_DIR}" && shasum -a 256 "${PKG_NAME}.tar.gz" > "${PKG_NAME}.tar.gz.sha256")
elif command -v openssl >/dev/null 2>&1; then
  HASH="$(openssl dgst -sha256 "${ARCHIVE_GZ}" | awk '{print $NF}')"
  printf "%s  %s\n" "${HASH}" "${PKG_NAME}.tar.gz" > "${CHECKSUM_FILE}"
else
  echo "ERROR: No SHA-256 tool found (install sha256sum, shasum, or openssl)." >&2
  exit 1
fi

ARCHIVE_BYTES="$(wc -c < "${ARCHIVE_GZ}" | tr -d ' ')"
echo "    Archive : ${ARCHIVE_GZ} (${ARCHIVE_BYTES} bytes)"
echo "    Checksum: $(cat "${CHECKSUM_FILE}")"
