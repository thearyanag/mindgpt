use reqwest;
use scraper::{Html, Selector};
use anyhow::{Result, Context};
use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FetchedContent {
    pub url: String,
    pub title: String,
    pub domain: String,
    pub description: Option<String>,
    pub text: String,
    pub source: Option<String>,
}

pub struct ContentFetcher;

impl ContentFetcher {
    /// Fetch content from a URL
    pub async fn fetch_url(url: &str) -> Result<FetchedContent> {
        let url_obj = Url::parse(url)
            .context("Invalid URL")?;

        // Fetch the HTML content
        let client = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36")
            .build()?;

        let response = client
            .get(url)
            .send()
            .await
            .context("Failed to fetch URL")?;

        let html_content = response
            .text()
            .await
            .context("Failed to read response body")?;

        // Parse HTML and extract main content
        let document = Html::parse_document(&html_content);
        
        // Extract title
        let title_selector = Selector::parse("title").unwrap();
        let title = document
            .select(&title_selector)
            .next()
            .map(|el| el.text().collect::<String>().trim().to_string())
            .unwrap_or_else(|| url_obj.host_str().unwrap_or("Untitled").to_string());

        // Extract description from meta tags
        let description = Self::extract_meta_description(&document);

        // Extract main content - try common article/content selectors
        let text = Self::extract_main_content(&document);

        // Get domain
        let domain = url_obj
            .host_str()
            .unwrap_or("unknown")
            .to_string();

        Ok(FetchedContent {
            url: url.to_string(),
            title,
            domain,
            description,
            text,
            source: Some(url.to_string()),
        })
    }

    /// Extract meta description from HTML
    fn extract_meta_description(document: &Html) -> Option<String> {
        let meta_selector = Selector::parse("meta[name='description']").ok()?;
        document
            .select(&meta_selector)
            .next()
            .and_then(|el| el.value().attr("content"))
            .map(|s| s.to_string())
    }

    /// Extract main content from HTML
    /// Tries multiple selectors to find article content
    fn extract_main_content(document: &Html) -> String {
        // Try common article/content selectors in order of preference
        let selectors = [
            "article",
            "[role='article']",
            "main",
            ".content",
            ".post",
            ".article",
            "#content",
            "#main",
            ".entry-content",
            "body",
        ];

        for selector_str in &selectors {
            if let Ok(selector) = Selector::parse(selector_str) {
                if let Some(element) = document.select(&selector).next() {
                    let text = element.text().collect::<Vec<_>>().join(" ");
                    if text.len() > 100 {
                        // Found substantial content
                        return Self::clean_text(&text);
                    }
                }
            }
        }

        // Fallback: extract from body
        if let Ok(body_selector) = Selector::parse("body") {
            if let Some(body) = document.select(&body_selector).next() {
                return Self::clean_text(&body.text().collect::<Vec<_>>().join(" "));
            }
        }

        String::new()
    }

    /// Clean extracted text
    fn clean_text(text: &str) -> String {
        text.lines()
            .map(|line| line.trim())
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore] // Requires network access
    async fn test_fetch_url() {
        let result = ContentFetcher::fetch_url("https://example.com").await;
        assert!(result.is_ok());
        let content = result.unwrap();
        assert_eq!(content.domain, "example.com");
        assert!(!content.title.is_empty());
    }
}

