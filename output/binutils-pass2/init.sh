#!/bin/bash

set -e

PKGDIR="/var/lib/lucyos/packages/binutils-pass2"

init_pkgdir() {
    local pkgdir=${1:-$PKGDIR}

    echo "Initializing package directory: $pkgdir"

    mkdir -p "$pkgdir"/{src,pkg}
    mkdir -p "$pkgdir"/{build,logs,cache}

    echo "Package directory initialized at: $pkgdir"
    echo "  - src/   : source files go here"
    echo "  - pkg/   : packaged files go here"
    echo "  - build/ : build temporary files"
    echo "  - logs/  : build logs"
    echo "  - cache/ : cached dependencies"
}

clean_pkgdir() {
    local pkgdir=${1:-$PKGDIR}

    echo "Cleaning package directory: $pkgdir"
    rm -rf "$pkgdir"/{src,pkg,build,logs,cache}/*
}

# Create package directories if not exists
init_pkgdir
