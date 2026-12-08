#!/usr/bin/env bash
#
# rustedMemory installer / updater
#
# Always fetch this script from the dev branch so the installer stays current:
#
#   curl -fsSL https://raw.githubusercontent.com/bitzzzdev/rustedMemory/dev/scripts/install.sh | sh
#
# Examples:
#   curl -fsSL .../install.sh | sh            # interactively pick a channel
#   curl -fsSL .../install.sh | sh -s -- --channel stable   # non-interactive stable
#   curl -fsSL .../install.sh | sh -s -- --channel beta --skip-selection --update
#
set -euo pipefail

###############################################################################
# Configuration
###############################################################################
REPO="bitzzzdev/rustedMemory"
API_BASE="https://api.github.com/repos/${REPO}"
RAW_BASE="https://raw.githubusercontent.com/${REPO}/dev/scripts/install.sh"
SCRIPT_NAME="$(basename "$0")"
BINARY_NAME="rmd"
CLI_NAME="rm"
DEFAULT_INSTALL_DIR="${INSTALL_DIR:-${HOME}/.local/bin}"

###############################################################################
# Defaults (overridden by flags or interactive selection)
###############################################################################
CHANNEL=""
VERSION=""
ARCH=""
SKIP_SELECTION=0
DO_UPDATE=0
FORCE=0
INSTALL_DIR="${DEFAULT_INSTALL_DIR}"
VERBOSE=0

# Locate the system rm binary before we potentially install our own rm shim,
# so temp-file cleanup never resolves to the shim we ship.
SYSTEM_RM=""
for _candidate in /bin/rm /usr/bin/rm; do
  if [ -x "$_candidate" ] 2>/dev/null; then
    SYSTEM_RM="$_candidate"
    break
  fi
done
if [ -z "$SYSTEM_RM" ]; then
  SYSTEM_RM="rm"
fi

###############################################################################
# Helpers
###############################################################################
log() { printf '%s\n' "$*"; }
err() { printf 'installer: error: %s\n' "$*" >&2; }
warn() { printf 'installer: warning: %s\n' "$*" >&2; }
dbg() { [ "${VERBOSE}" -eq 1 ] && printf 'installer: debug: %s\n' "$*" >&2 || true; }

have() { command -v "$1" >/dev/null 2>&1; }

# Detect the machine architecture and map it to a Rust target triple.
detect_arch() {
  local uname_m
  uname_m="$(uname -m)"
  case "${uname_m}" in
    x86_64|amd64) echo "x86_64-unknown-linux-gnu" ;;
    aarch64|arm64) echo "aarch64-unknown-linux-gnu" ;;
    armv7l|armv7*) echo "armv7-unknown-linux-gnueabihf" ;;
    armv6l|armv6*) echo "armv6-unknown-linux-gnueabihf" ;;
    i686|i386|x86) echo "i686-unknown-linux-gnu" ;;
    *)
      err "unsupported architecture: ${uname_m}"
      err "supported: x86_64, aarch64, armv7, armv6, i686"
      return 1
      ;;
  esac
}

# Query the GitHub API for the latest release matching a channel.
# Channels: alpha (prerelease tag containing alpha), beta (prerelease tag containing beta),
# stable (non-prerelease). Returns JSON of the release object on stdout.
fetch_latest_release() {
  local channel="$1"
  local per_page=10
  local page=1
  local releases
  releases="$(curl -fsS --max-time 30 "${API_BASE}/releases?per_page=${per_page}&page=${page}" 2>/dev/null || true)"
  if [ -z "${releases}" ]; then
    err "could not contact GitHub API (${API_BASE})"
    return 1
  fi

  local match=""
  case "${channel}" in
    stable)
      match="$(printf '%s' "${releases}" | python3 -c '
import sys,json
data=json.load(sys.stdin)
for r in data:
    if not r.get("prerelease"):
        print(json.dumps(r)); break
' 2>/dev/null || true)"
      ;;
    beta)
      match="$(printf '%s' "${releases}" | python3 -c '
import sys,json
data=json.load(sys.stdin)
for r in data:
    t=r.get("tag_name","")
    if r.get("prerelease") and "beta" in t:
        print(json.dumps(r)); break
' 2>/dev/null || true)"
      ;;
    alpha|*)
      match="$(printf '%s' "${releases}" | python3 -c '
import sys,json
data=json.load(sys.stdin)
for r in data:
    t=r.get("tag_name","")
    if r.get("prerelease") and "alpha" in t:
        print(json.dumps(r)); break
' 2>/dev/null || true)"
      ;;
  esac

  if [ -z "${match}" ]; then
    err "no release found for channel: ${channel}"
    return 1
  fi
  printf '%s' "${match}"
}

# Extract a field from a JSON release object string using python3.
json_field() {
  local json="$1"
  local field="$2"
  printf '%s' "${json}" | python3 -c "import sys,json; print(json.load(sys.stdin).get('${field}',''))" 2>/dev/null || true
}

# Find the download URL for a given target triple among a release's assets.
asset_url_for_arch() {
  local json="$1"
  local target="$2"
  printf '%s' "${json}" | python3 -c "
import sys,json
r=json.load(sys.stdin)
target='${target}'
for a in r.get('assets',[]):
    name=a.get('name','')
    if name.endswith('-' + target) or name == target or name.startswith('rmd-' + target):
        print(a.get('browser_download_url',''))
        break
" 2>/dev/null || true
}

# Download a file, showing progress. Writes to stdout or a path.
download_to() {
  local url="$1"
  local out="$2"
  if have curl; then
    curl -fsSL --max-time 300 -o "${out}" "${url}"
  elif have wget; then
    wget -q -O "${out}" "${url}"
  else
    err "neither curl nor wget is available"
    return 1
  fi
}

# Ensure the install directory exists and is writable.
prepare_install_dir() {
  mkdir -p "${INSTALL_DIR}"
  if [ ! -w "${INSTALL_DIR}" ]; then
    err "install directory is not writable: ${INSTALL_DIR}"
    err "set INSTALL_DIR or run with sufficient permissions"
    return 1
  fi
}

# Install a downloaded binary into INSTALL_DIR.
install_binary() {
  local src="$1"
  local name="$2"
  local dest="${INSTALL_DIR}/${name}"
  if [ -e "${dest}" ] && [ "${FORCE}" -eq 0 ]; then
    warn "${name} already exists in ${INSTALL_DIR}; use --force to overwrite"
    return 0
  fi
  cp -f "${src}" "${dest}"
  chmod +x "${dest}"
  log "installed ${name} -> ${dest}"
}

# Add INSTALL_DIR to PATH guidance.
path_hint() {
  case ":${PATH}:" in
    *":${INSTALL_DIR}:"*) ;;
    *)
      warn "${INSTALL_DIR} is not on your PATH. Add it, e.g.:"
      warn "  export PATH=\"${INSTALL_DIR}:\$PATH\""
      ;;
  esac
}

# Install the systemd user service unit file.
install_systemd_unit() {
  local unit_name="rustedMemory@.service"
  local unit_url="https://raw.githubusercontent.com/${REPO}/dev/packaging/systemd/${unit_name}"
  local systemd_dir="${HOME}/.config/systemd/user"
  local unit_path="${systemd_dir}/${unit_name}"

  mkdir -p "${systemd_dir}"

  if ! download_to "${unit_url}" "${unit_path}"; then
    warn "could not download systemd unit file; skipping systemd installation"
    return 0
  fi

  # Substitute the actual binary path into the unit file.
  local tmp_unit
  tmp_unit="$(mktemp)"
  sed "s|/usr/bin/rmd|${INSTALL_DIR}/${BINARY_NAME}|g" "${unit_path}" > "${tmp_unit}"
  mv "${tmp_unit}" "${unit_path}"
  chmod 644 "${unit_path}"

  log "installed systemd unit -> ${unit_path}"
  log "enable it with: systemctl --user enable --now ${unit_name}"
}

###############################################################################
# Argument parsing
###############################################################################
usage() {
  cat <<EOF
Usage: ${SCRIPT_NAME} [options]

Options:
  --channel alpha|beta|stable   Release channel (default: interactive selection)
  --version TAG                 Exact release tag to install (default: latest for channel)
  --arch TARGET                 Rust target triple (default: auto-detect)
  --install-dir DIR             Install directory (default: ${DEFAULT_INSTALL_DIR})
  --skip-selection, -y          Skip interactive prompts; require --channel
  --update, -u                  Update rustedMemory and this installer to latest
  --force                       Overwrite existing binary without prompting
  --verbose                     Verbose debug output
  --help, -h                    Show this help

Examples:
  ${SCRIPT_NAME} --channel stable --skip-selection
  ${SCRIPT_NAME} --channel beta --update
  ${SCRIPT_NAME} --arch aarch64-unknown-linux-gnu --channel alpha
EOF
}

while [ $# -gt 0 ]; do
  case "$1" in
    --channel)
      shift; CHANNEL="$1";;
    --version)
      shift; VERSION="$1";;
    --arch)
      shift; ARCH="$1";;
    --install-dir)
      shift; INSTALL_DIR="$1";;
    --skip-selection|-y)
      SKIP_SELECTION=1;;
    --update|-u)
      DO_UPDATE=1;;
    --force)
      FORCE=1;;
    --verbose)
      VERBOSE=1;;
    --help|-h)
      usage; exit 0;;
    *)
      err "unknown option: $1"
      usage; exit 1;;
  esac
  shift
done

###############################################################################
# Self-update: refresh this installer from the dev branch
###############################################################################
self_update() {
  log "checking for installer updates from dev branch ..."
  local tmp
  tmp="$(mktemp)"
  if download_to "${RAW_BASE}" "${tmp}"; then
    if ! cmp -s "${tmp}" "$0" 2>/dev/null; then
      cp -f "${tmp}" "$0"
      chmod +x "$0"
      log "installer updated from dev branch"
    else
      log "installer is already up to date"
    fi
  else
    warn "could not fetch installer update; continuing with current version"
  fi
  rm -f "${tmp}"
}

###############################################################################
# Interactive channel selection
###############################################################################
select_channel_interactive() {
  if [ "${SKIP_SELECTION}" -eq 1 ]; then
    err "--skip-selection requires --channel to be set explicitly"
    return 1
  fi
  log "Select a release channel:"
  log "  1) alpha   (dev branch - latest, prerelease)"
  log "  2) beta    (pre-prod branch - release candidate, prerelease)"
  log "  3) stable  (prod branch - green stable release)"
  printf "choice [1-3]: "
  local choice=""
  if ! read -r choice; then
    err "no input received"
    return 1
  fi
  case "${choice}" in
    1) CHANNEL="alpha" ;;
    2) CHANNEL="beta" ;;
    3) CHANNEL="stable" ;;
    *)
      err "invalid choice: ${choice}"
      return 1
      ;;
  esac
  log "selected channel: ${CHANNEL}"
}

###############################################################################
# Main
###############################################################################
main() {
  dbg "repo=${REPO} install_dir=${INSTALL_DIR}"

  # When updating, refresh the installer first (always from dev branch).
  if [ "${DO_UPDATE}" -eq 1 ]; then
    self_update
  fi

  # Determine channel.
  if [ -z "${CHANNEL}" ]; then
    select_channel_interactive
  fi
  dbg "channel=${CHANNEL}"

  # Determine architecture.
  if [ -z "${ARCH}" ]; then
    ARCH="$(detect_arch)"
  fi
  dbg "arch=${ARCH}"

  # Prepare install directory.
  prepare_install_dir

  # Fetch the release metadata.
  local release_json
  if [ -n "${VERSION}" ]; then
    release_json="$(curl -fsS --max-time 30 "${API_BASE}/releases/tags/${VERSION}" 2>/dev/null || true)"
    if [ -z "${release_json}" ]; then
      err "release tag not found: ${VERSION}"
      return 1
    fi
  else
    release_json="$(fetch_latest_release "${CHANNEL}")"
  fi

  local tag_name download_url
  tag_name="$(json_field "${release_json}" "tag_name")"
  download_url="$(asset_url_for_arch "${release_json}" "${ARCH}")"

  if [ -z "${tag_name}" ]; then
    err "could not determine release tag"
    return 1
  fi
  if [ -z "${download_url}" ]; then
    err "no release asset for architecture ${ARCH} in ${tag_name}"
    return 1
  fi

  log "release: ${tag_name} (channel: ${CHANNEL}, arch: ${ARCH})"

  # Download and install the binary.
  local tmp_bin
  tmp_bin="$(mktemp)"
  download_to "${download_url}" "${tmp_bin}"
  chmod +x "${tmp_bin}"
  install_binary "${tmp_bin}" "${BINARY_NAME}"
  "$SYSTEM_RM" -f "${tmp_bin}"

  install_systemd_unit

  # Provide a convenience `rm` shim if it does not exist.
  if [ ! -e "${INSTALL_DIR}/${CLI_NAME}" ] || [ "${FORCE}" -eq 1 ]; then
    cat > "${INSTALL_DIR}/${CLI_NAME}" <<SHIM
#!/usr/bin/env sh
# rustedMemory CLI shim generated by the installer.
exec rmd "\$@"
SHIM
    chmod +x "${INSTALL_DIR}/${CLI_NAME}"
    log "installed ${CLI_NAME} shim -> ${INSTALL_DIR}/${CLI_NAME}"
  fi

  path_hint
  log "rustedMemory ${tag_name} installed successfully"
  log "run: rmd --help   or   rm status"
}

main "$@"
