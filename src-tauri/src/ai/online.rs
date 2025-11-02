use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;
use anyhow::{Result, Context};
use crate::ai::llm::{LLMMessage, FunctionDefinition};

/// OpenAI-compatible API client
pub struct OnlineAPIClient {
    client: Client,
    base_url: String,
    api_key: String,
    model_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Tool {
    #[serde(rename = "type")]
    tool_type: String,
    function: FunctionDefinition,
}

#[derive(Debug, Serialize, Deserialize)]
struct ChatCompletionRequest {
    model: String,
    messages: Vec<ChatMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    functions: Option<Vec<FunctionDefinition>>, // Legacy format
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<Vec<Tool>>, // Modern format
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_choice: Option<serde_json::Value>, // "auto" or specific tool
    stream: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct ChatMessage {
    role: String,
    content: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct ChatCompletionResponse {
    choices: Vec<Choice>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Choice {
    message: ResponseMessage,
}

#[derive(Debug, Serialize, Deserialize)]
struct ToolCall {
    id: Option<String>,
    #[serde(rename = "type")]
    call_type: Option<String>,
    function: Option<FunctionCall>,
}

#[derive(Debug, Serialize, Deserialize)]
struct ResponseMessage {
    content: Option<String>,
    #[serde(rename = "function_call")]
    function_call: Option<FunctionCall>, // Legacy format
    #[serde(rename = "tool_calls")]
    tool_calls: Option<Vec<ToolCall>>, // Modern format
}

#[derive(Debug, Serialize, Deserialize)]
struct FunctionCall {
    name: String,
    arguments: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct EmbeddingRequest {
    input: Vec<String>,
    model: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct EmbeddingResponse {
    data: Vec<EmbeddingData>,
}

#[derive(Debug, Serialize, Deserialize)]
struct EmbeddingData {
    embedding: Vec<f32>,
}

impl OnlineAPIClient {
    pub fn new(base_url: String, api_key: String, model_name: String) -> Self {
        let client = Client::builder()
            .build()
            .expect("Failed to create HTTP client");

        OnlineAPIClient {
            client,
            base_url,
            api_key,
            model_name,
        }
    }

    /// Generate chat completion
    pub async fn chat_completion(
        &self,
        messages: Vec<LLMMessage>,
        functions: Option<Vec<FunctionDefinition>>,
    ) -> Result<crate::ai::llm::LLMResponse> {
        let chat_messages: Vec<ChatMessage> = messages
            .into_iter()
            .map(|m| ChatMessage {
                role: m.role,
                content: m.content,
            })
            .collect();

        // Convert functions to tools format (modern API) if functions are provided
        let tools = functions.as_ref().map(|funcs| {
            funcs.iter().map(|f| Tool {
                tool_type: "function".to_string(),
                function: f.clone(),
            }).collect()
        });
        
        let request = ChatCompletionRequest {
            model: self.model_name.clone(),
            messages: chat_messages,
            functions: functions.clone(), // Keep for compatibility
            tools, // Modern format
            tool_choice: Some(serde_json::json!("auto")), // Auto-select tools
            stream: false,
        };

        let url = format!("{}/chat/completions", self.base_url);
        println!("   📡 API Request: POST {} (model: {})", url, self.model_name);
        println!("   📡 Request size: {} messages, {} chars total", 
            request.messages.len(),
            request.messages.iter().map(|m| m.content.len()).sum::<usize>());
        
        let response = self.client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await
            .context("Failed to send chat completion request")?;
        
        let status = response.status();
        println!("   📡 API Response: {} {}", status.as_u16(), status.as_str());
        
        if !status.is_success() {
            let error_text = response.text().await.unwrap_or_default();
            eprintln!("   ✗ API Error: {}", error_text);
            return Err(anyhow::anyhow!("API returned error: {} - {}", status, error_text));
        }

        let completion: ChatCompletionResponse = response
            .json()
            .await
            .context("Failed to parse chat completion response")?;

        let mut function_calls = Vec::new();
        let mut content = String::new();

        if let Some(choice) = completion.choices.first() {
            if let Some(msg_content) = &choice.message.content {
                content = msg_content.clone();
                println!("   📝 LLM Content: {} chars", content.len());
            }

            // Handle legacy function_call format
            if let Some(fc) = &choice.message.function_call {
                println!("   🔧 Function call (legacy): {}", fc.name);
                if let Ok(args) = serde_json::from_str::<serde_json::Value>(&fc.arguments) {
                    function_calls.push(crate::ai::llm::FunctionCall {
                        name: fc.name.clone(),
                        arguments: args,
                    });
                } else {
                    eprintln!("   ✗ Failed to parse function call arguments");
                }
            }
            
            // Handle modern tool_calls format (OpenAI/OpenRouter)
            if let Some(tool_calls) = &choice.message.tool_calls {
                println!("   🔧 Tool calls (modern): {} calls", tool_calls.len());
                for tool_call in tool_calls {
                    if let Some(func) = &tool_call.function {
                        println!("   🔧 Tool call function: {}", func.name);
                        if let Ok(args) = serde_json::from_str::<serde_json::Value>(&func.arguments) {
                            function_calls.push(crate::ai::llm::FunctionCall {
                                name: func.name.clone(),
                                arguments: args,
                            });
                        } else {
                            eprintln!("   ✗ Failed to parse tool call arguments");
                        }
                    }
                }
            }
        }
        
        println!("   📊 Function calls returned: {}", function_calls.len());

        Ok(crate::ai::llm::LLMResponse {
            content,
            function_calls,
        })
    }

    /// Generate embeddings
    pub async fn embeddings(&self, texts: Vec<String>) -> Result<Vec<Vec<f32>>> {
        let request = EmbeddingRequest {
            input: texts,
            model: "text-embedding-ada-002".to_string(), // Default, can be configured
        };

        let url = format!("{}/embeddings", self.base_url);
        let response = self.client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await
            .context("Failed to send embeddings request")?;

        let embedding_response: EmbeddingResponse = response
            .json()
            .await
            .context("Failed to parse embeddings response")?;

        Ok(embedding_response.data.into_iter().map(|d| d.embedding).collect())
    }
}

