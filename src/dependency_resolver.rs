use crate::html;
use scraper::{Html, Selector};
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DependencyType {
    Required,
    Recommended,
    Optional,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub url: String,
    pub dependencies: HashMap<DependencyType, Vec<String>>,
}

impl Package {
    pub fn new(name: String, version: String, url: String) -> Self {
        Self {
            name,
            version,
            url,
            dependencies: HashMap::new(),
        }
    }
}

pub struct DependencyResolver {
    cache: HashMap<String, Package>,
    base_url: String,
    version: String,
}

#[allow(dead_code)]
impl DependencyResolver {
    pub fn new() -> Self {
        Self {
            cache: HashMap::new(),
            base_url: "https://www.linuxfromscratch.org/blfs/view".to_string(),
            version: "svn".to_string(),
        }
    }

    pub fn with_version(version: &str) -> Self {
        Self {
            cache: HashMap::new(),
            base_url: "https://www.linuxfromscratch.org/blfs/view".to_string(),
            version: version.to_string(),
        }
    }

    fn parse_blfs_url(&self, url: &str) -> (String, String) {
        // Try to parse BLFS URL patterns:
        // https://www.linuxfromscratch.org/blfs/view/svn/xsoft/firefox.html
        // https://www.linuxfromscratch.org/blfs/view/8.2/xsoft/chromium.html
        // xsoft/firefox.html (relative)
        
        if url.starts_with("http") {
            // Extract version from URL
            let re = regex::Regex::new(r"/blfs/view/([^/]+)/(.+)$").unwrap();
            if let Some(caps) = re.captures(url) {
                let version = caps.get(1).unwrap().as_str().to_string();
                let path = caps.get(2).unwrap().as_str().to_string();
                return (version, path);
            }
        }
        
        // Default to svn version for relative URLs
        ("svn".to_string(), url.to_string())
    }

    fn build_url(&self, path: &str) -> String {
        // If it's already a full URL, return as-is
        if path.starts_with("http") {
            return path.to_string();
        }
        
        // Remove .html suffix if present, then add it back
        let clean_path = path.trim_end_matches(".html");
        
        // Build URL with detected version
        format!("{}/{}/{}.html", self.base_url, self.version, clean_path)
    }

    pub async fn resolve(&mut self, package_url: &str, include_optional: bool) -> Result<Vec<String>, Box<dyn std::error::Error>> {
        // Detect BLFS version from URL if provided
        let (version, pkg_path) = self.parse_blfs_url(package_url);
        self.version = version;
        
        println!("Resolving dependencies for: {}", package_url);
        println!("  BLFS version: {}", self.version);
        if include_optional {
            println!("  Including optional dependencies");
        }
        
        let mut graph: HashMap<String, HashSet<String>> = HashMap::new();
        let mut all_packages: HashMap<String, Package> = HashMap::new();
        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();

        // Build the initial URL properly
        let initial_url = self.build_url(&pkg_path);
        queue.push_back(initial_url);

        while let Some(url) = queue.pop_front() {
            if visited.contains(&url) {
                continue;
            }
            visited.insert(url.clone());

            println!("  Fetching: {}", url);
            match self.parse_package_page(&url).await {
                Ok(pkg) => {
                    let pkg_name = pkg.name.clone();
                    all_packages.insert(pkg_name.clone(), pkg.clone());

                    graph.entry(pkg_name.clone()).or_insert_with(HashSet::new);

                    let dep_types = if include_optional {
                        vec![DependencyType::Required, DependencyType::Recommended, DependencyType::Optional]
                    } else {
                        vec![DependencyType::Required, DependencyType::Recommended]
                    };

                    for dep_type in &dep_types {
                        if let Some(deps) = pkg.dependencies.get(dep_type) {
                            for dep in deps {
                                graph.get_mut(&pkg_name).unwrap().insert(dep.clone());
                                
                                let dep_url = self.build_url(&format!("{}.html", dep));
                                
                                if !visited.contains(&dep_url) {
                                    queue.push_back(dep_url);
                                }
                            }
                        }
                    }
                }
                Err(e) => {
                    eprintln!("  [WARN] Failed to parse {}: {}", url, e);
                }
            }
        }

        let mut sorted = self.topological_sort(&graph)?;
        
        // Remove duplicates by package name (keep the full path versions)
        let mut seen = HashSet::new();
        sorted.retain(|pkg| {
            // Only process packages with category paths (e.g., "general/libxml2")
            if !pkg.contains('/') {
                return false;
            }
            
            let pkg_name = pkg.split('/').last().unwrap_or(pkg);
            seen.insert(pkg_name.to_string())
        });
        
        Ok(sorted)
    }

    async fn parse_package_page(&mut self, url: &str) -> Result<Package, Box<dyn std::error::Error>> {
        let html_content = html::get(url).await?;
        let document = Html::parse_document(&html_content);

        let (name, version) = self.extract_package_info(&document, url)?;
        let mut package = Package::new(name.clone(), version, url.to_string());

        for dep_type in &[DependencyType::Required, DependencyType::Recommended, DependencyType::Optional] {
            let deps = self.extract_dependencies(&document, dep_type, url)?;
            if !deps.is_empty() {
                package.dependencies.insert(dep_type.clone(), deps);
            }
        }

        self.cache.insert(name, package.clone());
        Ok(package)
    }

    fn extract_package_info(&self, document: &Html, url: &str) -> Result<(String, String), Box<dyn std::error::Error>> {
        let title_selector = Selector::parse("h1.sect1, title")
            .map_err(|e| format!("Invalid title selector: {}", e))?;
        
        if let Some(title_el) = document.select(&title_selector).next() {
            let title = title_el.text().collect::<String>().trim().to_string();
            
            // Try to extract name and version from title like "Firefox-140.7.0esr"
            let re = regex::Regex::new(r"^([a-zA-Z][a-zA-Z0-9_-]*)-([0-9].*)$")?;
            if let Some(caps) = re.captures(&title) {
                let name = caps.get(1).unwrap().as_str().to_lowercase();
                let version = caps.get(2).unwrap().as_str().to_string();
                return Ok((name, version));
            }
        }

        // Fallback: extract from URL
        let url_parts: Vec<&str> = url.split('/').collect();
        let filename = url_parts.last().unwrap_or(&"unknown");
        let name = filename.trim_end_matches(".html");
        
        Ok((name.to_string(), "latest".to_string()))
    }

    fn extract_dependencies(&self, document: &Html, dep_type: &DependencyType, current_url: &str) -> Result<Vec<String>, Box<dyn std::error::Error>> {
        let class_name = match dep_type {
            DependencyType::Required => "required",
            DependencyType::Recommended => "recommended",
            DependencyType::Optional => "optional",
        };

        let selector_str = format!("p.{}", class_name);
        let selector = Selector::parse(&selector_str)
            .map_err(|e| format!("Invalid selector: {}", e))?;

        let mut dependencies = Vec::new();

        // Extract current category from URL
        let current_category = current_url
            .trim_end_matches(".html")
            .rsplit('/')
            .nth(1)
            .unwrap_or("general");

        if let Some(p_el) = document.select(&selector).next() {
            let link_selector = Selector::parse("a.xref")
                .map_err(|e| format!("Invalid link selector: {}", e))?;
            
            for link in p_el.select(&link_selector) {
                if let Some(href) = link.value().attr("href") {
                    // Handle relative URLs - remove ../ and .html
                    let dep_path = href
                        .trim_start_matches("../")
                        .trim_end_matches(".html");
                    
                    if !dep_path.is_empty() {
                        // If the dependency doesn't have a path, assume it's in the same category
                        let full_path = if dep_path.contains('/') {
                            dep_path.to_string()
                        } else {
                            format!("{}/{}", current_category, dep_path)
                        };
                        dependencies.push(full_path);
                    }
                }
            }
        }

        Ok(dependencies)
    }

    fn topological_sort(&self, graph: &HashMap<String, HashSet<String>>) -> Result<Vec<String>, Box<dyn std::error::Error>> {
        let mut in_degree: HashMap<String, usize> = HashMap::new();
        let mut result = Vec::new();
        let mut queue = VecDeque::new();

        for node in graph.keys() {
            in_degree.entry(node.clone()).or_insert(0);
        }

        for (_node, deps) in graph {
            for dep in deps {
                *in_degree.entry(dep.clone()).or_insert(0) += 1;
            }
        }

        for (node, &degree) in &in_degree {
            if degree == 0 {
                queue.push_back(node.clone());
            }
        }

        while let Some(node) = queue.pop_front() {
            result.push(node.clone());

            if let Some(deps) = graph.get(&node) {
                for dep in deps {
                    if let Some(degree) = in_degree.get_mut(dep) {
                        *degree -= 1;
                        if *degree == 0 {
                            queue.push_back(dep.clone());
                        }
                    }
                }
            }
        }

        if result.len() != graph.len() {
            eprintln!("[WARN] Cycle detected in dependency graph!");
            eprintln!("  Resolved: {} packages", result.len());
            eprintln!("  Total: {} packages", graph.len());
        }

        result.reverse();
        Ok(result)
    }
}

pub async fn resolve_package(url: &str, include_optional: bool) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let mut resolver = DependencyResolver::new();
    resolver.resolve(url, include_optional).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dependency_type_equality() {
        assert_eq!(DependencyType::Required, DependencyType::Required);
        assert_eq!(DependencyType::Recommended, DependencyType::Recommended);
        assert_eq!(DependencyType::Optional, DependencyType::Optional);
        assert_ne!(DependencyType::Required, DependencyType::Optional);
    }

    #[test]
    fn test_dependency_type_hash() {
        use std::collections::HashSet;
        let mut set = HashSet::new();
        set.insert(DependencyType::Required);
        set.insert(DependencyType::Required);
        assert_eq!(set.len(), 1);
    }

    #[test]
    fn test_package_new() {
        let pkg = Package::new(
            "test".to_string(),
            "1.0.0".to_string(),
            "https://example.com/test".to_string(),
        );
        
        assert_eq!(pkg.name, "test");
        assert_eq!(pkg.version, "1.0.0");
        assert_eq!(pkg.url, "https://example.com/test");
        assert!(pkg.dependencies.is_empty());
    }

    #[test]
    fn test_dependency_resolver_new() {
        let resolver = DependencyResolver::new();
        assert!(resolver.cache.is_empty());
        assert_eq!(resolver.version, "svn");
    }

    #[test]
    fn test_dependency_resolver_with_version() {
        let resolver = DependencyResolver::with_version("8.2");
        assert_eq!(resolver.version, "8.2");
    }

    #[test]
    fn test_parse_blfs_url_full() {
        let resolver = DependencyResolver::new();
        let (version, path) = resolver.parse_blfs_url(
            "https://www.linuxfromscratch.org/blfs/view/svn/xsoft/firefox.html"
        );
        
        assert_eq!(version, "svn");
        assert_eq!(path, "xsoft/firefox.html");
    }

    #[test]
    fn test_parse_blfs_url_versioned() {
        let resolver = DependencyResolver::new();
        let (version, path) = resolver.parse_blfs_url(
            "https://www.linuxfromscratch.org/blfs/view/8.2/xsoft/chromium.html"
        );
        
        assert_eq!(version, "8.2");
        assert_eq!(path, "xsoft/chromium.html");
    }

    #[test]
    fn test_parse_blfs_url_relative() {
        let resolver = DependencyResolver::new();
        let (version, path) = resolver.parse_blfs_url("xsoft/firefox.html");
        
        assert_eq!(version, "svn");
        assert_eq!(path, "xsoft/firefox.html");
    }

    #[test]
    fn test_build_url_relative() {
        let resolver = DependencyResolver::new();
        let url = resolver.build_url("xsoft/firefox");
        
        assert_eq!(url, "https://www.linuxfromscratch.org/blfs/view/svn/xsoft/firefox.html");
    }

    #[test]
    fn test_build_url_with_html_suffix() {
        let resolver = DependencyResolver::new();
        let url = resolver.build_url("xsoft/firefox.html");
        
        assert_eq!(url, "https://www.linuxfromscratch.org/blfs/view/svn/xsoft/firefox.html");
    }

    #[test]
    fn test_build_url_full() {
        let resolver = DependencyResolver::new();
        let url = resolver.build_url("https://example.com/page.html");
        
        assert_eq!(url, "https://example.com/page.html");
    }

    #[test]
    fn test_topological_sort_simple() {
        let resolver = DependencyResolver::new();
        let mut graph: HashMap<String, HashSet<String>> = HashMap::new();
        
        graph.insert("a".to_string(), vec!["b".to_string()].into_iter().collect());
        graph.insert("b".to_string(), vec![].into_iter().collect());
        
        let result = resolver.topological_sort(&graph).unwrap();
        
        assert_eq!(result.len(), 2);
        assert_eq!(result[0], "b");
        assert_eq!(result[1], "a");
    }

    #[test]
    fn test_topological_sort_chain() {
        let resolver = DependencyResolver::new();
        let mut graph: HashMap<String, HashSet<String>> = HashMap::new();
        
        graph.insert("a".to_string(), vec!["b".to_string()].into_iter().collect());
        graph.insert("b".to_string(), vec!["c".to_string()].into_iter().collect());
        graph.insert("c".to_string(), vec![].into_iter().collect());
        
        let result = resolver.topological_sort(&graph).unwrap();
        
        assert_eq!(result.len(), 3);
        assert_eq!(result[0], "c");
        assert_eq!(result[1], "b");
        assert_eq!(result[2], "a");
    }

    #[test]
    fn test_topological_sort_empty() {
        let resolver = DependencyResolver::new();
        let graph: HashMap<String, HashSet<String>> = HashMap::new();
        
        let result = resolver.topological_sort(&graph).unwrap();
        assert!(result.is_empty());
    }

    #[test]
    fn test_topological_sort_multiple_deps() {
        let resolver = DependencyResolver::new();
        let mut graph: HashMap<String, HashSet<String>> = HashMap::new();
        
        graph.insert("a".to_string(), vec!["b".to_string(), "c".to_string()].into_iter().collect());
        graph.insert("b".to_string(), vec![].into_iter().collect());
        graph.insert("c".to_string(), vec![].into_iter().collect());
        
        let result = resolver.topological_sort(&graph).unwrap();
        
        assert_eq!(result.len(), 3);
        assert_eq!(result[2], "a");
    }
}
