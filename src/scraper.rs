use crate::parser::ParsedCommand;
use crate::html;
use scraper::{Html, Selector};

fn decode_html_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

fn strip_html_tags(s: &str) -> String {
    let re = regex::Regex::new(r"<[^>]*>").unwrap();
    re.replace_all(s, "").to_string()
}

pub async fn scrape_commands(url: &str, selector: &str) -> Result<Vec<ParsedCommand>, Box<dyn std::error::Error>> {
    let html_content = html::get(url).await?;
    let document = Html::parse_document(&html_content);
    
    let sel = Selector::parse(selector).map_err(|e| format!("Invalid selector: {}", e))?;
    let elements = document.select(&sel);
    
    let parser = crate::command_parser::CommandParser::new();
    let mut all_commands = Vec::new();
    
    for el in elements {
        let inner_html = el.inner_html();
        let re = regex::Regex::new(r"<kbd[^>]*>([\s\S]*?)</kbd>")?;
        
        if let Some(caps) = re.captures(&inner_html) {
            if let Some(command_text) = caps.get(1) {
                let text = command_text.as_str().trim();
                let decoded = decode_html_entities(text);
                let cleaned = strip_html_tags(&decoded);
                let parsed = parser.parse(&cleaned);
                all_commands.extend(parsed);
            }
        }
    }
    
    Ok(all_commands)
}
