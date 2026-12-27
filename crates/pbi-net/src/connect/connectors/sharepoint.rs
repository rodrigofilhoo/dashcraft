//! SharePoint Online / OneDrive connector (`SharePoint.Files`, `SharePoint.Tables`).

use std::sync::Arc;

use crate::connect::credentials::Credential;
use crate::connect::http::{HttpRequest, RetryPolicy, Transport, send_with_retry};
use crate::connect::sdk::*;
use crate::connect::value::{Column, DataType, Schema, Table, Value};

use super::rest::json_to_value;

pub const KIND_SHAREPOINT: &str = "SharePoint";

/// SharePoint Online / OneDrive REST connector.
pub struct SharePointConnector {
    http: Arc<dyn Transport>,
    retry: RetryPolicy,
}

impl std::fmt::Debug for SharePointConnector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SharePointConnector")
            .finish_non_exhaustive()
    }
}

impl SharePointConnector {
    #[must_use]
    pub fn new(http: Arc<dyn Transport>) -> Self {
        Self {
            http,
            retry: RetryPolicy::default(),
        }
    }

    fn apply_auth(req: HttpRequest, cred: Option<&Credential>) -> HttpRequest {
        let req = req.header("Accept", "application/json;odata=nometadata");
        match cred {
            Some(Credential::OAuth { access_token, .. }) => {
                req.header("Authorization", &format!("Bearer {access_token}"))
            }
            Some(Credential::Key { key }) => req.header("Authorization", &format!("Bearer {key}")),
            Some(Credential::UsernamePassword { username, password }) => {
                use base64::Engine as _;
                let tok = base64::engine::general_purpose::STANDARD
                    .encode(format!("{username}:{password}"));
                req.header("Authorization", &format!("Basic {tok}"))
            }
            _ => req,
        }
    }

    fn fetch_json(&self, url: &str, ctx: &Context<'_>) -> Result<serde_json::Value> {
        let req = Self::apply_auth(HttpRequest::get(url), ctx.credential.as_ref());
        let resp = send_with_retry(&*self.http, &req, &self.retry, &ctx.cancel, ctx.diagnostics)?;
        if resp.status >= 400 {
            return Err(ConnectorError::DataSource(format!(
                "SharePoint HTTP {} from {url}",
                resp.status
            )));
        }
        resp.json()
    }
}

impl Connector for SharePointConnector {
    fn info(&self) -> ConnectorInfo {
        ConnectorInfo {
            kind: KIND_SHAREPOINT.into(),
            version: "1.0".into(),
            publish: PublishInfo {
                name: "SharePoint Online".into(),
                category: "Online Services".into(),
                description: "SharePoint Online lists and document libraries via REST API".into(),
                beta: false,
            },
            auth_kinds: vec![AuthKind::Aad, AuthKind::OAuth, AuthKind::UsernamePassword],
            capabilities: Capabilities {
                schema_discovery: true,
                ..Default::default()
            },
            params: vec![ParamSpec {
                key: "url".into(),
                caption: "Site URL".into(),
                required: true,
                advanced: false,
                sample: "https://contoso.sharepoint.com/sites/analytics".into(),
            }],
        }
    }

    fn resource(&self, params: &ConnectionParams) -> Result<DataSourceRef> {
        let url = params
            .get("url")
            .or_else(|| params.get("endpoint"))
            .map(|s| s.trim().trim_end_matches('/').to_owned())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ConnectorError::Expression("SharePoint requires 'url'".into()))?;
        Ok(DataSourceRef::new(KIND_SHAREPOINT, &url))
    }

    fn test_connection(&self, params: &ConnectionParams, ctx: &Context<'_>) -> Result<()> {
        let r = self.resource(params)?;
        let _ = self.fetch_json(&format!("{}/_api/web?$select=Title", r.path), ctx)?;
        Ok(())
    }

    fn navigate(&self, params: &ConnectionParams, ctx: &Context<'_>) -> Result<NavNode> {
        let r = self.resource(params)?;
        let json = self.fetch_json(
            &format!("{}/_api/web/lists?$select=Title,BaseTemplate", r.path),
            ctx,
        )?;
        let mut children = Vec::new();
        if let Some(arr) = json.get("value").and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(title) = item.get("Title").and_then(|v| v.as_str()) {
                    children.push(NavNode::leaf(
                        title,
                        vec![title.to_owned()],
                        ItemKind::Table,
                    ));
                }
            }
        }
        Ok(NavNode::folder(
            "SharePoint Lists",
            vec![],
            ItemKind::Folder,
            children,
        ))
    }

    fn schema(
        &self,
        _params: &ConnectionParams,
        _item: &[String],
        _ctx: &Context<'_>,
    ) -> Result<Schema> {
        Ok(Schema::new(vec![]))
    }

    fn execute(
        &self,
        params: &ConnectionParams,
        req: &ExecRequest,
        ctx: &Context<'_>,
    ) -> Result<ExecOutcome> {
        let r = self.resource(params)?;
        let mode = params.get("mode").map(String::as_str).unwrap_or("tables");
        let list_name = req.item.last().map(String::as_str).unwrap_or("Documents");
        let url = if mode == "files" && req.item.is_empty() {
            format!("{}/_api/web/lists/getbytitle('Documents')/items", r.path)
        } else {
            let escaped = list_name.replace('\'', "''");
            format!("{}/_api/web/lists/getbytitle('{escaped}')/items", r.path)
        };

        let json = self.fetch_json(&url, ctx)?;
        let arr = json
            .get("value")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        let mut col_names: Vec<String> = Vec::new();
        for item in &arr {
            if let Some(obj) = item.as_object() {
                for k in obj.keys() {
                    if !col_names.contains(k) {
                        col_names.push(k.clone());
                    }
                }
            }
        }

        let mut rows = Vec::with_capacity(arr.len());
        for item in &arr {
            let obj = item.as_object();
            let row = col_names
                .iter()
                .map(|c| {
                    obj.and_then(|o| o.get(c))
                        .map(json_to_value)
                        .unwrap_or(Value::Null)
                })
                .collect();
            rows.push(row);
        }

        let cols = col_names
            .into_iter()
            .map(|c| Column::new(c, DataType::Text))
            .collect();
        let table = Table::new(Schema::new(cols), rows);
        Ok(ExecOutcome {
            table,
            folded_steps: 0,
            native_query: None,
            requests: 1,
            bytes: 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connect::diagnostics::Diagnostics;
    use crate::connect::http::{HttpResponse, MockTransport};
    use crate::connect::query::QueryPlan;
    use std::collections::BTreeMap;

    #[test]
    fn sharepoint_navigate_and_execute_list() {
        let mock = Arc::new(MockTransport {
            handler: Box::new(|req| {
                if req.url.contains("_api/web/lists?") {
                    Ok(HttpResponse {
                        status: 200,
                        headers: BTreeMap::new(),
                        body: br#"{"value":[{"Title":"Tasks","BaseTemplate":107}]}"#.to_vec(),
                    })
                } else {
                    Ok(HttpResponse {
                        status: 200,
                        headers: BTreeMap::new(),
                        body: br#"{"value":[{"Id":1,"Title":"Ship Phase 2"}]}"#.to_vec(),
                    })
                }
            }),
        });
        let conn = SharePointConnector::new(mock);
        let diag = Diagnostics::default();
        let ctx = Context {
            credential: Some(Credential::OAuth {
                access_token: "tok".into(),
                refresh_token: None,
                expires_at_unix: None,
            }),
            cancel: CancellationToken::default(),
            diagnostics: &diag,
        };
        let params = [(
            "url".into(),
            "https://contoso.sharepoint.com/sites/bi".into(),
        )]
        .into_iter()
        .collect();
        let nav = conn.navigate(&params, &ctx).expect("nav");
        assert_eq!(nav.children.len(), 1);
        assert_eq!(nav.children[0].name, "Tasks");

        let out = conn
            .execute(
                &params,
                &ExecRequest {
                    item: vec!["Tasks".into()],
                    plan: QueryPlan::default(),
                    row_limit: None,
                },
                &ctx,
            )
            .expect("exec");
        assert_eq!(out.table.rows.len(), 1);
        assert_eq!(out.table.rows[0][1], Value::text("Ship Phase 2"));
    }
}
