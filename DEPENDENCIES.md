# Dependency Resolving

LucyOS includes a powerful dependency resolver that can automatically fetch and resolve package dependencies from BLFS (Beyond Linux From Scratch).

## Features

- **Automatic dependency resolution**: Fetches BLFS package pages and parses dependencies
- **Recursive resolution**: Resolves dependencies of dependencies
- **Topological sorting**: Orders packages in the correct build order
- **Cycle detection**: Warns about circular dependencies
- **Required & Recommended dependencies**: Includes both by default

## Usage

### Basic Usage

```bash
# Resolve dependencies for Firefox
lucyos resolve --url xsoft/firefox.html

# Resolve dependencies with full URL
lucyos resolve --url https://www.linuxfromscratch.org/blfs/view/svn/xsoft/firefox.html
```

### Advanced Options

```bash
# Include optional dependencies
lucyos resolve --url xsoft/firefox.html --include-optional

# Specify build directory
lucyos resolve --url xsoft/firefox.html --dir /path/to/build

# Use more parallel jobs
lucyos resolve --url xsoft/firefox.html --jobs 8
```

## Example Output

```
=== BLFS Dependency Resolver ===
  Package URL: xsoft/firefox.html
  Build directory: /home/user/LucyOS/build
  Jobs: 4
  Include optional: false

Resolving dependencies...
Resolving dependencies for: https://www.linuxfromscratch.org/blfs/view/svn/xsoft/firefox.html
  Fetching: https://www.linuxfromscratch.org/blfs/view/svn/xsoft/firefox.html
  Fetching: https://www.linuxfromscratch.org/blfs/view/svn/general/cbindgen
  Fetching: https://www.linuxfromscratch.org/blfs/view/svn/x/gtk3
  ...

=== Build Order ===
Total packages to build: 32

    1. postlfs/nss
    2. multimedia/pulseaudio
    3. general/icu
    ...

=== Ready to Build ===
To build these packages, run:
  lucyos build --dir /home/user/LucyOS/build --jobs 4
```

## How It Works

1. **Fetches the package page** from BLFS
2. **Parses required and recommended dependencies** from the HTML
3. **Recursively resolves** each dependency
4. **Builds a dependency graph** of all packages
5. **Topologically sorts** the graph to determine build order
6. **Detects cycles** and warns if found

## Supported BLFS Sections

The resolver works with any BLFS package URL, including:
- `xsoft/` - X Software (browsers, email clients, etc.)
- `general/` - General utilities
- `multimedia/` - Multimedia libraries
- `postlfs/` - Post-LFS packages
- `basicnet/` - Basic networking
- `x/` - X Window System libraries
- And more!

## Integration with Build System

After resolving dependencies, you can build all packages:

```bash
# Resolve and get build order
lucyos resolve --url xsoft/firefox.html

# Then build
lucyos build --stage all

# Or build with stage3 tarball
lucyos build --stage all --stage3
```

## Technical Details

- Uses HTML parsing with the `scraper` crate
- Implements topological sort for dependency ordering
- Caches fetched pages to avoid redundant requests
- Handles missing or malformed dependency data gracefully

## Limitations

- Requires internet connection to fetch BLFS pages
- Some packages may have circular dependencies (warned but still resolved)
- Optional dependencies not included by default (use `--include-optional`)
- Build scripts need to be generated separately with `lucyos generate`
