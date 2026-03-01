use crate::cache::{Cache, CacheStats};

pub fn run(
    _show_stats: bool,
    clear_all: bool,
    clear_http: bool,
    clear_sources: bool,
    clear_builds: bool,
) {
    let cache = Cache::new();

    if clear_all {
        match cache.clear() {
            Ok(stats) => {
                println!("✓ Cache cleared");
                println!("  Freed: {}", CacheStats::format_size(stats.total_size));
            }
            Err(e) => eprintln!("✗ Failed to clear cache: {}", e),
        }
        return;
    }

    if clear_http {
        match cache.clear_http() {
            Ok(count) => println!("✓ Cleared {} HTTP cache entries", count),
            Err(e) => eprintln!("✗ Failed to clear HTTP cache: {}", e),
        }
        return;
    }

    if clear_sources {
        match cache.clear_sources() {
            Ok(count) => println!("✓ Cleared {} cached sources", count),
            Err(e) => eprintln!("✗ Failed to clear source cache: {}", e),
        }
        return;
    }

    if clear_builds {
        match cache.clear_builds() {
            Ok(count) => println!("✓ Cleared {} cached builds", count),
            Err(e) => eprintln!("✗ Failed to clear build cache: {}", e),
        }
        return;
    }

    // Default: show stats
    match cache.stats() {
        Ok(stats) => {
            println!("╔══════════════════════════════════════════════════════════════╗");
            println!("║                       LPM Cache Statistics                    ║");
            println!("╚══════════════════════════════════════════════════════════════╝");
            println!("");
            println!("  Cache directory: {:?}", cache.get_cache_dir());
            println!("");
            println!("  HTTP Cache");
            println!("    Entries: {}", stats.http_count);
            println!("    Size:    {}", CacheStats::format_size(stats.http_size));
            println!("");
            println!("  Sources Cache");
            println!("    Files:   {}", stats.sources_count);
            println!(
                "    Size:    {}",
                CacheStats::format_size(stats.sources_size)
            );
            println!("");
            println!("  Builds Cache");
            println!("    Packages: {}", stats.builds_count);
            println!(
                "    Size:     {}",
                CacheStats::format_size(stats.builds_size)
            );
            println!("");
            println!("  Dependencies Cache");
            println!("    Entries:  {}", stats.deps_count);
            println!("");
            println!("  {}", "─".repeat(48));
            println!(
                "  Total Size: {}",
                CacheStats::format_size(stats.total_size)
            );
            println!("");
            println!("  Commands:");
            println!("    lpm cache --clear-all      Clear entire cache");
            println!("    lpm cache --clear-http     Clear HTTP cache only");
            println!("    lpm cache --clear-sources  Clear source files only");
            println!("    lpm cache --clear-builds   Clear build artifacts only");
            println!("");
        }
        Err(e) => eprintln!("✗ Failed to get cache stats: {}", e),
    }
}
