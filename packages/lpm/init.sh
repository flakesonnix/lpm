#!/bin/bash
set -e

PKGDIR="${LPM_PKGS:-/var/lib/lpm/packages}/lpm"
SOURCES="${SOURCES:-$HOME/LPM/build/sources}"
ROOTFS="${ROOTFS:-$HOME/LPM/build/rootfs}"
LOGS="${LOGS:-$HOME/LPM/build/logs}"

init_pkgdir() {
    mkdir -p "$PKGDIR"/{src,pkg,build,logs}
}

log() {
    echo "[$(date '+%H:%M:%S')] $1" | tee -a "$LOGS/lpm.log"
}

download() {
    log "Downloading lpm source..."
    
    # If running from git repo, use current source
    if [ -f "../../Cargo.toml" ]; then
        log "Using local git source"
        cp -r ../.. "$PKGDIR/src/lpm"
    else
        # Download from github
        local VERSION="0.1.0"
        local URL="https://github.com/lucyos/lpm/archive/v${VERSION}/lpm-${VERSION}.tar.gz"
        
        if [ ! -f "$SOURCES/lpm-${VERSION}.tar.gz" ]; then
            curl -L "$URL" -o "$SOURCES/lpm-${VERSION}.tar.gz"
        fi
        
        tar -xf "$SOURCES/lpm-${VERSION}.tar.gz" -C "$PKGDIR/src"
    fi
}

build() {
    cd "$PKGDIR/src/lpm"
    
    log "Building lpm with cargo..."
    cargo build --release
    
    log "Build complete!"
}

package() {
    cd "$PKGDIR/src/lpm"
    
    log "Installing lpm to $ROOTFS/usr/bin..."
    install -Dm755 target/release/lpm "$ROOTFS/usr/bin/lpm"
    
    log "Installing documentation..."
    install -Dm644 README.md "$ROOTFS/usr/share/doc/lpm/README.md"
    
    log "Package installed!"
}

# Main
init_pkgdir

if [ "$1" = "download" ]; then
    download
elif [ "$1" = "build" ]; then
    build
elif [ "$1" = "package" ]; then
    package
else
    # Full build
    download
    build
    package
fi
