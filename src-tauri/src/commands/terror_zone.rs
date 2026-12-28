use crate::error::AppError;
use serde::Deserialize;
use std::time::Duration;

const API_URL: &str = "https://api.d2-trade.com.cn/api/query/tz_online/zh-cn";

#[derive(Debug, Deserialize)]
struct TerrorZoneApiResponse {
    status: String,
    data: Option<Vec<TerrorZoneApiItem>>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct TerrorZoneApiItem {
    pub time: i64,
    pub end_time: i64,
    name: ZoneName,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum ZoneName {
    Single(String),
    Multiple(Vec<String>),
}

impl ZoneName {
    fn names(&self) -> Vec<String> {
        match self {
            ZoneName::Single(name) => vec![name.clone()],
            ZoneName::Multiple(names) => names.clone(),
        }
        .into_iter()
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .collect()
    }
}

impl TerrorZoneApiItem {
    pub(crate) fn names(&self) -> Vec<String> {
        self.name.names()
    }
}

pub(crate) async fn fetch_terror_zone_items() -> Result<Vec<TerrorZoneApiItem>, AppError> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|err| AppError::FileError(format!("创建 TZ 请求客户端失败: {}", err)))?;

    let response = client
        .get(API_URL)
        .send()
        .await
        .map_err(|err| AppError::FileError(format!("获取 TZ 预报失败: {}", err)))?;

    if !response.status().is_success() {
        return Err(AppError::FileError(format!(
            "获取 TZ 预报失败: HTTP {}",
            response.status()
        )));
    }

    let body = response
        .text()
        .await
        .map_err(|err| AppError::FileError(format!("读取 TZ 预报失败: {}", err)))?;

    let api_data: TerrorZoneApiResponse = serde_json::from_str(&body)?;
    if api_data.status != "ok" {
        return Err(AppError::FileError("TZ 预报接口返回异常".to_string()));
    }

    Ok(api_data.data.unwrap_or_default())
}
