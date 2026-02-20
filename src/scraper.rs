use crate::command_parser::CommandParser;
use crate::html;
use crate::parser::ParsedCommand;
use scraper::{Html, Selector};

pub async fn scrape_commands(url: &str, selector: &str) -> Result<Vec<ParsedCommand>, Box<dyn std::error::Error>> {
    let html_content = html::get(url).await?;
    let document = Html::parse_document(&html_content);
    
    let sel = Selector::parse(selector).map_err(|e| format!("Invalid selector: {}", e))?;
    let elements = document.select(&sel);
    
    let parser = CommandParser::new();
    let mut all_commands = Vec::new();
    
    for el in elements {
        let inner_html = el.inner_html();
        let re = regex::Regex::new(r"<kbd[^>]*>([\s\S]*?)</kbd>")?;
        
        if let Some(caps) = re.captures(&inner_html) {
            if let Some(command_text) = caps.get(1) {
                let text = command_text.as_str().trim();
                let parsed = parser.parse(text);
                all_commands.extend(parsed);
            }
        }
    }
    
    Ok(all_commands)
}
