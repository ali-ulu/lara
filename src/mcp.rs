use serde_json::{json, Value};
use sqlx::SqlitePool;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

pub async fn run(pool: SqlitePool) {
    let stdin = BufReader::new(tokio::io::stdin());
    let mut lines = stdin.lines();
    let mut stdout = tokio::io::stdout();

    while let Ok(Some(line)) = lines.next_line().await {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let err = json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": { "code": -32700, "message": format!("Parse error: {e}") }
                });
                let _ = write_line(&mut stdout, &err).await;
                continue;
            }
        };

        if let Some(resp) = handle_request(&pool, &req).await {
            let _ = write_line(&mut stdout, &resp).await;
        }
    }
}

async fn write_line(stdout: &mut tokio::io::Stdout, val: &Value) -> std::io::Result<()> {
    let mut s = serde_json::to_string(val).unwrap_or_else(|_| "{}".into());
    s.push('\n');
    stdout.write_all(s.as_bytes()).await?;
    stdout.flush().await
}

pub async fn handle_request(pool: &SqlitePool, req: &Value) -> Option<Value> {
    let id = req.get("id")?.clone();
    let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");

    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "lara", "version": "0.1.0" }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => {
            let tools: Vec<Value> = crate::llm::tool_definitions()
                .into_iter()
                .map(|t| {
                    json!({
                        "name": t.get("name").cloned().unwrap_or(Value::Null),
                        "description": t.get("description").cloned().unwrap_or(Value::Null),
                        "inputSchema": t.get("input_schema").cloned().unwrap_or_else(|| json!({"type": "object"}))
                    })
                })
                .collect();
            Ok(json!({ "tools": tools }))
        }
        "tools/call" => {
            let params = req.get("params").cloned().unwrap_or_else(|| json!({}));
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            let out = crate::llm::execute_tool(pool, name, &args).await;
            Ok(json!({
                "content": [{ "type": "text", "text": out }]
            }))
        }
        _ => Err((-32601, "Method not found")),
    };

    Some(match result {
        Ok(res) => json!({ "jsonrpc": "2.0", "id": id, "result": res }),
        Err((code, msg)) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": msg } }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    async fn test_pool() -> SqlitePool {
        SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("bellek veritabani acilamadi")
    }

    #[tokio::test]
    async fn id_olmayan_istek_yanit_uretmez() {
        let pool = test_pool().await;
        let notif = json!({"jsonrpc": "2.0", "method": "initialize"});
        assert!(handle_request(&pool, &notif).await.is_none());
    }

    #[tokio::test]
    async fn initialize_protokol_bilgisini_ve_id_yi_dondurur() {
        let pool = test_pool().await;
        let resp = handle_request(&pool, &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize"}))
            .await
            .unwrap();
        assert_eq!(resp["jsonrpc"], "2.0");
        assert_eq!(resp["id"], 1);
        assert_eq!(resp["result"]["protocolVersion"], "2024-11-05");
        assert_eq!(resp["result"]["serverInfo"]["name"], "lara");
    }

    #[tokio::test]
    async fn ping_bos_sonuc_dondurur() {
        let pool = test_pool().await;
        let resp = handle_request(&pool, &json!({"jsonrpc": "2.0", "id": "p", "method": "ping"}))
            .await
            .unwrap();
        assert_eq!(resp["result"], json!({}));
    }

    #[tokio::test]
    async fn bilinmeyen_metot_jsonrpc_hatasi_dondurur() {
        let pool = test_pool().await;
        let resp = handle_request(&pool, &json!({"jsonrpc": "2.0", "id": 9, "method": "yok/boyle"}))
            .await
            .unwrap();
        assert_eq!(resp["error"]["code"], -32601);
        assert_eq!(resp["error"]["message"], "Method not found");
        assert_eq!(resp["id"], 9);
    }

    #[tokio::test]
    async fn tools_list_semaya_uygun_tanimlar_dondurur() {
        let pool = test_pool().await;
        let resp = handle_request(&pool, &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}))
            .await
            .unwrap();
        let tools = resp["result"]["tools"].as_array().unwrap();
        assert!(!tools.is_empty());
        for t in tools {
            assert!(t["name"].is_string(), "ad eksik: {t}");
            assert!(t["inputSchema"].is_object(), "sema eksik: {t}");
        }
        assert!(tools.iter().any(|t| t["name"] == "get_help"));
    }

    #[tokio::test]
    async fn tools_call_metin_icerigi_dondurur() {
        let pool = test_pool().await;
        let resp = handle_request(
            &pool,
            &json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
                    "params": {"name": "get_help", "arguments": {}}}),
        )
        .await
        .unwrap();
        let content = resp["result"]["content"].as_array().unwrap();
        assert_eq!(content[0]["type"], "text");
        assert!(content[0]["text"].as_str().unwrap().contains("Lara"));
    }
}
