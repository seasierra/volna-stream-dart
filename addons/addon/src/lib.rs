//! What an addon written in Rust needs to answer VolnaStream. `addons/README.md` describes the
//! exchange, which any language can take part in.

use std::{env, future::Future, path::PathBuf, sync::Arc};

use anyhow::{Context, Result};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};
use tokio::{
    io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader},
    sync::mpsc,
};

#[derive(Deserialize)]
struct Request {
    id: u64,
    method: String,
    #[serde(default)]
    args: Value,
}

/// The folder where this addon may keep things. The app creates it.
pub fn data_folder() -> Result<PathBuf> {
    env::var_os("VOLNA_ADDON_DATA").map(PathBuf::from).context("VOLNA_ADDON_DATA is not set; the app starts addons")
}

pub fn args<T: DeserializeOwned>(value: Value) -> Result<T> {
    serde_json::from_value(value).context("unexpected arguments")
}

/// Answers the app's requests until it closes the connection, several at a time.
pub async fn serve<F, A>(answer: F) -> Result<()>
where
    F: Fn(String, Value) -> A + Send + Sync + 'static,
    A: Future<Output = Result<Value>> + Send,
{
    exchange(BufReader::new(tokio::io::stdin()), tokio::io::stdout(), answer).await
}

async fn exchange<F, A>(input: impl AsyncBufRead + Unpin, mut output: impl AsyncWrite + Unpin + Send + 'static, answer: F) -> Result<()>
where
    F: Fn(String, Value) -> A + Send + Sync + 'static,
    A: Future<Output = Result<Value>> + Send,
{
    let answer = Arc::new(answer);
    let (send, mut ready) = mpsc::unbounded_channel::<String>();
    let writer = tokio::spawn(async move {
        while let Some(line) = ready.recv().await {
            output.write_all(line.as_bytes()).await?;
            output.flush().await?;
        }
        std::io::Result::Ok(())
    });
    let mut lines = input.lines();
    while let Some(line) = lines.next_line().await? {
        let Ok(request) = serde_json::from_str::<Request>(&line) else { continue };
        let (answer, send) = (answer.clone(), send.clone());
        tokio::spawn(async move {
            let reply = match answer(request.method, request.args).await {
                Ok(result) => json!({ "id": request.id, "result": result }),
                Err(error) => json!({ "id": request.id, "error": format!("{error:#}") }),
            };
            let _ = send.send(format!("{reply}\n"));
        });
    }
    drop(send);
    writer.await??;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn answers_each_request() {
        let asked = concat!(
            "{\"id\":1,\"method\":\"double\",\"args\":21}\n",
            "not a request\n",
            "{\"id\":2,\"method\":\"other\"}\n",
        );
        let (output, mut given) = tokio::io::duplex(1024);
        exchange(asked.as_bytes(), output, |method, args| async move {
            anyhow::ensure!(method == "double", "unknown method {method}");
            Ok(json!(args.as_u64().unwrap() * 2))
        })
        .await
        .unwrap();
        let mut text = String::new();
        tokio::io::AsyncReadExt::read_to_string(&mut given, &mut text).await.unwrap();
        let mut replies: Vec<Value> = text.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        replies.sort_by_key(|r| r["id"].as_u64());
        assert_eq!(replies, [json!({ "id": 1, "result": 42 }), json!({ "id": 2, "error": "unknown method other" })]);
    }
}
